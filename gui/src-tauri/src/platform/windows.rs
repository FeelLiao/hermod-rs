//! Windows 平台原生代码：唯一允许 WinRT/Win32 `unsafe` 的模块。
//!
//! - `StoragePermissions`：fail-closed 的私有存储 DACL 后端；
//!   策略判断复用 core 的 `windows_acl_policy`，FFI 只做 token/SID/DACL 搬运。
//! - 系统颜色：WinRT `UISettings` 读取强调色/背景/前景。

use std::io;
use std::path::Path;
use std::sync::Arc;
pub mod picker;

use hermod_core::identity::StoragePermissions;
use hermod_core::identity::windows_acl_policy::{Ace, Principals};

// ---------------------------------------------------------------------------
// DACL 权限后端
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct WindowsStoragePermissions {
    principals: Principals,
    root: Option<std::path::PathBuf>,
}

impl WindowsStoragePermissions {
    pub fn new() -> io::Result<Self> {
        let principals = current_principals()?;
        let root = if principals.package().is_some() {
            // Only trust the package's OS-provided LocalFolder, never a caller-supplied path.
            let folder = windows::Storage::ApplicationData::Current()?
                .LocalFolder()?
                .Path()?;
            use std::os::windows::ffi::OsStringExt;
            let path = std::path::PathBuf::from(std::ffi::OsString::from_wide(&folder));
            if !path.is_absolute() {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            Some(path)
        } else {
            None
        };
        Ok(Self { principals, root })
    }
}

impl StoragePermissions for WindowsStoragePermissions {
    fn private_storage_root(&self) -> io::Result<Option<std::path::PathBuf>> {
        Ok(self.root.clone())
    }

    fn initialize_private(&self, path: &Path, directory: bool) -> io::Result<()> {
        // 契约（core storage.rs）：initialize 只在对象刚创建后被调用，
        // 职责是写入受保护 DACL 并自证；已存在对象从不修复。
        if !path.exists() {
            if directory {
                std::fs::create_dir(path)?;
            } else {
                std::fs::File::create(path)?;
            }
        }
        let result = unsafe { apply_protected_dacl(path, &self.principals, directory) };
        if let Err(error) = result {
            // 应用 ACL 失败：删除刚创建的对象，避免留下宽松条目。
            let _ = if directory {
                std::fs::remove_dir(path)
            } else {
                std::fs::remove_file(path)
            };
            return Err(error);
        }
        self.verify_private(path, directory)
    }

    fn verify_private(&self, path: &Path, directory: bool) -> io::Result<()> {
        let wide = to_wide(path);
        let (owner, protected, entries) = unsafe { read_dacl(&wide)? };
        self.principals
            .verify(&owner, protected, directory, &entries)
    }
}

/// 安装进程级权限后端；必须在 Identity/Contacts 打开前调用。
pub fn install_storage_permissions() -> io::Result<Option<std::path::PathBuf>> {
    let storage = WindowsStoragePermissions::new()?;
    let root = storage.private_storage_root()?;
    picker::set_packaged(root.is_some());
    hermod_core::identity::install_storage_permissions(Arc::new(storage))?;
    Ok(root)
}

/// Publisher-scoped Windows ID for local display only. No protocol identity fallback.
pub fn device_id() -> Option<String> {
    use windows::Security::Cryptography::CryptographicBuffer;
    use windows::System::Profile::{SystemIdentification, SystemIdentificationSource};

    let info = SystemIdentification::GetSystemIdForPublisher().ok()?;
    if info.Source().ok()? == SystemIdentificationSource::None {
        return None;
    }
    let encoded = CryptographicBuffer::EncodeToHexString(&info.Id().ok()?).ok()?;
    let id = String::from_utf16(&encoded).ok()?;
    (!id.is_empty()).then_some(id)
}

#[derive(Default, serde::Serialize)]
pub struct Addresses {
    ipv4: Option<std::net::Ipv4Addr>,
    ipv6: Option<std::net::Ipv6Addr>,
}

fn public_v6(ip: std::net::Ipv6Addr) -> bool {
    let [a, b, ..] = ip.segments();
    // Allocated global unicast space, excluding documentation, special-use and 6to4.
    (0x2000..=0x3fff).contains(&a)
        && !(a == 0x2001 && (b < 0x200 || b == 0xdb8))
        && a != 0x2002
        && !(a == 0x3fff && b < 0x1000)
}

/// Read local unicast addresses, preferring the adapter Windows uses for Internet access.
pub fn addresses() -> windows::core::Result<Addresses> {
    use std::net::IpAddr;
    use windows::Networking::Connectivity::NetworkInformation;

    let preferred = NetworkInformation::GetInternetConnectionProfile()
        .and_then(|profile| profile.NetworkAdapter())
        .and_then(|adapter| adapter.NetworkAdapterId())
        .ok();
    let mut candidates = Vec::new();
    for host in NetworkInformation::GetHostNames()? {
        let Ok(adapter) = host.IPInformation().and_then(|info| info.NetworkAdapter()) else {
            continue;
        };
        let Ok(name) = host.CanonicalName() else {
            continue;
        };
        let Ok(ip) = String::from_utf16_lossy(&name).parse::<IpAddr>() else {
            continue;
        };
        let primary = preferred.is_some() && adapter.NetworkAdapterId().ok() == preferred;
        candidates.push((!primary, ip));
    }
    candidates.sort_by_key(|&(secondary, ip)| {
        (matches!(ip, IpAddr::V4(v) if v.is_link_local()), secondary)
    });
    let mut result = Addresses::default();
    for (_, ip) in candidates {
        match ip {
            IpAddr::V4(v)
                if !v.is_loopback()
                    && !v.is_unspecified()
                    && !v.is_multicast()
                    && !v.is_broadcast() =>
            {
                result.ipv4.get_or_insert(v);
            }
            IpAddr::V6(v) if public_v6(v) => {
                result.ipv6.get_or_insert(v);
            }
            _ => {}
        }
    }
    Ok(result)
}

// ---------------------------------------------------------------------------
// 系统颜色（WinRT UISettings）
// ---------------------------------------------------------------------------

use crate::platform::colors::Rgba;

pub fn read_system_colors() -> Result<(Rgba, Rgba, Rgba), String> {
    use windows::UI::ViewManagement::{UIColorType, UISettings};

    fn to_rgba(value: windows::UI::Color) -> Rgba {
        Rgba {
            r: value.R,
            g: value.G,
            b: value.B,
            a: value.A,
        }
    }
    let settings = UISettings::new().map_err(|e| format!("UISettings: {e}"))?;
    let accent = to_rgba(
        settings
            .GetColorValue(UIColorType::Accent)
            .map_err(|e| format!("accent: {e}"))?,
    );
    let background = to_rgba(
        settings
            .GetColorValue(UIColorType::Background)
            .map_err(|e| format!("background: {e}"))?,
    );
    let foreground = to_rgba(
        settings
            .GetColorValue(UIColorType::Foreground)
            .map_err(|e| format!("foreground: {e}"))?,
    );
    Ok((accent, background, foreground))
}

// ---------------------------------------------------------------------------
// Win32 FFI（本文件是唯一 unsafe 边界）
// ---------------------------------------------------------------------------

use windows::Win32::Foundation::{
    CloseHandle, ERROR_SUCCESS, HANDLE, HLOCAL, LocalFree, WIN32_ERROR,
};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
    GetNamedSecurityInfoW, SDDL_REVISION_1, SE_FILE_OBJECT, SetNamedSecurityInfoW,
};
use windows::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACL, ACL_SIZE_INFORMATION, AclSizeInformation, DACL_SECURITY_INFORMATION,
    GetAce, GetAclInformation, GetSecurityDescriptorControl, GetSecurityDescriptorDacl,
    GetTokenInformation, OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, PSID, SE_DACL_PROTECTED, TOKEN_APPCONTAINER_INFORMATION, TOKEN_QUERY,
    TOKEN_USER, TokenAppContainerSid, TokenIsAppContainer, TokenUser,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{BOOL, PCWSTR, PWSTR};

fn to_wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);
    wide
}

fn pwstr_to_string(pointer: PWSTR) -> io::Result<String> {
    unsafe {
        let mut len = 0usize;
        while *pointer.as_ptr().add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(pointer.as_ptr(), len);
        Ok(String::from_utf16_lossy(slice))
    }
}

fn free_pwstr(pointer: PWSTR) {
    unsafe {
        LocalFree(Some(HLOCAL(pointer.as_ptr().cast())));
    }
}

fn win32_result(code: WIN32_ERROR, context: &'static str) -> io::Result<()> {
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("{context}: {code:?}"),
        ))
    }
}

fn current_principals() -> io::Result<Principals> {
    // SAFETY: The process token is opened once, queried synchronously and closed
    // after the closure, including on error. SID pointers never outlive their buffer.
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).map_err(|e| {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("OpenProcessToken: {e}"),
            )
        })?;
        let result = (|| {
            let query = |class, min: usize| -> io::Result<Vec<usize>> {
                let mut len = 0;
                let _ = GetTokenInformation(token, class, None, 0, &mut len);
                if (len as usize) < min {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                // Pointer-aligned storage covers the fixed header and trailing SID.
                let mut buf = vec![0usize; (len as usize).div_ceil(size_of::<usize>())];
                GetTokenInformation(token, class, Some(buf.as_mut_ptr().cast()), len, &mut len)?;
                Ok(buf)
            };
            let text = |sid: PSID| -> io::Result<String> {
                if sid.0.is_null() {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                let mut s = PWSTR::null();
                ConvertSidToStringSidW(sid, &mut s)?;
                let result = pwstr_to_string(s);
                free_pwstr(s);
                result
            };
            let user = query(TokenUser, size_of::<TOKEN_USER>())?;
            let user_sid = text((*user.as_ptr().cast::<TOKEN_USER>()).User.Sid)?;
            let app = query(TokenIsAppContainer, size_of::<u32>())?;
            let package = if app[0] != 0 {
                let info = query(
                    TokenAppContainerSid,
                    size_of::<TOKEN_APPCONTAINER_INFORMATION>(),
                )?;
                Some(text(
                    (*info.as_ptr().cast::<TOKEN_APPCONTAINER_INFORMATION>()).TokenAppContainer,
                )?)
            } else {
                None
            };
            Principals::new(user_sid, package)
        })();
        let _ = CloseHandle(token);
        result
    }
}

/// 对新建对象写入受保护 DACL（SDDL 由 core 策略生成）。
unsafe fn apply_protected_dacl(
    path: &Path,
    principals: &Principals,
    directory: bool,
) -> io::Result<()> {
    let wide = to_wide(path);
    let sddl_hstring = windows::core::HSTRING::from(principals.private_sddl(directory));
    let mut descriptor = PSECURITY_DESCRIPTOR(std::ptr::null_mut());
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &sddl_hstring,
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )
        .map_err(|e| {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("SDDL convert: {e}"),
            )
        })?;
        let apply = (|| {
            let mut present = BOOL::default();
            let mut dacl: *mut ACL = std::ptr::null_mut();
            let mut defaulted = BOOL::default();
            GetSecurityDescriptorDacl(descriptor, &mut present, &mut dacl, &mut defaulted)
                .map_err(|e| {
                    io::Error::new(io::ErrorKind::PermissionDenied, format!("get dacl: {e}"))
                })?;
            if !present.as_bool() || dacl.is_null() {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "SDDL produced no DACL",
                ));
            }
            win32_result(
                SetNamedSecurityInfoW(
                    PCWSTR(wide.as_ptr()),
                    SE_FILE_OBJECT,
                    DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION,
                    None,
                    None,
                    Some(dacl),
                    None,
                ),
                "SetNamedSecurityInfoW",
            )
        })();
        LocalFree(Some(HLOCAL(descriptor.0)));
        apply
    }
}

/// 读取 owner + 受保护标志 + allow-only ACE 列表，供 core 策略校验。
unsafe fn read_dacl(wide: &[u16]) -> io::Result<(String, bool, Vec<Ace>)> {
    unsafe {
        let mut owner = PSID(std::ptr::null_mut());
        let mut dacl: *mut ACL = std::ptr::null_mut();
        let mut descriptor = PSECURITY_DESCRIPTOR(std::ptr::null_mut());
        win32_result(
            GetNamedSecurityInfoW(
                PCWSTR(wide.as_ptr()),
                SE_FILE_OBJECT,
                OWNER_SECURITY_INFORMATION
                    | DACL_SECURITY_INFORMATION
                    | PROTECTED_DACL_SECURITY_INFORMATION,
                Some(&mut owner),
                None,
                Some(&mut dacl),
                None,
                &mut descriptor,
            ),
            "GetNamedSecurityInfoW",
        )?;

        let read = (|| {
            let mut sid_string = PWSTR::null();
            ConvertSidToStringSidW(owner, &mut sid_string).map_err(|e| {
                io::Error::new(io::ErrorKind::PermissionDenied, format!("owner sid: {e}"))
            })?;
            let owner_value = pwstr_to_string(sid_string)?;
            free_pwstr(sid_string);

            let mut control = 0u16;
            let mut revision = 0u32;
            GetSecurityDescriptorControl(descriptor, &mut control, &mut revision).map_err(|e| {
                io::Error::new(io::ErrorKind::PermissionDenied, format!("control: {e}"))
            })?;
            let protected = control & SE_DACL_PROTECTED.0 != 0;

            let mut entries = Vec::new();
            if !dacl.is_null() {
                let mut size_info = ACL_SIZE_INFORMATION::default();
                GetAclInformation(
                    dacl,
                    (&mut size_info as *mut ACL_SIZE_INFORMATION).cast(),
                    std::mem::size_of::<ACL_SIZE_INFORMATION>() as u32,
                    AclSizeInformation,
                )
                .map_err(|e| {
                    io::Error::new(io::ErrorKind::PermissionDenied, format!("acl info: {e}"))
                })?;
                for index in 0..size_info.AceCount {
                    let mut ace_pointer: *mut core::ffi::c_void = std::ptr::null_mut();
                    GetAce(dacl, index, &mut ace_pointer).map_err(|e| {
                        io::Error::new(io::ErrorKind::PermissionDenied, format!("get ace: {e}"))
                    })?;
                    let ace = ace_pointer.cast::<ACCESS_ALLOWED_ACE>();
                    let header = &(*ace).Header;
                    // 边界/类型检查先行（core 要求适配器负责内存安全检查）。
                    if header.AceSize < std::mem::size_of::<ACCESS_ALLOWED_ACE>() as u16 {
                        return Err(io::Error::new(
                            io::ErrorKind::PermissionDenied,
                            "ACE too small",
                        ));
                    }
                    // SidStart 是 SID 的第一个 DWORD，即 SID 结构的起始地址。
                    let sid_pointer = &raw const (*ace).SidStart;
                    let mut sid_string = PWSTR::null();
                    ConvertSidToStringSidW(PSID(sid_pointer.cast_mut().cast()), &mut sid_string)
                        .map_err(|e| {
                            io::Error::new(io::ErrorKind::PermissionDenied, format!("ace sid: {e}"))
                        })?;
                    let sid = pwstr_to_string(sid_string)?;
                    free_pwstr(sid_string);
                    entries.push(Ace {
                        kind: header.AceType,
                        flags: header.AceFlags,
                        mask: (*ace).Mask,
                        sid,
                    });
                }
            }
            Ok((owner_value, protected, entries))
        })();
        LocalFree(Some(HLOCAL(descriptor.0)));
        read
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn storage_boundary_matches_token() {
        use hermod_core::identity::StoragePermissions;
        let backend = super::WindowsStoragePermissions::new().unwrap();
        let root = backend.private_storage_root().unwrap();
        assert_eq!(root.is_some(), backend.principals.package().is_some());
        if let Some(root) = root {
            assert!(root.is_absolute() && root.is_dir());
        }
    }

    #[test]
    fn filters_non_public_ipv6() {
        for ip in [
            "::",
            "::1",
            "fe80::1",
            "fd00::1",
            "ff02::1",
            "2001:db8::1",
            "3fff::1",
            "::ffff:192.0.2.1",
        ] {
            assert!(!super::public_v6(ip.parse().unwrap()));
        }
        assert!(super::public_v6("2606:4700::1".parse().unwrap()));
    }

    #[test]
    #[ignore = "requires a local Windows runtime and active network adapter"]
    fn winrt_smoke() {
        assert!(super::device_id().is_some_and(|id| id.bytes().all(|b| b.is_ascii_hexdigit())));
        let result = super::addresses().unwrap();
        assert!(result.ipv4.is_some() || result.ipv6.is_some());
    }
}

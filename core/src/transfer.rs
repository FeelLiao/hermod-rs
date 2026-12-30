//! 传输语义：载荷分类、路径安全、完整性校验（M1.5）。
//!
//! 对应 Go 版 `hermod-go/pkg/transfer/transfer.go`：
//! - `Kind`（第 16 行）             → [`Kind`]
//! - `ClassifyInput`（第 34 行）     → [`classify_input`]
//! - `HashBytes`（第 61 行）         → [`hash_bytes`]
//! - `SafeDestinationPath`（第 83 行）→ [`safe_destination_path`]
//! - `TempPath`（第 109 行）         → [`temp_path`]
//!
//! `Metadata` 的 JSON 编解码（`EncodeMetadata`/`DecodeMetadata`）依赖
//! serde_json，安装后补充（见 M1.6 对拍）。高层 tx/rx 编排 API 属 M4。

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// 载荷类型（对应 Go `transfer.Kind`）。取值与 HTTP 头 `X-Hermod-Kind` 一致。
/// JSON/YAML 序列化为小写字符串。archive 表示未知长度的流式传输包。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    File,
    Text,
    Stream,
    /// A single length-independent tar.zst stream.
    Archive,
}

impl Kind {
    /// 与 JSON 载荷类型一致的字符串。
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::File => "file",
            Kind::Text => "text",
            Kind::Stream => "stream",
            Kind::Archive => "archive",
        }
    }

    /// 解析字符串为 Kind；非法输入返回 `None`。
    pub fn parse(s: &str) -> Option<Kind> {
        match s {
            "file" => Some(Kind::File),
            "text" => Some(Kind::Text),
            "stream" => Some(Kind::Stream),
            "archive" => Some(Kind::Archive),
            _ => None,
        }
    }
}

/// 载荷元数据（对应 Go `transfer.Metadata`），经 JSON 在两端交换：
/// 类型、原始文件名、大小、SHA-256。
///
/// JSON 字段序 `kind/name/size/sha256` 与 Go `json.Marshal` 一致；
/// `name` 为空时省略（对应 Go 的 `omitempty`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Metadata {
    pub kind: Kind,
    /// 原始文件名（仅 `KindFile` 有意义）。
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub size: i64,
    /// 载荷原始字节的 SHA-256（十六进制小写）。
    pub sha256: String,
}

/// 在加密端点交换阶段预告载荷；不包含本地路径或文件内容。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferOffer {
    pub kind: Kind,
    pub name: String,
    /// Only archives omit size. A zero-byte file still advertises Some(0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
}

/// 文件名长度上限（字节）。防止畸形元数据撑爆接收端路径。
pub const MAX_FILENAME_LEN: usize = 255;

/// 文件名卫生校验错误（协议 v2 前是 HTTP 头约定的一部分，现归入载荷元数据）。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NameError {
    #[error("filename is empty")]
    Empty,
    #[error("filename exceeds {MAX_FILENAME_LEN} bytes")]
    TooLong,
    #[error("filename contains CR/LF or double-quote")]
    Invalid,
}

/// 文件名卫生校验：拒绝空名、超长、CR/LF 与双引号
/// （对端可控的元数据；防下载端文件名注入/破坏）。
pub fn validate_filename(filename: &str) -> Result<(), NameError> {
    if filename.is_empty() {
        return Err(NameError::Empty);
    }
    if filename.len() > MAX_FILENAME_LEN {
        return Err(NameError::TooLong);
    }
    if filename.chars().any(|c| matches!(c, '\r' | '\n' | '"')) {
        return Err(NameError::Invalid);
    }
    Ok(())
}

impl TransferOffer {
    pub fn validate(&self) -> Result<(), String> {
        validate_filename(&self.name).map_err(|e| e.to_string())?;
        if (self.kind == Kind::Archive) != self.size.is_none() {
            return Err("Only archive streams must omit size".into());
        }
        if self.size.is_some_and(|size| size > i64::MAX as u64) {
            return Err("File size exceeds the supported range".into());
        }
        Ok(())
    }
}

/// 序列化元数据为 JSON 字节（对应 Go `EncodeMetadata`）。
pub fn encode_metadata(m: &Metadata) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(m)
}

/// 反序列化 JSON 字节为元数据（对应 Go `DecodeMetadata`）。
pub fn decode_metadata(data: &[u8]) -> Result<Metadata, serde_json::Error> {
    serde_json::from_slice(data)
}

/// 以 O_EXCL + 0600 创建临时文件（防覆盖/防他人读取）。
///
/// 对应 M4.4：rx 先写 `.hermod_tmp`，校验通过后再 `rename`。
pub fn create_temp(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    opts.open(path)
}

/// 计算字节切片的 SHA-256，返回十六进制小写（对应 Go `HashBytes`）。
pub fn hash_bytes(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

/// 对输入参数分类（对应 Go `ClassifyInput`）。
///
/// - `"-"` 或（空参数 + stdin 是管道）→ `Stream`
/// - 参数是已存在的文件 → `File`（返回文件基名）
/// - 参数是已存在的目录 → `Archive`（返回目录基名，打包时再生成包名）
/// - 其余 → `Text`
pub fn classify_input(arg: &str, is_stdin_piped: bool) -> (Kind, String) {
    if arg == "-" || (arg.is_empty() && is_stdin_piped) {
        return (Kind::Stream, String::new());
    }
    if std::path::Path::new(arg).is_file() {
        return (Kind::File, file_base(arg).to_string());
    }
    let path = std::path::Path::new(arg);
    if path.is_dir() {
        return (
            Kind::Archive,
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
        );
    }
    (Kind::Text, String::new())
}

/// 解析输出路径：拒绝目录穿越（剥掉所有目录分量），已存在时自动加去重后缀。
///
/// 对应 Go `SafeDestinationPath`。示例：`a.pdf` 已存在 → `a(1).pdf`。
/// `name` 来自不可信的对端，所以必须先剥掉目录分量，绝不能让对端把文件写到
/// 目标目录之外（如 `../../etc/passwd`）。
pub fn safe_destination_path(
    dir: &std::path::Path,
    name: &str,
) -> Result<std::path::PathBuf, TransferError> {
    // 1. 只取最后一段文件名，剥掉所有目录分量（兼容 / 和 \）。
    let mut base: String = file_base(name)
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    // 使用各平台都能接受的文件名，避免 Windows 保留设备名和末尾点/空格。
    base = base.trim_end_matches(['.', ' ']).to_string();
    let stem = base.split('.').next().unwrap_or("").to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|prefix| {
            stem.strip_prefix(prefix).is_some_and(|suffix| {
                matches!(
                    suffix,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        })
    {
        base.insert(0, '_');
    }
    // 给去重后缀和临时文件扩展名留空间，并且不截断 UTF-8 字符。
    while base.len() > 200 {
        base.pop();
    }
    base = base.trim_end_matches(['.', ' ']).to_string();
    // 2. 空 / "." / ".." 都归为占位名 "received"（与 Go 一致）。
    if base.is_empty() || base == "." || base == ".." {
        base = "received".to_string();
    }

    // 3. 目标不存在 → 直接用。
    let mut candidate = dir.join(&base);
    if !candidate.exists() {
        return Ok(candidate);
    }

    // 4. 存在 → 尝试 base(i)ext，i = 1..=9999。
    let ext = if base.ends_with(".tar.zst") {
        ".tar.zst"
    } else {
        file_ext(&base)
    };
    let stem = base.strip_suffix(ext).unwrap_or(&base);
    for i in 1..=9999 {
        candidate = dir.join(format!("{stem}({i}){ext}"));
        if !candidate.exists() {
            return Ok(candidate);
        }
    }

    // 5. 全部 9999 个都占满 → 放弃，避免静默覆盖。
    if candidate.exists() {
        return Err(TransferError::NoFreeName {
            name: base,
            dir: dir.display().to_string(),
        });
    }
    Ok(candidate)
}

/// 临时下载路径：目标路径 + `.hermod_tmp`（对应 Go `TempPath`）。
/// 先写到临时文件，校验通过后原子改名，失败则删临时文件。
pub fn temp_path(dest: &std::path::Path) -> std::path::PathBuf {
    let mut s = dest.as_os_str().to_owned();
    s.push(".hermod_tmp");
    std::path::PathBuf::from(s)
}

/// 取最后一段路径分量（对应 Go `filepath.Base`，兼容 `/` 与 `\`）。
fn file_base(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or("")
}

/// 取含点的扩展名（对应 Go `filepath.Ext`）：`a.pdf` → `.pdf`，`noext` → `""`。
fn file_ext(name: &str) -> &str {
    match name.rfind('.') {
        Some(idx) => &name[idx..],
        None => "",
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// 路径安全错误。
#[derive(Debug, thiserror::Error)]
pub enum TransferError {
    #[error(
        "all 9,999 numbered copies of \"{name}\" already exist in {dir}; \
         delete some files or choose a different destination"
    )]
    NoFreeName { name: String, dir: String },
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    /// 每个测试一个独立临时目录（放系统 temp 下，避免污染工作区）。
    fn temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let d =
            std::env::temp_dir().join(format!("hermod-transfer-{}-{tag}-{n}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// `hash_bytes` 用已知 SHA-256 基准验证（SHA-256("abc") 是公开标准值）。
    #[test]
    fn hash_bytes_known_value() {
        assert_eq!(
            hash_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            hash_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    /// Metadata JSON 编解码：字节格式与 Go `json.Marshal` 一致（无 HTML 转义时）+ 往返。
    #[test]
    fn metadata_json_matches_go() {
        let m = Metadata {
            kind: Kind::File,
            name: "report.pdf".to_string(),
            size: 11,
            sha256: hash_bytes(b"hello world"),
        };
        let encoded = encode_metadata(&m).unwrap();
        assert_eq!(
            String::from_utf8(encoded.clone()).unwrap(),
            r#"{"kind":"file","name":"report.pdf","size":11,"sha256":"b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9"}"#
        );
        assert_eq!(decode_metadata(&encoded).unwrap(), m);
    }

    /// `name` 为空时省略（对应 Go `omitempty`）；Go 的 HTML 转义输出也能解析。
    #[test]
    fn metadata_json_omitempty_and_parse_go_output() {
        let m = Metadata {
            kind: Kind::Stream,
            name: String::new(),
            size: 0,
            sha256: hash_bytes(b""),
        };
        let encoded = encode_metadata(&m).unwrap();
        assert_eq!(
            String::from_utf8(encoded).unwrap(),
            r#"{"kind":"stream","size":0,"sha256":"e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"}"#
        );
        // Go 默认会把 < > & 转义成 \u003c 等，也必须能解析
        let go_escaped = r#"{"kind":"file","name":"a\u003cb","size":3,"sha256":"aa"}"#;
        let m = decode_metadata(go_escaped.as_bytes()).unwrap();
        assert_eq!(m.name, "a<b");
    }

    #[test]
    fn classify_input_basic() {
        assert_eq!(classify_input("-", false), (Kind::Stream, String::new()));
        assert_eq!(classify_input("", true), (Kind::Stream, String::new()));
        assert_eq!(
            classify_input("hello world", false),
            (Kind::Text, String::new())
        );
        // 不存在的路径按文本处理
        assert_eq!(
            classify_input("/nonexistent/xyz", false),
            (Kind::Text, String::new())
        );

        // 真实文件 → File + 基名
        let dir = temp_dir("classify");
        assert_eq!(
            classify_input(dir.to_str().unwrap(), false).0,
            Kind::Archive
        );
        let f = dir.join("note.txt");
        fs::write(&f, "hi").unwrap();
        assert_eq!(
            classify_input(f.to_str().unwrap(), false),
            (Kind::File, "note.txt".to_string())
        );
    }

    /// 目录穿越必须被剥掉（安全核心）。
    #[test]
    fn strips_directory_traversal() {
        let dir = temp_dir("traversal");
        let p = safe_destination_path(&dir, "../../etc/passwd").unwrap();
        assert_eq!(p, dir.join("passwd"));
        assert_eq!(
            safe_destination_path(&dir, "a/b/c.txt").unwrap(),
            dir.join("c.txt")
        );
        // Windows 反斜杠同样要剥
        assert_eq!(
            safe_destination_path(&dir, r"a\b\evil.sh").unwrap(),
            dir.join("evil.sh")
        );
    }

    /// "." / ".." / 空 → 占位名 "received"。
    #[test]
    fn dots_become_received() {
        let dir = temp_dir("dots");
        assert_eq!(
            safe_destination_path(&dir, "..").unwrap(),
            dir.join("received")
        );
        assert_eq!(
            safe_destination_path(&dir, ".").unwrap(),
            dir.join("received")
        );
        assert_eq!(
            safe_destination_path(&dir, "").unwrap(),
            dir.join("received")
        );
    }

    /// 已存在 → 自动去重后缀 a(1).txt, a(2).txt……
    #[test]
    fn dedups_existing_file() {
        let dir = temp_dir("dedup");
        fs::write(dir.join("a.txt"), "1").unwrap();
        let p1 = safe_destination_path(&dir, "a.txt").unwrap();
        assert_eq!(p1, dir.join("a(1).txt"));
        fs::write(&p1, "2").unwrap();
        let p2 = safe_destination_path(&dir, "a.txt").unwrap();
        assert_eq!(p2, dir.join("a(2).txt"));
        // 无扩展名的情况
        fs::write(dir.join("report"), "x").unwrap();
        assert_eq!(
            safe_destination_path(&dir, "report").unwrap(),
            dir.join("report(1)")
        );
    }

    /// 名字不存在 → 原样返回（含扩展名保留）。
    #[test]
    fn fresh_name_unchanged() {
        let dir = temp_dir("fresh");
        assert_eq!(
            safe_destination_path(&dir, "report.pdf").unwrap(),
            dir.join("report.pdf")
        );
    }

    #[test]
    fn names_are_portable_across_desktop_and_mobile_filesystems() {
        let dir = temp_dir("portable");
        for (input, expected) in [
            ("CON.txt", "_CON.txt"),
            ("aux", "_aux"),
            ("LPT1.zip", "_LPT1.zip"),
            ("report:2026?.zip", "report_2026_.zip"),
            ("trailing. ", "trailing"),
            ("地球 3.0.zip", "地球 3.0.zip"),
            ("bad\0name", "bad_name"),
        ] {
            assert_eq!(
                safe_destination_path(&dir, input).unwrap(),
                dir.join(expected)
            );
        }
        let name = "地球".repeat(100);
        let path = safe_destination_path(&dir, &name).unwrap();
        assert!(path.file_name().unwrap().to_str().unwrap().len() <= 200);
        fs::write(&path, "content").unwrap();
        assert_ne!(safe_destination_path(&dir, &name).unwrap(), path);
    }

    #[test]
    fn temp_path_suffix() {
        assert_eq!(
            temp_path(Path::new("/tmp/x/a.pdf")),
            PathBuf::from("/tmp/x/a.pdf.hermod_tmp")
        );
    }

    /// 对端可控文件名的"性质测试"（确定性伪随机语料，不引新依赖）：
    /// 无论输入是什么，结论必须落在目标目录内、无路径分隔符/控制字符、
    /// 字节长度封顶，且同一输入在目录无变化时结果确定。
    #[test]
    fn hostile_name_corpus_never_escapes_or_panics() {
        let dir = temp_dir("corpus");
        let expected_dir = dir.canonicalize().unwrap();
        // 已知攻击向量：跨越目录、Windows 反斜杠、保留设备名、控制字符、注入
        let mut samples: Vec<String> = vec![
            "../../../etc/passwd",
            r"..\..\..\Windows\system32\config\SAM",
            "a/b/c/../../whoami.txt",
            "CON",
            "NUL.zip",
            "lpt9",
            "aux.",
            ".hidden",
            ". . .",
            " ",
            "\t\x07",
            "a\r\nb",
            "name\"quoted",
            "中文名<>*|?.pdf",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        samples.push("x".repeat(4096));
        // 再来 500 个确定性的伪随机关联样本
        let mut state: u32 = 0x4a_6c_3f_11;
        let mut next = move || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state
        };
        for _ in 0..500 {
            let len = (next() % 60) as usize;
            let mut name = String::with_capacity(len);
            for _ in 0..len {
                let choice = next() % 4;
                match choice {
                    0 => name.push(char::from((next() % 95) as u8 + 0x20)),
                    1 => name.push_str("../"),
                    2 => name.push_str(r"..\"),
                    _ => name.push_str(&format!("part{}.", next() % 9)),
                }
            }
            samples.push(name);
        }
        for name in &samples {
            let path = safe_destination_path(&dir, name).unwrap();
            let file = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            // 1. 位置不变量：永远是 dir 的直接子项
            assert_eq!(
                path.parent().map(|p| p.canonicalize().unwrap()),
                Some(expected_dir.clone())
            );
            // 2. 名字不变量：无分隔符、无控制字符、非空、字节长度封顶
            assert!(!file.is_empty(), "input {name:?} produced an empty name");
            assert!(
                !file.contains(['/', '\\']),
                "separator in {file:?} for {name:?}"
            );
            assert!(
                file.chars().all(|c| !c.is_control()),
                "control char in {file:?}"
            );
            assert!(file.len() <= 200 + 6, "too long: {file:?}");
            // 3. 确定性：目录未变化时，同一输入给同一输出
            assert_eq!(
                safe_destination_path(&dir, name).unwrap(),
                path,
                "nondeterministic for {name:?}"
            );
        }
    }
}

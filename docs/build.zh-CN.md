[← Hermod](../README.zh-CN.md) · [English](build.md)

# 构建与发布

## 从源码编译

通过 [rustup](https://rustup.rs/) 安装 Rust stable，版本至少为 1.99。命令行客户端和信令服务器使用同一个可执行程序。Tauri 2 和 Vue 3 图形界面与 CLI 共用 Rust 核心。

| 编译目标 | 其他依赖 |
| --- | --- |
| Linux 命令行 | C/C++ 构建工具，包括 `cc` 和 CMake。静态 musl 构建还需要 `musl-tools`。 |
| Windows | 带 MSVC 和 Windows SDK 的 Visual Studio Build Tools。桌面应用还需要 [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。 |
| 两个平台的图形界面 | Node.js 24 与 pnpm 12，和发布工作流保持一致 |
| Android APK | JDK 17、Android SDK 和 NDK、Rust 编译目标 `aarch64-linux-android` |

```sh
git clone https://github.com/FeelLiao/hermod-rs.git
cd hermod-rs
```

### 编译 CLI 和服务器

在仓库根目录构建，然后按系统检查生成的可执行文件。

```sh
cargo build -p hermod-cli --release --locked
# Linux
./target/release/hermod --version
```

```powershell
# Windows
.\target\release\hermod.exe --version
```

### 编译 Windows GUI

```powershell
cd gui
pnpm install --frozen-lockfile
pnpm tauri build --no-bundle
```

生成的程序位于 `gui/src-tauri/target/release/hermod-gui.exe`。使用 `pnpm tauri dev` 开启热更新。`pnpm build:windows` 只构建前端。

商店版在资源管理器的「右键 → 共享」中注册 HermodTransfer。源码构建的独立程序支持 `hermod-gui.exe --share "C:\Pictures\photo.jpg"`。如果希望从右键菜单调用，可在 `shell:sendto` 下创建指向该程序的快捷方式，目标路径后加 ` --share`。使用「发送到」会先打开待发送列表。

Windows 设置包括主题、日志等级、导出目录、QUIC 参数和底栏隐私。网络参数从下次传输开始生效。底栏里的 Windows 设备 ID 是 WinRT 标识。使用 `rx --from` 时，请从 `hermod device list` 查找配对 ID。

### Android GUI

Android 采用 Material 3 Expressive 和系统动态配色，手机使用底部导航，宽屏切换为侧边导航。在 `gui/` 中运行前端检查。

```sh
pnpm install --frozen-lockfile
pnpm typecheck
pnpm test
pnpm build:android
```

要在本地生成 ARM64 APK，先按 [Android 工作流](../.github/workflows/android.yml) 配置 SDK 和 NDK，然后在 `gui/` 下执行以下命令。Tauri 构建时会自动将 Hermod 启动图标复制到原生工程。本地生成的发布包需要签名后才能安装。

```sh
rustup target add aarch64-linux-android
pnpm tauri android init --ci --skip-targets-install
pnpm tauri android build --ci --target aarch64 --apk
```

## 发布流程

推送 `v*` 标签会触发 [Build and release](../.github/workflows/build-release.yml)。检查和各平台构建通过后，工作流会发布签名 Android APK 和两种架构的 Linux CLI，再将 Windows 双架构包提交微软商店审核。普通分支推送、PR 和手动构建均不发布。

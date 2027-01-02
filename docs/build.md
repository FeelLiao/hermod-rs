[← Hermod](../README.md) · [简体中文](build.zh-CN.md)

# Build and release

## Build from source

Install [Rust 1.99 or newer](https://rustup.rs/) using the stable toolchain. The CLI and signaling server share one executable. The Tauri 2 and Vue 3 apps use the same Rust core.

| Target | Additional dependencies |
| --- | --- |
| Linux CLI | C/C++ build tools including `cc` and CMake. Static musl builds need `musl-tools`. |
| Windows | Visual Studio Build Tools with MSVC and Windows SDK. The desktop app requires [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). |
| Both GUIs | Node.js 24 and pnpm 12, matching the release workflows |
| Android APK | JDK 17, Android SDK and NDK, Rust target `aarch64-linux-android` |

```sh
git clone https://github.com/FeelLiao/hermod-rs.git
cd hermod-rs
```

### CLI and server

Run from the repository root and check the resulting executable.

```sh
cargo build -p hermod-cli --release --locked
# Linux
./target/release/hermod --version
```

```powershell
# Windows
.\target\release\hermod.exe --version
```

### Windows GUI

```powershell
cd gui
pnpm install --frozen-lockfile
pnpm tauri build --no-bundle
```

The executable is `gui/src-tauri/target/release/hermod-gui.exe`. Use `pnpm tauri dev` for hot reload. `pnpm build:windows` builds only the frontend.

The Store package registers HermodTransfer in Explorer's **Share** menu. Unpackaged builds accept `hermod-gui.exe --share "C:\Pictures\photo.jpg"`. For a **Send to** entry, create a shortcut to the executable under `shell:sendto` and append ` --share` to its target. The files appear in a draft for review.

Settings include the theme, log level, export folder, QUIC tuning and status bar privacy. Network changes apply to the next transfer. The Windows device ID in the status bar is a WinRT identifier. For `rx --from`, use a pairing ID from `hermod device list`.

### Android GUI

The Material 3 Expressive interface uses system colors, bottom navigation on phones and a navigation rail on wide screens. From `gui/`, run these frontend checks.

```sh
pnpm install --frozen-lockfile
pnpm typecheck
pnpm test
pnpm build:android
```

For a local ARM64 APK, configure the SDK and NDK as in the [Android workflow](../.github/workflows/android.yml), then run the following from `gui/`. The Tauri build hook copies Hermod's launcher icons into the generated project. Local release APKs need signing before installation.

```sh
rustup target add aarch64-linux-android
pnpm tauri android init --ci --skip-targets-install
pnpm tauri android build --ci --target aarch64 --apk
```

## Releases

Branch pushes, pull requests and manual builds do not publish. Pushing a `v*` tag runs [Build and release](../.github/workflows/build-release.yml). After checks, Windows packaging and the Android/Linux release succeed, the workflow submits the x64 and ARM64 bundle for Microsoft Store review. The release workflow also requires a verified, signed Android APK.

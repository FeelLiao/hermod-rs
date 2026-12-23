# Build, test and release

## Repository layout

- `core`: cryptography, signaling, QUIC and transfer orchestration — the shared lower layer for CLI and other hosts.
- `cli`: CLI commands and integration tests.
- `gui`: Tauri 2 + Vue 3 desktop/mobile client (Windows Fluent Design; Android Material 3 Expressive). Fully self-contained pnpm workspace with its own `src-tauri` Cargo workspace (`gui/src-tauri`, path dependency on `core`).

## Toolchains

- Rust: workspace `rust-version` in `Cargo.toml`.
- Linux static musl builds require native C/C++ tooling (`cc`, `cmake` and `musl-tools`).
- Windows CLI source builds require the MSVC toolchain and Windows SDK installed with Visual Studio Build Tools.
- Windows GUI builds require the same MSVC toolchain; the app runs on the system WebView2 Runtime (no bundled bootstrapper, no installer).
- Android APK builds happen only in GitHub Actions (JDK 17 + Android SDK/NDK); no local Android SDK is required for frontend development.

## Local quality gates

Root workspace (unchanged):

```powershell
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo doc --no-deps --locked
```

GUI (`gui/`):

```powershell
pnpm install            # 一次性；提交的 pnpm-lock.yaml 保证可复现
pnpm typecheck
pnpm test
pnpm build:windows
pnpm build:android      # 前端 Android 产物；APK 由 CI 构建
```

GUI Rust (`gui/src-tauri`, independent workspace):

```powershell
cargo fmt --all -- --check
cargo check
cargo test
cargo clippy --all-targets
```

## Manual GUI build (Windows x64 exe, no installer)

```powershell
cd gui
pnpm install
pnpm tauri build --no-bundle
```

The binary is `gui/src-tauri/target/release/hermod-gui.exe`. It is a plain Win32 app:

- requires the WebView2 Runtime on the target machine (documented; not bundled);
- single-instance: launching a second copy focuses the existing window;
- data directory: `%LOCALAPPDATA%\com.feelliao.hermod\` (`settings.json`, `device-state/`, `inbox/`, `outgoing/`) — separate from the CLI's config and identity.

## Android

- `minSdk 35`, `targetSdk 36`, `compileSdk 36`, `arm64-v8a` only; the APK is built and signed by `.github/workflows/android.yml` using repository secrets.
- `targetSdk 36` intentionally does not request local-network permissions; this is re-evaluated at `targetSdk 37`.

## Manual CLI build

```powershell
cargo build -p hermod-cli --release --locked
```

On Windows the binary is `target/release/hermod.exe`; on Linux it is `target/release/hermod`.

## Releases

CI checks Rust formatting, tests, Clippy, rustdoc and supply-chain policy. Release tags build x64/ARM64 static musl Linux CLI binaries. GitHub Releases contain the two Linux CLI programs; unsigned or inspection artifacts and signing material are excluded. The Windows GUI is distributed as a direct exe build only (no installer, no auto-update); the Android APK is produced by CI with Actions-secrets signing.

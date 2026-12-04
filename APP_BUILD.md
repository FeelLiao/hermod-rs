# Build, test and release

Hermod uses **Tauri v2 + Vue 3 + VFluent3 + Naive UI + Tailwind CSS** for its desktop and mobile GUI, backed directly by Rust (`hermod-gui-core` + `hermod-core`).

## Repository layout

- `core`: cryptography, signaling, QUIC and transfer orchestration — the shared lower layer for CLI and GUI.
- `gui-core`: shared GUI application layer (`app` settings, jobs, cancellation, logs, private inbox), stable typed `gui_api` facade, and `windows` native ACL/broker modules.
- `src-tauri`: Tauri v2 backend (`hermod-transfer`), IPC commands, event streaming, Windows Mica/titlebar integration, and Android plugin bridge.
- `src`: Vue 3 + TypeScript + VFluent3 + Naive UI + Tailwind CSS frontend (Fluent Design with desktop & mobile responsive layouts).
- `cli`: CLI and integration tests (`hermod-cli`).
- `packaging`: Microsoft Store MSIX assets (`packaging/windows/`) and Android Kotlin SAF / foreground-service plugin sources (`packaging/android/`).
- `scripts`: build, MSIX packaging, Store submission, version sync, release allowlist, and native safety checks.

## Toolchains

- Rust: workspace `rust-version` in `Cargo.toml`.
- Node.js + pnpm (`package.json`, `vite.config.ts`).
- Windows: Visual Studio C++ Build Tools, WebView2 runtime, Windows SDK MakeAppx/MakePRI/SignTool (for MSIX).
- Android: minSdk 34, compile/target SDK 36, NDK 28.2.13676358. Build in GitHub Actions via `.github/workflows/android-release.yml` (`scripts/build-android.sh`).

## Local quality gates

```powershell
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
python scripts/check-unsafe-free.py
node scripts/check-release-version.mjs

pnpm install
pnpm build
```

Run standard Windows desktop dev / build:

```powershell
pnpm tauri dev
pnpm tauri build
```

## Windows desktop & MSIX runtime

The Tauri Windows binary supports both:
1. **Standard Windows desktop** (`tauri dev` / NSIS / MSI): stores private state in `app_local_data_dir()` with protected user/SYSTEM DACLs and uses native OS file dialogs.
2. **Packaged MSIX** (`FeelLiao.HermodTransfer`): when launched with a package identity, automatically stores private state and WebView2 `EBWebView` data under `ApplicationData.Current.LocalFolder` and uses WinRT file brokers.

Build an unsigned Store MSIX (`x64` or `arm64`):

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File `
  .\scripts\package-msix.ps1 `
  -Architecture x64 -OutputDirectory dist\windows
```

Combine x64 and ARM64 packages into a Store bundle:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File `
  .\scripts\bundle-msix.ps1 `
  -PackageDirectory dist\windows -OutputDirectory dist\windows
```

## Microsoft Store identity

| Property | Value |
| --- | --- |
| Display name | `HermodTransfer` |
| Identity name | `FeelLiao.HermodTransfer` |
| Publisher | `CN=37A01BFF-1DAB-45E5-9B67-AA76C0655A7C` |
| Publisher display name | `FeelLiao` |
| Package family name | `FeelLiao.HermodTransfer_8qnpvd7fj1r9a` |
| Store ID | `9PMPWN3HMR3M` |
| Languages | `en-US`, `zh-CN` |

Store versions map app `major.minor.patch` to `(major + 1).minor.patch.0`; app `0.5.0` becomes MSIX `1.5.0.0`.

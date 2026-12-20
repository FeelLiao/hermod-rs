# Build, test and release

## Repository layout

- `core`: cryptography, signaling, QUIC and transfer orchestration — the shared lower layer for CLI and other hosts.
- `cli`: CLI commands and integration tests.

## Toolchains

- Rust: workspace `rust-version` in `Cargo.toml`.
- Linux static musl builds require native C/C++ tooling (`cc`, `cmake` and `musl-tools`).
- Windows CLI source builds require the MSVC toolchain and Windows SDK installed with Visual Studio Build Tools.

## Local quality gates

```powershell
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo doc --no-deps --locked
```

## Manual CLI build

```powershell
cargo build -p hermod-cli --release --locked
```

On Windows the binary is `target/release/hermod.exe`; on Linux it is `target/release/hermod`.

## Releases

CI checks Rust formatting, tests, Clippy, rustdoc and supply-chain policy. Release tags build x64/ARM64 static musl Linux CLI binaries. GitHub Releases contain the two Linux CLI programs; unsigned or inspection artifacts and signing material are excluded.

<p align="center">
  <img src="gui/src-tauri/icons/128x128.png" alt="" width="88" height="88">
</p>
<h1 align="center">Hermod</h1>
<p align="center">
  <strong>Send files and folders directly between your phone and computer with a short code.</strong>
</p>
<p align="center">
  <a href="https://github.com/FeelLiao/hermod-rs/releases/latest"><img src="https://img.shields.io/github/v/release/FeelLiao/hermod-rs?color=006c4c" alt="Latest release"></a>
  <a href="https://github.com/FeelLiao/hermod-rs/actions/workflows/ci.yml"><img src="https://github.com/FeelLiao/hermod-rs/actions/workflows/ci.yml/badge.svg?branch=master" alt="CI status"></a>
  <a href="https://github.com/FeelLiao/hermod-rs/actions/workflows/android.yml"><img src="https://github.com/FeelLiao/hermod-rs/actions/workflows/android.yml/badge.svg?branch=master" alt="Android build status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/FeelLiao/hermod-rs" alt="MIT license"></a>
</p>
<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a>
</p>

Hermod connects Windows, Android and Linux devices for encrypted transfers. You can send files and folders without an account or a VPN. The Linux CLI also sends text and reads from standard input.

[First transfer](#send-your-first-file) · [Troubleshooting](#troubleshooting) · [Linux CLI](#cli-quick-start) · [Self-hosting](#run-a-rust-signaling-server) · [Build from source](#build-from-source)

## Download

| Platform | Requirements | Get Hermod |
| --- | --- | --- |
| Windows | Windows 10 build 19041 or later, x64 or ARM64 | [![Get HermodTransfer from Microsoft Store](https://get.microsoft.com/images/en-us%20dark.svg)](https://apps.microsoft.com/detail/9PMPWN3HMR3M) |
| Android | Android 15 or later, ARM64 | [Download signed APK](https://github.com/FeelLiao/hermod-rs/releases/latest/download/hermod-arm64.apk) |
| Linux CLI | x64 or ARM64 | [x64](https://github.com/FeelLiao/hermod-rs/releases/latest/download/hermod-linux-x64-musl) · [ARM64](https://github.com/FeelLiao/hermod-rs/releases/latest/download/hermod-linux-arm64-musl) |

On Windows, look for [HermodTransfer by FeelLiao](https://apps.microsoft.com/detail/9PMPWN3HMR3M). Store review can delay updates after a [GitHub release](https://github.com/FeelLiao/hermod-rs/releases). Windows CLI users can [build from source](#cli-and-server). There is no macOS release.

> **Upgrading from Flutter?** Export important inbox files before uninstalling the old app. The Tauri client has its own settings and contacts. Check the server fingerprint and pair again. Android users may see both apps installed.

## Send your first file

Connect both devices to the **same IPv4 LAN** or use **mutually reachable IPv6**. Both must reach the same signaling server and allow direct UDP traffic. For a first test, try your home Wi-Fi.

1. On the sending device, open **Send**, add files or folders and select **Generate code**. In the Microsoft Store build, use **Choose files** or **Choose folder** to grant access. Unpackaged Windows builds also support drag and drop.
2. Share the **complete code** privately with the intended recipient. On the other device, open **Receive**, enter the code and select **Receive**.
3. The transfer card shows whether the connection uses IPv4 or IPv6. Wait for verification to finish. In **Receive → Inbox**, choose **Export** for a file or **Extract to folder** or **Save archive** for a package. Each action keeps the original in the inbox.

**Reading the transfer card** — Tap the speed to switch between MB/s and Mbps. For folders, processing speed measures original file bytes while transfer speed measures compressed payload bytes. Highly compressible code can show a low transfer rate even as thousands of files are processed. Receivers show the bytes received without estimating a percentage for an archive.

**Network and privacy** — IP preferences apply only to P2P traffic. Signaling, fingerprint retrieval and device pairing choose an IP family automatically. On Android, tap the network on Send or Receive to see local addresses. The transfer card shows sender and receiver addresses, with ≈ marking an OS route estimate. Hide network details in Settings before screen sharing. Android notifications let you check progress and cancel a transfer. Power restrictions can still interrupt background transfers.

**Sending to the same device often?** Enable **Pair with this device** on both ends before starting. Next time, start sending first, then pick the sender under **Receive from**. Pairing never gives the other device access to browse your files.

![Example of sending a file from Windows and entering the matching code on Android](docs/images/transfer-en-US.png)

## Troubleshooting

| What happened | What to try |
| --- | --- |
| No code appears | Check that the sender can reach its signaling server. A code appears once the server assigns a channel. |
| The code works but the transfer stalls | Check for guest Wi-Fi isolation, UDP firewall rules and matching IP family settings. Update both clients. Hermod has no file relay or public IPv4 NAT traversal. |
| A paired device is unavailable | Start a send on the other device and check that both have an active pairing on the same server. Try a code if the server lacks device support. |
| The file is missing from Downloads | Open **Receive → Inbox** and export the verified file. Export keeps the inbox copy. |
| The Store app keeps asking where to export | Select the default export folder again in Settings so Windows can remember the permission. Extraction also needs space for a temporary uncompressed copy on the app data drive. |
| Android stalls while preparing a file | A single file or an archive member with an unknown size may need temporary space. Check free space and keep Hermod in the foreground. |
| Android 17 or later cannot connect on Wi-Fi | Allow Nearby devices for Hermod in Android settings. The app requests local network access when you start a transfer. |
| Browsing slows while sending | A full upload queue can delay other requests. Consider router SQM/AQM or external traffic shaping. |

WSL NAT often lacks IPv6. On supported Windows 11 systems with working IPv6, set `networkingMode=mirrored` under `[wsl2]` in your Windows user profile's `.wslconfig`. Save your work in WSL before running `wsl --shutdown` from Windows.

## Privacy and security

- Share a code only with someone you trust. Anyone with the complete code can try to connect. Remove codes, file paths and device addresses before [reporting a problem](https://github.com/FeelLiao/hermod-rs/issues).
- The default third-party server (`wss://oracle.stariverfeel.eu.org:4376`) helps peers connect and can observe connection metadata. Its SPKI fingerprint is built in. You can [run your own server](#run-a-rust-signaling-server).
- The peers exchange the filename, type and size in an encrypted handshake. File contents travel directly over QUIC with TLS 1.3 and SHA-256 integrity checks. Payload v3 replaces the old HTTP and WireGuard transports.

Read the [privacy policy](PRIVACY.md#english) for details about local storage, network metadata and diagnostic logs.

## CLI quick start

On each Linux device, open a terminal in the download directory. For ARM64, substitute `hermod-linux-arm64-musl` for the x64 filename. These examples use the static musl binaries.

```bash
chmod +x hermod-linux-x64-musl
./hermod-linux-x64-musl --version
```

On the sender, choose an existing file and leave the command running.

```bash
./hermod-linux-x64-musl tx ./archive.zip
```

On the receiver, replace `CODE` with the complete code shown on the sender.

```bash
./hermod-linux-x64-musl rx CODE -d ./received
```

The remaining examples assume the executable is available as `hermod` on your PATH. CLI and GUI settings, device identities and contacts are separate.

```bash
hermod tx 'Hello from Hermod'
printf 'Read from stdin\n' | hermod tx -
hermod -4 tx ./archive.zip --mtu 1280 --congestion bbr
hermod rx CODE --streams 4 --output ./received
hermod --help
hermod tx --help
```

[Device pairing](#cli-device-pairing-and-remarks) · [Configuration](#configuration-and-private-files) · [Transport options](#cli-transport-options)

## Multiple files and folders

**Both peers need a version with archive support.** Single files still announce their exact size. For multiple files or any folder, Hermod builds and compresses a tar archive as it sends it over a single QUIC stream. Transfer can start without a full size scan or a temporary archive. Review the selected folders for hidden files before sending.

```bash
# Choose one command on the sender
hermod tx ./photos
hermod tx ./report.pdf ./notes.txt ./photos --zstd-level -3

# Save the archive on the receiver, then extract it offline using its actual name
hermod rx CODE -d ./received
hermod export ./received/photos.tar.zst -d ./downloads
```

Zstd defaults to **level 1** for speed. The CLI accepts `-5` through `-1` and `1` through `9`. The GUI offers six presets. Archives always use one stream and show bytes transferred. Extraction preserves empty directories, adds a number if the destination folder exists and keeps the original package. Use `--files` to require paths or `--text` to send a literal string.

## CLI device pairing and remarks

Both peers must select the same trusted
signaling server. ID calls require an updated Rust server; the built-in server's
deployment version is not guaranteed by the client version.

First establish long-term trust explicitly on **both** sides:

```text
# Sender
hermod tx ./hello.txt --pair
# Receiver: use the complete transfer code printed by the sender
hermod rx CODE --pair
```

Ordinary `tx` / `rx CODE` transfers do not save contacts. Pairing confirmation and
file-transfer success are separate results: a later QUIC/file failure need not undo
a confirmed pairing. Repeating an existing matching pairing does not rotate its
secret or overwrite its local remark.

```text
hermod device id
hermod device list
hermod device rename DEVICE_ID "My laptop"
hermod device remove DEVICE_ID
```

A device ID is 32 lowercase hex characters derived from its public key. `rename`
sets a local remark, not a new ID or a name on the remote device. Remarks may repeat,
but `--from` requires an exact, unambiguous match; use the full ID when ambiguous.
A canonical ID is resolved as an ID first, not retried as a remark if absent.

For later transfers:

```text
# Sender must actively select this transfer's contents
hermod tx ./archive.zip
# Receiver: select by ID or local remark
hermod rx --from DEVICE_ID -d ./received
hermod rx --from "My laptop" -d ./received
```

`rx CODE` and `rx --from DEVICE` are mutually exclusive; `--from` cannot use `--pair`.
There is no background client daemon, remote file browser or arbitrary file pull.
One local identity can publish only one sending task at a time; another `tx` fails busy.
The sender keeps a code entry and an independent device-control connection; only an
authenticated candidate wins. Unknown or invalid ID candidates do not invalidate the
code. If device control is unsupported or disconnects, code transfer can remain
available; use `--verbose warning` for that diagnostic. ID authentication never silently
falls back to code authentication. Explicit pairing requires support and consent on both ends.

## Configuration and private files

| Platform | CLI configuration root |
| --- | --- |
| Windows | `%APPDATA%\Hermod` |
| Linux with an absolute `XDG_CONFIG_HOME` | `$XDG_CONFIG_HOME/hermod` |
| Linux otherwise | `~/.config/hermod` |

If the platform's configuration location cannot be determined, the implementation
falls back to a temporary directory; that is not a durable deployment location.
The configuration root is independent of the executable and current working directory.

```text
config root/
├── config.yaml             # selected server and its SPKI trust
├── device-state/
│   ├── device.json         # long-term identity, including PRIVATE KEY
│   ├── contacts.json       # pairing secrets, remarks, pending/active states
│   └── *.lock              # identity/contact transactions and sending lease
└── server/                 # created by serve
    ├── server-cert.pem     # public TLS certificate
    ├── server-key.der      # PRIVATE KEY, PKCS#8 DER
    └── server-cert.json    # certificate expiry metadata
```

Missing `config.yaml` uses built-in defaults; successful `trust` saves it. Its schema
contains `trust_version`, `server_url`, `trusted_servers` (currently one selected
server), and retained `tls_configuration` fields. Legacy PEM fields may be preserved;
new Rust server credentials live in `server/`, not those YAML fields. Tuning options
and receive destinations are not persisted. The global device ID and contacts remain
stable across server changes, but peers must meet on the same server; a stable ID
also permits correlation across servers.

Treat identity, contacts and server private keys as secrets: do not commit or share
them. Linux device storage checks owner-only 0700/0600 permissions; Windows device
storage sets and verifies private permissions for the current user and SYSTEM via
system PowerShell. No DPAPI/Keychain encryption is implemented. Parent directories
must be trusted; this is not protection against a malicious process running as you.
Invalid identity data or unsafe permissions cause errors, never silent identity reset.

Matching pending pairing states can be reconciled by explicitly repeating `--pair`.
An active pairing missing on the other side, or conflicting records, requires removing
the old contact on both sides and pairing again. Deleting a contact revokes only local
trust; the other device is not remotely erased and cannot automatically restore it.

## Run a Rust signaling server

```text
hermod serve -p 4376 --verbose info
# Restrict listeners if needed
hermod -4 serve -p 4376 --verbose info
hermod -6 serve -p 4376 --verbose info
```

Allow TCP 4376 for TLS/WSS and UDP 4376 for address reflection, plus peer UDP traffic
between clients. The service listens dual-stack by default. Port precedence is explicit
`--port` > `HERMOD_PORT` > 4376; `--port 0` selects an ephemeral port for local testing.
Persistent deployments should use a fixed port and preserve the `server/` directory.
Deleting its private key changes the SPKI fingerprint and requires clients to trust it again.
The server checks certificate renewal on startup and normally reuses the existing key.

### Change the trusted server

Verify the startup fingerprint through an independent channel. On each client, replace the example address and `HEX` with the verified values.

```text
hermod trust your-server.example.com:4376 --fingerprint HEX
```

Each client profile trusts one server. Successful verification selects the new server and replaces the previous trust record. Failed verification keeps the old configuration. Both `tx` and `rx` use the selected server.

Device registration proves possession of a private key; paired-device trust is still
checked end-to-end. Device routing state is in memory, while the server can observe
IDs, call relationships and source addresses. This service is not a file relay and does
not solve every NAT/firewall reachability problem. Local integration tests are not
public-network endurance or load certification. Supervise a production process and
back up its private keys without exposing them.

## CLI transport options

QUIC is the only data plane; receiving follows it automatically. There is no payload
rate limiter. Keep both peers open until the digest verdict completes. Tuning applies
only to this invocation: explicit values override built-in defaults, unspecified values
use defaults. Tuning is neither persisted nor read from YAML. Server trust configuration
still persists separately.

| Option | Default / meaning |
| --- | --- |
| `-4/--ipv4`, `-6/--ipv6` | Mutually exclusive; strictly restrict networking in tx/rx/trust/serve, including device control; no cross-family fallback |
| `-m/--mtu auto\|NUMBER` | auto; QUIC UDP payload cap 1200–1452 bytes; auto probes from 1200 to 1452 |
| `-c/--congestion auto\|bbr\|cubic\|newreno` | bbr; auto also selects BBR |
| `-P/--profile auto\|lan\|wan` | auto; no compatible alias |
| `--streams auto\|1..8` | auto; rx selects actual concurrency, subject to source capability and file size |
| `--chunk SIZE` | 1MiB; 256KiB–4MiB |
| `--window SIZE` | 64MiB per stream; 8MiB–256MiB; connection receive/send budget = window × 8 |
| `--udp-buffer SIZE` | 16MiB; 1MiB–64MiB requested socket buffer |
| `--slice-size SIZE` | 4MiB; 4MiB–64MiB slice target |
| `--prefetch NUMBER` | 16; 4–64 queued chunks |
| `--keepalive SECONDS` | 10; 0–60, 0 disables keepalive |
| `--idle-timeout SECONDS` | 30; 10–300 and strictly greater than keepalive |
| rx `-d/--output DIR` | `.`; output directory |
| serve `-p/--port PORT` | Numeric 0–65535; CLI > HERMOD_PORT > 4376 |
| `--verbose LEVEL`, `-q/--quiet` | Global log level (default none) and reduced status output |

Enum values are case-insensitive. Sizes accept integer bytes or integer KiB/MiB only
(e.g. `1048576`, `1024KiB`, `1MiB`), not decimals, MB or embedded spaces. Invalid values
fail before networking. All data-plane flags (mtu, congestion, profile and the eight
tuning options) are errors when explicitly passed to serve/trust/device, even with default values.

The receiver owns the stream plan: tx tuning cannot force rx concurrency. Auto profiles
use peer address classification, with a valid RTT ≤25ms additionally required for LAN
multi-stream selection when RTT is available. Keepalive/idle timeout configure QUIC;
idle-timeout also sets the CLI payload no-progress watchdog, not the separate handshake
budget. Larger windows, chunks and prefetch queues consume more resources, not guaranteed
throughput. The default connection window budget is 512MiB (up to 2GiB at the largest
setting); this is not an up-front allocation. A chunk × prefetch queue alone budgets
about 1–256MiB, excluding other buffers. Measure throughput, latency and memory on
your actual network; no before/after speedup has been established.

## Migrating from 0.3.x

| Removed | Replacement |
| --- | --- |
| `--wg-mtu`, `--transport`, `--limit-mbps` | Removed; QUIC only, no payload rate limiter |
| `--quic-mtu N` | `--mtu N`, a hard discovery ceiling |
| `--quic-cc ALGORITHM` | `--congestion ALGORITHM` |
| tx/rx `--server`, tx `--words` | Select server with trust; CLI codes are fixed at three words |
| rx `--destination DIR` | `-d/--output DIR` |
| `--profile compatible` | Use wan as appropriate; old value and alias are removed |
| serve `-l/--listen`, HERMOD_LISTEN | `serve -p/--port`, HERMOD_PORT; CLI > environment > 4376 |

`serve` now runs the signaling/NAT helper service, with dual-stack listening by default;
use global -4 or -6 to restrict its family. This is not a file relay.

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

Settings include the theme, log level, export folder, QUIC tuning and status bar privacy. Network changes apply to the next transfer. The Windows device ID in the status bar is a WinRT identifier. For `rx --from`, use a pairing ID from `hermod device list`.

### Android GUI

The Material 3 Expressive interface uses system colors, bottom navigation on phones and a navigation rail on wide screens. From `gui/`, run these frontend checks.

```sh
pnpm install --frozen-lockfile
pnpm typecheck
pnpm test
pnpm build:android
```

For a local ARM64 APK, configure the SDK and NDK as in the [Android workflow](.github/workflows/android.yml), then run the following from `gui/`. The Tauri build hook copies Hermod's launcher icons into the generated project. Local release APKs need signing before installation.

```sh
rustup target add aarch64-linux-android
pnpm tauri android init --ci --skip-targets-install
pnpm tauri android build --ci --target aarch64 --apk
```

## Releases

Branch pushes, pull requests and manual builds do not publish. Pushing a `v*` tag runs [Build and release](.github/workflows/build-release.yml). After checks, Windows packaging and the Android/Linux release succeed, the workflow submits the x64 and ARM64 bundle for Microsoft Store review. The release workflow also requires a verified, signed Android APK.

[Windows Store packaging](gui/STORE.md) · [Core architecture](core/README.md) ·
[Changelog](CHANGELOG.md) · [Privacy policy / 隐私政策](PRIVACY.md) · [License](LICENSE)

Inspired by [Magic Wormhole](https://github.com/magic-wormhole/magic-wormhole).
The protocol uses CPace, authenticated endpoint exchange and transport encryption;
the legacy Go implementation shares the original signaling and transfer-code formats,
not the new device-control protocol or necessarily the current payload version.

# Hermod

[English](README.md) · [简体中文](README.zh-CN.md)

**Send a file or text directly to another device with a short transfer code.**
Hermod is an encrypted, peer-to-peer **IPv4 LAN / IPv6** transfer tool written in Rust. Files
travel between your devices; the signaling server only helps them connect.

- **Windows and Android:** send a file, receive by code or from a paired device, then export from the inbox.
- **Linux CLI:** static musl binaries for terminals and automation. The same CLI also builds from source on Windows.
- **One data-plane protocol:** QUIC (TLS 1.3, BBR by default); receivers follow the sender automatically.
- Files, text, cancellation, progress, server fingerprint pinning and SHA-256 verification.
- Runs in userspace: no VPN configuration, TUN interface or administrator privileges for transfers.

## Download

Choose the build for your device. Store certification is separate from GitHub releases.

| Device | Files to download |
| --- | --- |
| Windows x64 / ARM64 | [HermodTransfer on Microsoft Store](https://apps.microsoft.com/detail/9PMPWN3HMR3M) · publisher FeelLiao |
| Android 15+ ARM64 | [Signed APK](https://github.com/FeelLiao/hermod-rs/releases/latest/download/hermod-arm64.apk) |
| Linux terminal x64 / ARM64 | [GitHub Releases](https://github.com/FeelLiao/hermod-rs/releases/latest) · `hermod-linux-x64-musl` / `hermod-linux-arm64-musl` |

There are no macOS or Windows CLI release builds. Release attachments contain the signed Android APK and two Linux CLI programs. No certificates or installation scripts are published. GitHub also provides automatic source archives.

## Before connecting

**Use the same IPv4 LAN or reachable IPv6, and allow peer UDP traffic.**
QUIC supports private/link-local IPv4 LAN addresses, including IPv4-only
networks. Pairing still requires the selected signaling server; offline discovery,
Internet IPv4 NAT traversal and file relays are not provided. A network address
by itself does not guarantee that your router or firewall permits peer traffic.
The default signaling server is `wss://oracle.stariverfeel.eu.org:4376`; its SPKI
fingerprint is built in. A transfer code becomes usable after the server allocates it.

WSL NAT commonly lacks usable IPv6. On supported Windows 11/WSL systems, enable
`networkingMode=mirrored` in the Windows user profile's `.wslconfig`, then run
`wsl --shutdown` from Windows. Your Windows network must already have IPv6. Assigning
an arbitrary IPv6 address does not provide Internet routing.

The encrypted pairing exchange announces filename, type and size before payload
transfer. Current payload protocol v3 runs directly on QUIC streams and verifies
SHA-256; HTTP and WireGuard payloads are no longer supported. Use upgraded clients
on both devices; incompatible protocol versions fail explicitly.

## Send your first file

1. Open **Send**, choose a file and start the transfer. Share the code privately.
2. On the other device, open **Receive** and enter the code. To pair, enable pairing on both devices before starting.
3. Export the file from the inbox. Next time, start sending first, then select the paired sender on the receiving device.

**Upgrading from Flutter:** export important inbox files first. The Tauri client does not automatically import old settings or contacts. Check your server pin and pair again if needed. CLI and GUI state are separate.

**Linux:** download the musl CLI binary matching your CPU, then make it executable as shown below. Source builds require Rust 1.99 or newer and native C/C++ build tools.

## Build from source

### Prerequisites

- **Rust**: install via [rustup](https://rustup.rs/). The repository pins the stable toolchain in `rust-toolchain.toml` and requires Rust 1.99 or newer.
- **Windows**: Visual Studio Build Tools with MSVC and Windows SDK, plus [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) for the GUI. GUI CI uses Node.js 24 and pnpm 12.
- **Linux**: native C/C++ build tools (`cc`, `cmake`; `musl-tools` for static musl binaries) for the CLI.

Clone the repository first:

```sh
git clone https://github.com/FeelLiao/hermod-rs.git
cd hermod-rs
```

### CLI and server

From the repository root, with the Rust toolchain and native C/C++ tools installed:

```text
cargo build -p hermod-cli --release --locked
```

Windows produces `target/release/hermod.exe`; Linux produces `target/release/hermod`.
Both client commands and `serve` use this same executable. Verify the binary you run:

```powershell
# Windows
.\target\release\hermod.exe --version
```

```bash
# Linux
./target/release/hermod --version
```

This source version reports `hermod 0.5.3`. Windows CLI source builds are supported
for local use even though no Windows CLI release asset is published. Linux requires
a native linker such as `cc`; Rust alone is not sufficient.

### Windows GUI

The Tauri 2 + Vue 3 client shares the Rust core with the CLI. Windows settings include light, dark or system theme, log level, export folder and QUIC tuning. Network changes take effect on the next transfer. You can hide the local IPv4, global IPv6 and Windows device ID shown in the status bar. The WinRT ID is **not** the pairing ID for `rx --from`.

For a standalone build, run from the repository root:

```powershell
cd gui
pnpm install --frozen-lockfile
pnpm tauri build --no-bundle   # produces src-tauri/target/release/hermod-gui.exe
```

For development with hot reload, run `pnpm tauri dev` from `gui/` instead. `pnpm build:windows`
only builds the frontend; the full desktop executable is produced by the `pnpm tauri` commands.

### Android GUI

The Material 3 Expressive interface uses system colors, bottom navigation on phones and a navigation rail on wide screens. Android stages selected files in the app cache before sending. Allow enough free space and keep the app in the foreground during transfers. Export important files before clearing app data.

From `gui/`, run `pnpm typecheck`, `pnpm test` and `pnpm build:android` for frontend checks. The [Android workflow](.github/workflows/android.yml) builds the ARM64 APK separately.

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

Read the startup fingerprint and verify it independently on each client:

```text
hermod trust your-server.example.com:4376 --fingerprint HEX
```

Device registration proves possession of a private key; paired-device trust is still
checked end-to-end. Device routing state is in memory, while the server can observe
IDs, call relationships and source addresses. This service is not a file relay and does
not solve every NAT/firewall reachability problem. Local integration tests are not
public-network endurance or load certification. Supervise a production process and
back up its private keys without exposing them.

## CLI quick start

```bash
chmod +x hermod-linux-x64-musl
./hermod-linux-x64-musl tx ./archive.zip
# On the receiver, replace CODE with the sender's complete code:
./hermod-linux-x64-musl rx CODE -d ./received
```

Or install the binary as `hermod` and use:

```bash
hermod tx 'Hello from Hermod'
printf 'Read from stdin\n' | hermod tx -
hermod -4 tx ./archive.zip --mtu 1280 --congestion bbr
hermod rx CODE --streams 4 --output ./received
hermod serve -p 4376
hermod --help
hermod tx --help
```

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

**Custom server trust:** independently obtain the server's SHA-256 SPKI fingerprint,
then use `hermod trust SERVER --fingerprint HEX` (see `hermod trust --help`). Fetching
a fingerprint from the network alone is not identity verification. Each client profile
keeps **one trusted server**. Successful verification replaces the old trust and selects
the new server in one operation; failed verification retains the previous configuration.
tx/rx use that selected server; there is no per-transfer `--server` override. CLI config
is `$XDG_CONFIG_HOME/hermod/config.yaml`, or `~/.config/hermod/config.yaml` by default.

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

## Troubleshooting and development

- **Code cannot connect:** check both peers' IPv4 LAN/IPv6 routing, signaling reachability,
  UDP firewall rules, complete code, client versions and any -4/-6 restriction.
- **Device ID cannot connect:** check the updated Rust server, the sender's active
  `tx` task, and matching active pairings on both ends. A device ID is not a password.
- **Browsing slows while sending:** a saturated upload can queue browsing requests.
  Hermod has no payload rate limiter; consider router SQM/AQM or external traffic shaping.

## Releases

Branch pushes, pull requests and manual builds do not publish. Pushing a `v*` tag runs [Build and release](.github/workflows/build-release.yml). After checks, Windows packaging and the Android/Linux release succeed, the workflow submits the x64 and ARM64 bundle for Microsoft Store review. The release workflow also requires a verified, signed Android APK.

[Windows Store packaging](gui/STORE.md) · [Core architecture](core/README.md) ·
[Changelog](CHANGELOG.md) · [Privacy policy / 隐私政策](PRIVACY.md) · [License](LICENSE)

Inspired by [Magic Wormhole](https://github.com/magic-wormhole/magic-wormhole).
The protocol uses CPace, authenticated endpoint exchange and transport encryption;
the legacy Go implementation shares the original signaling and transfer-code formats,
not the new device-control protocol or necessarily the current payload version.

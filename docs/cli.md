[← Hermod](../README.md) · [简体中文](cli.zh-CN.md)

# Command line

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

The remaining examples assume the executable is available as `hermod` on your PATH. The CLI and GUI keep their settings, private keys and contacts separate, even if they show the same device ID.

```bash
hermod tx 'Hello from Hermod'
printf 'Read from stdin\n' | hermod tx -
hermod -4 tx ./archive.zip --mtu 1280 --congestion bbr
hermod rx CODE --streams 4 --output ./received
hermod --help
hermod tx --help
```

[Device pairing](#cli-device-pairing-and-remarks) · [Configuration](#configuration-and-private-files) · [Transport options](network.md)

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

The Windows CLI sends the contents of selected symbolic links and junctions. Archives retain the link name and store ordinary files and folders. Cycles, broken links and targets outside the selection are skipped and counted. Include an external target explicitly to authorize it.

## CLI device pairing and remarks

Use the same trusted signaling service on both devices. Paired transfers require both clients and a server with the new device protocol.

### Pair once with a code

Enable `--pair` on both ends. Share the complete code privately.

```bash
# Sender
hermod tx ./hello.txt --pair
# Receiver
hermod rx CODE --pair -d ./received
```

Ordinary code transfers never add contacts. Pairing is confirmed separately and may remain valid if a subsequent file transfer fails.

### Choose the other device

```bash
hermod device id
hermod device list
hermod device rename DEVICE_ID "My laptop"
```

Use a paired device's full 32-character lowercase hex ID or its exact, unique local remark. A remark stays on the device where you set it. If a remark matches the format of an ID, Hermod treats it as an ID.

### Send or receive first

On the receiver, choose the paired sender. On the sender, select the paired receiver and the files. Either command can start first. Replace the example remarks with your own.

```bash
# Receiver
hermod rx --from "My laptop" --wait-timeout 10m -d ./received
# Sender
hermod tx --to "My phone" --wait-timeout 10m ./archive.zip
```

Each command waits for one transfer. Omit `--wait-timeout` to wait without a deadline or specify a duration such as `90s`, `10m` or `2h`. Press Ctrl+C to cancel. The limit applies while establishing the session. It does not cap the duration of the file transfer.

Plain `tx` only generates a transfer code. It won't match `rx --from`. Use `--to` and `--from` together on opposite devices, without a code or `--pair`. The receiver cannot browse or retrieve other files.

### Restore a pairing

Hermod derives the device ID from a platform identifier when available. A matching ID alone cannot authenticate a device. If your contacts are marked `Legacy` or a signing key changed, verify the other device, remove any obsolete entries on **both** sides with `hermod device remove DEVICE_ID` and pair again by code. If Hermod can't read a platform ID, use an ordinary code transfer without `--pair`.

### Select a signaling service

The 0.6.0 client defaults to `wss://oracle.feelt.dpdns.org:443`. To use a different service, run `hermod trust wss://example.org:443` with your server address. An omitted port defaults to 443. Hermod verifies the HTTPS certificate and tests both signaling and device control before saving. For a self-signed server, pass `--fingerprint SHA256_HEX` with its TLS public key fingerprint verified through a separate trusted channel. See [Self-hosting](server.md).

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
├── config.yaml             # server, HTTPS trust or TLS public key fingerprint
├── device-state/
│   ├── device.json         # long-term identity, including PRIVATE KEY
│   ├── contacts.json       # pairing secrets, remarks, pending/active states
│   └── *.lock              # identity/contact transactions and sending lease
└── server/                 # created by serve
    ├── service-key.der     # PRIVATE service signing key by default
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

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

The remaining examples assume the executable is available as `hermod` on your PATH. CLI and GUI settings, device identities and contacts are separate.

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

[← Hermod](../README.md) · [简体中文](network.zh-CN.md)

# Network tuning

## Where did the connection stop?

| Stage | What to check |
| --- | --- |
| Signaling | Use **Settings → Server trust → Check connection**. The client defaults to `wss://oracle.feelt.dpdns.org:443`. A proxy needs to support WebSocket upgrades on both `/ws` and `/device`. Check DNS, certificate validity, the device clock and proxy routing if the check fails. |
| Waiting for the other device | Select each other on the same service. Pair `tx --to DEVICE` with `rx --from DEVICE`. A plain `tx` generates a code and cannot match a waiting receiver. Either device can wait first. Temporary connection failures during waiting trigger automatic retries. Use Ctrl+C or **Cancel** to stop. |
| Verifying the peer | For code transfers check the full code. For changed keys or legacy contacts, verify the devices and [pair again](migration.md). |
| Direct connection | Check guest Wi-Fi isolation, local network permission on Android 17+, host firewalls and UDP reachability. Leave P2P IP selection on Auto unless testing one family. A successful signaling check only confirms WSS connectivity. |
| Interrupted transfer | Keep both devices awake and retry the transfer from the start. If a receipt is missing, check the receiving inbox first to avoid duplicates. |

The signaling service only needs TCP for WSS. QUIC packets travel directly between the devices over UDP. Clients can use different IP versions for signaling and P2P. Both peers need a compatible path such as a shared IPv4 LAN or mutually reachable IPv6 addresses. There is no payload relay or public IPv4 NAT traversal service.

### UDP connection attempts

After exchanging encrypted endpoints, the sender starts QUIC immediately. The receiver sends short UDP probes from the same port it advertised. Additional probes are scheduled over the first four seconds while the handshake is pending. This helps when the first packets arrive before the other firewall allows replies. It cannot override a network that blocks UDP.

To test one additional UDP port, explicitly enable `--experimental-backup-port` in **both CLI commands**. It defaults to off. Only ports reserved and announced by the peers are candidates. Compare repeated runs on the same network before drawing conclusions about success rates.

```bash
# Sender
hermod --experimental-backup-port tx ./archive.zip
# Receiver
hermod --experimental-backup-port rx CODE -d ./received
```

## CLI transport options

QUIC is the only data plane; receiving follows it automatically. There is no payload
rate limiter. Keep both peers open until the digest verdict completes. Tuning applies
only to this invocation: explicit values override built-in defaults, unspecified values
use defaults. Tuning is neither persisted nor read from YAML. Server trust configuration
still persists separately.

| Option | Default / meaning |
| --- | --- |
| `-4/--ipv4`, `-6/--ipv6` | Use one to restrict P2P traffic or server listeners. Signaling clients, device control and fingerprint checks select the address family automatically. |
| `tx --to DEVICE`, `rx --from DEVICE` | One transfer with a paired ID or unique local remark. See [paired transfers](cli.md#cli-device-pairing-and-remarks). |
| `--wait-timeout TIME` | Optional on paired transfers, e.g. `10m`. No deadline for waiting by default. Connection attempts and the QUIC handshake have separate limits. |
| `--experimental-backup-port` | Off. A second UDP port is experimental and requires both peers to opt in. |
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
fail before networking. Explicit transport tuning flags are rejected by `serve`, `trust` and `device`, even with default values.

The receiver owns the stream plan: tx tuning cannot force rx concurrency. Auto profiles
use peer address classification, with a valid RTT ≤25ms additionally required for LAN
multi-stream selection when RTT is available. Keepalive/idle timeout configure QUIC;
idle-timeout also sets the CLI payload no-progress watchdog, not the separate handshake
budget. Larger windows, chunks and prefetch queues consume more resources, not guaranteed
throughput. The default connection window budget is 512MiB (up to 2GiB at the largest
setting); this is not an up-front allocation. A chunk × prefetch queue alone budgets
about 1–256MiB, excluding other buffers. Measure throughput, latency and memory on
your actual network; no before/after speedup has been established.

## WSL

WSL NAT often lacks IPv6. On supported Windows 11 systems with working IPv6, set `networkingMode=mirrored` under `[wsl2]` in your Windows user profile's `.wslconfig`. Save your work in WSL before running `wsl --shutdown` from Windows.

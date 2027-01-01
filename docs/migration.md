[← Hermod](../README.md) · [简体中文](migration.zh-CN.md)

# Migration

## New default server

Starting with 0.5.8, clients with both the previous built-in URL and its pinned key use `wss://oracle.feelt.dpdns.org:4376` when loading their settings. Custom endpoints and pins are preserved. Device IDs and contacts remain intact. Both peers need to use the same signaling service.

## Moving from Flutter

Export important files from the old inbox before uninstalling. The new client keeps its own settings and contacts. Verify the server key and pair again. Both Android apps may be installed at once.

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

## Legacy Go clients

The Rust client shares the original signaling and transfer-code formats with the Go implementation. Older clients may lack the current payload and device pairing protocols. Update both peers together.

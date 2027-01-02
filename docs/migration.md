[← Hermod](../README.md) · [简体中文](migration.zh-CN.md)

# Migration

## Upgrading to 0.6.0

Update both clients and the signaling service together. The new service protocol requires WSS on `/ws` and `/device`. If you self-host, see the [server guide](server.md) before switching clients.

1. **Check the server.** The client now defaults to `wss://oracle.feelt.dpdns.org:443`. A previous built-in endpoint with its original pin migrates automatically. Custom addresses and pins stay in place. A host without a port uses 443. If your service listens directly on 4376, include `:4376` in the address. The standalone `serve` listener still defaults to TCP 4376. The signaling server no longer needs a UDP listener or a public `/cert` endpoint.
2. **Verify the connection.** Use **Settings → Server trust → Check connection** or run `hermod trust wss://example.org:443` with your service address. The CLI saves the selection after verification. The default address requires a valid HTTPS certificate and the built-in service signing key. For a self-hosted server, use HTTPS verification or supply a TLS fingerprint verified separately. The CLI can also verify a distinct service signing key with `--service-fingerprint`.
3. **Pair again.** Previous contacts keep their remarks and appear as `Legacy`. They can no longer authorize delivery. Note any names you want to reuse, verify the other device and remove obsolete entries on each side. Use one code transfer with pairing enabled on both ends. Reapply local remarks to the new IDs.
4. **Change scripts for paired transfers.** Replace plain `tx` with `tx --to DEVICE` when the other side runs `rx --from DEVICE`. Each side selects the other by its full ID or a unique local remark. Either may start first. Use `--wait-timeout 10m` to limit waiting or Ctrl+C to cancel. Plain `tx` still works with `rx CODE`. [CLI examples](cli.md#cli-device-pairing-and-remarks)

### What happens to the device ID?

Hermod derives a single ID for display and transfers from a publisher-scoped Windows system ID, Android's `ANDROID_ID` or Linux's `machine-id`. The raw identifier stays local. A reinstall can preserve the derived ID if the platform identifier stays the same. Changes to system state, user, publisher or signing scope can produce a different ID. Keep using ordinary transfer codes if the identifier is unavailable.

Signing keys and contacts are stored separately from the platform ID. Losing a key requires a new pairing even when the ID stays the same. If one device keeps waiting after the other was reinstalled, cancel the task and check both pairing records. Waiting alone cannot tell you whether a key changed.

## Moving from Flutter

Export important files from the old inbox before uninstalling. The new client keeps its own settings and contacts. Check the signaling connection and pair again. Both Android apps may be installed at once.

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

`serve` listens for WSS connections on both address families by default. Restrict the listener with global `-4` or `-6`. On the clients these flags only constrain the P2P path. Files still travel directly by QUIC over UDP.

## Legacy Go clients

The familiar three-word code format does not ensure protocol compatibility. Use clients and a server that support the current WSS handshake and device protocol.

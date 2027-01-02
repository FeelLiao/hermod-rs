[← Hermod](../README.md) · [简体中文](server.zh-CN.md)

# Self-hosting WSS signaling

Hermod 0.6 uses signaling protocol 2. Both devices must use the same compatible server. Clients default to `wss://oracle.feelt.dpdns.org:443`. You can serve TLS directly or proxy WSS through Cloudflare.

| Connection | Port | Purpose |
| --- | --- | --- |
| Client → public endpoint | TCP 443 unless specified | WSS `/ws` for transfer codes and `/device` for device control and waiting |
| Cloudflare → origin | TCP 443 or TCP 4376 via an Origin Rule | TLS and WebSocket upgrades |
| Sender ↔ receiver | Direct UDP between peers | QUIC file transfer, subject to firewalls and NAT |

Signaling requires no UDP listener or public `/cert` endpoint. Clients request signed service information over both WSS routes. The server and a proxy terminating TLS can observe outer signaling messages, source addresses and device relationships. File bytes travel directly between peers. Route both paths to a single process as channel and device state lives in memory.

## Test locally

Use two terminals with a test profile. Start the server in the first and record both fingerprints. The listener binds all available interfaces by default. Limit external access with your firewall during testing.

```text
hermod serve --port 4376
```

In the second terminal replace `TLS_HEX` with the 64 hexadecimal characters from `Server public key fingerprint` and `SERVICE_HEX` with those from `Service signing key fingerprint`. Verify these values independently before using them on another machine.

```text
hermod trust 127.0.0.1:4376 --fingerprint TLS_HEX --service-fingerprint SERVICE_HEX
```

Expect the server version, protocol 2 and elapsed time. The probe checks signatures and matching service keys on both routes without registering a device or allocating a channel. Successful verification replaces the active CLI server. Failure preserves the previous configuration. To test a source checkout using only temporary directories, run `cargo test -p hermod-core --test server_e2e`.

## Certificates and service identity

Run the following command as a dedicated service account with the paths for your deployment. Provide a PEM chain with the leaf certificate first, plus the matching PEM private key. Restart after renewing the certificate.

```text
hermod serve --port 443 --tls-cert /etc/hermod/fullchain.pem --tls-key /etc/hermod/tls-key.pem
```

- **Ports.** A bare hostname selects port 443 on clients. The server uses `--port`, then `HERMOD_PORT`, then 4376. Use `--port 0` for an ephemeral test port. The listener defaults to dual stack. Use `hermod -4 serve` or `hermod -6 serve` to restrict its address family. A client's P2P address family preference applies independently of WSS.
- **HTTPS trust.** For publicly trusted certificates use `hermod trust signal.example.com` or enter the same domain in the GUI with the TLS fingerprint blank. On the CLI, `--ca-cert root.pem` selects only the supplied trust roots for this server and keeps hostname and validity checks. For a standalone self-signed server, `--fingerprint TLS_HEX` selects an explicit TLS pin. This option conflicts with `--ca-cert`.
- **Service identity.** The first launch generates `server/service-key.der` under the configuration directory. To supply an existing P-256 PKCS#8 DER private key, set `--service-key FILE`. Set the display name with `--service-name`. CLI clients can verify the service independently with `--service-fingerprint SERVICE_HEX`. Both fingerprints use SHA-256 of their respective public keys in SPKI format. TLS renewals leave the service key unchanged.
- **Backups.** Persist the entire `server/` directory and any external keys. Restrict private key access to the service account. The default configuration directory is `%APPDATA%\Hermod` on Windows and `$XDG_CONFIG_HOME/hermod` or `~/.config/hermod` on Linux. Without TLS files the server generates a self-signed certificate and `server/server-key.der`. Normal self-signed renewal reuses this TLS key.

## Cloudflare setup

1. Enable proxied DNS and [WebSockets](https://developers.cloudflare.com/network/websockets/). Confirm the edge certificate covers the exact hostname, especially for nested subdomains. Use [Full (strict)](https://developers.cloudflare.com/ssl/origin-configuration/ssl-modes/full-strict/) with a matching public or Cloudflare Origin CA certificate at the origin.
2. Use 443 externally. When the backend listens on 4376, override the destination port with an [Origin Rule](https://developers.cloudflare.com/rules/origin-rules/). Preserve the public Host header, set the correct origin SNI and pass WebSocket upgrades through on both `/ws` and `/device`. Avoid redirects, interactive challenges and browser login pages on these native client routes.
3. Restrict the origin firewall to the [current Cloudflare IPv4 and IPv6 ranges](https://www.cloudflare.com/ips/). Add one `--trusted-proxy CIDR` per trusted range that connects to the origin and keep both lists in sync. Trusted connections require a valid `CF-Connecting-IP`. Other connections are rate-limited by TCP peer address. If another proxy sits in front of Hermod, trust only the final hop that authenticates upstream traffic and rewrites that header.
4. Run `hermod trust signal.example.com --service-fingerprint SERVICE_HEX` on a staging domain. Leave the rotating Cloudflare edge TLS key unpinned. Test transfer codes, waiting for a paired device and verified file delivery over both IPv4 and IPv6 networks. A successful WSS probe still requires a separate test of direct UDP reachability.

## Upgrading from 0.5

Back up server keys and client state. Stage the 0.6 server at a separate endpoint before switching both clients and pairing again. Old clients cannot use the new signaling protocol. The former built-in endpoints `oracle.stariverfeel.eu.org:4376` and `oracle.feelt.dpdns.org:4376` migrate automatically only when the original built-in pin matches. Custom server addresses and pins are preserved. Verify trust again if changing ports or rotating keys.

**Official endpoint operators** must satisfy both public HTTPS validation and the built-in service pin. Check that the public key of the previous `server/server-key.der` has the fingerprint below, then supply a protected copy of that key via `--service-key`. Configure a separate origin certificate and fresh TLS private key. If the old private key is unavailable, distribute clients that trust the new service identity first.

```text
83af7f871a84195df2c37df14824df1ec5ce4cb1a9fa1cb3c5d6b1ccff98bff1
```

For a direct fallback, first verify that the origin presents a publicly trusted certificate for the hostname and retains the same protocol and service identity. Ordinary clients do not trust Cloudflare Origin CA by default. Rolling back the protocol requires restoring matching server and client versions and their saved state. Preserve new inbox files separately.

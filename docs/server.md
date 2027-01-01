[← Hermod](../README.md) · [简体中文](server.zh-CN.md)

# Self-hosting

The default server is `wss://oracle.feelt.dpdns.org:4376`. For a private deployment, both peers must verify and trust the same server. Check the saved address and fingerprint in **Settings → Server trust → Check connection**.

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

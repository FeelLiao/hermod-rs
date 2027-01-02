# Changelog

All notable changes to this project are documented in this file. The format is
based on [Keep a Changelog](https://keepachangelog.com/), and this project
adheres to [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.6.0] - 2027-01-02

### Added

- Add files from Android’s share sheet or the Windows Explorer Share menu. Review shared items before sending. Android also accepts text and URLs.
- Follow Windows file symlinks and directory junctions within the selection, preserving their names. Report skipped links when archiving.
- Choose a paired recipient for one transfer, or start waiting before the sender selects a file. Both sides can reconnect while waiting. The CLI accepts `tx --to`, `rx --from` and an optional `--wait-timeout`.
- Show connection stages, retry attempts, pairing changes and steps to resolve network failures. Android explains when a background wait was interrupted and requires a new confirmation.
- Retry UDP probes from the advertised socket over four seconds. Both CLI peers can opt into one additional negotiated port with `--experimental-backup-port`.

### Changed

- Version 0.6 requires signaling protocol v2 on both clients and the server. The built-in service uses WSS on port 443 with HTTPS certificate verification and a separate signed service identity. The P2P address preference applies only to the data connection.
- Use a Hermod-specific device ID derived from Windows, Android or Linux platform information. Signing keys remain independent. Existing contacts keep their labels and require pairing again.
- Code-only sessions now confirm readiness before QUIC starts. A paired device cannot claim a transfer sent by code.

### Removed

- The signaling server no longer listens for UDP or serves a public certificate endpoint. File data still travels directly between peers over QUIC.

## [0.5.8] - 2027-01-01

### Added

- Check the saved signaling connection and pinned key from Settings.
- Retry a failed send with the same selection and a fresh transfer code. Android can report verified transfers that finish in the background.

### Changed

- Switch the built-in signaling URL to `wss://oracle.feelt.dpdns.org:4376`. Existing clients migrate when both the previous URL and pinned key match.
- Replace the download table with direct platform buttons and move detailed setup and CLI instructions into bilingual guides.

### Fixed

- Filter private fields before storing GUI diagnostic entries. Viewing and copying use the same filtered log.
- Clear submitted receive codes and distinguish binary file sizes (KiB, MiB) from decimal transfer rates (MB/s, Mbps).

## [0.5.7] - 2027-01-01

### Changed

- Overlap bounded file reads, ordered TAR generation, Zstd compression and disk writes. Keep the single-stream archive format and level 1 default.
- Show compressed payload throughput separately from source file processing speed. Add a 60-second chart, endpoint details, network privacy controls and a verified transfer summary.
- Show local network addresses on Android and support progress and cancellation from the transfer notification.

### Fixed

- Apply IP family preferences only to peer traffic. Signaling and certificate checks choose an address family independently.
- Keep the Android page background flat, reserve space below cards and keep transfer actions near the top.

## [0.5.6] - 2026-12-31

### Fixed

- Use the Windows system picker and its access grants to read selections and export inbox items in the Microsoft Store build.
- Keep Android tab content at a stable width and restore each tab's scroll position without showing two pages at once.
- Exclude time spent waiting for a peer from the displayed transfer rate.

### Changed

- Show the connected peer's actual IPv4 or IPv6 protocol in the transfer card and CLI.
- Reduce folder transfer overhead by batching archive writes and reading Android directory entries without creating temporary files for each child. The default Zstd level remains 1.

## [0.5.5] - 2026-12-30

### Changed

- Refresh the Hermod icon on Windows and Android, including the adaptive and monochrome launcher layers, title bar and About page.

### Added

- Send multiple files or folders from the CLI, Windows or Android as a single streaming TAR + Zstandard archive. Compression defaults to level 1. Both peers need archive support.
- Keep received packages intact until export. Run `hermod export` offline or choose **Extract to folder** or **Save archive** in the inbox. Single files retain their existing wire format.

## [0.5.4] - 2026-12-29

### Fixed

- Cancel a pending connection immediately and release the task slot if the selected file disappears before sending.
- Distinguish sent files from files saved to the inbox. Refresh paired devices after a transfer and report the correct data directory for Microsoft Store installations.
- Restore visible Android progress bars and sync the Hermod launcher artwork in local and CI builds. Request local network access at transfer time on Android 17 and later.

### Changed

- Use matching Send and Receive navigation, validate transfer codes inline, and let people export a received file directly from the completion card.
- Improve keyboard navigation, screen reader labels, narrow layouts and dark mode. Expand the Windows sidebar by default when space allows.
- Add Microsoft Store links, illustrated setup steps and troubleshooting to both READMEs.

## [0.5.3] - 2026-12-28

### Fixed

- Fix Microsoft Store startup by using the package's LocalFolder and AppContainer SID for private storage checks. Standalone Windows builds retain their existing storage location.
- Resolve Android's system-provided data directory before validating private files. Align ARM64 native library segments for 16 KiB pages.
- Restore visible pairing switches, remove empty space below collapsed settings, and keep the launcher mark inside Android's adaptive icon safe area.

### Changed

- Refresh Android navigation, dynamic light/dark themes, selection sheets and touch feedback. Respect reduced motion.
- Publish the signed Android ARM64 APK alongside the Linux x64 and ARM64 CLI binaries. Submit the Windows bundle separately to Microsoft Store.

## [0.5.2] - 2026-12-27

### Fixed

- Use the Android SDK preinstalled on the Ubuntu runner and install only missing build components before building the ARM64 APK.
- Update the CLI workspace to `serde_json` 1.0.157 for RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659, and move the Serde family off yanked 1.0.229 releases.

## [0.5.1] - 2026-12-27

### Changed

- Replace the Flutter client and bridge with Tauri 2 and Vue 3, sharing the Rust transfer core. Export important inbox files before upgrading; old GUI preferences and contacts are not imported automatically.
- Windows uses Fluent controls, a collapsible sidebar, theme and log-level selectors, an optional status bar identity/address display, and a configurable inbox export folder. The displayed WinRT ID is not a pairing credential.
- Android targets ARM64 devices running Android 15 or later. The Material 3 Expressive interface uses dynamic colors, adaptive navigation and the system document picker.
- Restore x64 and ARM64 Store bundle validation and tag-triggered submission for HermodTransfer. Android APK artifacts are built separately. The payload protocol remains v3.

### Added

- Receive from a paired sender in the GUI and edit QUIC tuning with validation before the next transfer.
- Record transfer and device failures in diagnostics; keep redirected CLI output free of terminal formatting.

### Fixed

- Retry transient signaling DNS failures, share address resolutions and refresh the built-in server fingerprint. Verify custom pins independently.
- Refresh GUI logs as events arrive and align pairing switches with their complete labels and descriptions.

## [0.5.0] - 2026-11-13

### Device pairing

- Add persistent P-256 device identities and explicit two-sided CLI `--pair`.
- Receive from a paired device ID or an unambiguous local remark using `rx --from`.
- Add `device id/list/rename/remove`; remarks never change the device identity.
- Add authenticated Rust server device routing, dual-door rendezvous, recoverable
  pairing confirmation and generation-safe channel cleanup. Payload v3 is unchanged.
- Protect identity/contact files with private permissions and cross-process locks.
  Windows storage and real-server integration tests pass; Linux validation remains
  blocked by the local WSL environment's missing native C linker.

### CLI transport tuning

Implemented and covered by Rust workspace checks and tests. Real-network
performance improvements have not been measured.

- Tuning uses explicit CLI values for this invocation, otherwise built-in defaults;
  it is not persisted or read from YAML. Existing server/pin configuration remains.
- Add strict global -4/-6 selection for tx, rx, trust and serve, with no cross-family
  fallback. serve defaults to dual-stack and supports family-restricted listeners.
- Use case-insensitive auto/lan/wan profiles and auto/bbr/cubic/newreno congestion
  values (default BBR). Remove LinkProfile::Compatible and its alias without a GUI/
  bridge compatibility promise; this work does not modify those layers.
- Expose six resource options (streams, chunk, window, udp-buffer, slice-size,
  prefetch) and two resilience options (keepalive, idle-timeout), validated before
  networking. Sizes accept integer bytes or integer KiB/MiB. Explicit data-plane
  options on serve/trust are errors, including explicit default values.
- rx selects actual stream concurrency; tx budgets cannot force rx concurrency.
  Connection receive/send windows provision window × 8 for legal eight-stream
  peers. Larger windows, chunk/prefetch queues and socket buffers have memory
  tradeoffs; no throughput improvement has been measured for this change.
- idle-timeout configures QUIC and the CLI payload no-progress watchdog; the
  handshake budget remains separate. Payload v3 is unchanged; no 0-RTT, adv,
  initial-rtt or ack-delay option is introduced.
- Remove tx/rx server overrides, tx words, rx destination, serve listen and
  HERMOD_LISTEN. Use rx -d/--output and numeric serve -p/--port with precedence
  CLI > HERMOD_PORT > 4376. serve is an implemented signaling/NAT helper service.
- Correct current README guidance about removed bandwidth/WireGuard/HTTP support;
  preserve historical release entries. Unrelated dead-code cleanup is deferred.

### Fixed

- Check the pending Microsoft Store submission ID instead of object presence, and
  report its actual status so an unsubmitted draft is distinguishable from review.

### Added

- A manual read-only Store diagnostics workflow that reports submission references
  and status using the existing Actions secrets, without rebuilding packages.
- Flutter Material 3 Windows GUI backed by a safe JSON-lines Rust Core process, native file pickers, and x64/ARM64 Store MSIX packaging.

### Changed

- Moved the GUI application layer (`app` engine and `gui_api` facade) from
  `hermod-core` into `hermod-flutter-bridge`; Core is now strictly the shared
  lower layer for CLI and GUI.
- Replaced the JSON-lines child-process bridge with flutter_rust_bridge (v2)
  FFI: the GUI loads `hermod_flutter_bridge.dll` directly, the generated glue
  is the only unsafe code on the workspace, and `flutter/scripts/check-unsafe-free.py`
  keeps handwritten unsafe out.
- The CLI runs its async entrypoint on an explicit 64 MiB worker thread, and the
  CLI/GUI interoperability test isolates `%APPDATA%` on Windows so child
  processes read only the test configuration.
- Split the workspace into `core`, `cli`, `flutter-bridge` and `flutter`
  directories (previously prefixed `hermod-`); Cargo package names, the
  `hermod` binary and Store artifacts keep their identities.

### Removed

- Legacy Tauri, React, WebView, Fluent UI and Android plugin projects and their build dependencies.
- The WireGuard data plane. QUIC is now the only transfer protocol; the CLI
  `--transport` flag is gone, and saved settings carrying `transport:
  "wireguard"` are rejected with an explicit upgrade message instead of being
  migrated. Old peers that announce WireGuard endpoints are told to upgrade.
  The `kdf::derive_wg_psk` output survives as the channel-bound session key
  derivation (unused by QUIC authentication, kept for future pillars).
- The in-tunnel HTTP/1.1 payload framing and the bandwidth-limit pipeline
  (`transport/http`, `http_meta`, `bandwidth`). Payload protocol v2 runs on
  the QUIC stream directly: the receiver opens the stream, sends a 1-byte GO
  marker, reads exactly the announced number of bytes while hashing, and
  answers with `[status|sha256|size]`; the sender trusts only that verdict.
  Metadata (kind/name/size) comes exclusively from the `TransferOffer`
  announced during the endpoint exchange, and the endpoint header version is
  bumped to 2 — every legacy client is rejected at session setup. The
  receiver-side limit budget and the CLI `--limit-mbps` flag are gone;
  pacing is the job of the congestion controller (BBR) and QUIC flow control.

## [0.4.5] - 2026-10-29

### Changed

- Keep one trusted signaling server per profile. Verifying a replacement atomically
  replaces the pin and selects the server; migrate old lists using the selected URL.
- New GUI settings default to QUIC and unlimited bandwidth; retain saved preferences
  and offer an explicit migration to the new defaults. Receivers remain Auto.
- Announce encrypted file metadata before transfer, report totals before payload,
  validate offers against HTTP headers, and handle zero-byte files. CLI stdin uses
  bounded private staging before pairing instead of an in-memory buffer.
- Support IPv4 LAN direct transfer on independent QUIC and WireGuard transports,
  using dual-stack UDP with IPv4 fallback and bounded address candidates. Pairing
  still requires signaling; no Internet IPv4 NAT traversal or offline discovery.
- Add shared page and notification transitions, Material navigation/accordion motion,
  reduced-motion behavior, and independent progress rendering.
- Stop building the Linux ARM64 GUI in Actions; retain its static CLI. Linux x64
  still builds both programs.
- Deliver Windows MSIXBundle updates only to Microsoft Store; GitHub Releases contain
  exactly three Linux programs and one Android APK.
- Bump application versions to 0.4.5, Store bundle/package version to 1.4.5.0
  and Android versionCode to 40500.

### Added

- Automatically submit the validated Windows bundle after successful version-tag
  releases using the official Store CLI and `MS_STORE_APP_ID`. Preserve existing
  drafts, check product identity and increasing versions, and report initial acceptance.
- Bilingual privacy policy covering file and connection data, third-party signaling,
  local storage, permissions, retention and privacy contact. Store preparation now
  includes the policy and instructions for its public URL or text submission.

## [0.4.4] - 2026-10-26

### Added

- Bilingual Microsoft Store listing copy, six desktop screenshots per language,
  app icons, promotional art and a field-by-field upload guide. A Linux capture
  script regenerates and validates the assets using the shared UI and demo data.

### Fixed

- Use the reserved Microsoft Store name `HermodTransfer` for package and application
  display names. Check both names before packaging and publishing to catch the previous
  unreserved `Hermod` value. Package identity and publisher stay unchanged.

### Changed

- Publish one unsigned `hermod-windows.msixbundle` containing x64 and ARM64. Actions
  validates and smoke-tests each native package, bundles both, and verifies the embedded
  packages before publishing. Individual MSIX files are CI intermediates only.
- Release allowlist now contains six files. Bump application versions to 0.4.4,
  Store bundle/package version to 1.4.4.0 and Android versionCode to 40400.

## [0.4.3] - 2026-10-26

### Added

- English/Simplified Chinese GUI with system-language detection, a persistent language
  setting, translated accessibility labels, transfer states, native dialogs and Android
  foreground notifications. Both platforms share one translation catalog.
- English/Chinese MSIX declarations and localized descriptions compiled into resources.pri.

### Changed

- Windows MSIX packages now use the Partner Center identity `FeelLiao.HermodTransfer`,
  publisher `CN=37A01BFF-1DAB-45E5-9B67-AA76C0655A7C` and display publisher `FeelLiao`.
  Release MSIX files are unsigned Store uploads; CI signs only a disposable copy for
  installation/launch checks and verifies the expected package family name.
- Map app versions to Store versions as `(major + 1).minor.patch.0` (0.4.3 → 1.4.3.0),
  satisfying the nonzero major and reserved revision requirements without future collisions.
- Release allowlist contains seven packages/programs. Bump app versions to 0.4.3 and
  Android versionCode to 40300; existing settings default to system language.

### Removed

- Windows release signing secrets, test certificate exports and `Install-Hermod.ps1`.
  The one-time signing initializer now creates only the fixed Android key; existing
  local signing files are preserved. Windows users install through Store after publication.

## [0.4.2] - 2026-10-25

### Changed

- Split branch/PR quality checks into `ci.yml` and tag/manual packaging into
  `build-release.yml`. Packaging reuses CI at the same commit and waits for it;
  only a version-tag push publishes a Release. Manual runs only build artifacts.
- Bump workspace, frontend and Tauri versions to 0.4.2 and Android versionCode to 40200.

### Fixed

- Count complete dictionary words in CLI/GUI interoperability checks. Random codes
  containing `yo-yo` previously caused a false word-count failure in CI. Add
  deterministic coverage for the full wordlist and hyphenated-code password round trips;
  the transfer-code format and protocol behavior remain unchanged.

## [0.4.1] - 2026-10-25

### Changed

- Android CI builds and signs only the ARM64 APK, retaining signature, SDK, ABI
  and 16 KB alignment checks. Release publishing no longer waits for emulator jobs.
- Bump workspace, frontend and Tauri versions to 0.4.1 and Android versionCode to 40100.

### Removed

- Android API 34/37 emulator jobs, x86_64 test APK builds, instrumentation fixtures,
  test dependencies, test-copy generation steps and the separate Android lint task.
- Android phone/tablet browser test projects; desktop browser and Rust tests remain.

### Fixed

- Declare the Android document plugin's Activity dependency directly so its
  `ActivityResult` callbacks compile; app-module dependencies do not supply the
  plugin's compile classpath.
- Check fixed Windows and Android release signing secrets before installing build
  tools or compiling clients, and report the missing secret names without values.
- Document the signing-secret file mapping and how to retry a corrected workflow.

## [0.4.0] - 2026-10-25

### Added

- Shared Rust application engine and validated settings, persistent GUI configuration,
  bounded document streams, verified inbox exports and in-memory logs.
- Tauri Android Material Design 3 Web GUI sharing React pages with desktop; SAF URI
  access, dynamic colors, foreground progress and notification cancellation.
  Minimum API 34; compile/target API 37, with pinned SDK/Gradle/AGP/NDK toolchains.
- Official Fluent UI React v9 desktop interface with system themes, file/text sending,
  receive, cancellation, advanced network options and fingerprint trust management.
- Fixed signing-key initialization and documented GitHub Secrets, PowerShell-only
  Windows installation, MSIX installation/launch checks and Android API 34/37 tests.
- English and Chinese quick-start documentation, settings/export tests and actual
  CLI-to-GUI engine interoperability checks on both protocols.

### Changed

- Sender default is WireGuard; receiver remains Auto. Unified `--mtu` and
  `--congestion` apply to the selected protocol and reject incompatible settings.
- WireGuard auto MTU is 1400 and congestion control is CUBIC; QUIC auto uses BBR,
  begins MTU discovery at 1200 and obeys the configured UDP payload ceiling.
- GUI starts at 8 Mbps, CLI remains unlimited; saved changes affect future jobs.
- Release matrix: Windows GUI x64/ARM64 MSIX, Linux GUI x64/ARM64 AppImage,
  Linux CLI x64/ARM64 musl, Android ARM64 APK. Exact attachment allowlist, gated
  publication, fixed Windows PFX and Android keystore, no generated replacement keys.
- CLI respects an absolute XDG_CONFIG_HOME, falling back to ~/.config/hermod.

### Removed

- Public bind/listen controls, protocol-specific MTU/CC flags and unimplemented serve.
- macOS releases, Windows/Android CLI releases, portable Windows ZIP tooling,
  obsolete native Android UI/bridge crates and the separate GUI engine crate.
- Root packaging/windows nesting: GUI packaging, templates and native adapters now
  live entirely under hermod-app.
- Release checksums and auxiliary attachments; internal transfer SHA-256 remains.


## [0.3.1] - 2026-10-25

### Changed

- Windows GUI releases now contain only a portable ZIP; Linux GUI releases only
  AppImage. Android, macOS and the existing CLI release artifacts are preserved.
- Windows ZIP includes runtime instructions and optional tools to create an
  unsigned Microsoft Store MSIX using the publisher's own Partner Center identity.
  Ordinary ZIP files cannot be submitted directly as Store app packages.
- Platform-specific Tauri defaults disable Windows installers and keep macOS
  app/DMG bundles while limiting Linux to AppImage.

### Fixed

- Windows releases no longer depend on ephemeral MSIX certificates or the failing
  self-signed certificate-chain verification step. Manual Store packaging does
  not sign packages or change certificate trust stores.

## [0.3.0] - 2026-10-25

### Added

- Tauri 2 app for Windows, Linux, macOS and Android, replacing the egui prototype.
  Material Design 3 with desktop/phone layouts, dark mode, progress/RTT, transfer
  codes, cancellation, private verified inbox, native selection and export.
- Android document URI streaming, unknown-length staging and a foreground transfer
  service; no broad storage permissions or file contents passed through JavaScript.
- Test-signed Windows MSIX and Android APK, Linux AppImage/deb and unnotarized
  macOS Intel/ARM apps/DMGs in the unified GitHub Release workflow. Existing three
  command-line outputs are preserved; all release assets receive SHA-256 checksums.
- Per-transfer `--limit-mbps` on both CLI commands and an editable desktop cap.
  Payload is paced before transport writes; upgraded senders honor the receiver's
  budget. Limited QUIC sessions use smaller application windows.
- An isolated IPv6 latency reproduction example.
- WSL mirrored-networking setup and upload queueing investigation documentation.

### Fixed

- Portable receive filenames handle Windows device names, forbidden characters,
  trailing dots/spaces and overlong Unicode names without overwriting files.
- QUIC HTTP cancellation test waits for payload progress instead of a fixed sleep,
  preventing cancellation during the handshake under build load.

- Transfer codes appear only after signaling channel allocation succeeds, and
  signaling connection setup has a 15-second timeout.
- WireGuard opens its HTTP listener before its handshake to allow asynchronous
  file opening and desktop scheduling without racing a fast receiver.
- Test temporary directories include process IDs to avoid stale-run collisions.

## [0.2.1] - 2026-10-20

### Changed

- The sender progress bar now shows the QUIC **wire rate** (`udp_tx.bytes`
  delta), which keeps moving while the local send buffer drains. The bar's
  position and percentage remain based on file bytes written; WireGuard keeps
  its existing local rate display.

## [0.2.0] - 2026-10-20

### Added

- **QUIC data plane** is now the default transport; WireGuard remains available
  with `--transport wireguard`.
- The receiver defaults to `--transport auto`: it reads a small transport header
  from the sender's AEAD-encrypted endpoint bundle and selects the matching
  implementation itself.
- QUIC transport with TLS 1.3 server-certificate pinning, per-session ephemeral
  certificates, endpoint authentication through the CPace-encrypted endpoint
  bundle, and a 32-byte session-fingerprint stream preamble plus a one-time HTTP
  token for client authorization.
- BBR congestion control by default for QUIC, plus `--quic-cc bbr|cubic|newreno`
  for comparison and troubleshooting.
- QUIC throughput tuning: 64 MiB stream/connection windows, 64 MiB send window,
  8 MiB UDP socket buffers, PMTUD (1200–1452), low ACK delay, and parallel
  connection attempts across all IPv6 candidates.
- `--quic-mtu` for the initial QUIC UDP payload; `--wg-mtu` remains WireGuard-only.
- QUIC end-to-end tests (raw stream + HTTP/SHA-256) and an ignored 256 MiB
  throughput benchmark.

### Fixed

- QUIC now has the sender initiate the connection (matching WireGuard's firewall
  behavior), while the receiver acts as the QUIC server and sends UDP pinhole
  probes to open stateful-firewall return paths. The HTTP stream is still opened
  by the receiver and read by the sender.
- Peer cancellation is now transport-agnostic: QUIC uses explicit close code 1,
  maps stream/connection resets to a typed peer-cancelled marker, and the CLI
  prints `peer cancelled the transfer` without an `error:` prefix. Local Ctrl+C
  prints `interrupted`.

### Changed

- Transport HTTP/1.1 moved from `transport::wireguard::http` to the neutral
  `transport::http`, so QUIC does not depend on the WireGuard module.
- `orchestrate` is generic over `TransportConnection`; `session` wraps the opaque
  endpoint payload with a small transport header (inside AEAD) so the receiver can
  auto-select the implementation.
- The transport interface now exposes `set_credential_fingerprint`, a generic
  `AbortHandle`, and `shutdown`.

## [0.1.1]

### Added
- TCP/bridge/WireGuard statistics in the transport driver (debug every 2 s,
  info summary every 10 s): per-second tx/rx bytes, TCP send/receive queue
  occupancy, retransmissions, duplicate ACKs, bridge queue-full counts, and
  WireGuard delivery liveness.
- Android ARM64 build job in CI (NDK r29 / Android 16), released alongside
  Linux and Windows binaries.

### Fixed
- `hermod trust` now normalizes the URL (appends `:4376`) before fetching the
  SPKI, so pinning a server whose port was omitted no longer pins the wrong
  certificate.
- `hermod trust` sets the server as the default (`server_url`).
- Ctrl+C cancels the transfer immediately on both sides: the driver sends a
  TCP RST and the peer's bridge is closed, so the other side exits at once
  instead of waiting for the 30 s idle timeout.
- The peer now reports `peer cancelled the transfer` instead of a low-level
  I/O error.

## [0.1.0]

### Added

### Added
- Complete Rust implementation of the Hermod protocol:
  - CPace PAKE over P-256 (RFC 9496) with RFC 9380 hash-to-curve
  - HKDF-SHA256 key derivation, AES-256-GCM, EFF 1296-word transfer codes
  - WebSocket signaling client with SPKI certificate pinning
  - User-space WireGuard data plane (boringtun) over IPv6 UDP
  - In-process TCP/IP stack (smoltcp) with tunnel-internal HTTP/1.1
  - `hermod` CLI: `tx`, `rx`, `trust`, `serve` (serve deferred, D13)
- Structured, level-based logging via `tracing` (none/error/warning/info/debug)
- Level- and per-`--quiet`-aware status output aligned with the Go version
- Transfer integrity: both sides hash SHA-256 while streaming; the sender only
  completes after the receiver's digest matches (atomic temp-file rename)

### Fixed
- Path-MTU blackhole on real networks: default inner MTU 1400, `--wg-mtu`
  override, and CUBIC congestion control (smoltcp `socket-tcp-cubic`).
- WireGuard session expiry on long transfers: periodic rekey every 100 s.
- Receiver kernel UDP-buffer overflow: batch receive (up to 512 packets per
  smoltcp poll) and per-packet allocation elimination.
- Boringtun queued-packet handling: flush the internal queue after the
  handshake completes.
- `/ws` path handling and TOFU certificate fetch aligned with the Go server.

### Removed
- `--verify` / SAS out-of-band verification (design decision D12).
- IPv4, NAT hole punching, and UDP reflector (IPv6-only, D7).

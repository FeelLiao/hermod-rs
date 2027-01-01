<p align="right"><b>English</b>　<a href="README.zh-CN.md">简体中文</a></p>

<p align="center">
  <img src="docs/images/hermod-en.webp" width="100%" alt="Hermod sending a travel photo folder from Windows to Android with illustrative transfer data">
</p>

<p align="center">
  <strong>Encrypted file and folder transfers across computers, phones and terminals.</strong><br>
  No account needed. Pair your devices on the first transfer to skip the code next time.
</p>

<p align="center">
  <a href="https://apps.microsoft.com/detail/9PMPWN3HMR3M"><img src="docs/images/get-windows.svg" width="154" alt="Get Hermod for Windows from Microsoft Store"></a>
  <a href="https://github.com/FeelLiao/hermod-rs/releases/latest/download/hermod-arm64.apk"><img src="docs/images/get-android.svg" width="154" alt="Android ARM64 APK"></a>
  <a href="https://github.com/FeelLiao/hermod-rs/releases/latest/download/hermod-linux-x64-musl"><img src="docs/images/get-linux-x64.svg" width="154" alt="Linux x64 CLI"></a>
  <a href="https://github.com/FeelLiao/hermod-rs/releases/latest/download/hermod-linux-arm64-musl"><img src="docs/images/get-linux-arm64.svg" width="154" alt="Linux ARM64 CLI"></a>
</p>

<p align="center">
  <a href="https://github.com/FeelLiao/hermod-rs/releases/latest">Downloads</a> · <a href="#send-your-first-file">Quick start</a> · <a href="docs/cli.md">CLI</a> · <a href="docs/server.md">Self-hosting</a>
</p>

<details>
<summary>System requirements, other platforms and upgrades</summary>

**Windows**　Windows 10 version 2004 (build 19041) or newer on x64 or ARM64. Look for [HermodTransfer by FeelLiao](https://apps.microsoft.com/detail/9PMPWN3HMR3M) in the Microsoft Store. Store updates can arrive after a GitHub release.

**Android**　The signed ARM64 APK requires Android 15 or newer.

**Terminals and other platforms**　Linux downloads are static x64 and ARM64 CLI binaries. The Windows CLI can be [built from source](docs/build.md). This repository doesn't currently ship macOS or iOS packages.

**Upgrading from Flutter?** Export the old inbox, verify your server fingerprint and pair your devices again. [Read the migration guide](docs/migration.md).

</details>

## Send your first file

Start with both devices on the same Wi-Fi network. You can also use mutually reachable IPv6 addresses. Both devices need access to the same signaling service and a direct UDP path to each other.

**01　Pick what to send**<br>
Open **Send**, choose a document, an album or several folders, then generate a transfer code. Use the system picker to grant access in the Microsoft Store app.

**02　Share the code privately**<br>
Enter the full code on the other device under **Receive** and start the transfer. The transfer card shows both endpoints, the negotiated IP version and a live speed graph.

**03　Verify and export**<br>
Open **Receive → Inbox**. Export a file, or choose **Extract to folder** or **Save archive** for a package. The original stays in your inbox for future exports.

> [!TIP]
> Often move files between the same phone and computer? Enable pairing on both devices for the first transfer. Next time, start sending and choose the sender on the receiving device. Pairing only gives access to items the sender chooses to share.

## Send a project folder as it is

Hermod reads small files in parallel, puts them into an ordered TAR stream and compresses with Zstd as it sends. You can start without scanning for a total size or creating a full archive on disk. **Readable hidden files are included.** Check for secrets such as `.env` files before sharing a project.

**Why are there two speeds?**<br>
Processing speed counts original file bytes. Transfer speed measures compressed payload bytes, which can be much lower for source code. Tap the rate to switch between MB/s and Mbps. File sizes use KiB, MiB and GiB. The header uses example data. Actual speeds depend on your network, storage and files.

### From the terminal

With the executable on your `PATH` as `hermod`, send a folder to a phone or another computer.

```bash
hermod tx ./photos
```

To receive in a terminal, replace `CODE` with the sender's full code. You can extract the archive offline later.

```bash
hermod rx CODE -d ./received
hermod export ./received/photos.tar.zst -d ./downloads
```

[Install the CLI, send text, pipe standard input or pair devices →](docs/cli.md)

## Where do my files go?

A signaling server introduces the two devices and can see connection metadata. The devices transfer content directly over QUIC and TLS 1.3 and verify it with SHA-256. Hermod provides no file relay or public IPv4 NAT traversal.

Starting with 0.5.8 the default server is `wss://oracle.feelt.dpdns.org:4376`. Hermod pins its public key. Clients using the previous built-in address and key migrate automatically. Custom settings are preserved. [Run your own server](docs/server.md) · [Privacy policy](PRIVACY.md#english)

<details>
<summary><strong>Having trouble connecting, retrying or exporting?</strong></summary>

**No code appeared**　Open **Settings → Server trust → Check connection** to verify the saved signaling server and key. This check covers signaling only. P2P IP preferences apply independently.

**A code appeared but the transfer stalled**　Check guest Wi-Fi isolation, UDP firewall rules and compatible IP settings. On Android 17 or newer, grant local network access. If a paired device is missing, check that it has started sending.

**A transfer failed**　Retry from the beginning and share the new code. Reselect any changed or inaccessible items. Allow Android notifications to follow progress or cancel a task in the background.

**Can't find the file**　Export it from the inbox first. If Windows keeps prompting for a destination, reselect the default export folder. Extraction and reading cloud files may require temporary space.

[More network and performance settings](docs/network.md) · [Report an issue](https://github.com/FeelLiao/hermod-rs/issues)

</details>

---

[Build from source](docs/build.md)　·　[Core architecture](core/README.md)　·　[Changelog](CHANGELOG.md)　·　[Migration guide](docs/migration.md)

[![Latest release](https://img.shields.io/github/v/release/FeelLiao/hermod-rs?color=067555)](https://github.com/FeelLiao/hermod-rs/releases/latest)
[![CI](https://github.com/FeelLiao/hermod-rs/actions/workflows/ci.yml/badge.svg?branch=master)](https://github.com/FeelLiao/hermod-rs/actions/workflows/ci.yml)
[![MIT](https://img.shields.io/github/license/FeelLiao/hermod-rs)](LICENSE)

Inspired by [Magic Wormhole](https://github.com/magic-wormhole/magic-wormhole).

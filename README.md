<p align="right"><b>English</b>　<a href="README.zh-CN.md">简体中文</a></p>

<p align="center">
  <img src="docs/images/hermod-en.webp" width="100%" alt="Hermod sending a travel photo folder from Windows to Android with illustrative transfer data">
</p>

<p align="center">
  <a href="https://github.com/FeelLiao/hermod-rs/releases/latest"><img src="https://img.shields.io/github/v/release/FeelLiao/hermod-rs?color=067555" alt="Latest release"></a>
  <a href="https://github.com/FeelLiao/hermod-rs/actions/workflows/ci.yml"><img src="https://github.com/FeelLiao/hermod-rs/actions/workflows/ci.yml/badge.svg?branch=master" alt="CI status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/FeelLiao/hermod-rs" alt="MIT license"></a>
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
<summary><strong>📱 Supported platforms and upgrades</strong></summary>

**Windows**　Windows 10 version 2004 (build 19041) or newer on x64 or ARM64. Look for [HermodTransfer by FeelLiao](https://apps.microsoft.com/detail/9PMPWN3HMR3M) in the Microsoft Store. Store updates can arrive after a GitHub release.

**Android**　The signed ARM64 APK requires Android 15 or newer.

**Terminals and other platforms**　Linux downloads are static x64 and ARM64 CLI binaries. The Windows CLI can be [built from source](docs/build.md). This repository doesn't currently ship macOS or iOS packages.

**Upgrading from Flutter?** Export the old inbox, verify your server fingerprint and pair your devices again. [Read the migration guide](docs/migration.md).

</details>

<a name="send-your-first-file"></a>

## 🍿 Send your first file

Try sending a video from your computer to your phone. The easiest way to start is to connect both devices to the same Wi-Fi network.

**01　Pick what to send**<br>
On your computer, open **Send**, choose the video and generate a transfer code. You can also select several files or folders at once. You can also add items from the system share menu.

- **Windows Store app**　Right-click the files in Explorer and choose **Share → HermodTransfer**.
- **Android**　Choose **Share → Hermod** in Photos, a file manager or a browser. Text and URLs become a UTF-8 file named `message.txt`.

Review the draft in Hermod before sending. Windows symlinks and junctions are sent as ordinary copies. Select external targets explicitly to include them in a folder transfer.

**02　Enter the code**<br>
On your phone, open **Receive**, enter the full code and start the transfer. The transfer card shows both IP addresses, the IP version and a live speed graph. If you're sending to someone else, share the code privately.

**03　Verify and export**<br>
Open **Receive → Inbox**. Export a file, or choose **Extract to folder** or **Save archive** for a package. The original stays in your inbox for future exports.

### 🤝 Send to a paired device

For the first transfer, enable **Pair with this device** on both ends before generating or entering the code. Next time, **either device can start first**.

- **On your phone**　Open **Receive**, choose your computer under **Receive from** and tap **Wait for sender**.
- **On your computer**　Open **Send**, choose the files and your phone, then click **Send to device**.

Keep both tasks open. Each request covers one transfer and you can cancel while waiting. Generating a code starts a separate transfer that won't match a waiting device.

## 📦 Compress folders as you send them

Hermod reads small files in parallel, puts them into an ordered TAR stream and compresses with Zstd as it sends. You can start without scanning for a total size or creating a full archive on disk. **Readable hidden files are included.** Check for secrets such as `.env` files before sharing a project.

### 📈 Why are there two speeds?

**Processing speed** counts original file bytes. **Transfer speed** counts compressed payload bytes. If Hermod reads 100 MB of source code and sends 20 MB of compressed data in one second, the two rates are 100 MB/s and 20 MB/s.

Tap the rate to switch between MB/s and Mbps. File sizes use KiB, MiB and GiB. The header uses example data. Actual speeds depend on your network, storage and files.

## 💻 From the terminal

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

## 🔒 Where do my files go?

A signaling server introduces the two devices and can see connection metadata. The devices transfer content directly over QUIC and TLS 1.3 and verify it with SHA-256. Hermod provides no file relay or public IPv4 NAT traversal.

You can also transfer over IPv6 if the devices can reach each other. Both devices need access to the same signaling service and a direct UDP path to each other.

The 0.6.0 client defaults to `wss://oracle.feelt.dpdns.org:443`. It checks the HTTPS certificate and verifies the official service's signature over WSS. Self-hosted servers can also use a verified TLS public key fingerprint. [Run your own server](docs/server.md) · [Privacy policy](PRIVACY.md#english)

## 🧭 Help and documentation

<details>
<summary><strong>🛠️ Connection, retry and export issues</strong></summary>

**No code appeared**　Open **Settings → Server trust → Check connection** to check signaling and device control. P2P IP preferences apply only to the direct connection.

**Still waiting for a device**　Check that both devices selected each other on the same signaling service. For a legacy pairing or a changed key, verify the other device, remove the old entries on both sides and pair again with a code. A device ID alone can't restore trust.

**Direct connection failed**　Check guest Wi-Fi isolation, UDP firewall rules and compatible IP settings. On Android 17 or newer, grant local network access.

**A transfer stopped**　Retry from the beginning. For a code transfer, share the new code. For a paired transfer, select each other again. Reselect any changed or inaccessible items. Allow Android notifications to follow progress or cancel a task in the background.

**Can't find the file**　Export it from the inbox first. If Windows keeps prompting for a destination, reselect the default export folder. Extraction and reading cloud files may require temporary space.

[More network and performance settings](docs/network.md) · [Report an issue](https://github.com/FeelLiao/hermod-rs/issues)

</details>

[Build from source](docs/build.md)　·　[Core architecture](core/README.md)　·　[Changelog](CHANGELOG.md)　·　[Migration guide](docs/migration.md)

Inspired by [Magic Wormhole](https://github.com/magic-wormhole/magic-wormhole).

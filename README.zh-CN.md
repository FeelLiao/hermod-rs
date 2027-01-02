<p align="right"><a href="README.md">English</a>　<b>简体中文</b></p>

<p align="center">
  <img src="docs/images/hermod-zh.webp" width="100%" alt="Hermod 在 Windows 和 Android 间直传旅行照片文件夹，图中为演示数据">
</p>

<p align="center">
  <a href="https://github.com/FeelLiao/hermod-rs/releases/latest"><img src="https://img.shields.io/github/v/release/FeelLiao/hermod-rs?color=067555" alt="最新正式版"></a>
  <a href="https://github.com/FeelLiao/hermod-rs/actions/workflows/ci.yml"><img src="https://github.com/FeelLiao/hermod-rs/actions/workflows/ci.yml/badge.svg?branch=master" alt="持续集成状态"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/FeelLiao/hermod-rs" alt="MIT 许可证"></a>
</p>

<p align="center">
  <strong>电脑、手机和终端之间，端到端加密直传。</strong><br>
  无需注册，常用设备配对后可免输码。
</p>

<p align="center">
  <a href="https://apps.microsoft.com/detail/9PMPWN3HMR3M?hl=zh-CN"><img src="docs/images/get-windows.svg" width="154" alt="从微软商店获取 Windows 版"></a>
  <a href="https://github.com/FeelLiao/hermod-rs/releases/latest/download/hermod-arm64.apk"><img src="docs/images/get-android.svg" width="154" alt="Android ARM64 APK"></a>
  <a href="https://github.com/FeelLiao/hermod-rs/releases/latest/download/hermod-linux-x64-musl"><img src="docs/images/get-linux-x64.svg" width="154" alt="Linux x64 CLI"></a>
  <a href="https://github.com/FeelLiao/hermod-rs/releases/latest/download/hermod-linux-arm64-musl"><img src="docs/images/get-linux-arm64.svg" width="154" alt="Linux ARM64 CLI"></a>
</p>

<p align="center">
  <a href="https://github.com/FeelLiao/hermod-rs/releases/latest">全部下载</a> · <a href="#第一次传文件">快速上手</a> · <a href="docs/cli.zh-CN.md">命令行</a> · <a href="docs/server.zh-CN.md">自建服务</a>
</p>

<details>
<summary><strong>📱 支持的平台与升级说明</strong></summary>

**Windows**　支持 Windows 10 版本 2004（内部版本 19041）及以上的 x64 和 ARM64 设备。微软商店应用名为 [HermodTransfer](https://apps.microsoft.com/detail/9PMPWN3HMR3M?hl=zh-CN)，发布者为 FeelLiao。商店更新可能稍晚于 GitHub。

**Android**　下载已签名的 ARM64 APK，需要 Android 15 或更新版本。

**终端与其他平台**　Linux 提供 x64 和 ARM64 静态命令行程序。Windows CLI 可[从源码编译](docs/build.zh-CN.md)。当前仓库尚未提供 macOS 或 iOS 安装包。

**旧版升级**　从 Flutter 版迁移前先导出收件箱，再重新核对服务器指纹和配对设备。[查看迁移指南](docs/migration.zh-CN.md)

</details>

<a name="第一次传文件"></a>

## 🍿 第一次传文件

试试把电脑上的一段视频传到手机。最简单的方式是让两台设备连上同一个 Wi-Fi。

**01　选择内容**<br>
在电脑的「发送」页选中视频，点击「生成传输码」。支持多选文件和文件夹。也可以直接从系统分享菜单添加内容。

- **Windows 商店版**　右键选中的文件，选择「共享 → HermodTransfer」。
- **Android**　在相册、文件管理器或浏览器点「分享 → Hermod」。分享的文字和网址会保存为 `message.txt`。

两端都会先打开发送页，核对内容后再发送。Windows 符号链接和目录联接按实际内容发送。文件夹里指向所选范围外的链接会跳过，需要时请同时选择目标。

**02　输入传输码**<br>
在手机的「接收」页输入完整传输码，点击「开始接收」。传输卡片会显示两端的 IP 地址、所用协议（IPv4 或 IPv6）和实时速度。给别人传文件时，请私下分享传输码。

**03　校验后再导出**<br>
打开「接收 → 收件箱」。普通文件直接导出，文件夹可选「解包到文件夹」或「保存原包」。原件会留在收件箱，方便再次导出。

### 🤝 常用设备免输码

第一次传输时，双方在生成或输入传输码前都打开「同时与对方配对」。下次收发，**任意一端都可以先开始**。

- **在手机上**　打开「接收」，在「接收来源」选择电脑，点击「等待发送」。
- **在电脑上**　打开「发送」，选好文件，在「发送方式或接收设备」选择手机，点击「发送到此设备」。

保持双方任务开启，等待期间随时可以取消。每次仅传输本次选定的内容。单独生成传输码不会匹配正在等待的设备。

## 📦 整个文件夹，边压缩边发送

Hermod 会并行读取小文件，按顺序写入 TAR，再用 Zstd 边压缩边发送。无需预先统计目录总大小，也不用先在本地生成完整压缩包。**选中目录中的可读隐藏文件也会发送**，分享项目之前请检查 `.env` 等私密文件。

### 📈 为什么有两个速度？

**文件处理速度**按原始文件大小计算，**传输速度**按压缩后实际发送的数据量计算。比如一秒内读完 100 MB 源码，压缩后发出 20 MB，卡片上就会分别显示 100 MB/s 和 20 MB/s。

点击速度可切换 MB/s 和 Mbps。容量按 KiB、MiB、GiB 显示。首图使用演示数据，实际速度取决于网络、磁盘和文件类型。

## 💻 在终端里收发

把可执行文件放进 `PATH` 并命名为 `hermod`，就能从终端向手机或另一台电脑发送目录。

```bash
hermod tx ./photos
```

接收端也可以用 CLI。将 `CODE` 替换为对方分享的完整传输码，之后可以离线解包。

```bash
hermod rx CODE -d ./received
hermod export ./received/photos.tar.zst -d ./downloads
```

[安装 CLI、发送文本、读取标准输入和设备配对 →](docs/cli.zh-CN.md)

## 🔒 文件经过哪里？

信令服务器协助两端建立连接，能看到连接元数据。文件通过 QUIC 和 TLS 1.3 在设备间直传，接收后使用 SHA-256 校验。Hermod 不提供文件中转或公网 IPv4 NAT 打洞。

两台设备也可以通过互通的 IPv6 网络传输。双方都需要能访问同一台信令服务器，并允许设备间的 UDP 通信。

0.6.0 客户端默认连接 `wss://oracle.feelt.dpdns.org:443`，校验 HTTPS 证书，并通过 WSS 验证官方服务签名。自建服务器也可使用已核实的 TLS 公钥指纹。[自建服务器](docs/server.zh-CN.md) · [隐私政策](PRIVACY.md#简体中文)

## 🧭 帮助与文档

<details>
<summary><strong>🛠️ 连接、重试和导出问题</strong></summary>

**没有传输码**　打开「设置 → 服务器信任 → 检查连接」，检查信令和设备控制连接。P2P 的 IP 版本设置仅影响设备间的直连。

**一直在等待设备**　检查双方是否连接同一信令服务并互相选中了对方。遇到旧版配对或密钥变化，请核实对端设备，在两端移除旧记录，再用传输码重新配对。仅凭设备 ID 无法恢复信任。

**直连失败**　检查访客 Wi-Fi 隔离、防火墙 UDP 规则和双方的 P2P 地址设置。Android 17 及以上需要允许本地网络访问。

**发送中断**　从头重试。传输码收发请分享新码，定向收发请双方重新选择对方。如果文件或授权已变化，请重新选择。安卓允许通知后，可以在后台查看进度或取消任务。

**找不到文件**　确认已从收件箱导出。若 Windows 反复询问保存位置，重新选择默认导出目录。解包或从云端读取文件可能需要额外的临时空间。

[更多网络排查和性能设置](docs/network.zh-CN.md) · [反馈问题](https://github.com/FeelLiao/hermod-rs/issues)

</details>

[从源码编译](docs/build.zh-CN.md)　·　[核心架构](core/README.md)　·　[更新日志](CHANGELOG.md)　·　[迁移指南](docs/migration.zh-CN.md)

灵感来自 [Magic Wormhole](https://github.com/magic-wormhole/magic-wormhole)。

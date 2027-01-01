<p align="right"><a href="README.md">English</a>　<b>简体中文</b></p>

<p align="center">
  <img src="docs/images/hermod-zh.webp" width="100%" alt="Hermod 在 Windows 和 Android 间直传旅行照片文件夹，图中为演示数据">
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
<summary>系统要求、其他平台和旧版升级</summary>

**Windows**　支持 Windows 10 版本 2004（内部版本 19041）及以上的 x64 和 ARM64 设备。微软商店应用名为 [HermodTransfer](https://apps.microsoft.com/detail/9PMPWN3HMR3M?hl=zh-CN)，发布者为 FeelLiao。商店更新可能稍晚于 GitHub。

**Android**　下载已签名的 ARM64 APK，需要 Android 15 或更新版本。

**终端与其他平台**　Linux 提供 x64 和 ARM64 静态命令行程序。Windows CLI 可[从源码编译](docs/build.zh-CN.md)。当前仓库尚未提供 macOS 或 iOS 安装包。

**旧版升级**　从 Flutter 版迁移前先导出收件箱，再重新核对服务器指纹和配对设备。[查看迁移指南](docs/migration.zh-CN.md)

</details>

## 第一次传文件

先让两台设备连上同一个 Wi-Fi。也可以使用互通的 IPv6 网络。双方都需要能访问同一台信令服务器，并允许设备间的 UDP 通信。

**01　选择内容**<br>
在「发送」里选一个文件、一整个相册，或把多个文件夹一起加入。点击「生成传输码」。微软商店版请通过系统选择器授权。

**02　告诉对方传输码**<br>
通过私密渠道分享完整传输码。对方在「接收」里输入后，点击「开始接收」。传输卡片会显示两端的连接地址、速度和实际使用的 IP 版本。

**03　校验后再导出**<br>
打开「接收 → 收件箱」。普通文件直接导出，文件夹可选「解包到文件夹」或「保存原包」。原件会留在收件箱，方便再次导出。

> [!TIP]
> 经常在手机和电脑之间传文件？首次传输时双方都打开「同时与对方配对」。下次发送方选好文件并发起传输，接收方就可以直接选设备。配对设备只能接收你主动发送的内容。

## 整个项目目录，直接发过去

Hermod 会并行读取小文件，按顺序写入 TAR，再用 Zstd 边压缩边发送。无需预先统计目录总大小，也不用先在本地生成完整压缩包。**选中目录中的可读隐藏文件也会发送**，分享项目之前请检查 `.env` 等私密文件。

**传输卡片上的两个速度有什么区别？**<br>
文件处理速度按原始内容计算，传输速度按压缩后的有效数据计算。发送容易压缩的源码时，前者可能高得多。点击速度可以切换 MB/s 和 Mbps。容量按 KiB、MiB、GiB 显示。首图使用示例数据，实际速度取决于网络、磁盘和文件类型。

### 在终端里收发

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

## 文件经过哪里？

信令服务器协助两端建立连接，能看到连接元数据。文件通过 QUIC 和 TLS 1.3 在设备间直传，接收后使用 SHA-256 校验。Hermod 不提供文件中转或公网 IPv4 NAT 打洞。

从 0.5.8 开始，默认信令地址为 `wss://oracle.feelt.dpdns.org:4376`。客户端内置服务器公钥指纹。使用旧版默认地址和原指纹的配置会自动迁移，自定义配置会保留。[自建服务器](docs/server.zh-CN.md) · [隐私政策](PRIVACY.md#简体中文)

<details>
<summary><strong>连接不上、重试或导出失败？</strong></summary>

**没有传输码**　打开「设置 → 服务器信任 → 检查连接」，验证已保存的服务器地址和指纹。自检仅验证信令连接。P2P 的 IP 版本设置不会限制信令连接。

**有传输码但连不上**　检查访客 Wi-Fi 隔离、防火墙 UDP 规则和双方的 P2P 地址设置。Android 17 及以上需要允许本地网络访问。找不到已配对设备时，先确认对方已发起发送。

**发送中断**　点击「重试并生成新码」从头发送，记得分享新码。如果文件或授权已变化，请重新选择。安卓允许通知后，可以在后台查看进度或取消任务。

**找不到文件**　确认已从收件箱导出。若 Windows 反复询问保存位置，重新选择默认导出目录。解包或从云端读取文件可能需要额外的临时空间。

[更多网络排查和性能设置](docs/network.zh-CN.md) · [反馈问题](https://github.com/FeelLiao/hermod-rs/issues)

</details>

---

[从源码编译](docs/build.zh-CN.md)　·　[核心架构](core/README.md)　·　[更新日志](CHANGELOG.md)　·　[迁移指南](docs/migration.zh-CN.md)

[![最新版本](https://img.shields.io/github/v/release/FeelLiao/hermod-rs?color=067555)](https://github.com/FeelLiao/hermod-rs/releases/latest)
[![CI](https://github.com/FeelLiao/hermod-rs/actions/workflows/ci.yml/badge.svg?branch=master)](https://github.com/FeelLiao/hermod-rs/actions/workflows/ci.yml)
[![MIT](https://img.shields.io/github/license/FeelLiao/hermod-rs)](LICENSE)

灵感来自 [Magic Wormhole](https://github.com/magic-wormhole/magic-wormhole)。

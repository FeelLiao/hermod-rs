<p align="center">
  <img src="gui/src-tauri/icons/128x128.png" alt="" width="88" height="88">
</p>
<h1 align="center">Hermod</h1>
<p align="center">
  <strong>用一组传输码，在电脑和手机之间加密直传文件和文件夹。</strong>
</p>
<p align="center">
  <a href="https://github.com/FeelLiao/hermod-rs/releases/latest"><img src="https://img.shields.io/github/v/release/FeelLiao/hermod-rs?color=006c4c" alt="最新版本"></a>
  <a href="https://github.com/FeelLiao/hermod-rs/actions/workflows/ci.yml"><img src="https://github.com/FeelLiao/hermod-rs/actions/workflows/ci.yml/badge.svg?branch=master" alt="持续集成状态"></a>
  <a href="https://github.com/FeelLiao/hermod-rs/actions/workflows/android.yml"><img src="https://github.com/FeelLiao/hermod-rs/actions/workflows/android.yml/badge.svg?branch=master" alt="Android 构建状态"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/FeelLiao/hermod-rs" alt="MIT 许可证"></a>
</p>
<p align="center">
  <a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a>
</p>

Hermod 支持 Windows、Android 和 Linux 之间的点对点文件传输。无需注册账号或配置 VPN。Linux 命令行还可以发送文本、读取标准输入。

[第一次传文件](#第一次传文件) · [常见问题](#常见问题) · [Linux 命令行](#命令行快速开始) · [自建服务器](#运行-rust-信令服务器) · [从源码编译](#从源码编译)

## 下载

| 平台 | 系统和架构 | 下载入口 |
| --- | --- | --- |
| Windows | Windows 10 版本 2004（内部版本 19041）及以上，x64 或 ARM64 | [![从微软商店获取 HermodTransfer](https://get.microsoft.com/images/zh-cn%20dark.svg)](https://apps.microsoft.com/detail/9PMPWN3HMR3M?hl=zh-CN) |
| Android | Android 15 及以上，ARM64 | [下载已签名的 APK](https://github.com/FeelLiao/hermod-rs/releases/latest/download/hermod-arm64.apk) |
| Linux 命令行 | x64 或 ARM64 | [下载 x64](https://github.com/FeelLiao/hermod-rs/releases/latest/download/hermod-linux-x64-musl) · [下载 ARM64](https://github.com/FeelLiao/hermod-rs/releases/latest/download/hermod-linux-arm64-musl) |

在微软商店请认准 FeelLiao 发布的 [HermodTransfer](https://apps.microsoft.com/detail/9PMPWN3HMR3M?hl=zh-CN)。商店更新需要审核，可能晚于 [GitHub 发布](https://github.com/FeelLiao/hermod-rs/releases)。Windows 命令行可[从源码编译](#编译-cli-和服务器)。目前没有 macOS 发布包。

> **从 Flutter 版升级？** 卸载旧版前先导出收件箱中的重要文件。新版使用独立的设置和联系人，请重新核对服务器指纹并配对。Android 上两个版本可能同时存在。

## 第一次传文件

让两台设备接入**同一个 IPv4 局域网**，或确保双方的 **IPv6 地址互通**。两端还需能访问同一个信令服务器，并允许设备间的 UDP 通信。第一次可以先试试家里的 Wi-Fi。

1. 发送方打开「发送」，添加文件或文件夹，点击「生成传输码」。微软商店版请用「选择文件」或「选择文件夹」授权访问。未打包的 Windows 客户端也支持拖放。
2. 通过私密渠道把**完整传输码**发给对方。接收方打开「接收」，输入传输码，点击「开始接收」。
3. 连接建立后，传输卡片会显示实际使用的 IPv4 或 IPv6。等待校验完成。在「接收 → 收件箱」中，普通文件可直接「导出」。传输包可选「解包到文件夹」或「保存原包」。两种操作都会保留收件箱原件。

**查看传输状态**　点击速度可切换 MB/s 和 Mbps。发送文件夹时，「文件处理速度」按原始文件字节计算，「传输速度」按压缩后实际传输的包内容计算。代码压缩后体积可能很小，可以结合文件数和处理速度判断进度。接收端只显示收到的字节数，传输包完成前不估算百分比。

**网络与隐私**　IP 版本设置仅用于 P2P 传输。信令连接、指纹获取和设备配对自动选择 IP 版本。安卓发送和接收页面可展开本机网络，连接后可查看发送端和接收端地址。标有 ≈ 的地址由系统路由推测。录屏前可在设置里隐藏网络信息。安卓允许通知后可从通知栏查看传输和取消任务，系统省电限制仍可能中断后台任务。

**经常在同一对设备间传文件？** 双方在开始前打开「同时与对方配对」。下次先由发送方发起传输，再由接收方在「接收来源」里选择发送设备，就能免输码接收。配对后，对方也无法浏览你的文件。

![收发示例，左侧在 Windows 生成传输码，右侧在 Android 输入相同的传输码](docs/images/transfer-zh-CN.png)

## 常见问题

| 遇到的情况 | 建议操作 |
| --- | --- |
| 没有显示传输码 | 检查发送方能否连接信令服务器。服务器分配频道后才会显示传输码。 |
| 输入传输码后无法传输 | 检查访客 Wi-Fi 是否隔离设备，防火墙是否放行 UDP，双方 IP 版本设置是否兼容。请将两端更新到兼容版本。Hermod 不提供公网 IPv4 NAT 打洞或文件中转。 |
| 找不到已配对的设备 | 让对方先开始发送，确认双方都保留有效配对并使用同一服务器。若服务器不支持设备呼叫，可改用传输码。 |
| 下载目录里找不到文件 | 在「接收」页找到「收件箱」，导出已校验的文件。导出后收件箱仍会保留原件。 |
| 微软商店版反复询问导出位置 | 在设置中重新选择默认导出目录，让 Windows 保存访问授权。解包时，应用所在磁盘还需要容纳一份临时解包内容。 |
| Android 长时间停在准备文件 | 发送单个文件或遇到大小未知的文档时可能需要临时缓存。请检查剩余空间，传输期间保持应用在前台。 |
| Android 17 及以上在同一 Wi-Fi 下连不上 | 首次收发时请允许本地网络访问。此前拒绝过的用户可以在系统设置中打开 Hermod 的「附近的设备」权限。 |
| 发送时浏览网页很慢 | 上行带宽可能已被占满。可考虑路由器的 SQM/AQM 或外部流量整形。 |

WSL 默认的 NAT 网络通常缺少可用的 IPv6。若 Windows 11 本身已能访问 IPv6 且 WSL 支持镜像网络，可在 Windows 用户目录的 `.wslconfig` 中将 `[wsl2]` 下的 `networkingMode` 设为 `mirrored`。保存 WSL 中的工作后，在 Windows 运行 `wsl --shutdown`。

## 隐私与安全

- 任何掌握完整传输码的人都可以尝试连接。请只将传输码发给预期接收方。[反馈问题](https://github.com/FeelLiao/hermod-rs/issues)前，先隐去传输码、文件路径和设备地址。
- 默认第三方信令服务器（`wss://oracle.stariverfeel.eu.org:4376`）协助两端建立连接，可以看到连接元数据。客户端已内置其 SPKI 指纹。你也可以[自建信令服务器](#运行-rust-信令服务器)。
- 双方在加密协商中交换文件名、类型和大小。文件内容经 QUIC 和 TLS 1.3 在设备之间直传，并用 SHA-256 校验完整性。当前传输协议 v3 已替代旧版的 HTTP 和 WireGuard 传输。

有关本地存储、连接信息和诊断日志的处理方式，请参阅[隐私政策](PRIVACY.md#简体中文)。

## 命令行快速开始

在两台 Linux 设备上分别进入下载目录。以下以 x64 的 musl 静态可执行文件为例，ARM64 设备请将文件名换成 `hermod-linux-arm64-musl`。

```bash
chmod +x hermod-linux-x64-musl
./hermod-linux-x64-musl --version
```

发送端选择一个已有文件，运行后保持命令开启。

```bash
./hermod-linux-x64-musl tx ./archive.zip
```

接收端把 `CODE` 替换为发送端显示的完整传输码。

```bash
./hermod-linux-x64-musl rx CODE -d ./received
```

后续示例假设已将程序命名为 `hermod` 并加入 PATH。命令行和图形界面的设置、设备身份与联系人彼此独立。

```bash
hermod tx 'Hello from Hermod'
printf 'Read from stdin\n' | hermod tx -
hermod -4 tx ./archive.zip --mtu 1280 --congestion bbr
hermod rx CODE --streams 4 --output ./received
hermod --help
hermod tx --help
```

[设备配对](#cli-设备配对与备注) · [配置文件](#配置与私密文件) · [传输参数](#cli-传输参数)

## 多文件和文件夹

**收发双方都需升级到支持传输包的版本。** 单个文件按原协议预告大小。选择多个文件或任意文件夹时，Hermod 会在一条 QUIC 流上边打包、边压缩、边发送，省去预先统计总大小和生成整包的等待时间。请确认目录中包含的隐藏文件也可以发送。

```bash
# 发送方任选一条
hermod tx ./photos
hermod tx ./report.pdf ./notes.txt ./photos --zstd-level -3

# 接收方先保存原包，稍后按实际文件名离线导出
hermod rx CODE -d ./received
hermod export ./received/photos.tar.zst -d ./downloads
```

默认 Zstd 等级为 **1**，优先速度。CLI 可选 `-5` 到 `-1`、`1` 到 `9`，图形界面提供六档。传输包始终使用一条流，进度显示实际传输字节数。接收和导出分开执行，导出会还原空目录，遇到同名目录自动编号。用 `--files` 强制按路径处理，用 `--text` 明确发送字面文本。

## CLI 设备配对与备注

双方须选择同一个可信信令服务器；按 ID 呼叫需要更新后的 Rust server，
不能仅凭客户端版本就认定默认公共服务器已经升级。

首次建立长期信任时，**双方都必须显式启用配对**：

```text
# 发送端
hermod tx ./hello.txt --pair
# 接收端：使用发送端显示的完整传输码
hermod rx CODE --pair
```

普通 `tx` / `rx CODE` 不自动保存联系人。配对确认与文件传输结果独立：配对确认后，
即使 QUIC 或文件传输失败，配对仍可保留。重复已有匹配配对不轮换密钥，也不覆盖本机备注。

```text
hermod device id
hermod device list
hermod device rename DEVICE_ID "我的笔记本"
hermod device remove DEVICE_ID
```

设备 ID 是公钥派生的 32 位小写十六进制字符串。`rename` 只修改本机备注，不改变 ID，
也不修改对端名称。允许同名备注，但 `--from` 必须精确且唯一匹配；重名时使用完整 ID。
符合规范的完整 ID 优先按 ID 解析，找不到时不会再按备注查找。

后续传输：

```text
# 发送端仍需主动选定本次发送内容
hermod tx ./archive.zip
# 接收端按 ID 或本机备注选择
hermod rx --from DEVICE_ID -d ./received
hermod rx --from "我的笔记本" -d ./received
```

`rx CODE` 与 `rx --from DEVICE` 互斥，`--from` 不能与 `--pair` 同时使用。
没有客户端后台常驻、远程文件浏览或任意文件拉取；同一本机身份只能发布一个发送任务，
第二个 `tx` 会立即报忙。发送时传输码和独立设备控制连接并行等待，认证成功的候选才能获胜。
未知或认证失败的 ID 呼叫不会作废传输码。服务器不支持设备控制或控制连接断开时，码入口可以继续；
需要查看该诊断时使用 `--verbose warning`。ID 认证失败不自动降级为码认证；显式配对要求双方支持并同意。

## 配置与私密文件

| 平台 | CLI 配置根目录 |
| --- | --- |
| Windows | `%APPDATA%\Hermod` |
| Linux，设置了绝对路径的 XDG_CONFIG_HOME | `$XDG_CONFIG_HOME/hermod` |
| Linux，其他情况 | `~/.config/hermod` |

无法取得对应配置位置时，当前实现回退到临时目录；这不是适合长期部署的位置。
配置目录与可执行文件位置、当前工作目录无关。

```text
配置根目录/
├── config.yaml             # 当前服务器与其 SPKI 信任
├── device-state/
│   ├── device.json         # 长期身份，包含私钥
│   ├── contacts.json       # 配对秘密、备注、pending/active 状态
│   └── *.lock              # 身份、联系人事务和发送租约
└── server/                 # serve 创建
    ├── server-cert.pem     # 公开 TLS 证书
    ├── server-key.der      # 私钥，PKCS#8 DER
    └── server-cert.json    # 证书到期元数据
```

没有 `config.yaml` 时使用内建默认值，成功执行 `trust` 后保存。
字段包括 `trust_version`、`server_url`、`trusted_servers`（目前仅保留选中的一个服务器）
及保留的 `tls_configuration` 字段。旧 PEM 字段可能保留，新 Rust server 的证书和私钥
实际位于 `server/`，不使用这些 YAML 字段。传输调优和接收目录不持久化。
同一配置目录的设备 ID 和联系人不随服务器切换而改变，但双方必须连接同一服务器；
稳定 ID 也意味着不同服务器可能关联同一设备的活动。

身份、联系人和服务端私钥都是敏感数据，不要提交到 Git 或分享。
Linux 设备存储验证所有者和 0700/0600 权限；Windows 设备存储通过系统 PowerShell
设置并验证仅当前用户和 SYSTEM 可访问的私密权限，尚未实现 DPAPI/Keychain 加密。
父目录须可信，不承诺防御同用户恶意进程。身份损坏或权限不安全时明确失败，不静默重建身份。

匹配的待确认配对可由双方再次显式 `--pair` 核对恢复；一端已 active 而另一端没有记录，
或两端记录冲突时，需要双方删除旧联系人后重新配对。删除只撤销本机信任，
不会远程删除对端记录，也不会自动恢复信任。

## 运行 Rust 信令服务器

```text
hermod serve -p 4376 --verbose info
# 按需要限制监听地址族
hermod -4 serve -p 4376 --verbose info
hermod -6 serve -p 4376 --verbose info
```

放行 TCP 4376（TLS/WSS）和 UDP 4376（地址反射），客户端之间还须允许对端 UDP 通信。
默认双栈监听，端口优先级为显式 `--port` > `HERMOD_PORT` > 4376。
`--port 0` 用于本地测试时动态分配端口；长期部署应使用固定端口并持久保存 `server/`。
删除服务端私钥会改变 SPKI 指纹，客户端必须重新建立信任。
服务在启动时检查证书续期，正常续期复用现有密钥。

### 切换信任的服务器

通过独立的可信渠道核对服务启动时显示的指纹。确认一致后，在每个客户端用实际地址和指纹替换命令中的示例值。

```text
hermod trust your-server.example.com:4376 --fingerprint HEX
```

每份配置仅信任一个服务器。验证成功后，客户端会切换到新服务器并替换旧的信任记录。验证失败时保留原配置。`tx` 和 `rx` 使用已选择的服务器。

注册证明只证明连接持有对应私钥，设备间的联系人信任仍由两端验证。
设备路由状态只放内存，但服务器能观察 ID、呼叫关系和源地址。
它不提供文件中转，也不能解决所有 NAT/防火墙可达性问题。本机集成测试不等于公网长期运行或负载认证；
正式部署应配置进程守护，并安全备份私钥，不泄露到日志或仓库。

## CLI 传输参数

唯一数据面是 QUIC，接收端自动跟随，目前没有载荷限速器。
双方保持程序打开，直到摘要验证完成。调优仅用于本次调用：显式值覆盖内建默认，未输入项使用默认；
不持久化，不从 YAML 读取。服务器信任配置仍独立持久化。

| 参数 | 默认 / 作用 |
| --- | --- |
| `-4/--ipv4`、`-6/--ipv6` | 互斥；严格约束 tx/rx/trust/serve 的网络访问（含设备控制），不跨族回退 |
| `-m/--mtu auto\|数值` | auto；QUIC UDP 载荷上限 1200–1452 字节；auto 从 1200 探测到 1452 |
| `-c/--congestion auto\|bbr\|cubic\|newreno` | bbr；auto 同样选择 BBR |
| `-P/--profile auto\|lan\|wan` | auto；不保留 compatible 别名 |
| `--streams auto\|1..8` | auto；rx 决定实际并发，仍受源能力与文件大小限制 |
| `--chunk 大小` | 1MiB；256KiB–4MiB |
| `--window 大小` | 单流 64MiB；8MiB–256MiB；连接接收/发送预算 = window × 8 |
| `--udp-buffer 大小` | 16MiB；1MiB–64MiB，请求的 socket 缓冲 |
| `--slice-size 大小` | 4MiB；4MiB–64MiB，切片目标大小 |
| `--prefetch 数量` | 16；4–64 个预读块 |
| `--keepalive 秒` | 10；0–60，0 关闭 keepalive |
| `--idle-timeout 秒` | 30；10–300，且必须严格大于 keepalive |
| rx `-d/--output 目录` | `.`；接收目录 |
| serve `-p/--port 端口` | 纯数字 0–65535；CLI > HERMOD_PORT > 4376 |
| `--verbose 级别`、`-q/--quiet` | 全局日志级别（默认 none）和减少状态提示 |

枚举值大小写不敏感。大小仅接受整数字节或整数 KiB/MiB，例如 `1048576`、`1024KiB`、`1MiB`；
不接受小数、MB 或内嵌空格。非法值在联网前报错。全部数据面参数（mtu、congestion、profile 和八项调优）
在 serve/trust/device 中显式传入即错误，即使传的是默认值。

接收端拥有开流计划，tx 调优不能强迫 rx 并发。auto 按对端地址分类，有有效 RTT 时还需 ≤25ms 才选择 LAN 多流。
keepalive/idle-timeout 用于 QUIC，idle-timeout 也用于 CLI 载荷无进展看门狗，不改变独立的握手预算。
较大窗口、chunk 与预读队列会消耗更多资源，不保证吞吐提升。默认连接窗口预算为 512MiB，
最大设置为 2GiB，但不表示启动时立即分配这么多内存。单个 chunk × prefetch 队列预算约为
1–256MiB，此外还有其他缓冲。应在实际链路上测量吞吐、延迟和内存，目前没有前后提速对照结论。

## 从 0.3.x 迁移

| 已删除参数 / 功能 | 替代方法 |
| --- | --- |
| `--wg-mtu`、`--transport`、`--limit-mbps` | 已移除；仅 QUIC，没有载荷限速器 |
| `--quic-mtu N` | `--mtu N`，探测硬上限 |
| `--quic-cc 算法` | `--congestion 算法` |
| tx/rx `--server`、tx `--words` | 用 trust 选择服务器；CLI 固定三词码 |
| rx `--destination 目录` | `-d/--output 目录` |
| `--profile compatible` | 按需求使用 wan；旧值与别名均删除 |
| serve `-l/--listen`、HERMOD_LISTEN | `serve -p/--port`、HERMOD_PORT；CLI > 环境变量 > 4376 |

`serve` 现为实际的信令/NAT 辅助服务，默认双栈监听，可用全局 -4/-6 限制地址族；它不提供文件中转。

## 从源码编译

通过 [rustup](https://rustup.rs/) 安装 Rust stable，版本至少为 1.99。命令行客户端和信令服务器使用同一个可执行程序。Tauri 2 和 Vue 3 图形界面与 CLI 共用 Rust 核心。

| 编译目标 | 其他依赖 |
| --- | --- |
| Linux 命令行 | C/C++ 构建工具，包括 `cc` 和 CMake。静态 musl 构建还需要 `musl-tools`。 |
| Windows | 带 MSVC 和 Windows SDK 的 Visual Studio Build Tools。桌面应用还需要 [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。 |
| 两个平台的图形界面 | Node.js 24 与 pnpm 12，和发布工作流保持一致 |
| Android APK | JDK 17、Android SDK 和 NDK、Rust 编译目标 `aarch64-linux-android` |

```sh
git clone https://github.com/FeelLiao/hermod-rs.git
cd hermod-rs
```

### 编译 CLI 和服务器

在仓库根目录构建，然后按系统检查生成的可执行文件。

```sh
cargo build -p hermod-cli --release --locked
# Linux
./target/release/hermod --version
```

```powershell
# Windows
.\target\release\hermod.exe --version
```

### 编译 Windows GUI

```powershell
cd gui
pnpm install --frozen-lockfile
pnpm tauri build --no-bundle
```

生成的程序位于 `gui/src-tauri/target/release/hermod-gui.exe`。使用 `pnpm tauri dev` 开启热更新。`pnpm build:windows` 只构建前端。

Windows 设置包括主题、日志等级、导出目录、QUIC 参数和底栏隐私。网络参数从下次传输开始生效。底栏里的 Windows 设备 ID 是 WinRT 标识。使用 `rx --from` 时，请从 `hermod device list` 查找配对 ID。

### Android GUI

Android 采用 Material 3 Expressive 和系统动态配色，手机使用底部导航，宽屏切换为侧边导航。在 `gui/` 中运行前端检查。

```sh
pnpm install --frozen-lockfile
pnpm typecheck
pnpm test
pnpm build:android
```

要在本地生成 ARM64 APK，先按 [Android 工作流](.github/workflows/android.yml) 配置 SDK 和 NDK，然后在 `gui/` 下执行以下命令。Tauri 构建时会自动将 Hermod 启动图标复制到原生工程。本地生成的发布包需要签名后才能安装。

```sh
rustup target add aarch64-linux-android
pnpm tauri android init --ci --skip-targets-install
pnpm tauri android build --ci --target aarch64 --apk
```

## 发布流程

普通分支推送、PR 和手动构建都不发布。推送 `v*` 标签会运行 [Build and release](.github/workflows/build-release.yml)。检查、Windows 双架构打包和 Linux Release 成功后，工作流才会自动将 Windows 包提交微软商店审核。Android APK 通过签名校验后随 Linux CLI 一起发布。

[Windows 商店打包与发布](gui/STORE.md) · [core 架构说明](core/README.md) · [更新日志](CHANGELOG.md) · [隐私政策 / Privacy policy](PRIVACY.md) · [许可证](LICENSE)

项目灵感来自 [Magic Wormhole](https://github.com/magic-wormhole/magic-wormhole)。协议采用 CPace、
经过认证的端点交换和传输加密；与旧 Go 实现共享原有信令及传输码格式，
不代表 Go 支持新增设备控制协议或当前载荷版本。

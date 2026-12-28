# Hermod

[English](README.md) · [简体中文](README.zh-CN.md)

**选一个文件，分享传输码，直接传到另一台设备。**
Hermod 是使用 Rust 编写的加密 P2P **IPv4 局域网 / IPv6** 文件传输工具。文件在设备之间直传，
信令服务器只帮助双方建立连接，不中转文件。

- **Windows 和 Android**：选择文件发送，用传输码或已配对设备接收，再从收件箱导出。
- **Linux 命令行**：musl 静态可执行文件，适合终端和脚本；同一 CLI 也可在 Windows 从源码构建。
- 唯一数据面协议为 **QUIC**（TLS 1.3，默认 BBR）；接收端自动跟随。
- 支持文件、文本、取消、进度、服务器指纹信任与 SHA-256 校验。
- 传输在用户态完成，不需要配置 VPN、创建 TUN 网卡或使用管理员权限。

## 下载哪个文件？

按当前设备的系统和架构选择。微软商店需要单独审核，上架时间可能晚于 GitHub Release。

| 设备 | 下载文件 |
| --- | --- |
| Windows x64 / ARM64 | [微软商店 HermodTransfer](https://apps.microsoft.com/detail/9PMPWN3HMR3M)，发布者 FeelLiao |
| Android 15 及以上，ARM64 | [下载已签名的 APK](https://github.com/FeelLiao/hermod-rs/releases/latest/download/hermod-arm64.apk) |
| Linux 命令行 x64 / ARM64 | [GitHub Releases](https://github.com/FeelLiao/hermod-rs/releases/latest) 中的 `hermod-linux-x64-musl` / `hermod-linux-arm64-musl` |

不再构建 macOS 或 Windows CLI 发布包。Release 上传签名 Android APK 和两个 Linux CLI 程序，不上传证书、安装脚本、ZIP、deb、checksum、私钥、日志或调试符号。
GitHub 自动提供的源码下载链接属于平台功能。

## 连接前先确认网络

**双方处于同一 IPv4 局域网，或具有可达的 IPv6，并允许对端 UDP 通信。**
QUIC 支持私有 / 链路本地 IPv4 地址及纯 IPv4 网络。配对仍需连接所选信令服务器；
本版不提供离线发现、互联网 IPv4 NAT 打洞或文件中转。
有 IPv6 地址不代表路由器、防火墙一定放行。默认信令地址是
`wss://oracle.stariverfeel.eu.org:4376`，已内置其 SPKI 指纹。传输码只在服务器成功分配频道后显示。

WSL NAT 通常没有可用 IPv6。支持镜像网络的 Windows 11 / WSL 可在 Windows 用户目录的
`.wslconfig` 中设置 `networkingMode=mirrored`，然后从 Windows 执行 `wsl --shutdown`。
前提是 Windows 所在网络已经支持 IPv6；随意添加一个 IPv6 地址不能获得公网路由。

发送前的加密协商会预告文件名、类型和大小。当前 payload v3 直接使用 QUIC 流并校验 SHA-256，
不再支持 HTTP 或 WireGuard 载荷。请双方使用升级后的客户端；协议版本不兼容时明确报错。

## 第一次传文件

1. 在「发送」页选择文件并开始发送，通过可信渠道把传输码告知对方。
2. 对方在「接收」页输入传输码。若希望下次免输码，双方都要在开始前开启配对。
3. 接收完成后从收件箱导出文件。下次先由发送方开始发送，接收方即可直接选择已配对的发送设备。

**从 Flutter 版升级**：请先导出收件箱中的重要文件。新版不会自动导入旧设置或联系人，请重新核对服务器指纹，必要时重新配对。GUI 与 CLI 的配置和设备身份彼此独立。

**Linux**：下载与 CPU 架构匹配的 musl CLI 可执行文件，然后按下方说明赋予执行权限和使用。源码构建需要 Rust 1.99 或更新版本以及本地 C/C++ 构建工具。

## 从源码编译

### 前置条件

- **Rust**：通过 [rustup](https://rustup.rs/) 安装。仓库在 `rust-toolchain.toml` 中固定使用 stable 工具链，要求 Rust 1.99 或更新版本。
- **Windows**：安装带 MSVC 和 Windows SDK 的 Visual Studio Build Tools。桌面 GUI 还需要 [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。GUI 的 CI 使用 Node.js 24 和 pnpm 12。
- **Linux**：编译 CLI 需要本地 C/C++ 构建工具（`cc`、`cmake`；构建静态 musl 可执行文件还需 `musl-tools`）。

先克隆仓库：

```sh
git clone https://github.com/FeelLiao/hermod-rs.git
cd hermod-rs
```

### 编译 CLI 和服务器

在仓库根目录执行：

```text
cargo build -p hermod-cli --release --locked
```

Windows 生成 `target/release/hermod.exe`，Linux 生成 `target/release/hermod`。
客户端和 `serve` 使用同一个可执行程序。验证当前运行的版本：

```powershell
# Windows
.\target\release\hermod.exe --version
```

```bash
# Linux
./target/release/hermod --version
```

当前源码版本输出 `hermod 0.5.3`。虽然不发布 Windows CLI 安装包，但可以在 Windows
本地从源码编译使用。Linux 还需要 `cc` 等本地链接器，仅安装 Rust 不够。

### 编译 Windows GUI

Tauri 2 + Vue 3 客户端与 CLI 共用 Rust 核心。Windows 可选择浅色、深色或跟随系统，设置日志等级、导出目录和 QUIC 参数。网络参数从下次传输生效。底栏显示本机网卡 IPv4、可用的公网 IPv6 和 Windows 设备 ID，可在设置中隐藏。WinRT 设备 ID **不能**用于 CLI 的 `rx --from` 配对接收。

在仓库根目录执行以下命令生成独立 EXE：

```powershell
cd gui
pnpm install --frozen-lockfile
pnpm tauri build --no-bundle   # 生成 src-tauri/target/release/hermod-gui.exe
```

开发调试时在 `gui/` 下运行 `pnpm tauri dev`。`pnpm build:windows` 只构建前端；
完整桌面可执行文件由 `pnpm tauri` 命令生成。

### Android GUI

Android 使用 Material 3 Expressive 界面和系统动态配色，手机采用底部导航，宽屏切换为侧边导航。系统文件选择器选中的文件会先复制到应用缓存，请预留空间并在传输期间保持应用在前台。清除应用数据前请先导出重要收件。

在 `gui/` 中执行 `pnpm typecheck`、`pnpm test` 和 `pnpm build:android` 检查前端。ARM64 APK 由独立的 [Android 工作流](.github/workflows/android.yml) 构建。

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

读取启动时显示的指纹，并让每个客户端通过可信渠道核对后执行：

```text
hermod trust your-server.example.com:4376 --fingerprint HEX
```

注册证明只证明连接持有对应私钥，设备间的联系人信任仍由两端验证。
设备路由状态只放内存，但服务器能观察 ID、呼叫关系和源地址。
它不提供文件中转，也不能解决所有 NAT/防火墙可达性问题。本机集成测试不等于公网长期运行或负载认证；
正式部署应配置进程守护，并安全备份私钥，不泄露到日志或仓库。

## 命令行快速开始

```bash
chmod +x hermod-linux-x64-musl
./hermod-linux-x64-musl tx ./archive.zip
# 在另一端把 CODE 替换为完整传输码
./hermod-linux-x64-musl rx CODE -d ./received
```

也可将程序安装为 `hermod`：

```bash
hermod tx 'Hello from Hermod'
printf 'Read from stdin\n' | hermod tx -
hermod -4 tx ./archive.zip --mtu 1280 --congestion bbr
hermod rx CODE --streams 4 --output ./received
hermod serve -p 4376
hermod --help
hermod tx --help
```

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

**自建服务器信任**：从可信渠道取得服务器 SPKI SHA-256 指纹后，运行
`hermod trust SERVER --fingerprint HEX`。仅从网络获取指纹本身不能证明服务器身份。
每个客户端配置只保留**一个信任的服务器**。验证成功后同时替换旧信任并切换服务器，失败则保留原配置。
tx/rx 使用该服务器，不再支持本次传输的 `--server` 覆盖。CLI 配置位于 `$XDG_CONFIG_HOME/hermod/config.yaml`，默认是
`~/.config/hermod/config.yaml`。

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

## 常见问题

- **传输码连不上**：检查双方 IPv4 局域网 / IPv6 路由、信令服务器、UDP 防火墙、完整传输码、客户端版本及 -4/-6 限制。
- **设备 ID 连不上**：确认双方选择同一个已升级 Rust server、发送端正在运行 `tx`、双方保留匹配的 active 配对。设备 ID 不是密码。
- **发送时网页很卡**：上行跑满会挤占其他请求；当前没有载荷限速器，可考虑路由器 SQM/AQM 或外部流量整形。



## 发布流程

普通分支推送、PR 和手动构建都不发布。推送 `v*` 标签会运行 [Build and release](.github/workflows/build-release.yml)。检查、Windows 双架构打包和 Linux Release 成功后，工作流才会自动将 Windows 包提交微软商店审核。Android APK 通过签名校验后随 Linux CLI 一起发布。

[Windows 商店打包与发布](gui/STORE.md) · [core 架构说明](core/README.md) · [更新日志](CHANGELOG.md) · [隐私政策 / Privacy policy](PRIVACY.md) · [许可证](LICENSE)

项目灵感来自 [Magic Wormhole](https://github.com/magic-wormhole/magic-wormhole)。协议采用 CPace、
经过认证的端点交换和传输加密；与旧 Go 实现共享原有信令及传输码格式，
不代表 Go 支持新增设备控制协议或当前载荷版本。

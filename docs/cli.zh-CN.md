[← Hermod](../README.zh-CN.md) · [English](cli.md)

# 命令行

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

后续示例假设已将程序命名为 `hermod` 并加入 PATH。即使显示相同的设备 ID，命令行和图形界面的设置、私钥与联系人也分别保存。

```bash
hermod tx 'Hello from Hermod'
printf 'Read from stdin\n' | hermod tx -
hermod -4 tx ./archive.zip --mtu 1280 --congestion bbr
hermod rx CODE --streams 4 --output ./received
hermod --help
hermod tx --help
```

[设备配对](#cli-设备配对与备注) · [配置文件](#配置与私密文件) · [传输参数](network.zh-CN.md)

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

Windows CLI 会读取所选符号链接和目录联接的目标，按链接名写入普通文件或目录。打包时跳过循环链接、失效链接和超出所选范围的链接，并显示跳过数量。需要包含外部目标时，请把目标一起加入发送列表。

## CLI 设备配对与备注

双方请选择同一个可信信令服务。定向收发需要两端客户端和信令服务器都支持新版设备协议。

### 首次用传输码配对

双方都加上 `--pair`，私下分享完整传输码。

```bash
# 发送端
hermod tx ./hello.txt --pair
# 接收端
hermod rx CODE --pair -d ./received
```

普通传输码收发不会保存联系人。配对和传输会分别确认，即使后续文件传输失败，已确认的配对仍可保留。

### 选择对方设备

```bash
hermod device id
hermod device list
hermod device rename DEVICE_ID "我的笔记本"
```

可以使用已配对设备的完整 ID（32 位小写十六进制）或精确且唯一的本机备注。备注仅保存在设置它的设备上。符合 ID 格式的备注会按 ID 解析。

### 双方都可以先开始

接收端指定发送设备，发送端指定接收设备和文件。任一端都可以先执行命令，请将示例备注替换为各自保存的名称。

```bash
# 接收端
hermod rx --from "我的笔记本" --wait-timeout 10m -d ./received
# 发送端
hermod tx --to "我的手机" --wait-timeout 10m ./archive.zip
```

每条命令只等待一次传输。省略 `--wait-timeout` 可以持续等待，也可设置 `90s`、`10m`、`2h` 等时长。按 Ctrl+C 取消。等待上限只适用于建立会话阶段，不限制文件传输时长。

普通 `tx` 只生成传输码，不会匹配 `rx --from`。定向收发时两端分别使用 `--to` 和 `--from`，不能同时使用传输码或 `--pair`。接收端无法浏览或拉取其他文件。

### 重新配对

Hermod 会根据可用的系统标识生成设备 ID。仅凭相同 ID 无法验证设备身份。如果联系人标记为 `Legacy` 或签名密钥已更换，请核实对端设备，**双方**用 `hermod device remove DEVICE_ID` 移除已有的旧记录，再用传输码重新配对。读不到系统标识时，仍可用普通传输码收发，不加 `--pair`。

### 选择信令服务

0.6.0 客户端默认连接 `wss://oracle.feelt.dpdns.org:443`。如需更换，请将 `hermod trust wss://example.org:443` 中的地址替换为自己的信令服务器地址。省略端口时默认使用 443。Hermod 会先校验 HTTPS 证书并检查信令和设备控制连接，成功后才会保存。自签名服务器可加 `--fingerprint SHA256_HEX`，请先通过其他可信渠道核实 TLS 公钥指纹。详见[自建服务器](server.zh-CN.md)。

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
├── config.yaml             # 当前服务器、HTTPS 信任或 TLS 公钥指纹
├── device-state/
│   ├── device.json         # 长期身份，包含私钥
│   ├── contacts.json       # 配对秘密、备注、pending/active 状态
│   └── *.lock              # 身份、联系人事务和发送租约
└── server/                 # serve 创建
    ├── service-key.der     # 默认服务签名私钥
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

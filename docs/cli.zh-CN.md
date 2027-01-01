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

后续示例假设已将程序命名为 `hermod` 并加入 PATH。命令行和图形界面的设置、设备身份与联系人彼此独立。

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

[← Hermod](../README.zh-CN.md) · [English](server.md)

# 自建 WSS 信令服务

Hermod 0.6 使用第 2 版信令协议。两台设备需要使用同一台兼容的服务器。客户端默认连接 `wss://oracle.feelt.dpdns.org:443`。自建服务可以直接对外提供 TLS，也可以通过 Cloudflare 代理。

| 网络路径 | 端口 | 用途 |
| --- | --- | --- |
| 客户端 → 公网入口 | TCP 443，地址中可指定其他端口 | WSS `/ws` 处理传输码会合，`/device` 处理设备控制和等待 |
| Cloudflare → 源站 | TCP 443，或通过 Origin Rule 转到 TCP 4376 | 保持 TLS 和 WebSocket 升级 |
| 发送方 ↔ 接收方 | 设备间直接使用 UDP | QUIC 传输文件，受两端防火墙与 NAT 限制 |

信令服务无需开放 UDP，也没有公开的 `/cert` 接口。客户端在两条 WSS 路径上直接请求带签名的服务信息。信令服务和终止 TLS 的代理能看到外层信令、来源 IP 和设备关联信息。文件内容由设备直接传输。频道和设备路由只保存在内存，建议两条路径都指向同一个进程。

## 先在本机验证

在测试配置下打开两个终端。第一个终端启动服务，记录日志中的两个指纹。服务默认监听所有可用接口，测试时用防火墙限制外部访问。

```text
hermod serve --port 4376
```

在另一个终端用实际的 64 位十六进制指纹替换占位符。`TLS_HEX` 对应 `Server public key fingerprint`，`SERVICE_HEX` 对应 `Service signing key fingerprint`。在其他机器上使用前，请通过独立可信渠道核对。

```text
hermod trust 127.0.0.1:4376 --fingerprint TLS_HEX --service-fingerprint SERVICE_HEX
```

成功时会显示服务器版本、协议 2 和耗时。连接检查会验证两条路径的签名及服务公钥一致性，无需注册设备或分配频道。`trust` 成功后会替换当前 CLI 配置中的服务器，失败时保留原配置。只想在源码目录做本机验证时，可运行 `cargo test -p hermod-core --test server_e2e`，测试使用临时目录。

## 域名、证书与服务身份

使用独立的服务账户运行以下示例。将文件路径换成真实值。源站证书链须以站点证书开头，证书和匹配的 TLS 私钥均采用 PEM。更换证书后重启进程。

```text
hermod serve --port 443 --tls-cert /etc/hermod/fullchain.pem --tls-key /etc/hermod/tls-key.pem
```

- **默认端口**。客户端只输入域名时使用 443。服务端依次采用 `--port`、`HERMOD_PORT`、4376。`--port 0` 让系统分配测试端口。服务默认双栈监听，可用 `hermod -4 serve` 或 `hermod -6 serve` 限制监听地址族。客户端的 P2P 地址族偏好不限制 WSS 连接。
- **HTTPS 信任**。公开可信的域名证书可直接运行 `hermod trust signal.example.com`。GUI 填写同一域名并留空 TLS 指纹。CLI 私有 CA 使用 `--ca-cert root.pem`，仅对当前服务器信任该 PEM 中的根，仍检查域名和有效期。自签名的独立服务可显式使用 `--fingerprint TLS_HEX`，不能与 `--ca-cert` 同用。
- **服务身份**。首次启动在配置目录下生成 `server/service-key.der`。通过 `--service-key FILE` 可指定已有的 P-256 PKCS#8 DER 私钥。`--service-name` 可设置服务名称。CLI 可加 `--service-fingerprint SERVICE_HEX` 独立核验服务身份。两种指纹均为相应公钥 SPKI 的 SHA-256。服务密钥独立于 TLS 证书的续期周期。
- **备份**。持久保存整个 `server/` 目录和外部密钥，仅允许运行账户读取私钥。Windows 默认配置目录为 `%APPDATA%\Hermod`，Linux 为 `$XDG_CONFIG_HOME/hermod` 或 `~/.config/hermod`。未提供 TLS 文件时会生成自签证书和 `server/server-key.der`，正常续期复用该 TLS 密钥。

## Cloudflare 回源

1. 开启域名的 DNS 代理和 [WebSockets](https://developers.cloudflare.com/network/websockets/)。确认边缘证书的 SAN 确实覆盖该域名，特别是多级子域名。使用 [Full (strict)](https://developers.cloudflare.com/ssl/origin-configuration/ssl-modes/full-strict/)，为源站安装匹配域名的公信证书或 Cloudflare Origin CA 证书。
2. 外部使用 443。若源站监听 4376，设置 [Origin Rule](https://developers.cloudflare.com/rules/origin-rules/) 覆盖目标端口。保留公开域名的 Host 和正确的回源 SNI，原样转发 `/ws` 和 `/device` 的 Upgrade。两条路径均需允许原生客户端通过，避免重定向、网页登录和交互式验证码。
3. 将源站防火墙限定到 [Cloudflare 当前的 IPv4 和 IPv6 网段](https://www.cloudflare.com/ips/)。每个实际连接源站的受信网段都加一次 `--trusted-proxy CIDR`，与防火墙规则同步更新。只有来自受信代理的连接才读取 `CF-Connecting-IP`，缺失或无效会被拒绝。其他连接使用 TCP 对端地址限流。若中间还有代理，只信任会验证上游并重写该请求头的最后一跳。
4. 在独立测试域名上运行 `hermod trust signal.example.com --service-fingerprint SERVICE_HEX`。不要固定 Cloudflare 边缘证书的 TLS 指纹。分别从 IPv4、IPv6 网络验证传输码、设备等待与文件校验。WSS 检查成功后，仍需实测两台设备能否直接通过 UDP 互通。

## 从 0.5 升级

先备份服务端密钥和客户端状态，在独立入口验证 0.6 服务，再切换两端客户端并重新配对。旧客户端与新信令协议无法互通。旧内置地址 `oracle.stariverfeel.eu.org:4376` 和 `oracle.feelt.dpdns.org:4376` 仅在保留原内置指纹时自动迁移到新入口。自建地址和自定义指纹保留，修改端口或密钥时需重新验证。

**官方入口维护者**需要同时通过公开 HTTPS 校验和内置服务指纹校验。先确认旧 `server/server-key.der` 的公钥指纹与下值一致，再通过 `--service-key` 指向该私钥的受保护副本。为源站另配 TLS 证书和新私钥。若原私钥不可用，需先发布信任新服务身份的客户端。

```text
83af7f871a84195df2c37df14824df1ec5ce4cb1a9fa1cb3c5d6b1ccff98bff1
```

需要绕过代理回退到直连时，先确认源站使用客户端可验证的域名证书，且保持协议与服务身份一致。普通客户端默认不信任 Cloudflare Origin CA。退回旧协议时应成套恢复旧服务和客户端状态，另行保留升级后收到的文件。

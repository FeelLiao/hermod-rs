[← Hermod](../README.zh-CN.md) · [English](network.md)

# 网络与性能

## 连接卡在哪一步？

| 阶段 | 排查方法 |
| --- | --- |
| 连接信令服务器 | 打开「设置 → 服务器信任 → 检查连接」。客户端默认连接 `wss://oracle.feelt.dpdns.org:443`。反向代理需允许 `/ws` 和 `/device` 两条路径进行 WebSocket 升级。自检失败时请检查 DNS、证书有效期、本机时间和代理转发规则。 |
| 等待对方 | 在同一信令服务中互相选中对方。发送端用 `tx --to 设备`，接收端用 `rx --from 设备`。普通 `tx` 会生成传输码，无法匹配等待中的接收端。双方都可以先开始。等待期间临时掉线会自动重试，按 Ctrl+C 或点击「取消」可结束任务。 |
| 验证对方身份 | 传输码收发请核对完整传输码。密钥变化或遇到旧版联系人，请核实设备并[重新配对](migration.zh-CN.md)。 |
| 建立直连 | 检查访客 Wi-Fi 隔离、Android 17 及以上的本地网络权限、主机防火墙和 UDP 是否互通。建议 P2P 地址族设为「自动」，排查单一网络时再指定 IPv4 或 IPv6。信令自检通过只表明 WSS 可用。 |
| 传输中断 | 保持双方设备唤醒，从头重试。若提示未收到回执，先检查接收方收件箱，避免重复发送。 |

信令服务器只需 TCP 承载 WSS，设备间直接使用 UDP 进行 QUIC 传输。信令连接和 P2P 传输可以使用不同的 IP 版本。两端需要可互通的路径，如同一个 IPv4 局域网或互通的 IPv6 网络。Hermod 不提供文件中转或公网 IPv4 NAT 打洞服务。

### UDP 直连尝试

双方加密交换端点后，发送端立即发起 QUIC 连接。接收端从已告知对方的同一端口发送短 UDP 探测包。在握手尚未完成时，前四秒内会安排多次探测，减少防火墙尚未放行回包时首包丢失的影响。网络完全阻断 UDP 时，这种方法无效。

如需试验一个额外的 UDP 端口，请在**两端 CLI 命令**都显式加入 `--experimental-backup-port`。该选项默认关闭，只尝试双方已预留并通告的端口。建议在同一网络重复对照测试，再判断成功率是否提高。

```bash
# 发送端
hermod --experimental-backup-port tx ./archive.zip
# 接收端
hermod --experimental-backup-port rx CODE -d ./received
```

## CLI 传输参数

唯一数据面是 QUIC，接收端自动跟随，目前没有载荷限速器。
双方保持程序打开，直到摘要验证完成。调优仅用于本次调用：显式值覆盖内建默认，未输入项使用默认；
不持久化，不从 YAML 读取。服务器信任配置仍独立持久化。

| 参数 | 默认 / 作用 |
| --- | --- |
| `-4/--ipv4`、`-6/--ipv6` | 互斥。限制 tx/rx 的 P2P 连接或 serve 的监听地址族。客户端信令、设备控制和指纹获取自动选择地址族。 |
| `tx --to 设备`、`rx --from 设备` | 输入已配对设备的 ID 或唯一的本机备注，授权一次收发。[查看示例](cli.zh-CN.md#cli-设备配对与备注) |
| `--wait-timeout 时长` | 定向收发可设置，如 `10m`，默认持续等待。单次连接尝试和 QUIC 握手另有超时限制。 |
| `--experimental-backup-port` | 默认关闭。实验性的第二个 UDP 端口，需双方同时开启。 |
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
不接受小数、MB 或内嵌空格。非法值在联网前报错。`serve`、`trust` 和 `device` 都不接受传输调优参数，即使传的是默认值。

接收端拥有开流计划，tx 调优不能强迫 rx 并发。auto 按对端地址分类，有有效 RTT 时还需 ≤25ms 才选择 LAN 多流。
keepalive/idle-timeout 用于 QUIC，idle-timeout 也用于 CLI 载荷无进展看门狗，不改变独立的握手预算。
较大窗口、chunk 与预读队列会消耗更多资源，不保证吞吐提升。默认连接窗口预算为 512MiB，
最大设置为 2GiB，但不表示启动时立即分配这么多内存。单个 chunk × prefetch 队列预算约为
1–256MiB，此外还有其他缓冲。应在实际链路上测量吞吐、延迟和内存，目前没有前后提速对照结论。

## WSL

WSL 默认的 NAT 网络通常缺少可用的 IPv6。若 Windows 11 本身已能访问 IPv6 且 WSL 支持镜像网络，可在 Windows 用户目录的 `.wslconfig` 中将 `[wsl2]` 下的 `networkingMode` 设为 `mirrored`。保存 WSL 中的工作后，在 Windows 运行 `wsl --shutdown`。

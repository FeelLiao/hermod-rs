[← Hermod](../README.zh-CN.md) · [English](migration.md)

# 版本迁移

## 切换默认信令服务器

从 0.5.8 开始，使用旧版内置地址和指纹的客户端会在读取配置时切换到 `wss://oracle.feelt.dpdns.org:4376`。已自定义地址或指纹的配置保持不变。设备 ID 和联系人不受影响。两端请使用同一台信令服务器。

## 从 Flutter 版升级

卸载前先导出旧版收件箱中的重要文件。新版使用独立设置和联系人，请重新核对指纹并配对。Android 上两个版本可能同时存在。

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

## 旧版 Go 客户端

Rust 客户端沿用旧 Go 实现的信令和传输码格式。旧版未必支持当前传输协议和设备配对，建议两端一起升级。

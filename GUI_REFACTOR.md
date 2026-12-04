# GUI 重构说明：Flutter → Tauri v2 + Vue 3

记录 GUI 从 Flutter（flutter_rust_bridge FFI）迁移到 Tauri v2 + Vue 3 的现状：
哪些已实施、哪些有计划但尚未实施、哪些明确暂缓。与本文对应的代码基线：
`refactor(gui)!: migrate GUI from Flutter to Tauri v2 + Vue 3` 及其后续提交。

## 1. 背景与目标

- 0.5.0 的 Windows/Android GUI 基于 Flutter（Material 3）+ flutter_rust_bridge。
  迁移后统一为 **Tauri v2 + Vue 3**：Windows 桌面（含 MSIX 商店包）与 Android
  共用同一套 Tauri 后端与 Web 前端。
- 视觉风格改为 **Fluent Design**：`@creatorsn/vfluent3` 为主导，Naive UI 补充
  对话框/下拉/消息提示，Tailwind CSS 4 管布局与响应式。
- 信息架构与 Flutter 版保持一致（传输 / 设备 / 收件箱 / 设置四页），
  视觉按 Fluent 重新设计，不做逐像素还原。
- 目标是让 GUI 覆盖 CLI 的全部用户面能力（`serve` 除外，见 §5）。

## 2. 新架构

```text
core/            hermod-core        密码学、信令、QUIC、传输编排（CLI/GUI 共享）
gui-core/        hermod-gui-core    GUI 应用层：app 引擎 + 稳定 gui_api 门面
                                    + windows ACL/文件代理模块
src-tauri/       hermod-transfer    Tauri v2 后端：IPC commands、事件流、
                                    窗口主题、Windows 打包态文件代理、Android 插件桥
src/             Vue 3 前端          视图 / store / bridge / i18n / 主题
packaging/                          MSIX 资产 + Android Kotlin（SAF/前台服务）
scripts/                            构建、MSIX 打包、商店提交、版本与安全检查
```

分层语义（与 Flutter 时代一致）：

- `gui_api` 门面（`GuiController` + DTO）是 GUI 唯一业务入口，序列化名与前端
  `src/types/hermod.ts` 一一对应。
- 传输状态由 Rust Core 持有，前端只展示与交互；私有收件箱路径不进入 WebView 层。
- 工作区继续禁止手写 unsafe（`scripts/check-unsafe-free.py`），仅
  `gui-core/src/windows/` 两个白名单模块例外。

前端结构：

- `src/App.vue`：导航骨架（桌面 NavigationView + 自绘 Fluent 标题栏；移动端
  底部 tab）、错误横幅、关闭确认、主题绑定（CSS 变量 + naive-ui + vfluent3 +
  原生标题栏三方同步）。
- `src/views/`：TransferView、DevicesView、InboxView、SettingsView（含高级
  网络调优折叠区、诊断区）。
- `src/stores/hermod.ts`：手写 reactive 单例 store（22 个 action，全局互斥
  operating 锁、文件操作取消通道、终态刷新）。
- `src/services/bridge.ts`：Tauri command 绑定 + 事件监听 + 错误归一化。
- `src/i18n/index.ts`：98 个 key 的中英文双语（类型层面强制对齐）。

## 3. 已实施

### 3.1 功能面（CLI → GUI 映射）

| CLI 能力 | GUI 状态 |
| --- | --- |
| `tx` 文件发送（选择文件 → 生成传输码） | ✅ |
| `rx` 传输码接收 / 从已配对设备接收 | ✅ |
| `--pair` 显式配对（发送侧开关） | ✅ |
| `trust` 指纹验证（probe → 展示 → 确认信任） | ✅ |
| `device id/list/rename/remove` | ✅（列表含配对状态徽章、备注/删除） |
| 11 项传输调优（mtu/congestion/profile/streams/chunk/window/udp-buffer/slice-size/prefetch/keepalive/idle-timeout） | ✅ 设置页折叠区，随设置持久化为任务冻结快照 |
| `-4/-6` 地址族（ip_family） | ✅ |
| `--verbose` / `--quiet`（内存日志 + 精简状态） | ✅ |
| 进度（字节/总量/速率/RTT/SHA-256 摘要/传输协议徽章） | ✅ |
| 传输码词数 words（GUI 特有，1..=32） | ✅ |
| 接收协议 receive_transport=auto（GUI 特有） | ✅ |
| `rx -d` 接收目录 | ✅ 以"默认导出目录"实现：设置页选择目录（`choose_destination`/`clear_destination` command，经 `Engine::set_destination` 持久化），导出另存对话框预填该目录；接收仍先落私有收件箱、导出手动确认 |
| 进度瞬时速率 | ✅ `TransferSnapshot.rate_bps`：gui-core 内 10Hz 进度上的平滑估计器（EMA，250ms 采样窗口），前端优先展示，缺失时回退全程平均速率 |
| `tx` 文本发送 | ❌ 暂缓（见 §5） |
| `tx -` stdin 管道发送 | ❌ 暂缓（CLI 场景） |
| `serve` 信令服务器 | ❌ 不进 GUI（CLI-only） |

### 3.2 本轮迁移新增/修复（提交索引）

| 提交 | 内容 |
| --- | --- |
| `8c1c496` | 迁移基线：删除 flutter/、flutter-bridge/；新增 src-tauri/、src/、gui-core/、packaging/、scripts/、pnpm/Vite 工程；CI 工作流改用 pnpm/Tauri 管线 |
| `55e014b` | gui-core 快照加速率字段；src-tauri 新增导出目录选择/清除 command；export_received 预填目录 |
| `2d1bf6a` | 设置页默认导出目录卡片；主题同步原生标题栏（sync_window_theme）；untrusted_server 错误引导跳转；诊断区展示版本/平台/本机地址；删除未使用依赖（pinia、@tauri-apps/plugin-dialog）；document.lang 随语言切换；pnpm workspace 构建脚本白名单 |
| `5e8714a` | **WebView2 宿主 WinRT 激活崩溃修复**（见 §4） |

### 3.3 工程与验收

- 质量门全绿：`cargo fmt` / `cargo test --workspace --locked` /
  `cargo clippy --workspace --all-targets --locked -- -D warnings` /
  `pnpm build`（vue-tsc + vite）/ `check-unsafe-free.py`。
- Windows dev 模式实机验收通过（`pnpm tauri dev` 稳定运行，四页可浏览）。
- gui-core 单测新增：速率估计器（亚窗口采样/增长/回退重置、相位限制）、
  支持目录探测回归测试。

## 4. 关键实现注记

### 4.1 WebView2 宿主中的 WinRT 激活访问冲突（重要）

**现象**：Tauri 宿主进程中，webview 创建之后在任何线程（主线程/worker 均实测）
激活 WinRT `ApplicationData` 静态工厂都触发 `0xc0000005`；webview 创建前与
纯进程内则任意线程正常。迁移前该路径从未暴露——`tauri dev` 模式此前从未运行过。

**修复**：`gui-core::windows::files::packaged_support_directory()` 结果进程内
恒定，改为 OnceLock 缓存，首次调用（Tauri setup，webview 创建前）完成 WinRT
激活并预热，此后所有线程走缓存；`support_directory()`/`private_directory()`
从同一缓存派生。

**遗留风险（未解决，见 §5）**：打包态（MSIX）的文件选择/导出使用 WinRT
`FileOpenPicker`/`FolderPicker`（`pick_to_private`/`export_from_private`），
这些激活发生在 webview 创建之后，理论上与崩溃同路径，**本机构建无法证明其
安全**，需要在 MSIX 打包态实测；若复现，需要把 picker 流程改为主线程预激活
或换用非 WinRT 选择器。

### 4.2 其余实现要点

- 私有收件箱模型不变：接收固定写入应用私有目录，导出（另存为）是唯一出口；
  `destination` 只作导出目录预填，不影响接收落盘。
- 设置保存仍拒绝 destination 变更（必须走系统目录选择器），保存与导出目录
  两条持久化路径互不干扰。
- 关闭确认链路：标题栏关闭 → Rust 拦截发 `close-requested` → 前端弹确认 →
  `confirm_close`（shutdown + Android 服务停止 + 暂存源释放）。
- 打包态（MSIX）走 WinRT 文件代理与 `ApplicationData` 私有目录；开发态走
  `app_local_data_dir` 与 tauri dialog 插件。
- pnpm v10 构建脚本白名单写在 `pnpm-workspace.yaml`（esbuild/swiper/vue-demi），
  缺失会导致 `pnpm install` 以 ERR_PNPM_IGNORED_BUILDS 失败并连带 `pnpm build`。

## 5. 计划中但未实施（暂缓清单）

按决策记录标注原因；恢复时按优先级排序。

| 项 | 状态 | 说明 / 原因 |
| --- | --- | --- |
| 文本发送（CLI `tx <文本>` → message.txt） | 暂缓（产品决策） | `StartRequest.text` 字段与 `Engine::start` 实现都在，仅 gui_api 的 `start_request` 显式拒绝；UI 需要文本输入面板与大小上限（1MiB）设计。本轮决定跳过 |
| stdin 管道发送（`tx -`） | 暂缓（产品决策） | 面向终端脚本；GUI 场景由文件选择 + 未来文本发送覆盖 |
| `serve` 进 GUI | 不做（产品决策） | 长驻信令服务与传输 GUI 场景不符，保持 CLI-only |
| `--from` 备注解析 | 未实施 | CLI 的 `contacts.resolve` 支持"无歧义本地备注"寻址；GUI 目前只按规范设备 ID 接收，设备页同时展示备注与完整 ID，可用性可接受。如需对齐可在 gui_api 增加 resolve |
| 打包态 WinRT picker 的 post-webview 崩溃风险 | **待验证** | §4.1 遗留风险；MSIX 打包态实测前不应发布商店包。需要一轮 `package-msix.ps1` + 真机安装验证文件选择/导出 |
| MSIX 打包与商店提交链路验证 | 未验证 | 迁移后未运行 `package-msix.ps1`/`bundle-msix.ps1`/`submit-store.py` 全链路；脚本本身已迁移到 scripts/，版本号映射逻辑未重验 |
| Android 端验证 | 未验证 | 代码保持可编译；`android-release.yml` 工作流与 SAF/前台服务插件未在本机验证（本轮验收范围限定 Windows 桌面） |
| CI 工作流实跑 | 未验证 | 三个 workflow 已改写为 pnpm/Tauri 管线，但迁移后未推送触发过完整 CI |
| 前端测试框架（vitest） | 暂缓（决策） | 迁移收尾阶段 UI 变动大，快照/组件测试维护成本高；靠 vue-tsc 严格类型 + Rust 测试 + 实机目测兜底 |
| CHANGELOG Unreleased | 见 CHANGELOG | 本轮改动已补记；正式版本号与发布说明留待发布时定稿 |
| 代码体积优化 | 未实施 | vite 构建提示主 chunk >1MB（naive-ui/vfluent3 全量引入）；可做按需引入或 manualChunks，非阻塞 |
| 小型 UI 清理 | 未实施 | `fv-toggle-switch on="" off=""` 与 `fv-expander content=""` 的空 props 规避写法、`.fluent-expander-auto` 依赖 Chromium `interpolate-size` 的展开动画 hack，均待库版本升级后复检 |
| 闲置数据展示 | 未实施 | `TransferSnapshot.phase_message`（后端更细的英文文案）、`received_id`、`GuiDeviceDto.created_at/updated_at`、`TransferEvent.sequence`（前端用本地 revision 计数代替）暂无 UI 消费；保留字段便于后续使用 |
| 错误码分支化 | 部分实施 | `untrusted_server` 已有专属引导；其余 code 仍是统一横幅展示，可按需增加分支 |
| 应用自更新 | 未实施 | Windows 更新走 Microsoft Store 分发，未做应用内更新检查 |

## 6. 验证方式

```powershell
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
python scripts/check-unsafe-free.py
pnpm build            # vue-tsc + vite
pnpm tauri dev        # Windows 实机验收
```

涉及打包态 WinRT 行为的改动，必须额外跑 §5 的 MSIX 验证项。

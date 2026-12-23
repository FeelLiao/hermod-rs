# Hermod GUI 实施计划

> 状态：已实施（阶段 0–5 本地完成）。Windows x64 exe 与 GUI↔CLI 双向传输闭环已在真实信令服务器验证；Android APK 由 GitHub Actions 构建（`.github/workflows/android.yml`），实机验收在后续迭代。
> 目标：在独立 `gui/` 目录内实现 Tauri + Vue 3 桌面（Windows Fluent Design）与 Android（Material 3 Expressive）客户端；不修改、不污染 `core` 和 `cli`。

## 1. 目标与非目标

### 目标

- Windows 端遵循 Fluent Design，使用 `@creatorsn/vfluent3`。
- Android 端遵循 Material 3 Expressive，使用 `@m3ui-vue/m3ui-vue`。
- 系统颜色作为唯一颜色来源：
  - Windows：WinRT `UISettings`；
  - Android：Kotlin 侧读取 Material 3 dynamic color roles。
- 支持发送单个文件、接收文件、设备配对/管理、服务器信任、基础与高级传输设置、验证后收件箱、导出、进度与取消、内存日志页。
- Windows 首期完成完整闭环，直接编译 exe，不做安装包。
- Android 首期完成跨平台 UI 抽象与 Kotlin 插件骨架；`arm64-v8a` APK 通过 GitHub Actions 构建，本地不构建 Android。

### 非目标（首期）

- 不发送文本、不发送 stdin、不支持文件夹。
- 不支持多文件批量队列、断点续传。
- 不做托盘常驻、后台服务或关窗继续传输。
- 不做自动更新。
- 不做 Windows MSIX/AppContainer/Store 或 MSI/NSIS 安装包。
- 不做 macOS、Linux GUI。
- 不加 Android x86/x86_64 ABI，不申请应用商店 AAB。
- `targetSdk 36` 阶段不主动申请 Android 本地网络权限（`targetSdk 37` 再评估）。
- 不向 `core` 添加 GUI 状态、窗口或 UI 类型。

## 2. 已确认决策

### 2.1 工程与依赖

- `gui/` 为完全自包含的 pnpm 工程。
- 前端：Tauri 2 + Vite + Vue 3 + TypeScript（strict）+ Tailwind CSS v4 + `vue-router` + `vue-i18n`。
- 前端应用状态使用 Vue `reactive`/composable 单例 store，**不直接安装 Pinia**（避免与 `@creatorsn/vfluent3` 内嵌的 Pinia 2 冲突）。
- 组件库通过 `pnpm add` 安装最新版，`package.json` 不手写精确版本；提交自动生成的 `pnpm-lock.yaml`。
- UI 库按目标平台构建时择一加载：
  - `VITE_PLATFORM=windows` → `@creatorsn/vfluent3`；
  - `VITE_PLATFORM=android` → `@m3ui-vue/m3ui-vue`。
- `gui/src-tauri` 是独立 Cargo workspace，通过 path 依赖 `../../core`；不加入根 `Cargo.toml` 的 workspace。

### 2.2 平台与交互

- Windows 目标：Windows 10 2004+ / Windows 11 x64，普通 Win32 Tauri 应用；直接 `--no-bundle` 编译 exe；运行依赖系统 WebView2 Runtime（文档说明，不打包引导程序）。
- Android 目标：Android 15+（minSdk 35），`targetSdk 36`、`compileSdk 36`，仅 `arm64-v8a`；Android 构建只在 GitHub Actions 进行。
- Windows 不生成安装包，首期不接入 Release CI；Android APK 由 GitHub Actions 使用 Actions secrets 签名。
- GUI 单主窗口；Windows 使用 single-instance 插件，第二次启动聚焦已有窗口；Android 保持系统默认单任务行为。
- Windows 关闭窗口即退出；有进行中任务时先确认并取消；不做托盘。
- Android 切后台/锁屏时使用 `dataSync` 前台服务 + 常驻通知（进度、取消入口），运行时申请 `POST_NOTIFICATIONS`；仅使用 SAF 访问文件，不申请全盘存储权限；强制 edge-to-edge 并使用 insets。
- 明暗模式两端都只跟随系统，不提供手动覆盖。
- 界面语言：简体中文与 English；默认跟随系统，可手动覆盖并持久化。
- Tauri identifier / Android applicationId：`com.feelliao.hermod`；显示名：`Hermod`。
- 版本统一从根 `Cargo.toml` 的 workspace version 派生（当前 `0.5.0`）。

### 2.3 功能与状态

- 只发送单个普通文件；不支持文本、文件夹、多选批量。
- Windows 支持单文件拖拽到窗口/发送页；Android 不使用拖拽。
- Windows 文件选择/导出使用 Tauri dialog 插件；Android 使用 Kotlin SAF 插件；发送前 Android 将选中 URI 复制到私有 cache 得到可 seek 路径；接收文件写入应用私有 inbox，导出通过 SAF tree URI 并持久化目录授权。
- 同一时刻只允许一个发送或接收任务；取消立即丢弃临时数据；已验证 inbox 条目可删除，导出只复制不删除；不提供断点续传。
- 每次任务开始时取设置快照；运行中修改设置只影响后续任务。
- 服务器信任：支持“获取指纹并确认”和手动输入 64 位十六进制指纹；获取本身不自动信任；失败保留原配置。
- 日志/诊断页：tracing subscriber 写入最多 500 条内存环形缓冲，可查看、复制、清空；不自动上传、不写日志文件。
- 设置：GUI 应用数据目录下的版本化 JSON，原子写入；不读取 CLI 的 `config.yaml`，不迁移旧 GUI 数据；恢复默认只重置偏好设置，不删除设备身份、联系人和收件箱。
- GUI 与 CLI 使用各自数据目录，默认不共享设备身份/联系人（Windows GUI 使用 Tauri `app_local_data_dir`；Android 使用应用私有文件目录）。
- GUI 数据目录包含：`settings.json`（含服务器信任与偏好/调优）、`device-state/`（由 core 管理）、`inbox/` 与 `inbox.json` 索引、`outgoing/`（临时导出/缓存）。
- 传输码：首期 GUI 发送默认生成 3 词传输码（与 CLI 对齐）；接收支持 core 允许的任意 `>=3` 词传输码。

### 2.4 系统颜色

- Windows（Rust）：
  - 使用 `windows::UI::ViewManagement::UISettings::GetColorValue` 读取 `Accent`、`AccentLight1-3`、`AccentDark1-3`、`Background`、`Foreground`。
  - 不监听 `UISettings::ColorValuesChanged` 或 `WM_SETTINGCHANGE`。
  - 启动时读取；在 Tauri `WindowEvent::Focused(true)` 与 `WindowEvent::ThemeChanged` 时刷新并推送前端。
  - 明暗模式由 Tauri 内置 `Window::theme()` / `ThemeChanged` 提供。
  - 系统未直接提供的语义角色（surface、outline、hover、pressed、disabled、on-* 等）由上述系统值确定性派生，不硬编码品牌色。
- Android（Kotlin）：
  - 使用 Material Components 的 `DynamicColors` / `MaterialColors` 读取完整 Material 3 color roles。
  - 启动、Activity `onResume`、配置/`uiMode` 变化时重新读取并推送前端，不轮询。
  - 不监听壁纸变化事件；明暗模式仍使用 Tauri `theme()` + `ThemeChanged`。
- 前端只应用统一的 CSS 变量/token；平台适配层负责映射到 VFluent3 或 m3ui 的变量。

### 2.5 状态边界与 API

- `hermod-gui` 的 Rust 侧是唯一状态拥有者：设置、任务、取消、收件箱、设备、信任、日志、系统颜色。
- 前端只通过 Tauri 命令读取快照/发起动作，通过 Tauri 事件接收状态变化；前端不直接访问文件系统、设备私钥或 core。
- `core` 与 `cli` 保持只读；如确实缺少平台无关公共 API，仅补充最小公共 API 并补 core 测试，不加入 GUI 逻辑。
- 平台原生代码隔离：
  - Windows WinRT/Win32 `unsafe` 仅允许出现在 `gui/src-tauri/src/platform/windows*.rs`；
  - Android Kotlin 代码仅位于 `gui/src-tauri/` 下的平台插件目录。

## 3. 总体架构

```text
┌────────────────────────────── gui/ ──────────────────────────────┐
│  Vue 3 + TypeScript + Vite + Tailwind CSS v4 (pnpm)              │
│  routes / features / composable stores / bridge (invoke+listen)  │
│         │                     │                        │          │
│         ▼                     ▼                        ▼          │
│  ui/windows (VFluent3)   ui/android (m3ui)       shared tokens   │
│         └────────────────────┬───────────────────────┘           │
│                              ▼                                   │
│  Tauri commands / events (typed TS wrappers)                     │
└──────────────────────────────┬───────────────────────────────────┘
                               ▼
┌────────────────────── gui/src-tauri (Rust) ──────────────────────┐
│  app state / settings / transfer manager / inbox / trust / logs  │
│  platform/windows: StoragePermissions + WinRT system colors      │
│  platform/android: Tauri Android plugin bridge                   │
│  plugins/android (Kotlin): DynamicColors, SAF, foreground svc    │
└──────────────────────────────┬───────────────────────────────────┘
                               ▼
                     hermod-core（不修改 GUI 逻辑）
```

### 3.1 目录规划

```text
gui/
├── package.json
├── pnpm-lock.yaml
├── vite.config.ts
├── tsconfig.json
├── index.html
├── src/                    # 仅前端 Vue/TypeScript 源码，不含任何 Rust
│   ├── main.ts
│   ├── app/
│   │   └── App.vue
│   ├── router/
│   ├── bridge/
│   │   ├── commands.ts
│   │   ├── events.ts
│   │   └── types.ts
│   ├── stores/
│   │   ├── app.ts
│   │   ├── transfer.ts
│   │   ├── settings.ts
│   │   ├── devices.ts
│   │   ├── inbox.ts
│   │   └── logs.ts
│   ├── features/
│   │   ├── transfer/
│   │   ├── inbox/
│   │   ├── devices/
│   │   ├── settings/
│   │   └── diagnostics/
│   ├── ui/
│   │   ├── shared/        # 通用类型、布局、无障碍辅助
│   │   ├── windows/       # VFluent3 适配组件
│   │   └── android/       # m3ui 适配组件
│   ├── styles/
│   │   ├── tokens.css
│   │   └── platform/
│   ├── i18n/
│   └── platform/
│       ├── index.ts
│       └── types.ts
├── src-tauri/              # 全部 Rust 代码都在 src-tauri 内；这是独立 Cargo workspace
│   ├── Cargo.toml         # 独立 [workspace]，path 依赖 ../../core
│   ├── tauri.conf.json
│   ├── build.rs
│   ├── capabilities/
│   ├── src/               # Cargo/Tauri 约定的 Rust crate 源码目录
│   │   ├── main.rs
│   │   ├── lib.rs
│   │   ├── app/
│   │   │   ├── mod.rs
│   │   │   ├── state.rs
│   │   │   ├── settings.rs
│   │   │   ├── commands.rs
│   │   │   ├── events.rs
│   │   │   ├── transfer.rs
│   │   │   ├── inbox.rs
│   │   │   ├── devices.rs
│   │   │   ├── trust.rs
│   │   │   └── logs.rs
│   │   └── platform/
│   │       ├── mod.rs
│   │       ├── windows.rs
│   │       └── android.rs
│   └── plugins/
│       └── android/       # 本地 Tauri Android 插件（Rust + Kotlin），仍在 src-tauri 内
└── scripts/               # 仅必要的前端/检查脚本
```

根目录 `Cargo.toml` 不加入 `gui/src-tauri`；`gui/src-tauri/Cargo.toml` 使用独立 `[workspace]`，path 依赖 `hermod-core`。

## 4. 模块设计

### 4.1 前端共享层

- `src/bridge/`：类型化 `invoke`/`listen` 封装，不向 feature 暴露 Tauri 原始字符串。
- `src/stores/`：基于 `reactive`/`shallowReactive` 的应用状态；任务状态由 Rust 事件驱动，前端不重复维护权威状态。
- `src/ui/`：定义统一组件接口（按钮、卡片、对话框、文本输入、开关、进度、导航栏、空状态、Toast 等）；`windows` 用 VFluent3 实现，`android` 用 m3ui 实现。共享页面只导入统一接口。
- Vite `resolve.alias` 按 `VITE_PLATFORM` 选择 `src/ui/windows` 或 `src/ui/android`；平台不匹配的组件库不进入产物。
- 路由与页面：
  - Windows 左侧 NavigationView：传输、收件箱、设备、设置、诊断；
  - Android 底部导航 + 顶部 App Bar，宽屏切 NavigationRail；
  - 两端共享 `features/` 页面。
- i18n：`zh-CN` / `en`，默认读取系统语言并允许在设置中覆盖。
- 颜色：`tokens.css` 定义统一语义变量；平台适配层把系统颜色 JSON 映射到 VFluent3/m3ui 变量。

### 4.2 Rust GUI 后端

- **启动**：初始化 Tauri、日志订阅、数据目录、设置加载、core 身份/联系人、平台权限后端、single-instance（Windows）、窗口事件与 Android 插件。
- **settings**：版本化 JSON、原子替换、默认值/校验；保存 `Config`（服务器信任）与 GUI 偏好、网络/调优选项；不读取 CLI 配置。
- **transfer manager**：
  - 单一活动任务锁；
  - 发送：验证文件、构造 `TransferOffer`、生成传输码、建立 `SessionOptions`，调用 core `sender_device_session` / `sender_dual_session`，在 `on_ready` 后向前端发布传输码；调用 `orchestrate::serve_file`；
  - 接收：按传输码或设备 ID 调用 `receiver_session_with` / `receiver_pairing_session` / `receiver_device_session`，调用 `orchestrate::receive` 写入 inbox；
  - 取消：保存 core `AbortHandle`，取消后等待任务收尾并清理临时文件；
  - 进度回调只更新内存状态，按约 100ms 节流推送事件，结束时强制发送最终状态。
- **inbox**：维护 `inbox/` 与 `inbox.json` 索引；删除条目同时删除文件；导出只复制；导出目标由平台适配器选择。
- **devices**：通过 core `Identity` / `Contacts` 执行列表、备注改名、删除、发送租约和配对流程；设备密钥永远不进入前端。
- **trust**：调用 core `fetch_server_spki_with_family` 获取指纹，用户确认后才 `Config::replace_trust`；保存到 GUI 设置文件。
- **logs**：安装 tracing subscriber，将格式化日志写入 500 条内存环形缓冲；提供读取/清空命令和变更事件；不写磁盘。
- **core API 映射**：

| GUI 能力 | core 公开 API |
| --- | --- |
| 设备身份/联系人 | `Identity::load_or_create`、`Contacts::open/list/rename/remove/acquire_send_lease` |
| 服务器信任 | `config::Config`、`Config::replace_trust`、`signal::tls::fetch_server_spki_with_family` |
| 连接选项 | `options::{IpFamily, Mtu, Congestion, LinkProfile, TransferTuning}`、`SessionOptions` |
| 发送会话 | `crypto::wordlist::generate_transfer_code`、`session::sender_device_session` / `sender_dual_session` |
| 接收会话 | `session::receiver_session_with` / `receiver_pairing_session` / `receiver_device_session` |
| 文件发送/接收 | `orchestrate::serve_file`、`orchestrate::receive`、`TransferOffer` |

### 4.3 平台插件

**Windows（`platform/windows.rs`）**

- 实现 `hermod_core::identity::StoragePermissions`，在创建身份/联系人前注入；使用 core 的 `windows_acl_policy` 做策略判断，Win32 token/SID/DACL FFI 仅限本模块。
- 用 WinRT `UISettings` 读取系统颜色；`WindowEvent::Focused`/`ThemeChanged` 刷新并 emit。
- single-instance 插件；Tauri dialog 插件；单文件拖拽事件处理。
- 直接 exe 构建，不加入安装打包。

**Android（`src-tauri/plugins/android`）**

- Kotlin 插件职责：
  - 读取 Material 3 dynamic color roles 并推送前端；
  - SAF 文件选择（`OpenDocument`）与导出目录授权（`OpenDocumentTree`）；
  - 将选中 URI 复制到应用 cache 并返回本地路径、文件名、大小；
  - `dataSync` 前台服务、通知渠道、进度更新与取消动作；
  - `POST_NOTIFICATIONS` 运行时权限请求；
  - Activity 生命周期/配置变化/insets 通知。
- Rust 侧仅做桥接和任务协调；核心传输逻辑仍在 core。
- Android 构建只在 GitHub Actions 执行，不要求本地安装 Android SDK/NDK 来验证前端。

## 5. 命令与事件契约（首版）

### 5.1 命令（frontend → Rust）

- `bootstrap()`：窗口启动快照（版本、平台、设置、设备 ID、联系人、inbox、日志、系统颜色）。
- 设置：`get_settings()`、`save_settings(settings)`、`reset_settings()`。
- 信任：`fetch_server_fingerprint(server)`、`save_trust(server, fingerprint)`。
- 设备：`list_devices()`、`rename_device(id, name)`、`remove_device(id)`。
- 文件：`pick_send_file()`；Windows 拖拽路径通过事件进入相同校验流程。
- 传输：`start_send(path, pair)`、`start_receive_code(code, pair)`、`start_receive_device(id)`、`cancel_transfer()`、`get_transfer_status()`。
- 收件箱：`list_inbox()`、`export_inbox_item(id)`、`delete_inbox_item(id)`。
- 日志：`get_logs()`、`clear_logs()`。
- 系统颜色：`refresh_system_colors()`（平台内部也会自动刷新）。

### 5.2 事件（Rust → frontend）

- `transfer-state`：`{ phase, code?, file?, bytes, total?, speed?, error?, receipt? }`。
- `system-colors-changed`：`{ mode, tokens }`。
- `inbox-changed`、`devices-changed`、`logs-changed`：用于刷新前端快照。

事件负载使用统一 TypeScript 类型；Rust 侧序列化 snake_case/camelCase 必须与 `src/bridge/types.ts` 一致。

## 6. 分阶段实施步骤

### 阶段 0：工程骨架与隔离验证

- 创建 `gui/`、`gui/src-tauri/`、Vite/Tauri 配置和 `pnpm` 脚本。
- 确认 `gui/src-tauri` 独立 Cargo workspace 可 `cargo check`，根 workspace 的 `core`/`cli` 不发生变化。
- 建立前端 build/test/typecheck 脚本与基础 CI 占位检查。
- 验收：`pnpm install`、`pnpm build`（空壳）、`cargo check`（Rust 空壳）通过。

### 阶段 1：前端基础与双平台 UI 适配

- 配置 Vue Router、Tailwind v4、`vue-i18n`、composable store 骨架。
- 实现统一 UI 组件接口及 Windows（VFluent3）/Android（m3ui）适配层。
- 实现导航壳、页面骨架（传输、收件箱、设备、设置、诊断）。
- 实现 `VITE_PLATFORM` 条件入口，验证 Windows 构建不包含 m3ui、Android 构建不包含 VFluent3。
- 验收：两端平台 `pnpm build` 通过；页面可导航；语言切换生效。

### 阶段 2：Rust GUI 后端与平台基础

- 实现 `hermod-gui` 状态、设置 JSON 原子读写、日志环形缓冲、命令/事件框架。
- 接入 core `Identity`/`Contacts`；Windows 实现并注入 `StoragePermissions`。
- 实现 Windows 系统颜色读取、Tauri 主题同步、启动/聚焦/主题变化刷新。
- 实现 single-instance、关闭确认、Tauri dialog 文件选择与单文件拖拽。
- 验收：Windows GUI 能启动，显示设备 ID、系统颜色跟随系统，设置/日志/关闭确认正常。

### 阶段 3：Windows 功能闭环

- 文件发送：选文件/拖拽 → 校验 → 生成传输码 → `sender_device_session`/`sender_dual_session` → `serve_file` → 进度/取消/完成。
- 文件接收：传输码/设备 ID → core 会话 → `orchestrate::receive` → inbox 索引。
- 收件箱导出/删除、设备列表/备注/删除、配对流程、服务器信任获取/手动信任。
- 设置页完整网络/调优项（高级折叠）、README/使用说明中的 Windows exe 与 WebView2 要求。
- 验收：Windows 与 CLI 之间通过本地/真实信令完成双向文件传输；取消、错误、重复重名、inbox 导出和信任失败路径均有测试或手动验证。

### 阶段 4：Android 插件与骨架

- 创建本地 Tauri Android 插件；接入 Kotlin Material Components 动态颜色读取与刷新事件。
- 接入 SAF 选择/导出、cache 复制、权限持久化。
- 接入 `dataSync` 前台服务、通知、`POST_NOTIFICATIONS`、Android 15/16 edge-to-edge insets。
- 配置 `minSdk 35`、`targetSdk 36`、`compileSdk 36`、仅 `arm64-v8a`。
- 添加 GitHub Actions Android 构建工作流（签名 secrets；不在本地执行 Android 构建）。
- 验收：CI 产出 arm64 APK；至少完成静态检查和构建成功；实机验收放在下一阶段。

### 阶段 5：加固与交付

- 补齐 Rust 单元/集成测试、前端 Vitest 测试（状态、桥接、格式化、i18n）。
- 校验 core/cli 原有门禁不变：`cargo fmt --all -- --check`、`cargo test --workspace --locked`、Clippy、rustdoc、cargo-deny。
- 更新 `APP_BUILD.md`、`README` 相关 GUI 构建说明。
- 验收：Windows 本地 exe 可构建并完成发送/接收/设置/颜色/日志闭环；Android CI 可重复构建 APK；无 core/cli 污染。

## 7. 验证清单

- 根 workspace：`cargo test --workspace --locked`、`cargo clippy --workspace --all-targets --locked -- -D warnings`、`cargo fmt --all -- --check`。
- GUI Rust：在 `gui/src-tauri` 执行 `cargo check`、`cargo test`、`cargo clippy`（独立 workspace，不影响根锁文件）。
- 前端：`pnpm typecheck`、`pnpm test`、`pnpm build:windows`、`pnpm build:android`。
- Windows 手工验证：
  - `pnpm tauri build --no-bundle` 生成 exe（不生成安装包）；
  - 启动/重启 single-instance；
  - 系统主题和强调色在启动、聚焦、系统主题切换后更新；
  - 发送/接收真实文件与 CLI 互通；
  - 取消任务、关闭确认、inbox 导出/删除、信任失败回滚；
  - 日志页只保留内存 500 条。
- Android：仅 CI 构建验证；检查 `arm64-v8a`、权限、SAF、前台服务和颜色桥接代码路径。

## 8. 风险与应对

- **最新版依赖漂移**：`pnpm-lock.yaml` 提交并固定安装；后续升级单独评估。`@creatorsn/vfluent3` 自带 Pinia 2 和旧 Swiper/GSAP 传递依赖，应用层不安装 Pinia。
- **Tailwind v4 / m3ui 兼容**：m3ui 要求 Vue 3.5+、Tailwind 4；平台构建分开验证，避免跨平台 CSS 污染。
- **Tauri Android 限制**：`Window::set_theme` 不支持 Android，因此采用只跟随系统；主题事件与动态颜色桥接需要在 CI/真机阶段验证。
- **Windows ACL**：GUI 启动前注入 `StoragePermissions`，任何 token/SID/DACL 检查失败都 fail-closed，不降级为宽松权限。
- **直接 exe 运行**：目标机器必须有 WebView2 Runtime；文档明确说明，不引入安装器或引导程序。
- **Android 未来权限**：目标 SDK 升到 37 时再处理 `ACCESS_LOCAL_NETWORK`/`NEARBY_WIFI_DEVICES`，当前不提前申请。
- **核心复用**：只调用 core 现有公共 API；若发现缺口先补最小、平台无关 API 和 core 测试，不把 GUI 状态放回 core。

## 9. 完成定义

- `gui/` 可独立安装依赖并构建 Windows x64 exe；根 `core`/`cli` 构建与测试保持通过。
- Windows 端可完成单文件发送、接收、收件箱导出、设备管理、信任管理、设置、日志、系统颜色跟随和取消/关闭流程。
- Android 端具备可编译的插件骨架、动态颜色读取、SAF、前台服务与 CI arm64 APK 构建路径。
- 所有已确认约束（只发文件、无安装包、无自动更新、无 Pinia、仅系统颜色、单窗口、独立数据目录）在实现和文档中保持一致。

# Hermod GUI UI 优化方案（Windows · Fluent Design）

> 状态：**方案文档，未改动任何代码**。实施时按 §5 分阶段推进，每阶段独立验收。
> 上位文档：[GUI_IMPLEMENTATION_PLAN.md](GUI_IMPLEMENTATION_PLAN.md)（架构与边界决策仍然有效，本文不推翻）。
> 参考对象：[Ray-lea/Argus](https://github.com/Ray-lea/Argus) —— Rust + GPUI Kit 的 Windows 任务管理器（约 35k stars）。
> 参考快照：commit `214d10c`（2026-12-24 经本地 10808 SOCKS5 代理下载），解压于 `target/argus-ref/`（被 `.gitignore` 忽略，不入库）。
> 范围：仅 `gui/` 的 **Windows 端视觉与交互**；不改 `core`/`cli`，不改 Android 功能，不新增产品功能。

**许可边界（重要）**：Argus 为 **AGPL-3.0**，Hermod 为 **MIT**。本方案只参考其**设计语言、交互模式与公开设计参数**（布局尺寸、动效时长、语义角色划分），这些与微软 Fluent/WinUI 公开规范同源；**不得复制 Argus 的源代码、图标、截图或其他资产**进入 Hermod。文中出现的 Argus 色值仅作为"无系统值时的回退参考"，Hermod 的颜色仍以系统颜色为唯一来源（计划 §2.4 不变）。

---

## 1. 背景与目标

功能闭环已完成（计划阶段 0–5）：单文件发送/接收、收件箱、设备、信任、设置、日志、系统颜色跟随均可用。但当前 UI 是"语义占位级"实现：组件库只接了最薄一层，页面用原生 HTML 控件兜底，没有任何动效与反馈设计，与 Windows 11 Fluent Design 的质感差距明显。

**目标**：在不改变架构与功能边界的前提下，把 Windows 端提升到 Fluent Design（WinUI 3 风格）的视觉与动效水准，具体对标 Argus 已验证的实现细节：

1. **材质与层次**：Mica 窗口背景 + 半透明卡片层 + 描边分层，替代现在的实色平面。
2. **颜色与排版**：完整语义 token（含二级/三级文字、浮层、遮罩、危险色），13px 基准字号阶梯，等宽数字。
3. **组件质感**：按钮变体真实生效、Fluent 对话框/Toast/InfoBar 替代 `window.confirm` 与 `console.error`。
4. **动效**：页面切换、导航指示器、对话框、展开器、列表增删都有符合 Fluent 曲线的过渡，且可随系统动画设置关闭。
5. **信息布局**：设置页卡片行 + 分组导轨，传输页大号码展示，状态栏，空状态插画化。

**非目标**：

- 不引入 GPUI/WPF/WinUI 等原生 UI 框架，继续 Tauri 2 + Vue 3 + VFluent3 + Tailwind v4。
- 不做自定义标题栏的窗口按钮自绘（保留系统 caption 按钮，白拿贴靠布局）；Mica 之外的亚克力/云母变体不做。
- 不改 Android 适配层的功能（但新增共享组件必须给 Android 端补对应实现，见 §4.0）。
- 不新增产品功能（搜索、托盘、多任务等仍按原计划非目标）。

---

## 2. 现状诊断（逐条有据）

| # | 问题 | 证据 | 影响 |
| --- | --- | --- | --- |
| D1 | **按钮 variant 完全失效**：`primary/secondary/outline/text` 声明了但模板未使用，所有按钮渲染成同一种默认样式 | [AppButton.vue:6-17](gui/src/ui/windows/AppButton.vue#L6-L17) | 主操作（发送/接收/确认信任）不突出，页面没有视觉焦点 |
| D2 | **系统强调色映射无效**：`windows.css` 设置的 `--fv-accent-default` 在 VFluent3 中**不存在**；库实际消费 `--fv-primary-bgcolor`/`--fv-primary-color`（`:root` 定义，格式为 `r, g, b` 三元组，默认 `0, 90, 158`） | [windows.css:5](gui/src/styles/platform/windows.css#L5)；`gui/node_modules/@creatorsn/vfluent3/dist/style.css` | 用户系统强调色改了，界面按钮/进度条/输入框焦点色仍是库默认蓝 |
| D3 | `accentLight`/`accentDark` 派生结果与 `accent` 完全相同，未用 WinRT 的 AccentLight1-3/Dark1-3 | [colors.rs:91-92](gui/src-tauri/src/platform/colors.rs#L91-L92) | 悬停/ pressed 的强调色层次缺失 |
| D4 | 导航壳是手画 `router-link` 列表：无图标、无选中指示器、无指示器滑动、无展开/收窄 | [AppShell.vue:17-30](gui/src/ui/windows/AppShell.vue#L17-L30) | 与 Fluent NavigationView 差距最大的单点 |
| D5 | **无对话框**：删除收件箱用浏览器原生 `window.confirm`；删除设备**没有任何确认** | [InboxView.vue:21](gui/src/features/inbox/InboxView.vue#L21)、[DevicesView.vue:31-37](gui/src/features/devices/DevicesView.vue#L31-L37) | 原生 confirm 丑且不可主题化；误删设备无挽回 |
| D6 | **错误不可见**：导出失败、改名失败、信任保存失败等只 `console.error`；成功只 `console.info` | InboxView.vue:14-17、DevicesView.vue:25-27、SettingsView.vue:37-39 等 | 用户操作失败毫无感知 |
| D7 | 设置页用原生 `<select>`、`<details>`；语言用**两个互斥开关**表达，且没有"跟随系统"选项（`Settings.locale=null` 语义存在但 UI 无法选回） | [SettingsView.vue:92-101](gui/src/features/settings/SettingsView.vue#L92-L101)、[SettingsView.vue:140-194](gui/src/features/settings/SettingsView.vue#L140-L194) | 控件风格断裂；语言无法恢复跟随系统 |
| D8 | 无字号阶梯：全站 `text-sm/xl/xs` 混用；无等宽数字，进度字节数/速度刷新时横向抖动；传输码用普通字体 | tokens.css、[TransferView.vue:122-132](gui/src/features/transfer/TransferView.vue#L122-L132) | 排版粗糙，数字跳动 |
| D9 | **零动效**：页面切换瞬移、状态卡突然出现/消失、列表增删无过渡、导航无指示器动画 | router/index.ts、TransferView.vue:119、各 `v-if` | "不流畅"的直接来源 |
| D10 | 卡片是平面 `div + border`，无 Fluent 半透明层（layer）、无圆角规范、无浮层/遮罩层次 | [AppCard.vue:6](gui/src/ui/windows/AppCard.vue#L6) | 界面"平"、"闷" |
| D11 | 窗口无 Mica、无背景色配置（启动白闪）；最小 480×360 小于可用布局下限 | [tauri.conf.json:13-22](gui/src-tauri/tauri.conf.json#L13-L22) | 无 Win11 质感；窄窗口布局挤压 |
| D12 | 二级文字用 `opacity-60/50/40` 表达，对比度不可控（40% 前景在浅底上远低于 4.5:1） | InboxView.vue:52、SettingsView.vue:188 等 | 可读性与无障碍不达标 |
| D13 | 空状态纯文字两行，无图标无动作 | [AppEmptyState.vue](gui/src/ui/windows/AppEmptyState.vue) | 页面空洞 |
| D14 | 字体栈首项 `"Segoe UI Variable"` 不是有效家族名（Win11 实际家族为 `Segoe UI Variable Text/Display/Small`），实际回退到旧 Segoe UI | [tokens.css:33-34](gui/src/styles/tokens.css#L33-L34) | 拿不到 Win11 的字形与光学尺寸 |
| D15 | 无状态栏；版本号挤在导航角落；设备 ID 只在 bootstrap 里，界面无展示 | AppShell.vue:19 | 缺少 Argus 式"底部信息带"的完成感 |
| D16 | 拖拽发送只有事件通路，窗口/发送页**没有任何拖放视觉 affordance** | init.ts:39-49、TransferView.vue:85 | 用户不知道可以拖 |

---

## 3. Argus 设计语言提取（参考分析）

Argus 用 GPUI 原生绘制，Hermod 用 WebView，**框架不可迁移，设计语言可迁移**。以下参数来自其公开仓库（路径相对 `target/argus-ref/`），并与 WinUI/Fluent 公开规范一致。

### 3.1 窗口解剖

来源：`docs/design/window.md`、`docs/architecture/frontend.md`、`resources/theme.json`。

```text
┌────────────────────────────────────────────────────────────┐
│ 标题栏 48px：图标+名称 │ 搜索框(宽30%,≤480px) │ 置顶 最小化 最大化 关闭 │  ← caption 按钮 46×32，贴右上
├────────────────────────────────────────────────────────────┤
│ 页面栏：导航标签(选中=16×3 强调色下划线) │ 页面控件/更多菜单        │
├────────────────────────────────────────────────────────────┤
│ 概况带（大数字+迷你曲线卡片）/ 页面内容（卡片层）                  │
├────────────────────────────────────────────────────────────┤
│ 状态栏：版本徽章 · 统计信息            刷新频率 · 暂停 · 权限徽章   │
└────────────────────────────────────────────────────────────┘
```

- 标题栏其余区域注册为拖动区，双击最大化；窗口按钮走系统原生命中，**保留贴靠布局**。
- 默认 1000×680，最小客户区 640×480（取常见贴靠区域最窄一档）。
- 导航默认顶部标签，可切侧边；侧边默认仅图标，☰ 展开，可拖宽。**Hermod 按原计划保留左侧 NavigationView**（5 个页面、Windows 设置式布局），吸收其指示器与动效参数即可。
- 窄窗口紧凑分级：先图标化 → 控件换行 → 标签换行；按实际可用空间判断，不按固定断点。

### 3.2 材质与层次

来源：`docs/design/window.md`、`resources/theme.json`。

| 层 | 浅色 | 深色 | 用途 |
| --- | --- | --- | --- |
| 窗口底 | Mica（Win11 22H2+，build ≥ 22621）；否则实色 `#f3f3f3` | Mica；否则 `#202020` | 窗口背景，随壁纸/主题 |
| `layer` 卡片层 | `rgb(255 255 255 / .50)` | `rgb(255 255 255 / .035)` | 页面卡片、设置行 |
| `layer-strong` | `rgb(255 255 255 / .78)` | `rgb(255 255 255 / .06)` | 需要更实的卡片/表头 |
| `control` 控件底 | `rgb(255 255 255 / .72)` | `rgb(255 255 255 / .06)` | 按钮/输入框/下拉底 |
| `flyout` 浮层 | `rgb(250 250 252 / .90)` | `rgb(40 41 48 / .92)` | 菜单/下拉/提示/Toast |
| `scrim` 遮罩 | `rgb(0 0 0 / .28)` | `rgb(0 0 0 / .45)` | 对话框遮罩 |
| `stroke` 描边 | `rgb(0 0 0 / .075)` | `rgb(255 255 255 / .07)` | 卡片/浮层 1px 边框 |
| `stroke-strong` | `rgb(0 0 0 / .14)` | `rgb(255 255 255 / .12)` | 需要更明确的边界 |

关键取舍（直接照搬到 WebView 同样成立）：

- **浮层靠背景+边框分层，统一关闭投影**；只有对话框用遮罩+投影。半透明面上画投影在部分 NVIDIA 环境会出光晕/闪白。
- **不用 backdrop-filter 模糊**：浮层用高不透明度实色透底（.90/.92），性能与兼容性都更好。
- 云母窗口的文字按窗口底色预合成边缘（GPUI 专属优化，WebView 由 Chromium 自动处理，无需迁移）。

### 3.3 色板（语义角色）

来源：`resources/theme.json`（light/dark 两节）。**Hermod 不硬编码这些值**——它们只用于：① 无系统值时的回退参考；② 校验派生公式的观感。系统色派生规则见 §4.1。

| 角色 | 浅色 | 深色 | 说明 |
| --- | --- | --- | --- |
| accent | `#0067c0` | `#4cc2ff` | 系统强调色（Hermod 从 WinRT 读） |
| on-accent | `#ffffff` | `#00213b` | 强调色上的文字（按亮度选黑/白） |
| ink / ink-2 / ink-3 | `#1b1c22` / `#5b5f6d` / `#8e92a0` | `#f1f2f6` / `#a9adbb` / `#6f7384` | 一级/二级/三级文字 |
| hover / hover-strong / press | 黑 4% / 6% / 7% | 白 4.5% / 8% / **3%** | 注意深色 press 比 hover **更暗**（叠加减少） |
| danger / on-danger | `#c42b1c` / `#ffffff` | `#ff6a5c` / `#2a0400` | 破坏性操作 |
| scroll-thumb / hover | 黑 22% / 38% | 白 20% / 34% | 滚动条 |

### 3.4 字体与排版

来源：`resources/theme.json`、`docs/architecture/frontend.md#缩放与排版`。

- 基准 **13px**，正文行高 **1.4**；界面字体 `Segoe UI Variable Text` → `Segoe UI` → `Microsoft YaHei UI`；大数字用 `Segoe UI Variable Display`（光学尺寸）；等宽 `Cascadia Mono` → `Cascadia Code` → `Consolas`。
- 字号角色：页面标题 **26**、概况大数字 **34**、指标数字 **20**、正文 13、辅助 12；选中标签/分组标题字重 **500**。
- **全局启用等宽数字 `tnum`**：所有刷新的数字（进度、速度、大小、计数）位数变化不抖动。
- 标题与辅助文字按基准字号比例缩放（支持界面缩放设置）。

### 3.5 圆角与描边

来源：`frontend/theme.rs:298-299`、`frontend/widgets.rs:432-479`。

| 元素 | 圆角 |
| --- | --- |
| 对话框 / 菜单 / 通知 / 卡片（radius_lg） | **8px** |
| 分段控件选项 | 4px（内层 3px） |
| 键盘焦点框 | 7px，2px 描边 |
| 选中竖条 | 2px |
| 按钮 | 4px（Fluent 标准） |

描边统一 1px `stroke`；焦点框 2px 强调色。

### 3.6 选中与焦点（Fluent 的标志性细节）

来源：`docs/design/README.md`、`frontend/widgets.rs:435-454`。

- 列表选中行 = **强调色 15% 淡底 + 行首 3×16px 竖条**（圆角 2，垂直居中）。竖条才是状态判据：浅色下淡底/白底对比接近 1:1，**状态标记与相邻色对比 ≥ 3:1**，不单独靠淡底表示状态。
- 弹出列表当前项只加竖条，不加淡底。
- 开关开启用强调色描边；键盘焦点用焦点框（不是 hover 底色）。
- 分段控件选中项 = 凸起面（control-checked）+ 1px stroke 环 + 浅色下 0/1/2 微投影。

### 3.7 动效参数（可直接移植到 CSS）

来源：`resources/theme.json`、`docs/design/window.md`、`docs/architecture/frontend.md#对话框与输入`、`docs/guide/settings/animation.md`。

| 场景 | 时长 | 曲线 | 备注 |
| --- | --- | --- | --- |
| 通用中速 `t-med` | **167ms** | ease-out `cubic-bezier(0.1,0.9,0.2,1)` | 悬停、展开、高度过渡 |
| 通用慢速 `t-slow` | **250ms** | 同上 | 页面、指示器 |
| 页面切换 | 250ms | ease-out cubic | **只滑入不淡入**；方向按导航顺序；从新页面首帧起计时 |
| 导航指示器移动 | 250ms | ease-out | 16×3 竖条/下划线滑动 |
| 对话框打开 | 250ms | `cubic-bezier(0,0,0,1)` | 缩放 **96%→100%**；前 **83ms 线性淡入** |
| 对话框关闭 | 167ms | 同上 | 缩向 96%；100ms 线性淡出后移除 |
| 遮罩 | 167ms | linear | 嵌套对话框共用遮罩，反向从当前值继续 |
| 下拉打开 | 167ms | 减速 | 从控件一侧**裁剪展开**，不淡入 |
| 下拉关闭 | 83ms | 匀速 | 裁剪收起，不淡出（避免半透明闪白） |
| 菜单关闭 | 0 | — | 直接消失，不播退出动画 |
| 展开器高度 | 167ms | Fluent 移动曲线 | 内容淡入淡出+滑动，相邻卡片随动不跳 |
| 滚轮滑行 | ~170ms 停稳 | 临界阻尼弹簧 | 触控板越界回弹；关闭动画时直接到位 |
| 详情面板 | 原位淡入淡出 | — | 不滑动，连续切换不闪烁 |

- 全部动效**跟随 Windows"动画效果"设置**，可独立关闭；关闭后一切立即出现/消失。
- 微动效只做一次性整体变换并回静止态，不做循环动效。

### 3.8 组件与信息模式

来源：`docs/guide/settings.md` 与设置页截图、`docs/design/README.md`。

- **设置页**：左侧分组导轨（顶部搜索框，图标+名称，选中=强调色竖条+淡底）；右侧**每个设置项一张卡片行**：`图标 │ 标题+描述（两级文字） │ 控件（右对齐）`；内容最宽 **960px** 居中，窄窗占满。功能关闭时从属设置收起只留开关。
- **分段控件**表达互斥少量选项（主题：跟随系统/浅色/深色）。
- **InfoBar**（操作提示/警告）：图标+文字+关闭按钮，页面内嵌。
- **概况带**：大号数字+单位+迷你趋势，先分配读数位置再用剩余空间画图。
- **状态栏**：版本徽章+运行统计；右侧放刷新/暂停等全局状态。
- **徽章/标签**：状态（未响应/已暂停/未签名）用小圆角标签，颜色语义化。
- 空状态、加载 shimmer、骨架屏齐备。

参考截图（本地快照，仅供对照，不入库）：

- [Argus 浅色主界面](target/argus-ref/docs/images/screenshot-light.png) / [深色](target/argus-ref/docs/images/screenshot-dark.png)
- [设置页浅色](target/argus-ref/docs/images/guide/settings-light.png)

---

## 4. Hermod 优化方案（映射到现有栈）

### 4.0 总原则

1. **架构不变**：Rust 仍是唯一状态拥有者；前端只经 bridge；`core`/`cli` 零改动；平台隔离不变（Win32/WinRT 代码只在 `platform/windows*.rs`）。
2. **token 驱动**：所有新视觉只消费 `--h-*` 语义变量；系统颜色仍是唯一颜色来源，Argus 色板只作回退参考。
3. **VFluent3 优先，自绘补位**：库有的组件（NavigationView/Expander/MessageBar/ComboBox/ProgressRing…）优先用库；库没有的（ContentDialog/Toast/分段控件/图标）按 Fluent 规范自绘薄封装。**不升级/不替换依赖**（库内嵌 Pinia 2 与旧 GSAP/Swiper 的约束见计划 §8）。
4. **双平台构建必须同时通过**：`features/` 只从 `@ui` 导入。本文新增的每个 `App*` 组件，必须同时在 `ui/windows/` 与 `ui/android/` 提供实现（Android 用 m3ui 映射或语义等价的最简实现），否则 `pnpm build:android` 会断。Android 视觉不在本次范围，但接口要补齐。
5. **动效可降级**：CSS transition/transform 实现；尊重 `prefers-reduced-motion`，并读取 Windows 动画设置（§4.6）；关闭后全部瞬时。
6. **无障碍不回归**：现有 AppSwitch 的"原生 checkbox + 视觉层"模式保留；新对话框/Toast 补齐焦点管理与 aria。
7. **i18n 同步**：新增用户可见文案同时进 `zh-CN.ts` 与 `en.ts`。

### 4.1 token 层重构（P0）

**Rust 侧 `platform/colors.rs`**：

- 修复 D3：真正读取并派生 `AccentLight1-3`/`AccentDark1-3`（WinRT `UISettings.GetColorValue` 已支持这些键），`accentLight`/`accentDark` 不再等于 accent。
- `ColorTokens` 扩展以下角色（serde camelCase，前端 `types.ts` 同步）：

| 新 token | 派生规则（从系统 accent/background/foreground 确定性派生） | 对标 Argus |
| --- | --- | --- |
| `ink2` | `mix(foreground, background, 0.35)` | ink-2 |
| `ink3` | `mix(foreground, background, 0.58)` | ink-3 |
| `layer` | 浅色 `rgba(255,255,255,.50)` / 深色 `rgba(255,255,255,.035)`（锚点白/黑按 mode） | layer |
| `layerStrong` | 浅 `.78` / 深 `.06` | layer-strong |
| `control` | 浅 `rgba(255,255,255,.72)` / 深 `rgba(255,255,255,.06)` | control |
| `controlHover` | 浅 `rgba(250,250,250,.55)` / 深 `rgba(255,255,255,.085)` | control-hover |
| `controlChecked` | 浅 `#ffffff` / 深 `rgba(255,255,255,.12)` | control-checked |
| `flyout` | 浅 `rgba(250,250,252,.90)` / 深 `rgba(40,41,48,.92)`（可由 background 微调） | flyout |
| `scrim` | 浅 `rgba(0,0,0,.28)` / 深 `rgba(0,0,0,.45)` | scrim |
| `stroke` / `strokeStrong` | 现有 outline 拆两档：`foreground` 4.5% / 12%（深色用白） | stroke / stroke-strong |
| `danger` / `onDanger` | 浅 `#c42b1c`/白，深 `#ff9964` 系/深底（现有 `--h-error` 升级为一对） | danger |
| `success` / `warning` / `info` | 语义状态色（Fluent 通信色，回退值见 §3.3 思路；深色提亮） | — |
| `scrollThumb` / `scrollThumbHover` | 前景 22%/38%（深色白 20%/34%） | scroll-thumb |
| `focus` | = accent | ring |

  派生保持现有 `mix()`/`luminance()` 工具与测试风格；`on_accent` 亮度阈值逻辑保留。所有派生加单元测试（明暗两色各断言关键角色）。
- `hover`/`pressed` 保留现有语义，但**深色 pressed 改为比 hover 更暗**（白 3% vs 4.5%），与 Fluent/Argus 一致。

**前端 `platform/colors.ts`**：

- `TOKEN_VARS` 补齐新角色。
- 新增 **VFluent3 桥接**（修复 D2）：把 accent hex 转成 `r, g, b` 三元组字符串，写入：
  - `--fv-primary-bgcolor: "R, G, B"`（库以 `rgb(var(...))` 消费，**不能带 `rgb()` 外壳**）
  - `--fv-primary-color: "R, G, B"`（输入框焦点下划线等）
  - 按需覆盖 `--fv-light-bgcolor*`/`--fv-dark-bgcolor*`/`--fv-*-border-color` 使库控件表面与系统 token 对齐。
  - 这些变量库定义在 `:root`，用 `document.documentElement.style.setProperty` 内联覆盖即可胜出。
- 设置 `root.style.colorScheme = mode`（让原生滚动条/表单控件跟随明暗）。

**`styles/tokens.css`**：

- 回退值重写为 §3.3 参考色板的 `light-dark()` 形式（仅无系统值时生效），补齐全部新角色。
- 字体栈修复 D14：`"Segoe UI Variable Text", "Segoe UI", "Microsoft YaHei UI", ...`；Display 角色单独类（§4.2）。
- 删除 `opacity-*` 表达文字等级的用法指引（§4.7）。

**`styles/platform/windows.css`**：删除无效的 `--fv-accent-default`，改为注释说明桥接在 `colors.ts` 运行时完成。

### 4.2 字号阶梯与数字（P0）

新增 `styles/typography.css`（或 tokens.css 内 utility 类），基准 13px、行高 1.4：

| 角色 | 字号/行高 | 字重 | 用途 |
| --- | --- | --- | --- |
| Caption | 12/16 | 400 | 元信息、提示、状态栏 |
| Body | 13/18（中文可 14/20） | 400 | 正文、列表项 |
| BodyStrong | 13/18 | 600 | 卡片标题、选中项 |
| Subtitle | 16/22 | 600 | 区块标题 |
| Title | 20/26 | 600 | 页面标题（替代现 text-xl） |
| TitleLarge | 26/32 | 600 | 设置分组大标题（可选） |
| Display | 34/40 | 600 | 传输码、概况大数字 |

- Display/Title 用 `font-family: "Segoe UI Variable Display", ...` + `font-optical-sizing: auto`。
- **`.tnum`（`font-variant-numeric: tabular-nums`）全局默认开启**（body 级），数字刷新不抖。
- **`.mono`**：`"Cascadia Mono", "Cascadia Code", Consolas, monospace`，用于传输码输入、SHA-256、设备 ID、日志。
- 页面标题统一 Title；卡片标题 BodyStrong；辅助文字 Caption + `--h-ink2/ink3`（不再用 opacity）。

### 4.3 窗口与壳（P1）

**窗口配置（`tauri.conf.json` + `platform/windows.rs`）**：

- 默认尺寸改 **1000×680**，最小 **640×480**（对标 Argus 的贴靠下限；现 480×360 放不下导航+内容）。
- 配置 `backgroundColor`（浅 `#f3f3f3` / 深 `#202020` 的启动近似值）消除启动白闪。
- **Mica 运行时门控**（不在 conf 里写死 transparent）：Rust 侧读 OS build（`RtlGetVersion`/`VerifyVersionInfo`，仅 `platform/windows.rs`），**build ≥ 22621（Win11 22H2）** 时调用 `window.set_effects(Some(mica))` 并按需 `set_background_color` 透明化；否则保持不透明 + 实色底。这与 Argus 的版本边界一致，避免 Win10/21H2 上透明窗口露桌面。
- 前端 body 背景：Mica 生效时用透明/半透明 token（`--h-background` 在 mica 模式下设为透明，卡片用 layer）；否则实色。由 `system-colors-changed` 事件附带 `backdrop: "mica" | "solid"` 字段驱动。
- **保留系统原生标题栏与 caption 按钮**（白拿贴靠布局、双击最大化、系统动画）。不做 Argus 式自绘标题栏——Hermod 没有全局搜索，自绘收益低、成本高（拖动区/命中/贴靠都要自己处理）。应用标识放导航头部（图标+Hermod+版本）。

**导航壳（`AppShell.vue` 重写）**：

- 首选 **`FvNavigationView`**（库自带选中指示器滑动：其实现含 `currentTop/currentHeight/timer.slider`）；若其 API/样式与 token 冲突难以驯服，则自绘 Fluent 导航：
  - 左侧 240–280px，`--h-surface-alt`/透明底；头部应用图标+名称；底部设置/诊断按 Fluent 惯例沉底（`setting` 槽）。
  - 每项：Segoe Fluent Icons 图标 + 标签；选中 = 强调色 15% 淡底 + **3×16 竖条**（§3.6）；hover/pressed 用 token。
  - 指示器滑动 250ms `cubic-bezier(0.1,0.9,0.2,1)`（单个绝对定位竖条按选中项 offset 做 transform 过渡）。
  - 窄窗（<640 内容区）自动收为仅图标栏（对标 Argus 侧栏收窄）。
- 图标用系统字体 **Segoe Fluent Icons**（Win10 回退 Segoe MDL2 Assets），新建 `AppIcon`（CSS font-family + 码点），不引第三方图标库。导航码点示例（以微软字形表为准）：传输 `E8AB`、收件箱 `E715`、设备 `E772`、设置 `E713`、诊断 `E756`。
- **页面切换过渡**：`<router-view v-slot>` + `<Transition>`，250ms ease-out cubic，**只位移不淡入**（enter-from 按导航顺序 ±24px translateX）；离开页绝对定位避免布局跳。从托盘/二次启动聚焦等"窗口刚出现"场景直接就位（对标 Argus `PageInPlace`）。
- **状态栏**（新增，窗口底部 28–32px，stroke 上边框，Caption/ink2）：左 = 版本徽章 `v0.5.0` + 设备 ID 短码（mono，可复制）；右 = 传输状态点+文字（空闲/等待/传输中…）+ 收件箱计数。数据全部来自现有 store，无新后端。

### 4.4 组件层升级（P0–P2）

约定：所有组件只消费 token；高度/圆角/间距按 Fluent：按钮高 32、圆角 4、水平内边距 12；卡片圆角 8、内边距 16；浮层圆角 8 + 1px stroke。

| 组件 | 现状 | 方案 |
| --- | --- | --- |
| **AppButton** | variant 失效（D1） | 用 FvButton 的样式 props 真实映射变体：`primary` = `background: var(--h-accent)`、`foreground: var(--h-on-accent)`、无边框；`secondary` = `background: var(--h-control)`、`borderColor: var(--h-stroke-strong)`、`borderWidth: 1`；`text` = 透明底、hover `--h-hover`；新增 `danger` = `--h-danger`/`--h-on-danger`。`borderRadius: 4`。pressed 用 `--h-pressed` 叠加；focus-visible 2px 强调色焦点框（圆角 7）。若 FvButton 的 hover/reveal 与 token 冲突，退化为自绘 `<button>` + token 类（保留库的 reveal 可选）。 |
| **AppCard** | 平面 div（D10） | `background: var(--h-layer)`、`border: 1px var(--h-stroke)`、`radius 8`；可选 `strong`（layerStrong）与 `header` 槽（BodyStrong 标题 + 右侧动作）。 |
| **AppDialog**（新） | 无（D5） | ContentDialog 风格自绘：Teleport 遮罩（`--h-scrim`，167ms linear）+ 居中面板（flyout 底、radius 8、stroke、标题 Subtitle、正文 Body、 footer 右对齐按钮）。打开 96%→100% 250ms `cubic-bezier(0,0,0,1)` + 83ms 线性淡入；关闭 167ms/100ms。焦点陷阱、Esc 关闭、关闭后焦点还原、`role=dialog aria-modal`。提供 `danger` 变体（确认按钮 danger）。**替换所有 window.confirm；设备删除必须接确认**。 |
| **AppToast**（新） | 无（D6） | 右上角堆叠（标题栏下方），flyout 底+stroke、radius 8、**无投影**；167ms 滑入+淡入，4s 自动消失（hover 暂停）；severity（success/error/info/warning）图标+色条；`role=status`/`alert`。全局 `toast()` composable。**替换所有 console.error/info 的用户可见路径**（导出成功/失败、改名失败、信任保存失败、复制成功等）。 |
| **AppInfoBar** | 无 | 直接用 **FvMessageBar**，severity 色映射到 token；用于页面内持久提示（信任未配置、传输失败详情、收件箱导出说明），可关闭。 |
| **AppTextField** | 基本可用 | 保留 FvTextField；标签 Body（非 xs/opacity）；焦点下划线经 `--fv-primary-color` 桥接生效；新增 `error` 态（danger 下划线+Caption 错误文字）与 `mono` 选项（传输码/指纹）。 |
| **AppSelect**（新） | 原生 select（D7） | **FvComboBox**（或 FvDropDown）映射；选项面板走 flyout token、裁剪展开 167ms/收起 83ms（§3.7）。替换设置页全部 `<select>`。 |
| **AppSegmented**（新） | 无 | 自绘分段控件：track = control 底 + stroke，选中项 = controlChecked 凸起面 + 1px stroke 环 + 浅色微投影（0 1px 2px 黑 8%），选项圆角 4；用于语言（跟随系统/中文/English）等互斥少量选项。 |
| **AppExpander** | 原生 details（D7） | **FvExpander**；高度 167ms Fluent 曲线，内容淡入+滑动，相邻卡片随动。用于高级网络设置、SHA 详情。 |
| **AppSwitch** | 模式正确 | 保留原生 checkbox+a11y 结构；视觉对齐 token（开启=accent 底/描边，关闭=ink3 描边）。 |
| **AppProgress** | FvProgressBar | 保留；不确定态改 **FvProgressRing**（小环）或库 loading 条；确定态宽度变化加 ≤100ms linear 过渡（与 Rust 100ms 节流对齐，不卡顿不追帧）。 |
| **AppEmptyState** | 纯文字（D13） | AppIcon（48px，ink3）+ Title 级标题 + Caption 说明 + 可选动作按钮；垂直居中。 |
| **AppBadge**（新） | 手画 span | 小圆角标签：设备 active=success 淡底+深字、pending=warning 淡底；传输 phase 同映射；状态色对比 ≥3:1。 |
| **AppIcon**（新） | 无 | Segoe Fluent Icons 字体封装，`size`/`color` props，aria-hidden。 |

### 4.5 五页重设计（P2–P3）

通用：内容列居中，传输/收件箱/设备最宽 **720–800px**，设置 **960px**（对标 Argus）；页面标题 Title；卡片间距 8–12；所有列表行 hover = `--h-hover`，选中/当前 = 15% 淡底+竖条。

**传输页**（核心页，重点打磨）：

```text
传输（Title）
┌ 发送卡片 ────────────────────────────────┐
│ ┌ 拖放区：虚线 stroke、radius 8、≥120px ┐ │
│ │  上传图标 + "拖拽文件到此处，或点击选择"  │ │
│ └────────────────────────────────────┘ │
│ [已选文件 chip：文件图标 名称 大小 ×]      │
│ 配对开关                        [选择文件] [发送(primary)] │
└────────────────────────────────────────┘
┌ 接收卡片 ────────────────────────────────┐
│ 传输码输入（mono）  配对开关   [接收(primary)] │
└────────────────────────────────────────┘
┌ 状态卡片（有任务时滑入） ───────────────────┐
│ phase 徽章 + 文件名                        │
│ waiting：传输码 Display 大字 + [复制]（复制后变✓） │
│ transferring：进度条 + tnum "12.3 MB / 64 MB · 8.2 MB/s" │
│ completed：success InfoBar + "查看收件箱" 动作 │
│ failed：error InfoBar + 重试；busy 时 [取消(secondary)] │
└────────────────────────────────────────┘
```

- 拖放区 dragover = accent 描边 + accent 8% 淡底（修复 D16）；drop 后 chip 淡入。
- 传输码：Display 字号、字距略宽、`user-select: all`；复制按钮图标化（E8C8），成功后图标变 CheckMark（E73E）1.5s + Toast。
- 状态卡出现/消失用 167ms 高度+淡入过渡（不再瞬移，修复 D9）。

**收件箱**：

- 列表行（44–48px）：文件类型图标 │ 名称（Body，truncate）+ 元信息 Caption（大小 · 时间，ink2）│ 右侧图标按钮（导出 E838 / 删除 E74D，ink2→hover ink，带 tooltip+aria-label）。
- SHA-256：mono Caption 截断，点击复制（Toast 反馈）；或收进行展开器。
- 删除 → AppDialog（danger 确认）；导出成功/失败 → Toast（修复 D5/D6）。
- 行增删用 `<TransitionGroup>` 167ms 淡入+位移。
- 空状态：收件箱图标 + "还没有收到文件" + "去接收" 动作（跳传输页）。

**设备**：

- 行：首字母圆形头像（accent 15% 底 + accent 字）│ 名称 + 状态徽章 │ ID mono Caption │ 动作（发送 E724[仅 active] / 改名 E70F / 删除 E74D）。
- 改名：行内 AppTextField + 确认/取消图标按钮（Enter 提交、Esc 取消）。
- 删除 → AppDialog danger（修复"无确认"）。
- 空状态：设备图标 + "还没有配对设备" + 说明（去传输页勾选配对）。

**设置**（P3，对标 Argus 设置页）：

- 左侧分组导轨：基本 / 服务器信任 / 网络调优 / 关于与重置；图标+名称，选中竖条+淡底；顶部可选搜索框（过滤设置项，Ctrl+F 聚焦）。
- 右侧**每设置项一张卡片行**：`图标 │ 标题(BodyStrong)+描述(Caption ink2) │ 控件右对齐`。
- 语言：**AppSegmented 三选**（跟随系统/中文/English），修复 D7 的"无法跟随系统"。
- 信任：服务器 URL 字段 + [获取指纹]（fetching 时按钮内 ProgressRing）→ 指纹 mono 只读展示 + [确认信任]；手动输入收进 AppExpander；成功 InfoBar/Toast，失败行内 danger 文字（不再 console）。
- 网络：四个 AppSelect 卡片行（IP 族/拥塞控制/链路 profile/流数）+ 只读调优摘要（mono Caption）收进 AppExpander。
- 重置：AppDialog 确认后执行；说明文字 Caption。

**诊断**：

- 工具栏：复制/清空（图标+文字）+ 条数徽章；自动滚动开关。
- 日志：mono 12px，按级别前缀着色（WARN=warning、ERROR=danger，其余 ink2）；渲染上限（如最近 200 条 + "加载更多"），避免 500 条全量重排。
- 空状态：终端图标 + "暂无日志"。

### 4.6 动效与反馈规范（统一表）

实现：CSS transition/animation + Vue Transition；**只动 transform/opacity**（高度过渡用 grid-rows 或 FLIP，避免 layout 动画卡顿）。

| 触发 | 动效 | 参数 |
| --- | --- | --- |
| 页面切换 | 滑入（不淡入） | 250ms ease-out cubic |
| 导航指示器 | 位移 | 250ms `cubic-bezier(0.1,0.9,0.2,1)` |
| 对话框开/关 | 缩放+淡入 / 缩+淡出 | 250/83ms 开，167/100ms 关，`cubic-bezier(0,0,0,1)` |
| 遮罩 | 透明度 | 167ms linear |
| 下拉/组合框面板 | 裁剪展开/收起 | 167ms 减速 / 83ms 匀速 |
| 菜单/Tooltip 关闭 | 瞬时 | 0 |
| 展开器/状态卡高度 | 高度+内容淡入滑 | 167ms Fluent 曲线 |
| 列表增删 | 淡入+位移 | 167ms |
| Toast | 滑入+淡入 / 淡出 | 167ms / 100ms |
| 进度条宽度 | 宽度 | ≤100ms linear |
| hover/pressed | 底色 | 瞬时或 ≤83ms（Argus 悬停即改底色，不重建） |

降级链：`prefers-reduced-motion: reduce` → 全部 0ms；**Windows 动画设置**：Rust 侧 `SystemParametersInfo(SPI_GETCLIENTAREAANIMATION)`（仅 `platform/windows.rs`）读取，随 bootstrap/系统事件推送 `animationsEnabled`；设置页可加"界面动画"开关（默认跟随系统，对标 Argus）。关闭后所有过渡瞬时、滚动直接到位。

### 4.7 无障碍与对比度

- 文字等级一律用 `ink/ink2/ink3` token，**禁止 opacity 调文字**（修复 D12）；正文对比 ≥4.5:1，状态标记 ≥3:1（派生公式需校验，必要时加深 ink2）。
- 焦点：`:focus-visible` 2px accent 焦点框（圆角 7、offset 2）；导航/列表支持方向键；对话框焦点陷阱+还原；Toast `aria-live`。
- 图标按钮必须有 `aria-label` + tooltip；保留 AppSwitch 原生通路。
- 明暗两主题都要过一遍对比度（深色 accent 浅底上的文字用 on-accent 规则）。

### 4.8 性能与工程注意

- WebView2 下避免 `backdrop-filter`、大面积 box-shadow 动画；浮层用实色透底（§3.2）。
- 进度事件维持 Rust 100ms 节流；前端不再额外加 rAF 追帧。
- 日志/长列表限制渲染条数；`tnum` 消除数字抖动引起的重排。
- Mica 由 DWM 合成，前端透明底不增加绘制成本；但**透明窗口 + 不支持的系统 = 露桌面**，必须运行时门控（§4.3）。
- 新增组件补 Vitest 冒烟（变体渲染、对话框焦点、toast 队列）；`pnpm typecheck/test/build:windows/build:android` 全绿；`gui/src-tauri` 的 `cargo check/test/clippy` 全绿。

---

## 5. 分阶段实施与验收

| 阶段 | 内容 | 验收标准 |
| --- | --- | --- |
| **P0 视觉与反馈基础**（收益最大） | §4.1 token 重构（含 D2/D3 修复）+ §4.2 字号阶梯 + AppButton 变体 + AppDialog/AppToast 替换 confirm/console + AppCard 层次 | 主按钮明显突出；改系统强调色后按钮/进度/焦点色随之变；删除有 Fluent 确认框；操作失败有可见 Toast；明暗两色截图对比通过 |
| **P1 壳与动效** | Mica 门控 + backgroundColor + 尺寸；导航（FvNavigationView 或自绘）+图标+指示器；页面过渡；状态栏；AppIcon | Win11 22H2+ 见 Mica，Win10 实色不露桌面；导航选中滑动 250ms；切页滑入；状态栏显示版本/设备/任务态 |
| **P2 页面重设计** | 传输/收件箱/设备三页 + 空状态 + 徽章 + 拖放 affordance | 拖放有视觉反馈；传输码大字+复制反馈；列表行 hover/动作齐备；空状态有图标有动作 |
| **P3 设置 overhaul + 收尾** | 设置分组导轨+卡片行+分段语言+Expander；诊断页；a11y 审计；动画降级；窄窗紧凑 | 语言可回"跟随系统"；高级设置展开动画；640px 窄窗可用；reduced-motion 全瞬时；对比度达标 |

每阶段验证：`pnpm typecheck && pnpm test && pnpm build:windows && pnpm build:android`；`gui/src-tauri` 内 `cargo check && cargo test && cargo clippy -- -D warnings`；手工清单：明/暗、100%/150% DPI、640px 窄窗、Win10 回退、系统动画关闭、键盘走查。根 workspace 门禁（`cargo fmt/test/clippy`）不受影响。

---

## 6. 风险与边界

- **VFluent3 驯服成本**：`FvNavigationView` 等组件 props 类型为 `any`、内部自带主题与 Pinia 2；实施时先做最小 spike 验证 token 覆盖与指示器行为，驯服不了就按 §4.3/§4.4 自绘薄封装（Fluent 规范公开，自绘可控）。不升级依赖。
- **Mica 兼容性**：仅 Win11 22H2+；透明化必须运行时门控并在 Win10 实机/虚拟机验证回退；WebView2 版本差异需实测。
- **双平台接口**：新 App* 组件必须同步补 `ui/android/`，否则 Android CI 断（§4.0-4）。
- **AGPL 边界**：只参考设计参数与模式，不复制 Argus 代码/资产；色值回退参考同源 Fluent 公开规范。
- **系统色唯一来源不变**：Argus 静态色板仅作回退与观感校验，不硬编码品牌色（计划 §2.4）。
- **功能边界不变**：单任务、无托盘、无安装包等原非目标继续有效；本方案不加功能。

---

## 附录 A：Argus 参考文件索引（快照 `target/argus-ref/`）

| 主题 | 文件 |
| --- | --- |
| 设计原则 | `docs/design/README.md` |
| 窗口材质/标题栏/遮罩/浮层 | `docs/design/window.md` |
| 色板/字体/布局/动效时长 | `resources/theme.json` |
| 语义角色映射/圆角/等宽数字 | `src-gpui/src/frontend/theme.rs` |
| 选中竖条/分段面/焦点框 | `src-gpui/src/frontend/widgets.rs`（`SELECTED_TINT`、`selection_mark`、`segment_face`） |
| 对话框/页面切换/滚动/下拉时序 | `docs/architecture/frontend.md` |
| 设置页布局 | `docs/guide/settings.md` + `docs/images/guide/settings-*.png` |
| 外观/动画设置语义 | `docs/guide/settings/appearance.md`、`animation.md` |

刷新快照：`python target/fetch_argus.py`（经 127.0.0.1:10808 SOCKS5，stdlib 实现，见脚本注释）。

## 附录 B：Hermod 待改文件清单

| 文件 | 改动 |
| --- | --- |
| `gui/src-tauri/src/platform/colors.rs` | 扩展 ColorTokens、修复 accentLight/Dark、动画设置读取（可选） |
| `gui/src-tauri/src/platform/windows.rs` | Mica 门控、build 检测、SPI 动画设置 |
| `gui/src-tauri/src/lib.rs` | set_effects/backgroundColor 装配 |
| `gui/src-tauri/tauri.conf.json` | 尺寸/backgroundColor |
| `gui/src/bridge/types.ts` | ColorTokens 新字段、backdrop/animationsEnabled |
| `gui/src/platform/colors.ts` | 新 token 映射 + VFluent3 三元组桥接 + colorScheme |
| `gui/src/styles/tokens.css`、`platform/windows.css`、新增 `typography.css` | 回退值/字体/字号阶梯/tnum/mono |
| `gui/src/ui/windows/*` | AppShell/AppButton/AppCard/AppEmptyState 重写；新增 AppDialog/AppToast/AppInfoBar/AppSelect/AppSegmented/AppExpander/AppBadge/AppIcon |
| `gui/src/ui/android/*` | 新组件的 m3ui/最简等价实现（保 build:android） |
| `gui/src/features/*` | 五页按 §4.5 重设计 |
| `gui/src/i18n/locales/{zh-CN,en}.ts` | 新文案 |
| `gui/src/tests/*` | 新组件冒烟测试 |

---

## 7. 实施记录（2026-12-24）

本轮按本文档落地了 **P0/P1 布局与视觉基础 + P2/P3 的页面布局**（未改 `core`/`cli` 与 Rust 代码）：

**已完成**

- **token 与排版**：`tokens.css` 增补 ink2/ink3、layer/control/flyout/scrim、stroke、danger/success/warning/info、accent-soft、滚动条、焦点与动效 token；新增 `typography.css`（13px 基准阶梯、标题/正文/说明、`tnum`、页面与卡片布局工具类、滑动过渡）；字体栈修正为 `Segoe UI Variable Text`；全局滚动条、`focus-visible`、`prefers-reduced-motion`。
- **系统色**：新增 `platform/derive.ts` 纯函数派生（补全 accentLight/Dark，派生全部语义角色，单测覆盖），`platform/colors.ts` 写入 CSS 变量并桥接 VFluent3 的 `--fv-primary-bgcolor`/`--fv-primary-color`（原 `--fv-accent-default` 无效已删除）；启动首帧仍有 `light-dark()` 回退。系统色仍是唯一颜色来源。
- **组件**：重写 AppButton（primary/secondary/outline/text/danger 真实生效）、AppCard（layer/stroke/8px 圆角/标题与动作槽）、AppTextField（mono/error/autofocus）、AppSwitch（Fluent 轨道，保留原生 checkbox 无障碍通路）、AppProgress（确定/不确定动画）、AppEmptyState（图标化）；新增共享组件 AppDialog、AppToastHost+toast、AppSegmented、AppSelect、AppExpander、AppBadge、AppIcon（内联 SVG）；Android 适配层补齐同名导出与接口。
- **窗口壳**：左侧 Fluent NavigationView（应用标识、图标、选中淡底+3×16 竖条滑动指示器、窄窗自动收窄为图标栏）、页面滑入过渡（250ms，按导航方向，不淡入）、底部状态栏（版本/设备 ID 可复制/传输状态点/收件箱计数）。窗口默认尺寸改为 1000×680、最小 640×480。
- **页面**：传输页（双卡片并排、拖放区、文件 chip、大号传输码+复制反馈、状态卡片过渡、成功/错误 InfoBar）；收件箱（行布局、图标动作、SHA 可复制、删除对话框、Toast、空状态动作）；设备（首字母头像、状态徽章、行内改名、删除确认对话框）；设置（左侧分组导航、卡片行布局、语言分段控件可回“跟随系统”并持久化、信任表单草稿回填、网络下拉/展开器、重置确认）；诊断（工具栏、条数徽章、行号与级别着色、空状态）。
- **反馈与持久化**：用户可见失败改为 Toast（不再静默 `console.error`）；删除收件箱/设备/恢复默认使用 AppDialog 确认；`setLocale(null)` 清除 localStorage 覆盖并随 Rust 设置持久化；设置页在 bootstrap 前后正确回填信任草稿。
- **依赖取舍**：VFluent3 运行时不再在 Windows 入口加载（其样式为旧版 Fluent、固定浅灰表面且整包约 1.7MB），组件改由本适配层直接消费 `--h-*` token 实现 Fluent 外观；`package.json` 依赖保留未动。Windows 产物由 CSS 1074KB / JS 753KB 降至约 38.6KB / 204KB。
- **验证**：`pnpm typecheck` 通过；Vitest 12 项通过（沙箱内用 `--pool=threads`，因默认 forks 子进程被限制）；`pnpm build:windows` 与 `pnpm build:android` 通过；用无头 Edge 对 5 个页面做了深色布局截图核对（`target/shot-*.png`，gitignored）。

**尚未实施（后续迭代）**

- **Mica 窗口材质**：需要 Tauri 窗口特效能力与 Windows 11 build 22621+ 运行时门控，并保留 Win10 实色回退；需真实窗口验证，不在本轮无头环境内冒险。
- **Windows“动画效果”设置联动**：目前仅响应 `prefers-reduced-motion`；`SPI_GETCLIENTAREAANIMATION` 读取与设置页动画开关待 Rust 侧补充。
- **Rust 侧 ColorTokens 扩展**：当前新语义角色由 `platform/derive.ts` 从前端收到的系统色派生（结果一致，系统色仍是唯一来源）；是否下沉到 Rust 可按后续需要决定。
- **Android 端视觉细化**：仅保证统一组件接口与 `build:android` 通过，Material 3 的页面级重设计未做。
- **设置分组滚动高亮**：分组导航目前点击跳转并高亮，滚动跟随（IntersectionObserver）未做。

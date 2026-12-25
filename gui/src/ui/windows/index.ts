import type { App } from "vue";

import "../../styles/platform/windows.css";

export { default as AppShell } from "./AppShell.vue";
export { default as AppButton } from "./AppButton.vue";
export { default as AppTextField } from "./AppTextField.vue";
export { default as AppSwitch } from "./AppSwitch.vue";
export { default as AppProgress } from "./AppProgress.vue";
export { default as AppCard } from "./AppCard.vue";
export { default as AppEmptyState } from "./AppEmptyState.vue";

// 跨平台共享的 Fluent 风格基础组件（Android 适配层同构导出）。
export { default as AppIcon } from "../shared/Icon.vue";
export { default as AppBadge } from "../shared/Badge.vue";
export { default as AppDialog } from "../shared/Dialog.vue";
export { default as AppSegmented } from "../shared/Segmented.vue";
export { default as AppSelect } from "../shared/Select.vue";
export { default as AppExpander } from "../shared/Expander.vue";
export { default as AppToastHost } from "../shared/ToastHost.vue";
export { default as AppPageHeader } from "../shared/PageHeader.vue";
export { toast } from "../shared/toast";
export type { ToastTone } from "../shared/toast";
export type { IconName } from "../shared/icons";

/**
 * Windows UI 适配层初始化。
 *
 * VFluent3 的组件样式是旧版 Fluent（固定浅灰表面、0.6s 悬停过渡、无完整
 * 语义 token），无法随系统亮度/强调色切换，且整包约 1.7MB。现由本适配层的
 * 组件直接消费 `--h-*` 语义 token 实现同源 Fluent 设计；依赖保留在
 * package.json 中，不再在运行时加载。
 */
export function installUI(_app: App): void {
  // 无全局组件需要注册；组件均通过 `@ui` 显式导出。
}

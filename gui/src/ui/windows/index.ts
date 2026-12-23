import type { App } from "vue";

import FvComponentPlugins from "@creatorsn/vfluent3";
import "@creatorsn/vfluent3/style.css";
import "../../styles/platform/windows.css";

export { default as AppShell } from "./AppShell.vue";
export { default as AppButton } from "./AppButton.vue";
export { default as AppTextField } from "./AppTextField.vue";
export { default as AppSwitch } from "./AppSwitch.vue";
export { default as AppProgress } from "./AppProgress.vue";
export { default as AppCard } from "./AppCard.vue";
export { default as AppEmptyState } from "./AppEmptyState.vue";

/** 安装 Windows UI 适配层（VFluent3 全局组件）。 */
export function installUI(app: App): void {
  app.use(FvComponentPlugins);
}

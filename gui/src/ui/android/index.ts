import type { App } from "vue";

import { createM3UI } from "@m3ui-vue/m3ui-vue";
import "@m3ui-vue/m3ui-vue/styles";
import "../../styles/platform/android.css";

export { default as AppShell } from "./AppShell.vue";
export { default as AppButton } from "./AppButton.vue";
export { default as AppTextField } from "./AppTextField.vue";
export { default as AppSwitch } from "./AppSwitch.vue";
export { default as AppProgress } from "./AppProgress.vue";
export { default as AppCard } from "./AppCard.vue";
export { default as AppEmptyState } from "./AppEmptyState.vue";

/** 安装 Android UI 适配层（m3ui 插件；明暗/动态色阶段 2 由 Kotlin 桥接）。 */
export function installUI(app: App): void {
  app.use(createM3UI({ persistPalette: false }));
}

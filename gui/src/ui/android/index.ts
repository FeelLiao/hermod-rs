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

// 与 Windows 适配层同构的共享组件（功能页只从 @ui 导入）。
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

/** 安装 Android UI 适配层（m3ui 插件；明暗/动态色经 Kotlin 桥接）。 */
export function installUI(app: App): void {
  app.use(createM3UI({ persistPalette: false }));
}

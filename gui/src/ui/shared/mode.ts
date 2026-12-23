import { reactive } from "vue";

import type { Platform } from "@/stores/app";

export type UIMode = "light" | "dark";

/** 系统 colors 事件驱动；VFluent3/m3ui 的 theme 参数从这里取。 */
export interface ModeStore {
  mode: UIMode;
  platform: Platform;
}

export const modeStore: ModeStore = reactive({
  mode: "light",
  platform: __HERMOD_PLATFORM__,
});

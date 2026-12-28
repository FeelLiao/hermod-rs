import { reactive } from "vue";

export type Platform = "windows" | "android";

export interface AppStore {
  platform: Platform;
  version: string;
  deviceId: string | null;
  bootstrapped: boolean;
}

/** 编译期常量兜底；bootstrap 后以 Rust 下发的值为准。 */
export const appStore: AppStore = reactive({
  platform: __HERMOD_PLATFORM__,
  version: "0.5.3",
  deviceId: null,
  bootstrapped: false,
});

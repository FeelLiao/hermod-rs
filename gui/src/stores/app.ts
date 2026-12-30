import { reactive } from "vue";
import { version } from "../../package.json";

export type Platform = "windows" | "android";

export interface AppStore {
  platform: Platform;
  requiresPicker: boolean;
  version: string;
  dataDirectory: string | null;
  deviceId: string | null;
  bootstrapped: boolean;
}

/** 编译期常量兜底；bootstrap 后以 Rust 下发的值为准。 */
export const appStore: AppStore = reactive({
  platform: __HERMOD_PLATFORM__,
  requiresPicker: __HERMOD_PLATFORM__ === "android",
  version,
  dataDirectory: null,
  deviceId: null,
  bootstrapped: false,
});

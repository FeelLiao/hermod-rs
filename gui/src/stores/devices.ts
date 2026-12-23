import { reactive } from "vue";

import type { DeviceInfo } from "@/bridge/types";

export const devicesStore = reactive({
  devices: [] as DeviceInfo[],
});

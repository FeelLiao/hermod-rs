import { computed, reactive } from "vue";

import { appStore } from "./app";
import { i18n } from "@/i18n";
import type { DeviceInfo } from "@/bridge/types";

export const devicesStore = reactive({
  devices: [] as DeviceInfo[],
});

// Only explicitly paired contacts can be targeted for delivery.
export const deviceIdUnavailable = computed(() => appStore.bootstrapped && !appStore.deviceId);
export const activeDevices = computed(() => deviceIdUnavailable.value
  ? [] : devicesStore.devices.filter(device => device.state === "active"));

export function peerLabel(id: string): string {
  const name = activeDevices.value.find(device => device.id === id)?.name.trim();
  return `${name || i18n.global.t("about.device")} · ${id.slice(0, 8)}`;
}

export const deviceOptions = computed(() => [
  { value: "", label: i18n.global.t("transfer.yourCode") },
  ...activeDevices.value.map(({ id }) => ({ value: id, label: peerLabel(id) })),
]);

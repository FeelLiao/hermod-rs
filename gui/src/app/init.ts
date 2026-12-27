/** 应用初始化：bootstrap 快照 + 事件订阅；Rust 侧是权威状态。 */
import { commands } from "@/bridge/commands";
import { events } from "@/bridge/events";

import { appStore } from "@/stores/app";
import { devicesStore } from "@/stores/devices";
import { inboxStore } from "@/stores/inbox";
import { logsStore } from "@/stores/logs";
import { applySettingsToStores, settingsStore } from "@/stores/settings";
import { transferStore } from "@/stores/transfer";
import { applySystemColors } from "@/platform/colors";
import type { TransferState } from "@/bridge/types";

let started = false;

/** 只在应用启动时调用一次；重复调用为幂等 no-op。 */
export async function initBridge(): Promise<void> {
  if (started) return;
  started = true;

  if (__HERMOD_PLATFORM__ === 'android') {
    const { initAndroidColors } = await import('@/platform/androidColors');
    initAndroidColors();
  } else {
    // Register before refreshing: the initial native event may predate the webview.
    void events.systemColorsChanged(applySystemColors)
      .then(() => commands.refreshSystemColors()).catch(() => {});
  }

  // 2) 事件订阅（Rust 是权威，前端只做镜像）
  void events.transferState((state: TransferState) => {
    transferStore.phase = state.phase;
    transferStore.code = state.code;
    transferStore.fileName = state.file;
    transferStore.bytes = state.bytes;
    transferStore.total = state.total;
    transferStore.speed = state.speed;
    transferStore.error = state.error;
    transferStore.receipt = state.receipt;
  });
  void events.inboxChanged(refreshInbox);
  void events.devicesChanged(refreshDevices);
  // Coalesce bursts rather than fetching 500 rows for every debug message.
  let scheduled = false;
  void events.logsChanged(() => {
    if (scheduled) return;
    scheduled = true;
    window.setTimeout(() => { scheduled = false; void refreshLogs(); }, 100);
  });
  void events.sendFileDropped(({ path }: { path: string }) => {
    // 拖拽路径进入与文件选择相同的校验流程。
    commands
      .validateSendFile(path)
      .then((info) => {
        transferStore.pendingFile = { path, ...info };
      })
      .catch((error: string) => {
        transferStore.error = error;
      });
  });

  // 3) bootstrap 快照
  const snapshot = await commands.bootstrap();
  appStore.version = snapshot.version;
  appStore.platform = snapshot.platform === "android" ? "android" : "windows";
  appStore.deviceId = snapshot.deviceId;
  applySettingsToStores(snapshot.settings);
  devicesStore.devices = snapshot.contacts;
  inboxStore.items = snapshot.inbox;
  logsStore.entries = snapshot.logs;
  transferStore.phase = snapshot.transfer.phase;
  transferStore.code = snapshot.transfer.code;
  transferStore.fileName = snapshot.transfer.file;
  transferStore.bytes = snapshot.transfer.bytes;
  transferStore.total = snapshot.transfer.total;
}

async function refreshInbox(): Promise<void> {
  inboxStore.items = await commands.listInbox();
}

async function refreshDevices(): Promise<void> {
  devicesStore.devices = await commands.listDevices();
}

async function refreshLogs(): Promise<void> {
  logsStore.entries = await commands.getLogs();
}

export { settingsStore };

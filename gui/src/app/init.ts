/** 应用初始化：bootstrap 快照 + 事件订阅；Rust 侧是权威状态。 */
import { commands } from "@/bridge/commands";
import { events } from "@/bridge/events";

import { appStore } from "@/stores/app";
import { devicesStore } from "@/stores/devices";
import { inboxStore } from "@/stores/inbox";
import { logsStore } from "@/stores/logs";
import { applySettingsToStores, settingsStore } from "@/stores/settings";
import { applyTransferState, isTransferBusy, isTransferFinished, resetTransfer, transferStore } from "@/stores/transfer";
import { applySystemColors } from "@/platform/colors";
import { i18n } from "@/i18n";
import { router } from "@/router";
import { toast } from "@/ui/shared/toast";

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
  let receivedState = false;
  await events.transferState(state => {
    receivedState = true;
    applyTransferState(state);
    if (!isTransferFinished(state.phase)) return;
    // Pairing may have succeeded even if the subsequent file transfer failed.
    void refreshDevices().catch(() => toast.error(i18n.global.t("devices.refreshFailed")));
    const receiving = state.direction === "receive";
    if (router.currentRoute.value.path === (receiving ? "/receive" : "/transfer")) return;
    if (state.phase === "completed") {
      toast.success(i18n.global.t(receiving ? "transfer.received" : "transfer.sent"));
    } else if (state.phase === "failed") {
      toast.error(i18n.global.t("transfer.status.failed"));
    }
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
    if (isTransferBusy(transferStore.phase)) {
      toast.warning(i18n.global.t("transfer.alreadyBusy"));
      return;
    }
    commands
      .validateSendFile(path)
      .then((info) => {
        if (isTransferBusy(transferStore.phase)) return;
        if (isTransferFinished(transferStore.phase)) resetTransfer();
        transferStore.pendingFile = { path, ...info };
        void router.push("/transfer");
      })
      .catch((error: string) => {
        toast.error(i18n.global.t("transfer.error", { error: String(error) }));
      });
  });

  // 3) bootstrap 快照
  const snapshot = await commands.bootstrap();
  appStore.version = snapshot.version;
  appStore.dataDirectory = snapshot.dataDirectory;
  appStore.platform = snapshot.platform === "android" ? "android" : "windows";
  appStore.deviceId = snapshot.deviceId;
  applySettingsToStores(snapshot.settings);
  devicesStore.devices = snapshot.contacts;
  inboxStore.items = snapshot.inbox;
  logsStore.entries = snapshot.logs;
  if (!receivedState) applyTransferState(snapshot.transfer);
  appStore.bootstrapped = true;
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

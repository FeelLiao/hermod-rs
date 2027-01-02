/** 应用初始化：bootstrap 快照 + 事件订阅；Rust 侧是权威状态。 */
import { commands } from "@/bridge/commands";
import { events } from "@/bridge/events";

import { appStore } from "@/stores/app";
import { devicesStore } from "@/stores/devices";
import { inboxStore } from "@/stores/inbox";
import { logsStore } from "@/stores/logs";
import { applySettingsToStores, settingsStore } from "@/stores/settings";
import { applyTransferState, isTransferBusy, isTransferFinished, transferStore, waitingPaused } from "@/stores/transfer";
import { watch } from "vue";
import { addItems, editingDisabled, importShare } from "@/features/transfer/selection";
import { transferFailure } from "@/features/transfer/failure";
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
  let receivedState = 0;
  await events.transferState(state => {
    receivedState++;
    applyTransferState(state);
    if (!isTransferFinished(state.phase)) return;
    // Pairing may have succeeded even if the subsequent file transfer failed.
    void refreshDevices().catch(() => toast.error(i18n.global.t("devices.refreshFailed")));
    const receiving = state.direction === "receive";
    if (router.currentRoute.value.path === (receiving ? "/receive" : "/transfer")) return;
    if (state.phase === "completed") {
      toast.success(i18n.global.t(receiving ? "transfer.received" : "transfer.sent"));
    } else if (state.phase === "failed") {
      toast.error(transferFailure(state.errorCode));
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
  void events.sendFileDropped(async ({ paths }) => {
    if (await addItems(paths)) void router.push("/transfer");
  });

  // 3) bootstrap 快照
  const snapshot = await commands.bootstrap();
  appStore.version = snapshot.version;
  appStore.requiresPicker = snapshot.requiresPicker;
  appStore.dataDirectory = snapshot.dataDirectory;
  appStore.platform = snapshot.platform === "android" ? "android" : "windows";
  appStore.deviceId = snapshot.deviceId;
  applySettingsToStores(snapshot.settings);
  devicesStore.devices = snapshot.contacts;
  inboxStore.items = snapshot.inbox;
  logsStore.entries = snapshot.logs;
  if (!receivedState) applyTransferState(snapshot.transfer);
  appStore.bootstrapped = true;

  // Listen before draining the cold-start queue. Serialize wakeups so a batch
  // cannot be applied twice, or silently merged into an active transfer.
  let pending = false;
  let draining = false;
  async function drainShares() {
    if (!pending || draining || editingDisabled.value) return;
    draining = true;
    try {
      while (pending && !editingDisabled.value) {
        pending = false;
        if (await importShare()) {
          pending = true;
          await router.push("/transfer");
        }
      }
    } finally {
      draining = false;
    }
  }
  const wake = (notify = true) => {
    pending = true;
    if (notify && editingDisabled.value && !draining) toast.info(i18n.global.t("transfer.shareQueued"));
    void drainShares();
  };
  watch(editingDisabled, busy => { if (!busy) void drainShares(); });
  if (__HERMOD_PLATFORM__ === "android") window.addEventListener("hermod-share-ready", () => wake());
  else await events.shareReady(() => wake());
  wake(false);

  if (__HERMOD_PLATFORM__ === "android") {
    const showPaused = () => {
      if (waitingPaused.value) void router.replace(transferStore.direction === "receive" ? "/receive" : "/transfer");
    };
    showPaused();
    void events.backgroundUnavailable(() => toast.warning(i18n.global.t("mobile.foregroundOnly")));
    // Android can freeze the webview while the native service is still active.
    // Never start or resume a transfer in response to lifecycle events.
    document.addEventListener("visibilitychange", () => {
      if (document.hidden) return;
      if (waitingPaused.value) return showPaused();
      if (!isTransferBusy(transferStore.phase)) return;
      const generation = receivedState;
      void commands.getTransferStatus().then(state => {
        if (generation !== receivedState || !isTransferBusy(transferStore.phase)) return;
        applyTransferState(state);
        showPaused();
        if (!isTransferBusy(state.phase)) void refreshInbox().catch(() => {});
      }).catch(() => {});
    });
  }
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

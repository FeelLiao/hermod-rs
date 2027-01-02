import { computed, reactive, watch } from "vue";
import { commands } from "@/bridge/commands";
import type { SendFileInfo } from "@/bridge/types";
import { i18n } from "@/i18n";
import { activeDevices } from "@/stores/devices";
import { appStore } from "@/stores/app";
import { isTransferBusy, resetTransfer, transferStore } from "@/stores/transfer";
import { toast } from "@/ui/shared/toast";
import { checkLocalNetwork } from "./localNetwork";
import { transferFailure } from "./failure";

type SendItem = SendFileInfo & { path: string };
export const compressionLevels = [-5, -1, 1, 3, 6, 9] as const;
export const selection = reactive({
  items: [] as SendItem[],
  zstdLevel: 1,
  pair: false,
  recipient: "",
  retry: false,
  picking: false,
  submitting: false,
});

export const archive = computed(() => selection.items.length > 1 || selection.items[0]?.directory === true);
export const editingDisabled = computed(() =>
  selection.picking || selection.submitting || isTransferBusy(transferStore.phase),
);

function releaseUnused(paths: string[]) {
  if (paths.length && appStore.requiresPicker) {
    void commands.cleanupSelection(paths).catch(() => toast.warning(i18n.global.t("transfer.cleanupFailed")));
  }
}

function resetDraft() {
  selection.items = [];
  selection.zstdLevel = 1;
  selection.pair = false;
  selection.recipient = "";
  selection.retry = false;
}

// SendPanel unmounts while the transfer is live. Retain the draft across tabs,
// and let native completion/cancellation release the original picker grants.
watch(() => transferStore.phase, phase => {
  if (transferStore.direction !== "send") return;
  if (phase === "completed" || phase === "cancelled"
    || (phase === "failed" && ["ANDROID_BACKGROUND_LIMIT","WAIT_BACKGROUND_LIMIT","WAIT_INTERRUPTED"].includes(transferStore.errorCode ?? ""))) resetDraft();
  if (phase === "failed" && selection.items.length) selection.retry = true;
}, { flush: "sync" });

export function removeItem(index: number) {
  if (editingDisabled.value) return;
  const removed = selection.items.splice(index, 1);
  releaseUnused(removed.map(item => item.path));
  if (!selection.items.length) resetDraft();
}

export function clearSelection() {
  if (editingDisabled.value) return;
  releaseUnused(selection.items.map(item => item.path));
  resetDraft();
}

// Never commit a partial batch if any of the inputs is inaccessible.
export async function addItems(source: "files" | "folder" | string[]): Promise<boolean> {
  return appendItems(source);
}

// Only the native command can introduce broker-authorized shares into a Store draft.
// A DOM notification has no paths and cannot bypass picker validation.
export async function importShare(): Promise<boolean> {
  return appendItems("share");
}

async function appendItems(source: "files" | "folder" | "share" | string[]): Promise<boolean> {
  const shared = source === "share";
  const { t } = i18n.global;
  if (!shared && Array.isArray(source) && appStore.platform === "windows" && appStore.requiresPicker) {
    toast.warning(t("transfer.windowsGrant"));
    return false;
  }
  if (editingDisabled.value) {
    if (shared) return false;
    toast.warning(t("transfer.alreadyBusy"));
    return false;
  }
  selection.picking = true;
  let unique: string[] = [];
  try {
    let paths: string[];
    if (source === "share") paths = await commands.takeShare();
    else if (source === "files") paths = await commands.pickSendFiles();
    else if (source === "folder") {
      const path = await commands.pickSendFolder();
      paths = path ? [path] : [];
    } else paths = source;
    const existing = new Set(selection.items.map(item => item.path));
    unique = [...new Set(paths)].filter(path => !existing.has(path));
    if (unique.length !== paths.length) toast.info(t("transfer.duplicates"));
    if (!unique.length) return shared && paths.length > 0;
    const batch: SendItem[] = [];
    // Bound simultaneous IPC requests when Explorer drops a large selection.
    for (let i = 0; i < unique.length; i += 8) {
      const validated = await Promise.all(unique.slice(i, i + 8).map(async path => ({
        path, ...await commands.validateSendFile(path),
      })));
      if (isTransferBusy(transferStore.phase)) {
        releaseUnused(unique);
        toast.warning(t("transfer.alreadyBusy"));
        return false;
      }
      batch.push(...validated);
    }
    resetTransfer();
    selection.items = selection.items.concat(batch);
    if (shared) {
      selection.pair = false;
      selection.recipient = "";
      toast.info(t("transfer.shared"));
    }
    return true;
  } catch (error) {
    releaseUnused(unique);
    if (shared) {
      toast.error(t("transfer.shareFailed"));
      return unique.length > 0 || String(error) === "SHARE_UNREADABLE";
    } else if (String(error).includes("WINDOWS_LINK_UNAVAILABLE")) {
      toast.warning(t("transfer.linkUnavailable"));
    } else if (String(error).includes("WINDOWS_PICKER_REQUIRED")) {
      toast.warning(t("transfer.windowsGrant"));
    } else {
      toast.error(t("transfer.error", { error: String(error) }));
    }
    return false;
  } finally {
    selection.picking = false;
  }
}

export async function startSend(pair: boolean): Promise<void> {
  if (editingDisabled.value || !selection.items.length) return;
  const recipient = selection.recipient;
  selection.submitting = true;
  selection.pair = !recipient && pair;
  try {
    if (selection.retry) {
      // Never silently drop failed entries or substitute a directory for a file.
      for (let i = 0; i < selection.items.length; i += 8) {
        const batch = selection.items.slice(i, i + 8);
        const checked = await Promise.all(batch.map(item => commands.validateSendFile(item.path, true).catch(() => null)));
        const changed = batch.find((item, index) => {
          const info = checked[index];
          return !info || info.directory !== item.directory || info.name !== item.name || info.size !== item.size;
        });
        if (changed) {
          toast.error(i18n.global.t("transfer.reselect", { name: changed.name }));
          return;
        }
      }
    }
    await checkLocalNetwork();
    if (recipient && !activeDevices.value.some(device => device.id === recipient)) {
      toast.error(i18n.global.t("transfer.missingPeer"));
      return;
    }
    await commands.startSend(selection.items.map(item => item.path), selection.pair,
      archive.value ? selection.zstdLevel : 1, recipient || undefined);
  } catch (error) {
    selection.retry = true;
    toast.error(transferFailure(error));
  } finally {
    selection.submitting = false;
  }
}

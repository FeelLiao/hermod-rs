import { computed, reactive } from "vue";
import { commands } from "@/bridge/commands";
import type { SendFileInfo } from "@/bridge/types";
import { i18n } from "@/i18n";
import { appStore } from "@/stores/app";
import { isTransferBusy, resetTransfer, transferStore } from "@/stores/transfer";
import { toast } from "@/ui/shared/toast";
import { checkLocalNetwork } from "./localNetwork";

type SendItem = SendFileInfo & { path: string };
export const compressionLevels = [-5, -1, 1, 3, 6, 9] as const;
export const selection = reactive({
  items: [] as SendItem[],
  zstdLevel: 1,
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

export function removeItem(index: number) {
  if (editingDisabled.value) return;
  const removed = selection.items.splice(index, 1);
  releaseUnused(removed.map(item => item.path));
  if (!selection.items.length) selection.zstdLevel = 1;
}

export function clearSelection() {
  if (editingDisabled.value) return;
  releaseUnused(selection.items.map(item => item.path));
  selection.items = [];
  selection.zstdLevel = 1;
}

// Never commit a partial batch if any of the inputs is inaccessible.
export async function addItems(source: "files" | "folder" | string[]): Promise<boolean> {
  const { t } = i18n.global;
  if (Array.isArray(source) && appStore.platform === "windows" && appStore.requiresPicker) {
    toast.warning(t("transfer.windowsGrant"));
    return false;
  }
  if (editingDisabled.value) {
    toast.warning(t("transfer.alreadyBusy"));
    return false;
  }
  selection.picking = true;
  let unique: string[] = [];
  try {
    let paths: string[];
    if (source === "files") paths = await commands.pickSendFiles();
    else if (source === "folder") {
      const path = await commands.pickSendFolder();
      paths = path ? [path] : [];
    } else paths = source;
    const existing = new Set(selection.items.map(item => item.path));
    unique = [...new Set(paths)].filter(path => !existing.has(path));
    if (unique.length !== paths.length) toast.info(t("transfer.duplicates"));
    if (!unique.length) return false;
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
    return true;
  } catch (error) {
    releaseUnused(unique);
    if (String(error).includes("WINDOWS_PICKER_REQUIRED")) {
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
  selection.submitting = true;
  try {
    await checkLocalNetwork();
    await commands.startSend(selection.items.map(item => item.path), pair, archive.value ? selection.zstdLevel : 1);
    selection.items = [];
    selection.zstdLevel = 1;
  } catch (error) {
    toast.error(i18n.global.t("transfer.error", { error: String(error) }));
  } finally {
    selection.submitting = false;
  }
}

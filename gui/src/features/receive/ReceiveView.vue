<script setup lang="ts">
import NetworkCard from "@/ui/android/NetworkCard.vue";
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";

import {
  AppBadge,
  AppButton,
  AppCard,
  AppDialog,
  AppEmptyState,
  AppIcon,
  AppPageHeader,
  AppSelect,
  AppSwitch,
  AppTextField,
  toast,
} from "@ui";
import { commands } from "@/bridge/commands";
import type { InboxEntry } from "@/bridge/types";
import { formatBytes } from "@/ui/shared/format";
import { inboxStore } from "@/stores/inbox";
import { devicesStore } from "@/stores/devices";
import { isTransferBusy, resetTransfer, showTransferStatus, transferStore } from "@/stores/transfer";
import { checkLocalNetwork } from "@/features/transfer/localNetwork";
import { isTransferCode } from "./transferCode";
import ExportActions from "./ExportActions.vue";
import TransferStatusCard from "@/features/transfer/TransferStatusCard.vue";
import PairOption from "@/features/transfer/PairOption.vue";

const { t } = useI18n();
const desktop = __HERMOD_PLATFORM__ === "windows";
const submitting = ref(false);

const receiveCode = ref("");
const invalidCode = ref(false);
const exporting = ref<{ id: string; raw: boolean } | null>(null);
const newestFirst = computed(() => [...inboxStore.items].reverse());
const source = ref("");
const sources = computed(() => [
  { value: '', label: t('transfer.yourCode') },
  ...devicesStore.devices.filter(d => d.state === 'active').map(d => ({
    value: d.id, label: `${d.name || t('about.device')} · ${d.id.slice(0, 8)}`,
  })),
]);
watch(sources, items => { if (!items.some(item => item.value === source.value)) source.value = ''; });
const pairReceive = ref(false);
const pendingDelete = ref<InboxEntry | null>(null);
const deleting = ref(false);

const busy = computed(() => isTransferBusy(transferStore.phase));
const showStatus = computed(() => showTransferStatus("receive"));
watch([receiveCode, source], () => { invalidCode.value = false; });
watch(() => transferStore.phase, phase => {
  if (phase === "completed" && transferStore.direction === "receive") receiveCode.value = "";
});

function formatDate(epochSeconds: number): string {
  const date = new Date(epochSeconds * 1000);
  return desktop ? date.toLocaleString() : date.toLocaleString(undefined, { dateStyle: "short", timeStyle: "short" });
}

function onCodeEnter(event: KeyboardEvent): void {
  if (!event.isComposing) void startReceive();
}

async function startReceive(): Promise<void> {
  const code = receiveCode.value.trim();
  if ((!code && !source.value) || busy.value || submitting.value) return;
  if (!source.value && !isTransferCode(code)) {
    invalidCode.value = true;
    return;
  }
  submitting.value = true;
  try {
    await checkLocalNetwork();
    if (source.value) await commands.startReceiveDevice(source.value);
    else await commands.startReceiveCode(code, pairReceive.value);
  } catch (error) {
    toast.error(t("transfer.error", { error: String(error) }));
  } finally {
    submitting.value = false;
  }
}

async function copySha(sha256: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(sha256);
    toast.success(t("common.copied"));
  } catch {
    toast.error(t("common.copyFailed"));
  }
}

async function exportItem(id: string, raw: boolean): Promise<void> {
  if (exporting.value) return;
  exporting.value = { id, raw };
  try {
    const path = await commands.exportInboxItem(id, raw);
    if (path) toast.success(t("inbox.exported", { path }));
  } catch (error) {
    toast.error(t("inbox.exportFailed", { error: String(error) }));
  } finally {
    exporting.value = null;
  }
}

function requestDelete(item: InboxEntry): void {
  pendingDelete.value = item;
}

function cancelDelete(): void {
  if (deleting.value) return;
  pendingDelete.value = null;
}

async function confirmDelete(): Promise<void> {
  const target = pendingDelete.value;
  if (!target || deleting.value) return;
  deleting.value = true;
  try {
    const removed = await commands.deleteInboxItem(target.id);
    if (!removed) throw new Error(t("inbox.notFound"));
    if (transferStore.receipt?.inboxId === target.id) resetTransfer();
    pendingDelete.value = null;
    toast.success(t("inbox.deleted"));
  } catch (error) {
    toast.error(t("inbox.deleteFailed", { error: String(error) }));
  } finally {
    deleting.value = false;
  }
}
</script>

<template>
  <section class="h-page">
    <AppPageHeader :title="t('nav.receive')" />
    <NetworkCard v-if="!desktop && !showStatus" />

    <Transition name="rise">
      <TransferStatusCard v-if="showStatus">
        <template #received="{ id, archive, fileName }">
          <div class="flex flex-wrap items-center justify-end gap-2">
            <ExportActions :id="id" :archive="archive" :file-name="fileName" :exporting="exporting" primary @save="exportItem" />
          </div>
        </template>
      </TransferStatusCard>
    </Transition>

    <AppCard v-if="!busy" class="receive-form">
      <template v-if="!desktop && source" #header>
        <div class="flex items-center gap-3">
          <span class="md-emblem grid size-14 shrink-0 place-items-center"><AppIcon name="download" :size="28" /></span>
          <p class="text-sm text-neutral-foreground-2">{{ t('transfer.startReceiveDevice') }}</p>
        </div>
      </template>

      <div class="flex flex-wrap items-end gap-3">
        <label v-if="sources.length > 1" class="flex min-w-0 flex-col gap-1" :class="!desktop ? 'w-full' : source ? 'flex-1' : 'w-48'">
          <span class="text-caption-1 text-neutral-foreground-2">{{ t('receive.source') }}</span>
          <AppSelect v-model="source" :options="sources" :aria-label="t('receive.source')" :disabled="submitting" />
        </label>
        <AppTextField
          v-if="!source"
          v-model="receiveCode"
          :class="desktop ? 'min-w-0 flex-[1_1_240px]' : 'w-full'"
          :label="desktop ? t('transfer.yourCode') : t('mobile.receiveHint')"
          :placeholder="t('transfer.codePlaceholder')"
          :error="invalidCode ? t('transfer.invalidCode') : null"
          :disabled="busy || submitting"
          mono
          @keydown.enter="onCodeEnter"
        />
        <AppButton
          variant="primary"
          :class="!desktop && 'w-full'"
          :disabled="busy || submitting || (!source && receiveCode.trim().length === 0)"
          @click="startReceive"
        >
          <AppIcon name="receive" :size="16" />
          {{ t("transfer.startReceive") }}
        </AppButton>
      </div>

      <div v-if="desktop && !source" class="mt-1 border-t border-neutral-stroke-2 pt-4">
        <PairOption v-model="pairReceive" :disabled="submitting" />
      </div>
      <AppSwitch v-else-if="!desktop && !source" v-model="pairReceive" :label="t('transfer.pairOption')" :description="t('transfer.pairHint')" :disabled="submitting" />
    </AppCard>

    <AppCard>
      <template #header>
        <span class="h-card-heading">
          <AppIcon name="inbox" :size="20" class="h-card-heading-icon" />
          <h2 class="f-subtitle-2">{{ t("inbox.title") }}</h2>
        </span>
      </template>
      <template #actions>
        <AppBadge v-if="inboxStore.items.length > 0" tone="neutral">
          {{ t("inbox.count", { count: inboxStore.items.length }) }}
        </AppBadge>
      </template>

      <TransitionGroup
        v-if="inboxStore.items.length > 0"
        name="list"
        tag="ul"
        class="inbox-items -mx-4 -mb-4 flex list-none flex-col p-0"
      >
        <li
          v-for="item in newestFirst"
          :key="item.id"
          class="flex flex-wrap items-center gap-3 border-b border-neutral-stroke-2 px-4 py-3 transition-colors duration-fluent-fast ease-fluent-linear last:border-b-0 hover:bg-subtle-background-hover"
        >
          <span
            class="flex h-8 w-8 shrink-0 items-center justify-center rounded-fluent-md bg-neutral-background-3 text-neutral-foreground-2"
          >
            <AppIcon :name="item.archive ? 'archive' : 'file'" :size="20" />
          </span>
          <div class="flex min-w-0 flex-[1_1_160px] flex-col gap-0.5">
            <span class="f-body-1-strong truncate" :title="item.fileName">
              {{ item.fileName }}
            </span>
            <span class="f-caption-1 tnum text-neutral-foreground-2">
              <template v-if="desktop && item.archive">{{ t('inbox.archive') }} · </template>{{ formatBytes(item.size) }} · {{ formatDate(item.receivedAt) }}
            </span>
            <button
              type="button"
              class="h-mono text-caption-1 max-w-full self-start truncate border-none bg-transparent p-0 text-left text-neutral-foreground-3 hover:text-neutral-foreground-2 hover:underline"
              :title="item.sha256"
              :aria-label="`${t('common.copy')} ${t('inbox.sha')} · ${item.fileName}`"
              @click="copySha(item.sha256)"
            >
              {{ t("inbox.sha") }}: {{ item.sha256.slice(0, 20) }}…
            </button>
          </div>
          <div class="ml-auto flex max-w-full flex-wrap items-center justify-end gap-2">
            <ExportActions :id="item.id" :archive="item.archive === true" :file-name="item.fileName" :exporting="exporting" @save="exportItem" />
            <button
              type="button"
              class="h-icon-btn is-danger"
              :aria-label="`${t('inbox.delete')} · ${item.fileName}`"
              :disabled="exporting?.id === item.id"
              :title="t('inbox.delete')"
              @click="requestDelete(item)"
            >
              <AppIcon name="trash" :size="16" />
            </button>
          </div>
        </li>
      </TransitionGroup>

      <AppEmptyState v-else icon="inbox" :title="t('inbox.empty')" :message="desktop && !busy ? t('transfer.inboxHint') : t('inbox.emptyHint')" />
    </AppCard>

    <AppDialog
      :open="pendingDelete !== null"
      :title="t('inbox.deleteConfirm')"
      :confirm-text="t('inbox.delete')"
      :cancel-text="t('common.cancel')"
      variant="danger"
      :busy="deleting"
      @update:open="(open: boolean) => { if (!open) cancelDelete(); }"
      @confirm="confirmDelete"
      @cancel="cancelDelete"
    >
      <p class="f-body-1 m-0 break-words text-neutral-foreground-1">
        {{ pendingDelete?.fileName }}
      </p>
    </AppDialog>
  </section>
</template>

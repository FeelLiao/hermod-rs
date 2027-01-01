<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import { useI18n } from "vue-i18n";

import { AppBadge, AppButton, AppCard, AppIcon, AppProgress, toast } from "@ui";
import { commands } from "@/bridge/commands";
import { formatBytes } from "@/ui/shared/format";
import { isTransferBusy, resetTransfer, transferStore } from "@/stores/transfer";

import TransferMetrics from "./TransferMetrics.vue";
import { selection } from "./selection";
const { t } = useI18n();
const failure = computed(()=>{
 const message = transferStore.error ?? "";
 if (/os error (28|112)\b|no space|disk full/i.test(message)) return t("stats.noSpace");
 if (/permission denied|access is denied|0x80070005|os error (5|13)\b/i.test(message)) return t("stats.denied");
 if (/timed out|timeout/i.test(message)) return t("stats.timeout");
 return "";
});
const desktop = __HERMOD_PLATFORM__ === "windows";

const busy = computed(() => isTransferBusy(transferStore.phase));
const statusTitle = computed(() => {
  if (transferStore.phase === "transferring") {
    return t(transferStore.direction === "receive" ? "transfer.receiving" : "transfer.sending");
  }
  if (transferStore.phase === "completed") {
    return t(transferStore.direction === "receive" ? "transfer.received" : "transfer.sent");
  }
  return t(`transfer.status.${transferStore.phase}`);
});

const phaseTone = computed<"neutral" | "accent" | "success" | "danger" | "warning">(() => {
  switch (transferStore.phase) {
    case "preparing":
    case "waiting":
    case "transferring":
      return "accent";
    case "completed":
      return "success";
    case "failed":
      return "danger";
    case "cancelled":
      return "warning";
    default:
      return "neutral";
  }
});

const progressTone = computed<"accent" | "success" | "danger">(() => {
  if (transferStore.phase === "completed") return "success";
  if (transferStore.phase === "failed") return "danger";
  return "accent";
});

const progressValue = computed<number | null>(() => {
  const { phase, bytes, total } = transferStore;
  if (phase === "preparing" || phase === "waiting") return null;
  if (phase === "completed") return 100;
  if (total != null && total > 0) return Math.min(99, Math.floor((bytes / total) * 100));
  return null;
});

const showProgress = computed(() => busy.value || transferStore.phase === "completed");
const showBytes = computed(() => transferStore.phase === "transferring");

const copiedCode = ref(false);
let copyResetTimer: ReturnType<typeof setTimeout> | null = null;

async function copyCode(): Promise<void> {
  if (!transferStore.code) return;
  try {
    await navigator.clipboard.writeText(transferStore.code);
    copiedCode.value = true;
    toast.success(t("common.copied"));
    if (copyResetTimer !== null) clearTimeout(copyResetTimer);
    copyResetTimer = setTimeout(() => {
      copiedCode.value = false;
      copyResetTimer = null;
    }, 1500);
  } catch {
    toast.error(t("common.copyFailed"));
  }
}

async function cancel(): Promise<void> {
  try {
    await commands.cancelTransfer();
  } catch (error) {
    toast.error(t("transfer.error", { error: String(error) }));
  }
}

onBeforeUnmount(() => {
  if (copyResetTimer !== null) clearTimeout(copyResetTimer);
});
</script>

<template>
  <AppCard class="transfer-status">
    <template #header>
      <h2 v-if="desktop" class="flex min-w-0 items-center gap-3 f-subtitle-2" aria-live="polite">
        <AppIcon :name="busy ? 'transfer' : transferStore.phase === 'failed' ? 'error' : transferStore.phase === 'cancelled' ? 'x' : 'success'" :size="20" />
        <span>{{ statusTitle }}</span>
      </h2>
      <h2 v-else class="flex min-w-0 flex-1 items-center gap-2 text-base font-medium" role="status">
        <AppIcon :name="busy ? 'transfer' : phaseTone === 'success' ? 'success' : phaseTone === 'danger' ? 'error' : 'x'" :size="24" />
        {{ statusTitle }}
      </h2>
    </template>
    <template #actions>
      <AppBadge v-if="transferStore.ipFamily && !transferStore.metrics" tone="neutral" class="shrink-0">{{ transferStore.ipFamily }}</AppBadge>
      <AppBadge v-if="!desktop && showBytes && progressValue !== null" :tone="phaseTone">{{ progressValue }}%</AppBadge>
      <AppButton v-if="busy" variant="secondary" @click="cancel">{{ t('transfer.cancel') }}</AppButton>
      <button v-else type="button" class="h-icon-btn" :aria-label="t('common.close')" :title="t('common.close')" @click="resetTransfer">
        <AppIcon name="x" />
      </button>
    </template>

    <div v-if="transferStore.fileName && !transferStore.receipt" class="flex min-w-0 items-center gap-2 text-neutral-foreground-2">
      <AppIcon name="file" :size="20" />
      <span class="truncate" :title="transferStore.fileName">{{ transferStore.fileName }}</span>
    </div>
    <Transition name="rise">
    <div
      v-if="transferStore.phase === 'waiting' && transferStore.code"
      class="flex flex-col items-center gap-3 rounded-fluent-lg bg-neutral-background-2 p-4 text-center"
    >
      <span class="f-caption-1 text-neutral-foreground-2">{{ t("transfer.yourCode") }}</span>
      <code class="f-title-1 h-mono max-w-full select-all [overflow-wrap:anywhere] text-brand-foreground-1" :class="!desktop && 'md-code'">
        {{ transferStore.code }}
      </code>
      <span class="f-body-1 text-neutral-foreground-2">{{ t("transfer.shareHint") }}</span>
      <AppButton variant="secondary" @click="copyCode">
        <AppIcon :name="copiedCode ? 'check' : 'copy'" :size="16" />
        {{ copiedCode ? t("common.copied") : t("transfer.copyCode") }}
      </AppButton>
    </div>
    </Transition>

    <AppProgress v-if="busy && (progressValue !== null || !showBytes || !transferStore.metrics)" :aria-label="statusTitle" :value="progressValue" :tone="progressTone" />

    <p v-if="showBytes && (transferStore.total != null || !transferStore.metrics)" class="flex flex-wrap items-baseline gap-2 f-body-1 tnum m-0 text-neutral-foreground-2">
      <strong v-if="desktop && progressValue !== null" class="f-subtitle-1 mr-auto text-neutral-foreground-1">{{ progressValue }}%</strong>
      <span v-if="transferStore.total != null || !transferStore.metrics">{{ formatBytes(transferStore.bytes) }}<template v-if="transferStore.total != null"> / {{ formatBytes(transferStore.total) }}</template></span>
      <span v-if="transferStore.speed != null && !transferStore.metrics">· {{ formatBytes(transferStore.speed) }}/s</span>
    </p>
    <div v-if="transferStore.receipt" class="h-notice h-notice--success" role="status">
      <AppIcon name="success" :size="16" class="h-notice-icon" />
      <span class="min-w-0 [overflow-wrap:anywhere]">{{ transferStore.receipt.fileName }} · {{ formatBytes(transferStore.receipt.size) }}</span>
    </div>
    <p v-if="transferStore.direction === 'receive' && transferStore.receipt?.archive" class="text-body-1 text-neutral-foreground-2">
      {{ t('inbox.archiveHint') }}
    </p>
    <slot v-if="transferStore.receipt?.inboxId" name="received" :id="transferStore.receipt.inboxId"
      :archive="transferStore.receipt.archive" :fileName="transferStore.receipt.fileName" />

    <TransferMetrics v-if="transferStore.metrics && showProgress" />
    <p v-if="showBytes && transferStore.total == null" class="text-caption-1 text-neutral-foreground-2">
      {{ t(transferStore.direction === 'send' ? 'transfer.streamingSend' : 'transfer.streamingReceive') }}
    </p>

    <div v-if="transferStore.phase === 'failed' && transferStore.error" class="h-notice h-notice--danger" role="alert">
      <AppIcon name="error" :size="16" class="h-notice-icon" />
      <span class="min-w-0 [overflow-wrap:anywhere]">{{ t("transfer.error", { error: transferStore.error }) }}</span>
    </div>

    <p v-if="transferStore.phase === 'failed'" class="f-body-1 text-neutral-foreground-2">{{ failure || t("transfer.recovery") }}</p>
    <p v-if="transferStore.phase === 'failed' && transferStore.direction === 'send' && selection.retry"
      class="f-body-1 text-neutral-foreground-2">{{ t('transfer.retryHint') }}</p>

  </AppCard>
</template>

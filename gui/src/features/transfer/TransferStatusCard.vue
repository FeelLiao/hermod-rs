<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import type { Router } from "vue-router";

import { AppBadge, AppButton, AppCard, AppIcon, AppProgress, toast } from "@ui";
import { commands } from "@/bridge/commands";
import { duration, formatBytes } from "@/ui/shared/format";
import { peerLabel } from "@/stores/devices";
import { appStore } from "@/stores/app";
import { diagnosticReport, safeErrorCode, transferFailure } from "./failure";
import { isTransferBusy, resetTransfer, transferStatusTitle as statusTitle, transferStore, waitingPaused } from "@/stores/transfer";

import TransferMetrics from "./TransferMetrics.vue";
import { selection } from "./selection";
const { t } = useI18n();
const peer = computed(() => transferStore.peerDeviceId ? peerLabel(transferStore.peerDeviceId) : "");
const now = ref(Date.now());
const waiting = computed(() => !!peer.value && (transferStore.phase === "preparing" || transferStore.phase === "waiting"));
const waitingTime = computed(() => duration(Math.floor((now.value - (transferStore.waitingSinceMs ?? now.value)) / 1000) * 1000));
watch(waiting, (active, _, cleanup) => {
  if (!active || typeof window === "undefined") return;
  now.value = Date.now();
  const clock = window.setInterval(() => { now.value = Date.now(); }, 1000);
  cleanup(() => window.clearInterval(clock));
}, { immediate: true });
const desktop = __HERMOD_PLATFORM__ === "windows";

const busy = computed(() => isTransferBusy(transferStore.phase));

const phaseTone = computed<"neutral" | "accent" | "success" | "danger" | "warning">(() => {
  switch (transferStore.phase) {
    case "preparing":
    case "waiting":
    case "transferring":
      return "accent";
    case "completed":
      return "success";
    case "failed":
      return waitingPaused.value ? "warning" : "danger";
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

async function copyDiagnostic(): Promise<void> {
  try {
    await navigator.clipboard.writeText(diagnosticReport(appStore.version, transferStore));
    toast.success(t("common.copied"));
  } catch {
    toast.error(t("common.copyFailed"));
  }
}

const stopping = ref(false);
async function cancel(target?: { router: Router; route: string }): Promise<void> {
  if (stopping.value) return;
  stopping.value = true;
  try {
    const cancelled = await commands.cancelTransfer();
    if (cancelled && target) await target.router.push(target.route);
  } catch {
    toast.error(t("transfer.cancelFailed"));
  } finally {
    stopping.value = false;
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
        <AppIcon :name="busy ? 'transfer' : phaseTone === 'success' ? 'success' : phaseTone === 'danger' ? 'error' : waitingPaused ? 'info' : 'x'" :size="24" />
        {{ statusTitle }}
      </h2>
    </template>
    <template #actions>
      <AppBadge v-if="transferStore.ipFamily && !transferStore.metrics" tone="neutral" class="shrink-0">{{ transferStore.ipFamily }}</AppBadge>
      <AppBadge v-if="!desktop && showBytes && progressValue !== null" :tone="phaseTone">{{ progressValue }}%</AppBadge>
      <AppButton v-if="busy" variant="secondary" :disabled="stopping" @click="cancel()">{{ t('transfer.cancel') }}</AppButton>
      <button v-else type="button" class="h-icon-btn" :aria-label="t('common.close')" :title="t('common.close')" @click="resetTransfer">
        <AppIcon name="x" />
      </button>
    </template>

    <div v-if="peer" class="flex min-w-0 flex-col gap-1">
      <p class="flex min-w-0 flex-wrap items-center gap-2">
        <AppIcon name="devices" :size="20" />
        <bdi class="min-w-0 flex-[1_1_11rem] [overflow-wrap:anywhere] font-medium" :title="peer">{{ peer }}</bdi>
        <span v-if="waiting && transferStore.waitingSinceMs" class="text-caption-1 tnum text-neutral-foreground-2">
          {{ t('transfer.waitTime', { time: waitingTime }) }}
        </span>
      </p>
      <p v-if="waiting && transferStore.stage === 'waiting'" class="text-body-1 text-neutral-foreground-2">
        {{ t(transferStore.direction === 'receive' ? 'transfer.waitHint' : 'transfer.recipientHint') }}
      </p>
      <p v-if="!desktop && waiting" class="text-caption-1 text-neutral-foreground-2">{{ t('mobile.backgroundLimits') }}</p>
      <details v-if="waiting && transferStore.stage === 'waiting'" class="mt-1 text-caption-1 text-neutral-foreground-2">
        <summary class="cursor-pointer">{{ t('transfer.waitingHelp') }}</summary>
        <p class="mt-1">{{ t('transfer.waitingHelpHint') }}</p>
        <div class="mt-2 flex flex-wrap gap-2">
          <AppButton v-if="transferStore.direction === 'receive'" variant="secondary" :disabled="stopping"
            @click="cancel({ router: $router, route: '/transfer' })">{{ t('transfer.switchToSend') }}</AppButton>
          <AppButton variant="text" :disabled="stopping" @click="cancel({ router: $router, route: '/devices' })">{{ t('transfer.managePairing') }}</AppButton>
        </div>
      </details>
    </div>
    <p v-if="busy && transferStore.stage === 'reconnecting'" class="text-body-1 text-neutral-foreground-2">
      {{ t('transfer.reconnecting', { count: transferStore.attempt }) }}
    </p>

    <div v-if="transferStore.fileName && !transferStore.receipt" class="flex min-w-0 items-center gap-2 text-neutral-foreground-2">
      <AppIcon name="file" :size="20" />
      <span class="truncate" :title="transferStore.fileName">{{ transferStore.fileName }}</span>
    </div>
    <Transition name="rise">
    <div
      v-if="!peer && transferStore.phase === 'waiting' && transferStore.code"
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

    <p v-if="transferStore.metrics?.pack?.skippedLinks" role="status" class="text-body-1">
      {{ t('transfer.skippedLinks', { count: transferStore.metrics.pack.skippedLinks }) }}
    </p>
    <TransferMetrics v-if="transferStore.metrics && showProgress" />
    <p v-if="showBytes && transferStore.total == null" class="text-caption-1 text-neutral-foreground-2">
      {{ t(transferStore.direction === 'send' ? 'transfer.streamingSend' : 'transfer.streamingReceive') }}
    </p>

    <div v-if="waitingPaused" role="status" class="text-body-1">
      <p>{{ transferFailure(transferStore.errorCode) }}</p>
      <p class="mt-1">{{ t(transferStore.direction === 'send' ? 'transfer.reselectAfterPause' : 'transfer.confirmAfterPause') }}</p>
    </div>
    <div v-else-if="transferStore.phase === 'failed'" class="h-notice h-notice--danger" role="alert">
      <AppIcon name="error" :size="16" class="h-notice-icon" />
      <span class="min-w-0 [overflow-wrap:anywhere]">{{ transferFailure(transferStore.errorCode) }}</span>
    </div>
    <AppButton v-if="transferStore.phase === 'failed' && transferStore.errorCode === 'PAIRING_CHANGED'"
      variant="secondary" @click="$router.push('/devices')">{{ t('transfer.reviewPairing') }}</AppButton>

    <details v-if="transferStore.phase === 'failed'" class="text-caption-1 text-neutral-foreground-2">
      <summary class="cursor-pointer">{{ t('transfer.diagnosticDetails') }}</summary>
      <p class="mt-1 [overflow-wrap:anywhere]">{{ safeErrorCode(transferStore.errorCode) }}
        <template v-if="transferStore.stage"> · {{ t(`transfer.stages.${transferStore.stage}`) }}</template>
        <template v-if="transferStore.attempt"> · {{ t('transfer.attempts', { count: transferStore.attempt }) }}</template>
      </p>
      <AppButton variant="text" @click="copyDiagnostic">{{ t('transfer.copyDiagnostic') }}</AppButton>
    </details>
    <p v-if="transferStore.phase === 'failed' && transferStore.direction === 'send' && selection.retry && !['RECEIPT_UNKNOWN', 'PAIRING_CHANGED'].includes(transferStore.errorCode ?? '')"
      class="f-body-1 text-neutral-foreground-2">{{ t(selection.recipient ? 'transfer.retryDirectHint' : 'transfer.retryHint') }}</p>

  </AppCard>
</template>

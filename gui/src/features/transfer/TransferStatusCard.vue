<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import { useI18n } from "vue-i18n";

import { AppBadge, AppButton, AppCard, AppIcon, AppProgress, toast } from "@ui";
import { commands } from "@/bridge/commands";
import { formatBytes } from "@/ui/shared/format";
import { isTransferBusy, transferStore } from "@/stores/transfer";

const { t } = useI18n();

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
  if (total != null && total > 0) return Math.min(100, Math.round((bytes / total) * 100));
  return null;
});

const showProgress = computed(() => busy.value || transferStore.phase === "completed");
const showBytes = computed(
  () => transferStore.phase === "transferring" && transferStore.total != null,
);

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
  } catch (error) {
    toast.error(t("transfer.error", { error: String(error) }));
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
  <AppCard>
    <template #header>
      <span class="h-card-heading">
        <AppIcon name="transfer" :size="20" class="h-card-heading-icon" />
        <span class="f-subtitle-2">{{ t("transfer.title") }}</span>
      </span>
    </template>
    <template #actions>
      <AppBadge :tone="phaseTone">{{ t(`transfer.status.${transferStore.phase}`) }}</AppBadge>
    </template>

    <div
      v-if="transferStore.phase === 'waiting' && transferStore.code"
      class="flex flex-col items-center gap-2 rounded-fluent-lg border border-neutral-stroke-2 bg-neutral-background-3 p-4 text-center"
    >
      <span class="f-caption-1 text-neutral-foreground-2">{{ t("transfer.yourCode") }}</span>
      <code class="f-title-1 h-mono max-w-full select-all break-all text-brand-foreground-1">
        {{ transferStore.code }}
      </code>
      <AppButton variant="secondary" @click="copyCode">
        <AppIcon :name="copiedCode ? 'check' : 'copy'" :size="16" />
        {{ copiedCode ? t("common.copied") : t("transfer.copyCode") }}
      </AppButton>
    </div>

    <AppProgress v-if="showProgress" :value="progressValue" :tone="progressTone" />

    <p v-if="showBytes" class="f-body-1 tnum m-0 text-neutral-foreground-2">
      {{ formatBytes(transferStore.bytes) }} / {{ formatBytes(transferStore.total ?? 0) }}
      <template v-if="transferStore.speed"> · {{ formatBytes(transferStore.speed) }}/s</template>
    </p>

    <div v-if="transferStore.receipt" class="h-notice h-notice--success" role="status">
      <AppIcon name="success" :size="16" class="h-notice-icon" />
      <span>{{ t("transfer.receivedOk", { name: transferStore.receipt.fileName }) }}</span>
    </div>

    <div v-if="transferStore.error" class="h-notice h-notice--danger" role="alert">
      <AppIcon name="error" :size="16" class="h-notice-icon" />
      <span>{{ t("transfer.error", { error: transferStore.error }) }}</span>
    </div>

    <div v-if="busy" class="flex justify-end">
      <AppButton variant="secondary" @click="cancel">
        <AppIcon name="x" :size="16" />
        {{ t("transfer.cancel") }}
      </AppButton>
    </div>
  </AppCard>
</template>

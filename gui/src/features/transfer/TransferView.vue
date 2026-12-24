<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useRouter } from "vue-router";

import {
  AppBadge,
  AppButton,
  AppCard,
  AppIcon,
  AppProgress,
  AppSwitch,
  AppTextField,
  toast,
} from "@ui";
import { commands } from "@/bridge/commands";
import { formatBytes } from "@/ui/shared/format";
import { transferStore } from "@/stores/transfer";

const { t } = useI18n();
const router = useRouter();

const receiveCode = ref("");
const pairSend = ref(false);
const pairReceive = ref(false);
const dragActive = ref(false);
const copiedCode = ref(false);
let copyResetTimer: ReturnType<typeof setTimeout> | null = null;

const busy = computed(() => {
  const phase = transferStore.phase;
  return phase === "preparing" || phase === "waiting" || phase === "transferring";
});

const finished = computed(() => {
  const phase = transferStore.phase;
  return phase === "completed" || phase === "failed" || phase === "cancelled";
});

const showStatus = computed(() => busy.value || finished.value);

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
  if (phase === "transferring") return null;
  return null;
});

const showProgress = computed(() => busy.value || transferStore.phase === "completed");

const showBytes = computed(
  () => transferStore.phase === "transferring" && transferStore.total != null,
);

async function pickFile(): Promise<void> {
  if (busy.value) return;
  try {
    const path = await commands.pickSendFile();
    if (!path) return;
    const info = await commands.validateSendFile(path);
    transferStore.pendingFile = { path, ...info };
    transferStore.error = null;
  } catch (error) {
    toast.error(t("transfer.error", { error: String(error) }));
  }
}

async function startSend(): Promise<void> {
  const file = transferStore.pendingFile;
  if (!file || busy.value) return;
  try {
    await commands.startSend(file.path, pairSend.value);
    transferStore.pendingFile = null;
  } catch (error) {
    toast.error(t("transfer.error", { error: String(error) }));
  }
}

async function startReceive(): Promise<void> {
  const code = receiveCode.value.trim();
  if (!code || busy.value) return;
  try {
    await commands.startReceiveCode(code, pairReceive.value);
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

function removePending(): void {
  transferStore.pendingFile = null;
}

function openInbox(): void {
  void router.push("/inbox");
}

onMounted(() => {
  if (transferStore.phase === "completed" || transferStore.phase === "failed" || transferStore.phase === "cancelled") {
    transferStore.phase = "idle";
    transferStore.receipt = null;
    transferStore.error = null;
  }
});
</script>

<template>
  <section class="h-page">
    <header class="h-page-head">
      <div>
        <h1 class="h-title">{{ t("transfer.title") }}</h1>
        <p class="h-page-sub">{{ t("transfer.subtitle") }}</p>
      </div>
    </header>

    <div class="h-grid-2 pair-grid">
      <AppCard class="pair-card">
        <template #header>
          <span class="h-card-heading">
            <AppIcon name="upload" :size="16" class="h-card-heading-icon" />
            <span class="h-body-strong">{{ t("transfer.sendTitle") }}</span>
          </span>
        </template>

        <button
          type="button"
          class="dropzone"
          :class="{ active: dragActive }"
          :disabled="busy"
          @click="pickFile"
          @dragenter.prevent="dragActive = true"
          @dragover.prevent="dragActive = true"
          @dragleave.prevent="dragActive = false"
          @drop.prevent="dragActive = false"
        >
          <span class="dropzone-icon">
            <AppIcon name="upload" :size="22" />
          </span>
          <span class="dropzone-title">{{ t("transfer.dropTitle") }}</span>
          <span class="dropzone-hint">{{ t("transfer.dropHint") }}</span>
        </button>

        <div v-if="transferStore.pendingFile" class="file-chip">
          <span class="file-chip-icon">
            <AppIcon name="file" :size="18" />
          </span>
          <span class="file-chip-meta">
            <span class="file-chip-name">{{ transferStore.pendingFile.name }}</span>
            <span class="file-chip-size tnum">{{ formatBytes(transferStore.pendingFile.size) }}</span>
          </span>
          <button
            type="button"
            class="h-icon-btn"
            :aria-label="t('transfer.removeFile')"
            :title="t('transfer.removeFile')"
            :disabled="busy"
            @click="removePending"
          >
            <AppIcon name="x" :size="14" />
          </button>
        </div>

        <AppSwitch v-model="pairSend" :label="t('transfer.pairSend')" :disabled="busy" />

        <div class="h-card-actions">
          <AppButton variant="secondary" :disabled="busy" @click="pickFile">
            <AppIcon name="folder" :size="14" />
            {{ transferStore.pendingFile ? t("transfer.pickAnother") : t("transfer.pickFile") }}
          </AppButton>
          <AppButton variant="primary" :disabled="busy || !transferStore.pendingFile" @click="startSend">
            <AppIcon name="send" :size="14" />
            {{ t("transfer.startSend") }}
          </AppButton>
        </div>
      </AppCard>

      <AppCard class="pair-card">
        <template #header>
          <span class="h-card-heading">
            <AppIcon name="download" :size="16" class="h-card-heading-icon" />
            <span class="h-body-strong">{{ t("transfer.receiveTitle") }}</span>
          </span>
        </template>

        <AppTextField
          v-model="receiveCode"
          :label="t('transfer.yourCode')"
          :placeholder="t('transfer.codePlaceholder')"
          :disabled="busy"
          mono
        />

        <AppSwitch v-model="pairReceive" :label="t('transfer.pairReceive')" :disabled="busy" />

        <div class="h-card-actions">
          <AppButton
            variant="primary"
            :disabled="busy || receiveCode.trim().length === 0"
            @click="startReceive"
          >
            <AppIcon name="receive" :size="14" />
            {{ t("transfer.startReceive") }}
          </AppButton>
        </div>
      </AppCard>
    </div>

    <Transition name="rise">
      <AppCard v-if="showStatus" class="status-card">
        <template #header>
          <span class="h-card-heading">
            <AppIcon name="transfer" :size="16" class="h-card-heading-icon" />
            <span class="h-body-strong">{{ t("transfer.title") }}</span>
          </span>
        </template>
        <template #actions>
          <AppBadge :tone="phaseTone">{{ t(`transfer.status.${transferStore.phase}`) }}</AppBadge>
        </template>

        <div v-if="transferStore.phase === 'waiting' && transferStore.code" class="code-block">
          <span class="code-label">{{ t("transfer.yourCode") }}</span>
          <code class="code-value h-display h-mono">{{ transferStore.code }}</code>
          <div class="code-actions">
            <AppButton variant="secondary" @click="copyCode">
              <AppIcon :name="copiedCode ? 'check' : 'copy'" :size="14" />
              {{ copiedCode ? t("common.copied") : t("transfer.copyCode") }}
            </AppButton>
          </div>
        </div>

        <AppProgress
          v-if="showProgress"
          :value="progressValue"
          :tone="progressTone"
        />

        <p v-if="showBytes" class="transfer-meta tnum">
          {{ formatBytes(transferStore.bytes) }} / {{ formatBytes(transferStore.total ?? 0) }}
          <template v-if="transferStore.speed"> · {{ formatBytes(transferStore.speed) }}/s</template>
        </p>

        <div v-if="transferStore.receipt" class="h-notice h-notice--success" role="status">
          <AppIcon name="success" :size="16" class="h-notice-icon" />
          <span>{{ t("transfer.receivedOk", { name: transferStore.receipt.fileName }) }}</span>
          <button type="button" class="h-notice-action" @click="openInbox">
            {{ t("transfer.openInbox") }}
          </button>
        </div>

        <div v-if="transferStore.error" class="h-notice h-notice--danger" role="alert">
          <AppIcon name="error" :size="16" class="h-notice-icon" />
          <span>{{ t("transfer.error", { error: transferStore.error }) }}</span>
        </div>

        <div v-if="busy" class="status-actions">
          <AppButton variant="secondary" @click="cancel">
            <AppIcon name="x" :size="14" />
            {{ t("transfer.cancel") }}
          </AppButton>
        </div>
      </AppCard>
    </Transition>
  </section>
</template>

<style scoped>
.pair-grid {
  align-items: stretch;
}

.pair-card {
  height: 100%;
}

.pair-card :deep(.h-card-actions) {
  margin-top: auto;
}

.dropzone {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 6px;
  width: 100%;
  min-height: 132px;
  padding: 18px 16px;
  border-radius: var(--h-radius-md);
  border: 1px dashed var(--h-stroke-strong);
  background: var(--h-control);
  color: var(--h-foreground);
  text-align: center;
  cursor: pointer;
  transition:
    background-color var(--h-motion-med) linear,
    border-color var(--h-motion-med) linear;
}

.dropzone:hover:not(:disabled) {
  background: var(--h-control-hover);
  border-color: var(--h-ink2);
}

.dropzone.active {
  border-color: var(--h-accent);
  background: var(--h-accent-soft);
}

.dropzone:disabled {
  opacity: 0.5;
  cursor: default;
}

.dropzone-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: 8px;
  background: var(--h-accent-soft);
  color: var(--h-accent);
}

.dropzone-title {
  font-size: 13px;
  font-weight: 600;
}

.dropzone-hint {
  max-width: 320px;
  font-size: 12px;
  line-height: 16px;
  color: var(--h-ink2);
}

.file-chip {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 8px 8px 12px;
  border-radius: var(--h-radius-sm);
  border: 1px solid var(--h-stroke);
  background: var(--h-control);
}

.file-chip-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  flex-shrink: 0;
  border-radius: 6px;
  background: var(--h-accent-soft);
  color: var(--h-accent);
}

.file-chip-meta {
  display: flex;
  flex-direction: column;
  gap: 1px;
  flex: 1;
  min-width: 0;
}

.file-chip-name {
  font-size: 13px;
  font-weight: 500;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.file-chip-size {
  font-size: 12px;
  color: var(--h-ink2);
}

.code-block {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  padding: 16px;
  border-radius: var(--h-radius-md);
  border: 1px solid var(--h-stroke);
  background: var(--h-control);
  text-align: center;
}

.code-label {
  font-size: 12px;
  color: var(--h-ink2);
}

.code-value {
  color: var(--h-accent);
  letter-spacing: 0.02em;
  user-select: all;
  overflow-wrap: anywhere;
}

.code-actions {
  display: flex;
  justify-content: center;
  gap: 8px;
}

.transfer-meta {
  margin: 0;
  font-size: 12px;
  line-height: 16px;
  color: var(--h-ink2);
}

.status-actions {
  display: flex;
  justify-content: flex-end;
}

.rise-enter-active,
.rise-leave-active {
  transition:
    opacity var(--h-motion-med) linear,
    transform var(--h-motion-med) var(--h-ease-standard);
}

.rise-enter-from,
.rise-leave-to {
  opacity: 0;
  transform: translateY(8px);
}
</style>

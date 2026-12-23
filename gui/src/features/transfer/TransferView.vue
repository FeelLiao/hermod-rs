<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";

import { AppButton, AppCard, AppProgress, AppSwitch, AppTextField } from "@ui";
import { commands } from "@/bridge/commands";
import { formatBytes } from "@/ui/shared/format";
import { transferStore } from "@/stores/transfer";

const { t } = useI18n();

const receiveCode = ref("");
const pairSend = ref(false);
const pairReceive = ref(false);
const busy = computed(() => transferStore.phase !== "idle" && transferStore.phase !== "completed" && transferStore.phase !== "failed" && transferStore.phase !== "cancelled");

const progressValue = computed<number | null>(() => {
  if (transferStore.phase === "preparing" || transferStore.phase === "waiting") return null;
  if (transferStore.total != null && transferStore.total > 0) {
    return Math.round((transferStore.bytes / transferStore.total) * 100);
  }
  return transferStore.phase === "transferring" ? null : 0;
});

async function pickFile(): Promise<void> {
  try {
    const path = await commands.pickSendFile();
    if (!path) return;
    const info = await commands.validateSendFile(path);
    transferStore.pendingFile = { path, ...info };
  } catch (error) {
    transferStore.error = String(error);
  }
}

async function startSend(): Promise<void> {
  const file = transferStore.pendingFile;
  if (!file) return;
  try {
    await commands.startSend(file.path, pairSend.value);
    transferStore.pendingFile = null;
  } catch (error) {
    transferStore.error = String(error);
  }
}

async function startReceive(): Promise<void> {
  const code = receiveCode.value.trim();
  if (!code) return;
  try {
    await commands.startReceiveCode(code, pairReceive.value);
  } catch (error) {
    transferStore.error = String(error);
  }
}

async function cancel(): Promise<void> {
  try {
    await commands.cancelTransfer();
  } catch (error) {
    transferStore.error = String(error);
  }
}

async function copyCode(): Promise<void> {
  if (transferStore.code) await navigator.clipboard.writeText(transferStore.code);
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
  <section class="flex max-w-xl flex-col gap-6">
    <h1 class="text-xl font-semibold">{{ t("transfer.title") }}</h1>

    <AppCard>
      <div class="flex flex-col gap-3">
        <h2 class="text-sm font-semibold">{{ t("transfer.sendTitle") }}</h2>
        <p class="text-xs opacity-60">{{ t("transfer.dropHint") }}</p>
        <p v-if="transferStore.pendingFile" class="text-sm">
          {{ t("transfer.fileSelected", { name: transferStore.pendingFile.name, size: formatBytes(transferStore.pendingFile.size) }) }}
        </p>
        <div class="flex flex-wrap gap-2">
          <AppButton variant="secondary" :disabled="busy" @click="pickFile">
            {{ transferStore.pendingFile ? t("transfer.pickAnother") : t("transfer.pickFile") }}
          </AppButton>
          <AppButton variant="primary" :disabled="busy || !transferStore.pendingFile" @click="startSend">
            {{ t("transfer.startSend") }}
          </AppButton>
        </div>
        <AppSwitch v-model="pairSend" :label="t('transfer.pairSend')" :disabled="busy" />
      </div>
    </AppCard>

    <AppCard>
      <div class="flex flex-col gap-3">
        <h2 class="text-sm font-semibold">{{ t("transfer.receiveTitle") }}</h2>
        <AppTextField
          v-model="receiveCode"
          :label="t('transfer.codePlaceholder')"
          :placeholder="t('transfer.codePlaceholder')"
          :disabled="busy"
        />
        <div class="flex flex-wrap gap-2">
          <AppButton variant="primary" :disabled="busy || receiveCode.trim().length === 0" @click="startReceive">
            {{ t("transfer.startReceive") }}
          </AppButton>
        </div>
        <AppSwitch v-model="pairReceive" :label="t('transfer.pairReceive')" :disabled="busy" />
      </div>
    </AppCard>

    <AppCard v-if="busy || transferStore.phase === 'completed' || transferStore.phase === 'failed' || transferStore.phase === 'cancelled'">
      <div class="flex flex-col gap-3">
        <p class="text-sm font-semibold">{{ t(`transfer.status.${transferStore.phase}`) }}</p>
        <p v-if="transferStore.code && transferStore.phase === 'waiting'" class="text-lg font-semibold tracking-wider" style="color: var(--h-accent)">
          {{ transferStore.code }}
        </p>
        <AppButton v-if="transferStore.phase === 'waiting'" variant="secondary" @click="copyCode">
          {{ t("transfer.copyCode") }}
        </AppButton>
        <AppProgress :value="progressValue" />
        <p v-if="transferStore.total != null && transferStore.phase === 'transferring'" class="text-xs opacity-70">
          {{ formatBytes(transferStore.bytes) }} / {{ formatBytes(transferStore.total) }}
          <template v-if="transferStore.speed"> · {{ formatBytes(transferStore.speed) }}/s</template>
        </p>
        <p v-if="transferStore.receipt" class="text-sm">
          {{ t("transfer.receivedOk", { name: transferStore.receipt.fileName }) }}
        </p>
        <p v-if="transferStore.error" class="text-sm" style="color: var(--h-error)">
          {{ t("transfer.error", { error: transferStore.error }) }}
        </p>
        <div v-if="busy">
          <AppButton variant="text" @click="cancel">{{ t("transfer.cancel") }}</AppButton>
        </div>
      </div>
    </AppCard>
  </section>
</template>

<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";

import { AppButton, AppCard, AppIcon, AppPageHeader, AppSwitch, toast } from "@ui";
import { commands } from "@/bridge/commands";
import { formatBytes } from "@/ui/shared/format";
import { isTransferBusy, isTransferFinished, transferStore } from "@/stores/transfer";
import TransferStatusCard from "./TransferStatusCard.vue";
import SendPanel from "./SendPanel.vue";

const { t } = useI18n();
const desktop = __HERMOD_PLATFORM__ === "windows";
const submitting = ref(false);

const pairSend = ref(false);
const dragActive = ref(false);

const busy = computed(() => isTransferBusy(transferStore.phase));
const showStatus = computed(() => busy.value || isTransferFinished(transferStore.phase));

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
  if (!file || busy.value || submitting.value) return;
  submitting.value = true;
  try {
    await commands.startSend(file.path, pairSend.value);
    if (transferStore.pendingFile === file) transferStore.pendingFile = null;
  } catch (error) {
    toast.error(t("transfer.error", { error: String(error) }));
  } finally {
    submitting.value = false;
  }
}

function removePending(): void {
  transferStore.pendingFile = null;
}
</script>

<template>
  <section class="h-page" :class="!desktop && 'h-page--narrow'">
    <AppPageHeader :title="t('transfer.title')" :description="desktop ? undefined : t('transfer.subtitle')" :divider="!desktop" />

    <SendPanel v-if="desktop && !busy" v-model="pairSend" :disabled="submitting" @pick="pickFile" @remove="removePending" @send="startSend" />
    <AppCard v-else-if="!desktop">
      <template #header>
        <span class="h-card-heading">
          <AppIcon name="upload" :size="20" class="h-card-heading-icon" />
          <span class="f-subtitle-2">{{ t("transfer.sendTitle") }}</span>
        </span>
      </template>

      <button
        type="button"
        class="flex min-h-[132px] w-full flex-col items-center justify-center gap-2 rounded-fluent-xl border border-dashed border-neutral-stroke-1 bg-neutral-background-1 px-4 py-5 text-center text-neutral-foreground-1 transition-colors duration-fluent-normal ease-fluent-decelerate-max hover:border-neutral-stroke-1-hover hover:bg-neutral-background-1-hover disabled:cursor-default disabled:border-neutral-stroke-disabled disabled:bg-neutral-background-disabled disabled:text-neutral-foreground-disabled"
        :class="
          dragActive &&
          'border-compound-brand-stroke bg-brand-background-2 ring-1 ring-compound-brand-stroke ring-inset'
        "
        :disabled="busy"
        @click="pickFile"
        @dragenter.prevent="dragActive = true"
        @dragover.prevent="dragActive = true"
        @dragleave.prevent="dragActive = false"
        @drop.prevent="dragActive = false"
      >
        <span class="flex h-10 w-10 items-center justify-center text-neutral-foreground-2">
          <AppIcon name="upload" :size="32" />
        </span>
        <span class="f-subtitle-2">
          {{ dragActive ? t("transfer.dropRelease") : t("transfer.dropTitle") }}
        </span>
        <span class="f-body-1 max-w-[340px] text-neutral-foreground-2">
          {{ t("transfer.dropHint") }}
        </span>
      </button>

      <div
        v-if="transferStore.pendingFile"
        class="flex items-center gap-3 rounded-fluent-md border border-neutral-stroke-2 bg-neutral-background-3 py-2 pl-3 pr-2"
      >
        <span class="flex h-8 w-8 shrink-0 items-center justify-center text-neutral-foreground-2">
          <AppIcon name="file" :size="20" />
        </span>
        <span class="flex min-w-0 flex-1 flex-col gap-0.5">
          <span class="f-body-1-strong truncate">{{ transferStore.pendingFile.name }}</span>
          <span class="f-caption-1 tnum text-neutral-foreground-2">
            {{ formatBytes(transferStore.pendingFile.size) }}
          </span>
        </span>
        <button
          type="button"
          class="h-icon-btn"
          :aria-label="t('transfer.removeFile')"
          :title="t('transfer.removeFile')"
          :disabled="busy"
          @click="removePending"
        >
          <AppIcon name="x" :size="16" />
        </button>
      </div>

      <AppSwitch v-model="pairSend" :label="t('transfer.pairSend')" :disabled="busy" />

      <div class="flex flex-wrap items-center justify-end gap-2">
        <AppButton variant="secondary" :disabled="busy" @click="pickFile">
          <AppIcon name="folder" :size="16" />
          {{ transferStore.pendingFile ? t("transfer.pickAnother") : t("transfer.pickFile") }}
        </AppButton>
        <AppButton variant="primary" :disabled="busy || !transferStore.pendingFile" @click="startSend">
          <AppIcon name="send" :size="16" />
          {{ t("transfer.startSend") }}
        </AppButton>
      </div>
    </AppCard>

    <Transition name="rise">
      <TransferStatusCard v-if="showStatus" />
    </Transition>
  </section>
</template>

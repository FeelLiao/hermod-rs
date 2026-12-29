<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";

import { AppButton, AppCard, AppIcon, AppPageHeader, AppSwitch, toast } from "@ui";
import { commands } from "@/bridge/commands";
import { formatBytes } from "@/ui/shared/format";
import { isTransferBusy, resetTransfer, showTransferStatus, transferStore } from "@/stores/transfer";
import { checkLocalNetwork } from "./localNetwork";
import TransferStatusCard from "./TransferStatusCard.vue";
import SendPanel from "./SendPanel.vue";

const { t } = useI18n();
const desktop = __HERMOD_PLATFORM__ === "windows";
const submitting = ref(false);

const pairSend = ref(false);
const picking = ref(false);

const busy = computed(() => isTransferBusy(transferStore.phase));
const showStatus = computed(() => showTransferStatus("send"));

async function pickFile(): Promise<void> {
  if (busy.value || picking.value || submitting.value) return;
  picking.value = true;
  try {
    const path = await commands.pickSendFile();
    if (!path) return;
    const info = await commands.validateSendFile(path);
    if (isTransferBusy(transferStore.phase)) return;
    resetTransfer();
    transferStore.pendingFile = { path, ...info };
  } catch (error) {
    toast.error(t("transfer.error", { error: String(error) }));
  } finally {
    picking.value = false;
  }
}

async function startSend(): Promise<void> {
  const file = transferStore.pendingFile;
  if (!file || busy.value || submitting.value) return;
  submitting.value = true;
  try {
    await checkLocalNetwork();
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
    <AppPageHeader :title="t(desktop ? 'transfer.title' : 'mobile.send')" />

    <Transition name="rise">
      <TransferStatusCard v-if="showStatus" />
    </Transition>

    <SendPanel v-if="desktop && !busy" v-model="pairSend" :disabled="picking || submitting" @pick="pickFile" @remove="removePending" @send="startSend" />
    <template v-else-if="!desktop && !busy">
      <AppCard class="md-tonal relative items-center text-center" :aria-busy="picking">
        <svg viewBox="0 0 168 112" class="mt-2 h-28 w-42 max-w-full" fill="none" aria-hidden="true">
          <circle cx="82" cy="56" r="54" fill="var(--md-surface)" opacity=".6" />
          <g transform="rotate(-10 78 54)">
            <rect x="39" y="20" width="68" height="78" rx="14" fill="var(--md-surface)" />
            <path d="M53 38h23m-23 10h37m-37 10h19" stroke="var(--md-primary)" stroke-width="5" stroke-linecap="round" opacity=".55" />
          </g>
          <g transform="rotate(9 111 65)">
            <rect x="76" y="36" width="62" height="62" rx="21" fill="var(--md-primary)" />
            <path d="M88 69l38-19-14 35-7-13-17-3zm17 3 21-22" stroke="var(--md-on-primary)" stroke-width="3" stroke-linejoin="round" />
          </g>
          <path d="M133 7l3 8 8 3-8 3-3 8-3-8-8-3 8-3zM24 70l2 6 6 2-6 2-2 6-2-6-6-2 6-2z" fill="var(--md-primary)" />
        </svg>
        <div class="flex w-full min-w-0 flex-col items-center gap-2" aria-live="polite">
          <h2 class="max-w-full text-xl leading-7 font-semibold [overflow-wrap:anywhere]">{{ transferStore.pendingFile?.name || t('mobile.choose') }}</h2>
          <p class="max-w-xs text-sm">{{ transferStore.pendingFile ? `${formatBytes(transferStore.pendingFile.size)} · ${t('transfer.readyHint')}` : t('mobile.sendHint') }}</p>
        </div>
        <button v-if="transferStore.pendingFile" type="button" class="h-icon-btn absolute! top-2 right-2" :aria-label="t('transfer.removeFile')" :disabled="picking || submitting" @click="removePending">
          <AppIcon name="x" />
        </button>
        <div class="flex w-full flex-wrap justify-center gap-2 pb-2">
          <AppButton :variant="transferStore.pendingFile ? 'outline' : 'primary'" :disabled="picking || submitting" @click="pickFile">
            <AppIcon name="folder" />{{ picking ? t('mobile.preparing') : t(transferStore.pendingFile ? 'transfer.pickAnother' : 'transfer.pickFile') }}
          </AppButton>
          <AppButton v-if="transferStore.pendingFile" variant="primary" :disabled="picking || submitting" @click="startSend">
            <AppIcon name="send" />{{ t('transfer.sendAction') }}
          </AppButton>
        </div>
      </AppCard>
      <AppCard><AppSwitch v-model="pairSend" :label="t('transfer.pairOption')" :description="t('transfer.pairHint')" :disabled="picking || submitting" /></AppCard>
    </template>

  </section>
</template>

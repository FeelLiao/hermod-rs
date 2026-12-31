<script setup lang="ts">
import NetworkCard from "@/ui/android/NetworkCard.vue";
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { AppPageHeader } from "@ui";
import { isTransferBusy, showTransferStatus, transferStore } from "@/stores/transfer";
import TransferStatusCard from "./TransferStatusCard.vue";
import SendPanel from "./SendPanel.vue";

const { t } = useI18n();
const desktop = __HERMOD_PLATFORM__ === "windows";
const busy = computed(() => isTransferBusy(transferStore.phase));
const showStatus = computed(() => showTransferStatus("send"));
</script>

<template>
  <section class="h-page" :class="!desktop && 'h-page--narrow'">
    <AppPageHeader :title="t('transfer.title')" />
    <NetworkCard v-if="!desktop && !showStatus" />
    <Transition name="rise">
      <TransferStatusCard v-if="showStatus" />
    </Transition>
    <SendPanel v-if="!busy" />
  </section>
</template>

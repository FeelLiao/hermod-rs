<script setup lang="ts">
import { ref } from "vue";
import { useI18n } from "vue-i18n";
import { AppButton, toast } from "@ui";
import { commands } from "@/bridge/commands";
import { appStore } from "@/stores/app";

const { t } = useI18n();
const checking = ref(false);

async function retry(): Promise<void> {
  if (checking.value) return;
  checking.value = true;
  try {
    const id = (await commands.bootstrap()).deviceId;
    if (!id) {
      toast.warning(t("failures.DEVICE_ID_UNAVAILABLE"));
      return;
    }
    appStore.deviceId = id;
    toast.success(t("devices.idReady"));
  } catch {
    toast.warning(t("failures.DEVICE_ID_UNAVAILABLE"));
  } finally {
    checking.value = false;
  }
}
</script>

<template>
  <div class="flex flex-wrap items-center gap-2 text-caption-1 text-neutral-foreground-2" role="status">
    <span class="min-w-0 flex-[1_1_13rem]">{{ t("failures.DEVICE_ID_UNAVAILABLE") }}</span>
    <AppButton variant="text" :disabled="checking" @click="retry">{{ t("devices.retryId") }}</AppButton>
  </div>
</template>

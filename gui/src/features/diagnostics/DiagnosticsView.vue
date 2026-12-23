<script setup lang="ts">
import { ref } from "vue";
import { useI18n } from "vue-i18n";

import { AppButton, AppCard, AppEmptyState } from "@ui";
import { commands } from "@/bridge/commands";
import { logsStore } from "@/stores/logs";

const { t } = useI18n();
const copied = ref(false);

async function copyLogs(): Promise<void> {
  await navigator.clipboard.writeText(logsStore.entries.join("\n"));
  copied.value = true;
  window.setTimeout(() => (copied.value = false), 1500);
}

async function clearLogs(): Promise<void> {
  try {
    await commands.clearLogs();
  } catch (error) {
    console.error(String(error));
  }
}
</script>

<template>
  <section class="flex max-w-3xl flex-col gap-6">
    <div class="flex items-center justify-between">
      <h1 class="text-xl font-semibold">{{ t("diagnostics.title") }}</h1>
      <span class="flex gap-2">
        <AppButton variant="text" @click="copyLogs">
          {{ copied ? t("diagnostics.copied") : t("diagnostics.copy") }}
        </AppButton>
        <AppButton variant="text" @click="clearLogs">{{ t("diagnostics.clear") }}</AppButton>
      </span>
    </div>
    <p class="text-xs opacity-50">{{ t("diagnostics.hint") }}</p>

    <AppCard v-if="logsStore.entries.length > 0">
      <pre class="max-h-96 overflow-y-auto whitespace-pre-wrap font-mono text-xs">{{ logsStore.entries.join("\n") }}</pre>
    </AppCard>

    <AppEmptyState v-else :title="t('diagnostics.empty')" />
  </section>
</template>

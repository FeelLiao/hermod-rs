<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";

import { AppBadge, AppButton, AppCard, AppEmptyState, AppIcon, AppPageHeader, toast } from "@ui";
import { commands } from "@/bridge/commands";
import { logsStore } from "@/stores/logs";

const { t } = useI18n();

const copying = ref(false);
const clearing = ref(false);
const entries = computed(() => logsStore.entries);

function lineClass(line: string): string {
  if (/\b(ERROR|FATAL)\b/.test(line)) return "text-danger";
  if (/\b(WARN|WARNING)\b/.test(line)) return "text-warning";
  return "text-neutral-foreground-2";
}

async function copyLogs(): Promise<void> {
  if (entries.value.length === 0 || copying.value) return;
  copying.value = true;
  try {
    await navigator.clipboard.writeText(entries.value.join("\n"));
    toast.success(t("common.copied"));
  } catch (error) {
    toast.error(t("diagnostics.copyFailed", { error: String(error) }));
  } finally {
    copying.value = false;
  }
}

async function clearLogs(): Promise<void> {
  if (entries.value.length === 0 || clearing.value) return;
  clearing.value = true;
  try {
    await commands.clearLogs();
    toast.success(t("diagnostics.cleared"));
  } catch (error) {
    toast.error(t("diagnostics.clearFailed", { error: String(error) }));
  } finally {
    clearing.value = false;
  }
}
</script>

<template>
  <section class="h-page">
    <AppPageHeader :title="t('diagnostics.title')" :description="t('diagnostics.hint')" divider>
      <template #actions>
        <AppBadge v-if="entries.length > 0" tone="neutral">
          {{ t("diagnostics.count", { count: entries.length }) }}
        </AppBadge>
        <AppButton variant="secondary" :disabled="entries.length === 0 || copying" @click="copyLogs">
          <AppIcon name="copy" :size="16" />
          {{ t("diagnostics.copy") }}
        </AppButton>
        <AppButton variant="secondary" :disabled="entries.length === 0 || clearing" @click="clearLogs">
          <AppIcon name="trash" :size="16" />
          {{ t("diagnostics.clear") }}
        </AppButton>
      </template>
    </AppPageHeader>

    <AppCard v-if="entries.length > 0" :padded="false" class="overflow-hidden">
      <div class="max-h-[64vh] overflow-y-auto py-2 font-mono">
        <div
          v-for="(line, index) in entries"
          :key="index"
          class="flex gap-3 whitespace-pre-wrap break-words px-4 py-0.5 text-caption-1 leading-5 transition-colors duration-fluent-faster ease-fluent-linear hover:bg-subtle-background-hover"
        >
          <span class="w-7 shrink-0 select-none text-right text-neutral-foreground-4" aria-hidden="true">
            {{ index + 1 }}
          </span>
          <span class="min-w-0 flex-1" :class="lineClass(line)">{{ line }}</span>
        </div>
      </div>
    </AppCard>

    <AppEmptyState v-else icon="diagnostics" :title="t('diagnostics.empty')" />
  </section>
</template>

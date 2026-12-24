<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";

import { AppBadge, AppButton, AppCard, AppEmptyState, AppIcon, toast } from "@ui";
import { commands } from "@/bridge/commands";
import { logsStore } from "@/stores/logs";

const { t } = useI18n();

const copying = ref(false);
const clearing = ref(false);
const entries = computed(() => logsStore.entries);

function lineTone(line: string): "error" | "warn" | "info" {
  if (/\b(ERROR|FATAL)\b/.test(line)) return "error";
  if (/\b(WARN|WARNING)\b/.test(line)) return "warn";
  return "info";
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
    <header class="h-page-head">
      <div>
        <h1 class="h-title">{{ t("diagnostics.title") }}</h1>
        <p class="h-page-sub">{{ t("diagnostics.hint") }}</p>
      </div>
      <div class="head-actions">
        <AppBadge v-if="entries.length > 0" tone="neutral">
          {{ t("diagnostics.count", { count: entries.length }) }}
        </AppBadge>
        <AppButton variant="secondary" :disabled="entries.length === 0 || copying" @click="copyLogs">
          <AppIcon name="copy" :size="14" />
          {{ t("diagnostics.copy") }}
        </AppButton>
        <AppButton variant="secondary" :disabled="entries.length === 0 || clearing" @click="clearLogs">
          <AppIcon name="trash" :size="14" />
          {{ t("diagnostics.clear") }}
        </AppButton>
      </div>
    </header>

    <AppCard v-if="entries.length > 0" :padded="false" class="log-card">
      <div class="log-lines h-mono">
        <div
          v-for="(line, index) in entries"
          :key="index"
          class="log-line"
          :data-tone="lineTone(line)"
        >
          <span class="log-index" aria-hidden="true">{{ index + 1 }}</span>
          <span class="log-text">{{ line }}</span>
        </div>
      </div>
    </AppCard>

    <AppEmptyState v-else icon="diagnostics" :title="t('diagnostics.empty')" />
  </section>
</template>

<style scoped>
.head-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
}

.log-card {
  overflow: hidden;
}

.log-lines {
  max-height: 64vh;
  overflow-y: auto;
  padding: 10px 0;
}

.log-line {
  display: flex;
  gap: 12px;
  padding: 2px 14px;
  font-size: 12px;
  line-height: 18px;
  white-space: pre-wrap;
  word-break: break-word;
}

.log-line:hover {
  background: var(--h-hover);
}

.log-index {
  flex-shrink: 0;
  width: 28px;
  text-align: right;
  color: var(--h-ink3);
  user-select: none;
}

.log-text {
  flex: 1;
  min-width: 0;
  color: var(--h-ink2);
}

.log-line[data-tone="warn"] .log-text {
  color: var(--h-warning);
}

.log-line[data-tone="error"] .log-text {
  color: var(--h-danger);
}
</style>

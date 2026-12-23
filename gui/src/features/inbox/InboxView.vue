<script setup lang="ts">
import { useI18n } from "vue-i18n";

import { AppButton, AppCard, AppEmptyState } from "@ui";
import { commands } from "@/bridge/commands";
import { formatBytes } from "@/ui/shared/format";
import { inboxStore } from "@/stores/inbox";

const { t } = useI18n();

async function exportItem(id: string): Promise<void> {
  try {
    const path = await commands.exportInboxItem(id);
    if (path) console.info(t("inbox.exported", { path }));
  } catch (error) {
    console.error(String(error));
  }
}

async function deleteItem(id: string): Promise<void> {
  if (!window.confirm(t("inbox.deleteConfirm"))) return;
  try {
    await commands.deleteInboxItem(id);
  } catch (error) {
    console.error(String(error));
  }
}
</script>

<template>
  <section class="flex max-w-xl flex-col gap-6">
    <h1 class="text-xl font-semibold">{{ t("inbox.title") }}</h1>

    <AppCard v-if="inboxStore.items.length > 0">
      <ul class="flex flex-col gap-4">
        <li
          v-for="item in inboxStore.items"
          :key="item.id"
          class="flex flex-col gap-1 border-b pb-3 last:border-b-0 last:pb-0"
          style="border-color: var(--h-outline)"
        >
          <div class="flex items-center justify-between gap-4 text-sm">
            <span class="truncate font-medium">{{ item.fileName }}</span>
            <span class="flex shrink-0 gap-2">
              <AppButton variant="text" @click="exportItem(item.id)">{{ t("inbox.export") }}</AppButton>
              <AppButton variant="text" @click="deleteItem(item.id)">{{ t("inbox.delete") }}</AppButton>
            </span>
          </div>
          <p class="text-xs opacity-60">
            {{ formatBytes(item.size) }} · {{ new Date(item.receivedAt * 1000).toLocaleString() }}
          </p>
          <p class="truncate text-xs opacity-40">{{ t("inbox.sha") }}: {{ item.sha256 }}</p>
        </li>
      </ul>
    </AppCard>

    <AppEmptyState v-else :title="t('inbox.empty')" />
  </section>
</template>

<script setup lang="ts">
import { ref } from "vue";
import { useI18n } from "vue-i18n";
import { useRouter } from "vue-router";

import {
  AppBadge,
  AppButton,
  AppCard,
  AppDialog,
  AppEmptyState,
  AppIcon,
  toast,
} from "@ui";
import { commands } from "@/bridge/commands";
import type { InboxEntry } from "@/bridge/types";
import { formatBytes } from "@/ui/shared/format";
import { inboxStore } from "@/stores/inbox";

const { t } = useI18n();
const router = useRouter();

const pendingDelete = ref<InboxEntry | null>(null);
const deleting = ref(false);

function formatDate(epochSeconds: number): string {
  return new Date(epochSeconds * 1000).toLocaleString();
}

async function copySha(sha256: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(sha256);
    toast.success(t("common.copied"));
  } catch {
    toast.error(t("common.copyFailed"));
  }
}

async function exportItem(id: string): Promise<void> {
  try {
    const path = await commands.exportInboxItem(id);
    if (path) toast.success(t("inbox.exported", { path }));
  } catch (error) {
    toast.error(t("inbox.exportFailed", { error: String(error) }));
  }
}

function requestDelete(item: InboxEntry): void {
  pendingDelete.value = item;
}

async function confirmDelete(): Promise<void> {
  const target = pendingDelete.value;
  if (!target || deleting.value) return;
  deleting.value = true;
  try {
    const removed = await commands.deleteInboxItem(target.id);
    if (!removed) throw new Error(t("inbox.notFound"));
    pendingDelete.value = null;
    toast.success(t("inbox.deleted"));
  } catch (error) {
    toast.error(t("inbox.deleteFailed", { error: String(error) }));
  } finally {
    deleting.value = false;
  }
}

function cancelDelete(): void {
  if (deleting.value) return;
  pendingDelete.value = null;
}

function goReceive(): void {
  void router.push("/transfer");
}
</script>

<template>
  <section class="h-page">
    <header class="h-page-head">
      <div>
        <h1 class="h-title">{{ t("inbox.title") }}</h1>
      </div>
      <AppBadge v-if="inboxStore.items.length > 0" tone="neutral">
        {{ t("inbox.count", { count: inboxStore.items.length }) }}
      </AppBadge>
    </header>

    <AppCard v-if="inboxStore.items.length > 0" :padded="false" class="list-card">
      <TransitionGroup name="list" tag="ul" class="item-list">
        <li v-for="item in inboxStore.items" :key="item.id" class="item-row">
          <span class="item-icon">
            <AppIcon name="file" :size="18" />
          </span>
          <div class="item-main">
            <span class="item-title" :title="item.fileName">{{ item.fileName }}</span>
            <span class="item-meta tnum">
              {{ formatBytes(item.size) }} · {{ formatDate(item.receivedAt) }}
            </span>
            <button
              type="button"
              class="sha-btn h-mono"
              :title="item.sha256"
              :aria-label="`${t('common.copy')} ${t('inbox.sha')}`"
              @click="copySha(item.sha256)"
            >
              {{ t("inbox.sha") }}: {{ item.sha256.slice(0, 20) }}…
            </button>
          </div>
          <div class="item-actions">
            <button
              type="button"
              class="h-icon-btn"
              :aria-label="t('inbox.export')"
              :title="t('inbox.export')"
              @click="exportItem(item.id)"
            >
              <AppIcon name="download" :size="16" />
            </button>
            <button
              type="button"
              class="h-icon-btn is-danger"
              :aria-label="t('inbox.delete')"
              :title="t('inbox.delete')"
              @click="requestDelete(item)"
            >
              <AppIcon name="trash" :size="16" />
            </button>
          </div>
        </li>
      </TransitionGroup>
    </AppCard>

    <AppEmptyState v-else icon="inbox" :title="t('inbox.empty')" :message="t('inbox.emptyHint')">
      <AppButton variant="primary" @click="goReceive">
        <AppIcon name="receive" :size="14" />
        {{ t("inbox.goReceive") }}
      </AppButton>
    </AppEmptyState>

    <AppDialog
      :open="pendingDelete !== null"
      :title="t('inbox.deleteConfirm')"
      :confirm-text="t('inbox.delete')"
      :cancel-text="t('common.cancel')"
      variant="danger"
      :busy="deleting"
      @update:open="(open: boolean) => { if (!open) cancelDelete(); }"
      @confirm="confirmDelete"
      @cancel="cancelDelete"
    >
      <p class="dialog-file">{{ pendingDelete?.fileName }}</p>
    </AppDialog>
  </section>
</template>

<style scoped>
.list-card {
  overflow: hidden;
}

.item-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
}

.item-row {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 14px;
  border-bottom: 1px solid var(--h-stroke);
  transition: background-color var(--h-motion-fast) linear;
}

.item-row:last-child {
  border-bottom: none;
}

.item-row:hover {
  background: var(--h-hover);
}

.item-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  flex-shrink: 0;
  border-radius: 6px;
  background: var(--h-control);
  color: var(--h-accent);
}

.item-main {
  display: flex;
  flex-direction: column;
  gap: 2px;
  flex: 1;
  min-width: 0;
}

.item-title {
  font-size: 13px;
  font-weight: 500;
  line-height: 18px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.item-meta {
  font-size: 12px;
  line-height: 16px;
  color: var(--h-ink2);
}

.sha-btn {
  align-self: flex-start;
  padding: 0;
  border: none;
  background: transparent;
  color: var(--h-ink3);
  font-size: 11px;
  line-height: 16px;
  cursor: pointer;
  text-align: left;
  max-width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.sha-btn:hover {
  color: var(--h-ink2);
  text-decoration: underline;
}

.item-actions {
  display: flex;
  align-items: center;
  gap: 4px;
  flex-shrink: 0;
}

.dialog-file {
  margin: 0;
  font-size: 13px;
  line-height: 18px;
  color: var(--h-foreground);
  overflow-wrap: anywhere;
}

.list-enter-active,
.list-leave-active {
  transition:
    opacity var(--h-motion-med) linear,
    transform var(--h-motion-med) var(--h-ease-standard);
}

.list-enter-from {
  opacity: 0;
  transform: translateY(-4px);
}

.list-leave-to {
  opacity: 0;
  transform: translateX(8px);
}

.list-move {
  transition: transform var(--h-motion-med) var(--h-ease-standard);
}
</style>

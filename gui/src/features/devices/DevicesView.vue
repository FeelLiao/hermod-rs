<script setup lang="ts">
import { ref } from "vue";
import { useI18n } from "vue-i18n";

import {
  AppBadge,
  AppCard,
  AppDialog,
  AppEmptyState,
  AppIcon,
  AppTextField,
  toast,
} from "@ui";
import { commands } from "@/bridge/commands";
import type { DeviceInfo } from "@/bridge/types";
import { devicesStore } from "@/stores/devices";

const { t } = useI18n();

const renamingId = ref<string | null>(null);
const renameValue = ref("");
const renaming = ref(false);
const pendingRemove = ref<DeviceInfo | null>(null);
const removing = ref(false);

function initials(name: string): string {
  const trimmed = name.trim();
  return trimmed ? trimmed.slice(0, 2).toUpperCase() : "?";
}

function beginRename(device: DeviceInfo): void {
  renamingId.value = device.id;
  renameValue.value = device.name;
}

function cancelRename(): void {
  if (renaming.value) return;
  renamingId.value = null;
  renameValue.value = "";
}

async function commitRename(id: string): Promise<void> {
  const name = renameValue.value.trim();
  if (!name || renaming.value) return;
  renaming.value = true;
  try {
    await commands.renameDevice(id, name);
    renamingId.value = null;
    renameValue.value = "";
    toast.success(t("devices.renamed"));
  } catch (error) {
    toast.error(t("devices.renameFailed", { error: String(error) }));
  } finally {
    renaming.value = false;
  }
}

function requestRemove(device: DeviceInfo): void {
  pendingRemove.value = device;
}

function cancelRemove(): void {
  if (removing.value) return;
  pendingRemove.value = null;
}

async function confirmRemove(): Promise<void> {
  const target = pendingRemove.value;
  if (!target || removing.value) return;
  removing.value = true;
  try {
    const removed = await commands.removeDevice(target.id);
    if (!removed) throw new Error(t("devices.notFound"));
    pendingRemove.value = null;
    toast.success(t("devices.removed"));
  } catch (error) {
    toast.error(t("devices.removeFailed", { error: String(error) }));
  } finally {
    removing.value = false;
  }
}
</script>

<template>
  <section class="h-page">
    <header class="h-page-head">
      <div>
        <h1 class="h-title">{{ t("devices.title") }}</h1>
      </div>
      <AppBadge v-if="devicesStore.devices.length > 0" tone="neutral">
        {{ t("devices.count", { count: devicesStore.devices.length }) }}
      </AppBadge>
    </header>

    <AppCard v-if="devicesStore.devices.length > 0" :padded="false" class="list-card">
      <TransitionGroup name="list" tag="ul" class="device-list">
        <li v-for="device in devicesStore.devices" :key="device.id" class="device-row">
          <span class="avatar" aria-hidden="true">{{ initials(device.name) }}</span>

          <div class="device-main">
            <div class="device-head">
              <span class="device-name" :title="device.name">{{ device.name }}</span>
              <AppBadge :tone="device.state === 'active' ? 'success' : 'warning'">
                {{ device.state === "active" ? t("devices.stateActive") : t("devices.statePending") }}
              </AppBadge>
            </div>
            <span class="device-id h-mono" :title="device.id">
              {{ t("devices.deviceId") }}: {{ device.id }}
            </span>
          </div>

          <div v-if="renamingId === device.id" class="rename-form">
            <AppTextField
              v-model="renameValue"
              :label="t('devices.nameLabel')"
              :disabled="renaming"
              autofocus
              @keydown.enter="commitRename(device.id)"
              @keydown.esc="cancelRename"
            />
            <button
              type="button"
              class="h-icon-btn"
              :title="t('devices.rename')"
              :aria-label="t('devices.rename')"
              :disabled="renaming || renameValue.trim().length === 0"
              @click="commitRename(device.id)"
            >
              <AppIcon name="check" :size="16" />
            </button>
            <button
              type="button"
              class="h-icon-btn"
              :title="t('common.cancel')"
              :aria-label="t('common.cancel')"
              :disabled="renaming"
              @click="cancelRename"
            >
              <AppIcon name="x" :size="16" />
            </button>
          </div>

          <div v-else class="device-actions">
            <button
              type="button"
              class="h-icon-btn"
              :title="t('devices.rename')"
              :aria-label="t('devices.rename')"
              @click="beginRename(device)"
            >
              <AppIcon name="edit" :size="16" />
            </button>
            <button
              type="button"
              class="h-icon-btn is-danger"
              :title="t('devices.remove')"
              :aria-label="t('devices.remove')"
              @click="requestRemove(device)"
            >
              <AppIcon name="trash" :size="16" />
            </button>
          </div>
        </li>
      </TransitionGroup>
    </AppCard>

    <AppEmptyState v-else icon="devices" :title="t('devices.empty')" :message="t('devices.emptyHint')" />

    <AppDialog
      :open="pendingRemove !== null"
      :title="t('devices.removeConfirm')"
      :confirm-text="t('devices.remove')"
      :cancel-text="t('common.cancel')"
      variant="danger"
      :busy="removing"
      @update:open="(open: boolean) => { if (!open) cancelRemove(); }"
      @confirm="confirmRemove"
      @cancel="cancelRemove"
    >
      <p class="dialog-hint">
        {{ t("devices.removeConfirmHint", { name: pendingRemove?.name ?? "" }) }}
      </p>
    </AppDialog>
  </section>
</template>

<style scoped>
.list-card {
  overflow: hidden;
}

.device-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
}

.device-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px;
  padding: 12px 14px;
  border-bottom: 1px solid var(--h-stroke);
  transition: background-color var(--h-motion-fast) linear;
}

.device-row:last-child {
  border-bottom: none;
}

.device-row:hover {
  background: var(--h-hover);
}

.avatar {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 36px;
  height: 36px;
  flex-shrink: 0;
  border-radius: 50%;
  background: var(--h-accent-soft);
  color: var(--h-accent);
  font-size: 12px;
  font-weight: 600;
  letter-spacing: 0.02em;
}

.device-main {
  display: flex;
  flex-direction: column;
  gap: 2px;
  flex: 1;
  min-width: 140px;
}

.device-head {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.device-name {
  font-size: 13px;
  font-weight: 500;
  line-height: 18px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.device-id {
  font-size: 11px;
  line-height: 16px;
  color: var(--h-ink2);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.device-actions {
  display: flex;
  align-items: center;
  gap: 4px;
  flex-shrink: 0;
}

.rename-form {
  display: flex;
  align-items: flex-end;
  gap: 4px;
  flex: 1 1 240px;
  max-width: 340px;
}

.rename-form > :first-child {
  flex: 1;
  min-width: 0;
}

.dialog-hint {
  margin: 0;
  font-size: 13px;
  line-height: 19px;
  color: var(--h-ink2);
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

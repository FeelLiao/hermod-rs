<script setup lang="ts">
import { ref } from "vue";
import { useI18n } from "vue-i18n";

import {
  AppBadge,
  AppButton,
  AppCard,
  AppDialog,
  AppEmptyState,
  AppIcon,
  AppPageHeader,
  AppTextField,
  toast,
} from "@ui";
import { commands } from "@/bridge/commands";
import type { DeviceInfo } from "@/bridge/types";
import { deviceIdUnavailable, devicesStore } from "@/stores/devices";
import DeviceIdHint from "./DeviceIdHint.vue";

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
    <AppPageHeader :title="t('devices.title')" divider>
      <template v-if="devicesStore.devices.length" #actions>
        <AppBadge tone="neutral">
          {{ t("devices.count", { count: devicesStore.devices.length }) }}
        </AppBadge>
      </template>

    </AppPageHeader>
    <AppCard v-if="deviceIdUnavailable"><DeviceIdHint /></AppCard>
    <AppCard v-if="devicesStore.devices.length > 0" :padded="false" class="overflow-hidden">
      <TransitionGroup name="list" tag="ul" class="flex list-none flex-col p-0">
        <li
          v-for="device in devicesStore.devices"
          :key="device.id"
          class="flex flex-wrap items-center gap-3 border-b border-neutral-stroke-2 px-4 py-3 transition-colors duration-fluent-fast ease-fluent-linear last:border-b-0 hover:bg-subtle-background-hover"
        >
          <span
            class="flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-brand-background-2 text-caption-1 font-semibold tracking-[0.02em] text-brand-foreground-1"
            aria-hidden="true"
          >
            {{ initials(device.name) }}
          </span>

          <div class="flex min-w-[140px] flex-1 flex-col gap-0.5">
            <div class="flex min-w-0 items-center gap-2">
              <span class="f-body-1-strong truncate" :title="device.name">
                {{ device.name || t('about.device') }}
              </span>
              <AppBadge :tone="device.state === 'active' ? 'success' : 'warning'">
                {{ t(device.state === "active" ? "devices.stateActive" : device.state === "legacy" ? "devices.stateLegacy" : "devices.statePending") }}
              </AppBadge>
            </div>
            <span v-if="device.state === 'legacy'" class="text-caption-1 text-neutral-foreground-2">{{ t('devices.legacyHint') }}</span>
            <span v-else class="h-mono text-caption-1 truncate text-neutral-foreground-2" :title="device.id">
              {{ t("devices.deviceId") }}: {{ device.id }}
            </span>
          </div>

          <div
            v-if="renamingId === device.id"
            class="flex max-w-[340px] flex-[1_1_240px] items-end gap-1"
          >
            <AppTextField
              v-model="renameValue"
              class="min-w-0 flex-1"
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

          <div v-else class="flex shrink-0 items-center gap-1">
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

    <AppEmptyState v-else icon="devices" :title="t('devices.empty')" :message="t('devices.emptyHint')">
      <AppButton @click="$router.push('/transfer')">
        <AppIcon name="send" />{{ t('transfer.sendTitle') }}
      </AppButton>
    </AppEmptyState>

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
      <p class="f-body-1 m-0 text-neutral-foreground-2">
        {{ t("devices.removeConfirmHint", { name: pendingRemove?.name ?? "" }) }}
      </p>
    </AppDialog>
  </section>
</template>

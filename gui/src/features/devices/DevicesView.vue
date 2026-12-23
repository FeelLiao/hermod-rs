<script setup lang="ts">
import { ref } from "vue";
import { useI18n } from "vue-i18n";

import { AppButton, AppCard, AppEmptyState, AppTextField } from "@ui";
import { commands } from "@/bridge/commands";
import { devicesStore } from "@/stores/devices";

const { t } = useI18n();

const renamingId = ref<string | null>(null);
const renameValue = ref("");

function beginRename(id: string, current: string): void {
  renamingId.value = id;
  renameValue.value = current;
}

async function commitRename(id: string): Promise<void> {
  const name = renameValue.value.trim();
  if (!name) return;
  try {
    await commands.renameDevice(id, name);
  } catch (error) {
    console.error(String(error));
  } finally {
    renamingId.value = null;
  }
}

async function removeDevice(id: string): Promise<void> {
  try {
    await commands.removeDevice(id);
  } catch (error) {
    console.error(String(error));
  }
}
</script>

<template>
  <section class="flex max-w-xl flex-col gap-6">
    <h1 class="text-xl font-semibold">{{ t("devices.title") }}</h1>

    <AppCard v-if="devicesStore.devices.length > 0">
      <ul class="flex flex-col gap-4">
        <li
          v-for="device in devicesStore.devices"
          :key="device.id"
          class="flex flex-col gap-2 border-b pb-3 last:border-b-0 last:pb-0"
          style="border-color: var(--h-outline)"
        >
          <div class="flex items-center justify-between gap-4 text-sm">
            <span class="truncate font-medium">{{ device.name }}</span>
            <span
              class="shrink-0 rounded-full px-2 py-0.5 text-[11px]"
              :style="device.state === 'active' ? 'background: var(--h-hover); color: var(--h-accent)' : 'background: var(--h-hover); opacity: 0.7'"
            >
              {{ device.state === "active" ? t("devices.stateActive") : t("devices.statePending") }}
            </span>
          </div>
          <p class="truncate text-xs opacity-50">{{ t("devices.deviceId") }}: {{ device.id }}</p>
          <div v-if="renamingId === device.id" class="flex items-center gap-2">
            <AppTextField v-model="renameValue" :label="t('devices.nameLabel')" class="flex-1" />
            <AppButton variant="primary" @click="commitRename(device.id)">{{ t("devices.rename") }}</AppButton>
          </div>
          <div v-else class="flex gap-2">
            <AppButton variant="text" @click="beginRename(device.id, device.name)">
              {{ t("devices.rename") }}
            </AppButton>
            <AppButton variant="text" @click="removeDevice(device.id)">{{ t("devices.remove") }}</AppButton>
          </div>
        </li>
      </ul>
    </AppCard>

    <AppEmptyState v-else :title="t('devices.empty')" />
  </section>
</template>

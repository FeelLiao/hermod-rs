<script setup lang="ts">
import { computed, ref } from 'vue';
import { NModal } from 'naive-ui';
import { useHermodStore } from '../stores/hermod';
import { HERMOD_ACCENT } from '../theme/fluent';
import type { GuiDeviceDto } from '../types/hermod';

const store = useHermodStore();
const l = store.messages;
const themeMode = store.resolvedTheme;
const isDark = computed(() => themeMode.value === 'dark');
const accent = computed(() => (isDark.value ? HERMOD_ACCENT.dark : HERMOD_ACCENT.light));
const accentFg = computed(() => (isDark.value ? '#081F17' : '#FFFFFF'));

const copiedOwn = ref(false);
const renameTarget = ref<GuiDeviceDto | null>(null);
const renameInput = ref('');
const deleteTarget = ref<GuiDeviceDto | null>(null);

async function copyOwnId() {
  const id = store.state.bootstrap?.device_id;
  if (!id) return;
  try {
    await navigator.clipboard.writeText(id);
    copiedOwn.value = true;
    setTimeout(() => {
      copiedOwn.value = false;
    }, 1600);
  } catch {
    // ignore
  }
}

function openRename(device: GuiDeviceDto) {
  renameTarget.value = device;
  renameInput.value = device.name;
}

async function confirmRename() {
  const target = renameTarget.value;
  if (!target) return;
  renameTarget.value = null;
  await store.renameDevice(target.device_id, renameInput.value);
}

async function confirmRemove() {
  const target = deleteTarget.value;
  if (!target) return;
  deleteTarget.value = null;
  await store.removeDevice(target.device_id);
}
</script>

<template>
  <div class="flex flex-col gap-4">
    <div class="flex items-start justify-between gap-3">
      <p class="text-[14.5px] leading-relaxed m-0" style="color: var(--hermod-text-secondary);">
        {{ l.deviceHint }}
      </p>
      <fv-button
        :theme="themeMode"
        icon="Refresh"
        :disabled="store.state.operating"
        :border-radius="6"
        class="shrink-0"
        @click="store.refreshDevices()"
      >
        {{ l.refresh }}
      </fv-button>
    </div>

    <!-- Own Device Card -->
    <section class="fluent-card-accent p-5 flex flex-col gap-3">
      <div class="flex items-center justify-between gap-3">
        <div class="flex items-center gap-2.5">
          <i class="ms-Icon ms-Icon--Devices3 text-lg" style="color: var(--hermod-accent);" />
          <h3 class="text-base font-semibold m-0" style="color: var(--hermod-text);">
            {{ l.ownDevice }}
          </h3>
        </div>
        <fv-button
          :theme="themeMode"
          :icon="copiedOwn ? 'CheckMark' : 'Copy'"
          :border-radius="6"
          @click="copyOwnId"
        >
          {{ copiedOwn ? l.copied : l.copy }}
        </fv-button>
      </div>
      <div
        class="fluent-mono text-[13.5px] break-all select-all"
        style="color: var(--hermod-text-secondary);"
      >
        {{ store.state.bootstrap?.device_id ?? '' }}
      </div>
    </section>

    <!-- Empty State -->
    <section
      v-if="store.state.devices.length === 0"
      class="fluent-card p-10 flex flex-col items-center justify-center gap-3 text-center"
    >
      <i class="ms-Icon ms-Icon--Devices3 text-4xl" style="color: var(--hermod-accent);" />
      <div class="text-base font-semibold" style="color: var(--hermod-text);">
        {{ l.emptyDevices }}
      </div>
    </section>

    <!-- Paired / Pending Device List -->
    <div v-else class="flex flex-col gap-3">
      <section
        v-for="device in store.state.devices"
        :key="device.device_id"
        class="fluent-card p-5 flex flex-col gap-3"
      >
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h3 class="text-base sm:text-lg font-semibold m-0 break-all" style="color: var(--hermod-text);">
            {{ device.name }}
          </h3>
          <span
            class="inline-flex items-center gap-1.5 text-xs font-semibold px-2.5 py-1 rounded-full"
            :style="{
              background: device.active ? 'var(--hermod-accent-tint)' : 'var(--hermod-card-alt)',
              color: device.active ? 'var(--hermod-accent)' : 'var(--hermod-text-secondary)',
              border: '1px solid var(--hermod-border)',
            }"
          >
            <i
              class="ms-Icon text-xs"
              :class="device.active ? 'ms-Icon--Shield' : 'ms-Icon--Sync'"
            />
            {{ device.active ? l.paired : l.pairingPending }}
          </span>
        </div>

        <div
          class="fluent-mono text-xs break-all select-all"
          style="color: var(--hermod-text-muted);"
        >
          {{ device.device_id }}
        </div>

        <div class="flex flex-wrap items-center gap-2.5 pt-1">
          <fv-button
            :theme="themeMode"
            :background="device.active && store.canStart.value ? accent : undefined"
            :foreground="device.active && store.canStart.value ? accentFg : undefined"
            icon="Download"
            :disabled="!store.canStart.value || !device.active"
            :border-radius="6"
            @click="store.receiveFromDevice(device.device_id)"
          >
            {{ l.receiveDevice }}
          </fv-button>
          <fv-button
            :theme="themeMode"
            icon="Edit"
            :disabled="store.state.operating"
            :border-radius="6"
            @click="openRename(device)"
          >
            {{ l.rename }}
          </fv-button>
          <fv-button
            :theme="themeMode"
            icon="Delete"
            :disabled="store.state.operating"
            :border-radius="6"
            @click="deleteTarget = device"
          >
            {{ l.delete }}
          </fv-button>
        </div>
      </section>
    </div>

    <!-- Rename Modal -->
    <n-modal
      :show="renameTarget !== null"
      preset="card"
      :title="l.rename"
      style="width: min(420px, calc(100vw - 32px));"
      @update:show="(v) => !v && (renameTarget = null)"
    >
      <div class="flex flex-col gap-4">
        <div class="text-xs font-medium" style="color: var(--hermod-text-secondary);">
          {{ l.deviceName }}
        </div>
        <fv-text-box
          v-model="renameInput"
          :theme="themeMode"
          :focus-border-color="accent"
          :border-radius="6"
          class="w-full"
          @keyup.enter="confirmRename"
        />
        <div class="flex justify-end gap-2.5 pt-1">
          <fv-button :theme="themeMode" :border-radius="6" @click="renameTarget = null">
            {{ l.cancel }}
          </fv-button>
          <fv-button
            :theme="themeMode"
            :background="accent"
            :foreground="accentFg"
            :border-radius="6"
            @click="confirmRename"
          >
            {{ l.rename }}
          </fv-button>
        </div>
      </div>
    </n-modal>

    <!-- Delete Confirmation Modal -->
    <n-modal
      :show="deleteTarget !== null"
      preset="card"
      :title="l.confirmDelete"
      style="width: min(420px, calc(100vw - 32px));"
      @update:show="(v) => !v && (deleteTarget = null)"
    >
      <div class="flex flex-col gap-4">
        <p class="text-[14px] m-0" style="color: var(--hermod-text-secondary);">
          {{ l.deleteHint }}
        </p>
        <div class="flex justify-end gap-2.5 pt-1">
          <fv-button :theme="themeMode" :border-radius="6" @click="deleteTarget = null">
            {{ l.cancel }}
          </fv-button>
          <fv-button
            :theme="themeMode"
            background="#C42B1C"
            foreground="#FFFFFF"
            :border-radius="6"
            @click="confirmRemove"
          >
            {{ l.delete }}
          </fv-button>
        </div>
      </div>
    </n-modal>
  </div>
</template>

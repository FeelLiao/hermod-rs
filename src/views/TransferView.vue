<script setup lang="ts">
import { computed, ref } from 'vue';
import { useHermodStore } from '../stores/hermod';
import { HERMOD_ACCENT } from '../theme/fluent';
import { formatBytes } from '../utils/formatters';
import TransferStatusCard from '../components/TransferStatusCard.vue';

const store = useHermodStore();
const l = store.messages;
const themeMode = store.resolvedTheme;
const isDark = computed(() => themeMode.value === 'dark');
const accent = computed(() => (isDark.value ? HERMOD_ACCENT.dark : HERMOD_ACCENT.light));
const accentFg = computed(() => (isDark.value ? '#081F17' : '#FFFFFF'));

const receiving = ref(false);
const codeInput = ref('');

const pairedDevices = computed(() => store.state.devices.filter((d) => d.active));

function handleReceiveCode() {
  if (!store.canStart.value) return;
  const trimmed = codeInput.value.trim();
  if (!trimmed) return;
  void store.receiveCode(trimmed);
}
</script>

<template>
  <div class="flex flex-col gap-5">
    <p class="text-[14.5px] leading-relaxed m-0" style="color: var(--hermod-text-secondary);">
      {{ l.transferHint }}
    </p>

    <TransferStatusCard
      v-if="store.state.status"
      :status="store.state.status"
      :quiet="store.state.taskSettings?.quiet ?? false"
      :operating="store.state.operating"
      :theme-mode="themeMode"
      :accent="accent"
      :l="l"
      @cancel="store.cancelTransfer()"
    />

    <template v-if="!store.active.value">
      <h2
        v-if="store.state.status?.done"
        class="text-lg font-semibold m-0 mt-1"
        style="color: var(--hermod-text);"
      >
        {{ l.nextTransfer }}
      </h2>

      <!-- Fluent Segmented Direction Switch -->
      <div
        class="grid grid-cols-2 p-1 rounded-lg gap-1"
        style="background: var(--hermod-card-alt); border: 1px solid var(--hermod-border);"
        role="tablist"
      >
        <button
          type="button"
          role="tab"
          :aria-selected="!receiving"
          :disabled="!store.canStart.value"
          class="seg-btn"
          :class="{ 'seg-btn--active': !receiving }"
          @click="store.canStart.value && (receiving = false)"
        >
          <i class="ms-Icon ms-Icon--Upload text-sm" />
          <span>{{ l.send }}</span>
        </button>
        <button
          type="button"
          role="tab"
          :aria-selected="receiving"
          :disabled="!store.canStart.value"
          class="seg-btn"
          :class="{ 'seg-btn--active': receiving }"
          @click="store.canStart.value && (receiving = true)"
        >
          <i class="ms-Icon ms-Icon--Download text-sm" />
          <span>{{ l.receive }}</span>
        </button>
      </div>

      <!-- Send Panel -->
      <section v-if="!receiving" class="fluent-card p-5 sm:p-6 flex flex-col gap-4">
        <div
          class="w-11 h-11 rounded-xl flex items-center justify-center"
          style="background: var(--hermod-accent-tint); color: var(--hermod-accent);"
        >
          <i class="ms-Icon ms-Icon--Upload text-xl" />
        </div>

        <div class="flex flex-col gap-1.5">
          <h3 class="text-lg sm:text-xl font-semibold m-0 break-all" style="color: var(--hermod-text);">
            {{ store.state.selection?.name ?? l.send }}
          </h3>
          <p class="text-[14px] m-0" style="color: var(--hermod-text-secondary);">
            {{
              store.state.selection?.size == null
                ? l.chooseFileHint
                : formatBytes(store.state.selection.size)
            }}
          </p>
        </div>

        <div class="flex flex-wrap items-center gap-3 pt-1">
          <fv-button
            v-if="!store.state.selection"
            :theme="themeMode"
            :background="accent"
            :foreground="accentFg"
            icon="Add"
            :disabled="!store.canStart.value"
            :border-radius="6"
            @click="store.chooseFile()"
          >
            {{ l.chooseFile }}
          </fv-button>

          <template v-else>
            <fv-button
              :theme="themeMode"
              :background="accent"
              :foreground="accentFg"
              icon="Permissions"
              :disabled="!store.canStart.value"
              :border-radius="6"
              @click="store.sendFile()"
            >
              {{ l.generateCode }}
            </fv-button>
            <fv-button
              :theme="themeMode"
              icon="Switch"
              :disabled="!store.canStart.value"
              :border-radius="6"
              @click="store.chooseFile()"
            >
              {{ l.chooseFile }}
            </fv-button>
          </template>
        </div>
      </section>

      <!-- Receive Panels -->
      <template v-else>
        <section class="fluent-card-accent p-5 sm:p-6 flex flex-col gap-4">
          <div class="flex flex-col gap-1">
            <h3 class="text-base sm:text-lg font-semibold m-0" style="color: var(--hermod-text);">
              {{ l.pairedDevices }}
            </h3>
            <p class="text-[13.5px] m-0" style="color: var(--hermod-text-secondary);">
              {{ l.receivePairedHint }}
            </p>
          </div>

          <p
            v-if="pairedDevices.length === 0"
            class="text-[14px] font-medium py-1 m-0"
            style="color: var(--hermod-text-secondary);"
          >
            {{ l.emptyDevices }}
          </p>

          <div v-else class="grid grid-cols-1 gap-3">
            <div
              v-for="device in pairedDevices"
              :key="device.device_id"
              class="fluent-card p-4 flex flex-col sm:flex-row sm:items-center justify-between gap-3"
            >
              <div class="min-w-0 flex flex-col gap-1">
                <div class="text-[15px] font-semibold truncate" style="color: var(--hermod-text);">
                  {{ device.name }}
                </div>
                <div
                  class="fluent-mono text-xs break-all select-all"
                  style="color: var(--hermod-text-muted);"
                >
                  {{ device.device_id }}
                </div>
              </div>
              <fv-button
                :theme="themeMode"
                :background="accent"
                :foreground="accentFg"
                icon="Download"
                :disabled="!store.canStart.value"
                :border-radius="6"
                class="shrink-0 self-start sm:self-center"
                @click="store.receiveFromDevice(device.device_id)"
              >
                {{ l.receiveDevice }}
              </fv-button>
            </div>
          </div>
        </section>

        <section class="fluent-card p-5 sm:p-6 flex flex-col gap-4">
          <div class="flex flex-col gap-1">
            <h3 class="text-base sm:text-lg font-semibold m-0" style="color: var(--hermod-text);">
              {{ l.transferCode }}
            </h3>
            <p class="text-[13.5px] m-0" style="color: var(--hermod-text-secondary);">
              {{ l.receiveCodeHint }}
            </p>
          </div>

          <div class="flex flex-col gap-3">
            <fv-text-box
              v-model="codeInput"
              :theme="themeMode"
              :disabled="!store.canStart.value"
              :placeholder="l.transferCode"
              left-icon="Permissions"
              :focus-border-color="accent"
              :border-radius="6"
              class="w-full"
              @keyup.enter="handleReceiveCode"
            />
            <div>
              <fv-button
                :theme="themeMode"
                :background="accent"
                :foreground="accentFg"
                icon="Download"
                :disabled="!store.canStart.value || codeInput.trim().length === 0"
                :border-radius="6"
                @click="handleReceiveCode"
              >
                {{ l.connectReceive }}
              </fv-button>
            </div>
          </div>
        </section>
      </template>

      <!-- Pairing Switch Card -->
      <section class="fluent-card p-4 sm:px-5 flex items-center justify-between gap-4">
        <div class="min-w-0 flex flex-col gap-0.5">
          <div class="text-[14.5px] font-semibold" style="color: var(--hermod-text);">
            {{ l.pairRequest }}
          </div>
          <div class="text-[13px] leading-snug" style="color: var(--hermod-text-secondary);">
            {{ l.pairHint }}
          </div>
        </div>
        <fv-toggle-switch
          :model-value="store.state.requestPairing"
          :theme="themeMode"
          :switch-on-background="accent"
          :disabled="!store.canStart.value"
          on=""
          off=""
          class="shrink-0"
          @update:model-value="store.setPairing"
        />
      </section>
    </template>
  </div>
</template>

<style scoped>
.seg-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 8px;
  min-height: 40px;
  padding: 6px 14px;
  border: 1px solid transparent;
  border-radius: 6px;
  background: transparent;
  color: var(--hermod-text-secondary);
  font-size: 13.5px;
  font-weight: 600;
  cursor: pointer;
  transition: all 0.16s ease;
}

.seg-btn:hover:not(:disabled):not(.seg-btn--active) {
  background: rgba(128, 128, 128, 0.08);
  color: var(--hermod-text);
}

.seg-btn--active {
  background: var(--hermod-card);
  color: var(--hermod-accent);
  border-color: var(--hermod-border);
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.06);
}

.seg-btn:disabled {
  opacity: 0.55;
  cursor: not-allowed;
}
</style>

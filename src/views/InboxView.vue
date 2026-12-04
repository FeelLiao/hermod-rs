<script setup lang="ts">
import { computed, ref } from 'vue';
import { NModal } from 'naive-ui';
import { useHermodStore } from '../stores/hermod';
import { HERMOD_ACCENT } from '../theme/fluent';
import { formatBytes } from '../utils/formatters';
import type { ReceivedItem } from '../types/hermod';

const store = useHermodStore();
const l = store.messages;
const themeMode = store.resolvedTheme;
const isDark = computed(() => themeMode.value === 'dark');
const accent = computed(() => (isDark.value ? HERMOD_ACCENT.dark : HERMOD_ACCENT.light));

const deleteTarget = ref<ReceivedItem | null>(null);
const copiedId = ref<string | null>(null);
const expandedIds = ref<Record<string, boolean>>({});

async function copyChecksum(item: ReceivedItem) {
  try {
    await navigator.clipboard.writeText(item.sha256);
    copiedId.value = item.id;
    setTimeout(() => {
      if (copiedId.value === item.id) copiedId.value = null;
    }, 1600);
  } catch {
    // ignore
  }
}

async function confirmRemove() {
  const target = deleteTarget.value;
  if (!target) return;
  deleteTarget.value = null;
  await store.removeItem(target);
}
</script>

<template>
  <div class="flex flex-col gap-4">
    <div class="flex items-start justify-between gap-3">
      <p class="text-[14.5px] leading-relaxed m-0" style="color: var(--hermod-text-secondary);">
        {{ l.privateInboxHint }}
      </p>
      <fv-button
        :theme="themeMode"
        icon="Refresh"
        :disabled="store.state.operating"
        :border-radius="6"
        class="shrink-0"
        @click="store.refreshInbox()"
      >
        {{ l.refresh }}
      </fv-button>
    </div>

    <section
      v-if="store.state.inbox.length === 0"
      class="fluent-card p-10 flex flex-col items-center justify-center gap-3 text-center"
    >
      <i class="ms-Icon ms-Icon--Inbox text-4xl" style="color: var(--hermod-accent);" />
      <div class="text-base font-semibold" style="color: var(--hermod-text);">
        {{ l.emptyInbox }}
      </div>
    </section>

    <div v-else class="flex flex-col gap-3">
      <section
        v-for="item in store.state.inbox"
        :key="item.id"
        class="fluent-card p-5 flex flex-col gap-3"
      >
        <div class="flex items-start gap-3">
          <div
            class="w-9 h-9 rounded-lg flex items-center justify-center shrink-0 mt-0.5"
            style="background: var(--hermod-accent-tint); color: var(--hermod-accent);"
          >
            <i class="ms-Icon ms-Icon--Page text-base" />
          </div>
          <div class="min-w-0 flex-1">
            <div class="text-[15px] font-semibold break-all" style="color: var(--hermod-text);">
              {{ item.name }}
            </div>
            <div class="text-[13px] fluent-mono mt-0.5" style="color: var(--hermod-text-secondary);">
              {{ formatBytes(item.size) }}
            </div>
          </div>
        </div>

        <fv-expander
          v-model="expandedIds[item.id]"
          :title="l.inboxChecksum"
          content=""
          icon="Shield"
          :theme="themeMode"
          :default-height="46"
          :max-height="160"
          :class="{ 'fluent-expander-auto': expandedIds[item.id] }"
          :title-background="isDark ? 'rgba(255,255,255,0.03)' : 'rgba(0,0,0,0.02)'"
          :expand-background="isDark ? 'rgba(255,255,255,0.02)' : 'rgba(0,0,0,0.015)'"
        >
          <div class="p-3 flex flex-col sm:flex-row sm:items-center justify-between gap-2">
            <span
              class="fluent-mono text-xs break-all select-all"
              style="color: var(--hermod-text-secondary);"
            >
              {{ item.sha256 }}
            </span>
            <fv-button
              :theme="themeMode"
              :icon="copiedId === item.id ? 'CheckMark' : 'Copy'"
              :font-size="12"
              :border-radius="6"
              class="shrink-0 self-start sm:self-center"
              @click="copyChecksum(item)"
            >
              {{ copiedId === item.id ? l.copied : l.copy }}
            </fv-button>
          </div>
        </fv-expander>

        <div class="flex flex-wrap items-center gap-2.5 pt-1">
          <fv-button
            :theme="themeMode"
            :background="accent"
            :foreground="isDark ? '#081F17' : '#FFFFFF'"
            icon="Save"
            :disabled="store.state.operating"
            :border-radius="6"
            @click="store.exportItem(item)"
          >
            {{ l.exportFile }}
          </fv-button>
          <fv-button
            :theme="themeMode"
            icon="Delete"
            :disabled="store.state.operating"
            :border-radius="6"
            @click="deleteTarget = item"
          >
            {{ l.delete }}
          </fv-button>
        </div>
      </section>
    </div>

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

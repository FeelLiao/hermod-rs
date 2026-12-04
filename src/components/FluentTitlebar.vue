<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue';
import { getCurrentWindow } from '@tauri-apps/api/window';

defineProps<{
  title: string;
}>();

const win = getCurrentWindow();
const maximized = ref(false);
let unlistenResize: (() => void) | null = null;

async function syncMaximized() {
  try {
    maximized.value = await win.isMaximized();
  } catch {
    // ignore in non-window preview contexts
  }
}

onMounted(async () => {
  await syncMaximized();
  try {
    unlistenResize = await win.onResized(() => {
      void syncMaximized();
    });
  } catch {
    // ignore
  }
});

onBeforeUnmount(() => {
  unlistenResize?.();
});

const minimize = () => void win.minimize();
const toggleMaximize = () => void win.toggleMaximize();
const closeWindow = () => void win.close();
</script>

<template>
  <header
    class="hidden md:flex items-center justify-between h-10 shrink-0 select-none pl-3.5 pr-0 border-b"
    style="border-color: var(--hermod-border);"
    data-tauri-drag-region
  >
    <div class="flex items-center gap-2.5 pointer-events-none" data-tauri-drag-region>
      <span
        class="inline-flex items-center justify-center w-5 h-5 rounded-md text-xs font-semibold"
        style="background: var(--hermod-accent); color: var(--hermod-accent-fg);"
      >
        H
      </span>
      <span class="text-[12.5px] font-semibold tracking-tight" style="color: var(--hermod-text);">
        {{ title }}
      </span>
    </div>

    <div class="flex items-center h-full">
      <button
        type="button"
        class="titlebar-btn"
        aria-label="Minimize"
        @click="minimize"
      >
        <i class="ms-Icon ms-Icon--ChromeMinimize text-[10px]" />
      </button>
      <button
        type="button"
        class="titlebar-btn"
        aria-label="Maximize"
        @click="toggleMaximize"
      >
        <i
          class="ms-Icon text-[10px]"
          :class="maximized ? 'ms-Icon--ChromeRestore' : 'ms-Icon--ChromeMaximize'"
        />
      </button>
      <button
        type="button"
        class="titlebar-btn titlebar-btn--close"
        aria-label="Close"
        @click="closeWindow"
      >
        <i class="ms-Icon ms-Icon--ChromeClose text-[10px]" />
      </button>
    </div>
  </header>
</template>

<style scoped>
.titlebar-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 46px;
  height: 100%;
  border: none;
  background: transparent;
  color: var(--hermod-text);
  cursor: pointer;
  transition: background-color 0.14s ease, color 0.14s ease;
}

.titlebar-btn:hover {
  background: rgba(128, 128, 128, 0.14);
}

.titlebar-btn--close:hover {
  background: #c42b1c;
  color: #ffffff;
}
</style>

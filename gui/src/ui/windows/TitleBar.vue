<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { getCurrentWindow } from "@tauri-apps/api/window";

import AppIcon from "../shared/Icon.vue";
import appIcon from "@/assets/icon-32.png";

const { t } = useI18n();

// Vite 预览 / 无头截图环境没有 Tauri 内部对象：此时按钮保持可渲染但不执行窗口操作。
const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const appWindow = isTauri ? getCurrentWindow() : null;
const maximized = ref(false);
let unlistenResize: (() => void) | null = null;

async function refreshMaximized(): Promise<void> {
  if (!appWindow) return;
  try {
    maximized.value = await appWindow.isMaximized();
  } catch {
    // 窗口已销毁或环境不支持时忽略。
  }
}

async function minimize(): Promise<void> {
  try {
    await appWindow?.minimize();
  } catch {
    // 忽略窗口操作失败。
  }
}

async function toggleMaximize(): Promise<void> {
  if (!appWindow) return;
  try {
    await appWindow.toggleMaximize();
    window.setTimeout(() => void refreshMaximized(), 120);
  } catch {
    // 忽略窗口操作失败。
  }
}

async function close(): Promise<void> {
  try {
    await appWindow?.close();
  } catch {
    // 关闭会经过 Rust 侧 CloseRequested 确认流程。
  }
}

function onTitlebarDoubleClick(event: MouseEvent): void {
  if ((event.target as HTMLElement | null)?.closest("button")) return;
  void toggleMaximize();
}

onMounted(async () => {
  if (!appWindow) return;
  await refreshMaximized();
  try {
    unlistenResize = await appWindow.onResized(() => void refreshMaximized());
  } catch {
    // 忽略事件订阅失败。
  }
});

onBeforeUnmount(() => {
  unlistenResize?.();
  unlistenResize = null;
});
</script>

<template>
  <!--
    自绘标题栏：左侧真实应用图标 + Hermod（不放副标题），
    右侧最小化 / 最大化(还原) / 关闭；空白区为拖动区。
    48px 高与 46×32 按钮属于 Windows 平台几何常量（GUI_UI_FLUENT2_PLAN.md §5.2）。
  -->
  <header
    class="relative z-20 flex h-12 shrink-0 select-none items-center bg-transparent"
    data-tauri-drag-region
    @dblclick="onTitlebarDoubleClick"
  >
    <div class="flex min-w-0 items-center gap-2 pl-3 pointer-events-none" data-tauri-drag-region>
      <img :src="appIcon" alt="" width="20" height="20" class="h-5 w-5 shrink-0" draggable="false" />
      <span class="truncate text-body-1 font-semibold text-neutral-foreground-1">Hermod</span>
    </div>

    <div class="h-full flex-1" data-tauri-drag-region />

    <div class="flex h-8 shrink-0 items-stretch self-start">
      <button
        type="button"
        class="flex w-[46px] items-center justify-center text-neutral-foreground-1 transition-colors duration-fluent-faster ease-fluent-linear hover:bg-subtle-background-hover active:bg-subtle-background-pressed focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-compound-brand-stroke"
        :title="t('titlebar.minimize')"
        :aria-label="t('titlebar.minimize')"
        @click="minimize"
      >
        <AppIcon name="minus" :size="16" />
      </button>
      <button
        type="button"
        class="flex w-[46px] items-center justify-center text-neutral-foreground-1 transition-colors duration-fluent-faster ease-fluent-linear hover:bg-subtle-background-hover active:bg-subtle-background-pressed focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-compound-brand-stroke"
        :title="maximized ? t('titlebar.restore') : t('titlebar.maximize')"
        :aria-label="maximized ? t('titlebar.restore') : t('titlebar.maximize')"
        @click="toggleMaximize"
      >
        <AppIcon :name="maximized ? 'restore' : 'square'" :size="16" />
      </button>
      <button
        type="button"
        class="flex w-[46px] items-center justify-center text-neutral-foreground-1 transition-colors duration-fluent-faster ease-fluent-linear hover:bg-titlebar-close hover:text-white active:bg-titlebar-close focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-compound-brand-stroke"
        :title="t('titlebar.close')"
        :aria-label="t('titlebar.close')"
        @click="close"
      >
        <AppIcon name="x" :size="16" />
      </button>
    </div>
  </header>
</template>

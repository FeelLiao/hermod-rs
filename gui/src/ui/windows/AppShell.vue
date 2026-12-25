<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";

import AppIcon from "../shared/Icon.vue";
import type { IconName } from "../shared/icons";
import { navItems, primaryNavItems, secondaryNavItems } from "../shared/nav";
import { toast } from "../shared/toast";
import TitleBar from "./TitleBar.vue";
import { appStore } from "@/stores/app";
import { inboxStore } from "@/stores/inbox";
import { transferStore } from "@/stores/transfer";

const { t } = useI18n();
const route = useRoute();

const SIDEBAR_KEY = "hermod.sidebar.collapsed";

/** 默认折叠为 56px 图标栏（对齐 Argus / Win11 设置）；仅当用户显式展开后记住 "0"。 */
function readCollapsed(): boolean {
  try {
    return localStorage.getItem(SIDEBAR_KEY) !== "0";
  } catch {
    return true;
  }
}

const collapsed = ref(readCollapsed());

watch(collapsed, (value) => {
  try {
    localStorage.setItem(SIDEBAR_KEY, value ? "1" : "0");
  } catch {
    // 持久化失败时仅影响下次启动的默认状态。
  }
});

function toggleSidebar(): void {
  collapsed.value = !collapsed.value;
}

const iconMap: Record<string, IconName> = {
  transfer: "transfer",
  receive: "inbox",
  devices: "devices",
  settings: "settings",
  about: "info",
  diagnostics: "diagnostics",
};

function isActive(path: string): boolean {
  return route.path === path;
}

const activeIndex = computed(() => {
  const index = navItems.findIndex((item) => item.route === route.path);
  return index >= 0 ? index : 0;
});

const pageDirection = ref<"right" | "left">("right");
watch(activeIndex, (next, previous) => {
  pageDirection.value = next >= previous ? "right" : "left";
});

const versionText = computed(() => (appStore.version ? `v${appStore.version}` : "—"));
const deviceShort = computed(() => (appStore.deviceId ? appStore.deviceId.slice(0, 8) : "—"));

const statusDotClass = computed(() => {
  switch (transferStore.phase) {
    case "preparing":
    case "waiting":
    case "transferring":
      return "bg-brand-background";
    case "completed":
      return "bg-success";
    case "failed":
      return "bg-danger";
    case "cancelled":
      return "bg-warning";
    default:
      return "bg-neutral-foreground-3";
  }
});

async function copyDeviceId(): Promise<void> {
  if (!appStore.deviceId) return;
  try {
    await navigator.clipboard.writeText(appStore.deviceId);
    toast.success(t("common.copied"));
  } catch {
    toast.error(t("common.copyFailed"));
  }
}
</script>

<template>
  <div class="app-window flex h-full w-full flex-col overflow-hidden bg-window-background text-neutral-foreground-1">
    <TitleBar />

    <div class="flex min-h-0 flex-1">
      <aside
        class="flex shrink-0 flex-col gap-1 overflow-hidden px-2 pb-2 pt-2 transition-[width] duration-fluent-gentle ease-fluent-decelerate-max"
        :class="collapsed ? 'w-14' : 'w-60'"
      >
        <button
          type="button"
          class="relative flex h-10 w-full shrink-0 items-center justify-center rounded-fluent-md text-neutral-foreground-2 transition-colors duration-fluent-faster ease-fluent-linear hover:bg-subtle-background-hover hover:text-neutral-foreground-1 active:bg-subtle-background-pressed focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-compound-brand-stroke"
          :title="collapsed ? t('nav.expandSidebar') : t('nav.collapseSidebar')"
          :aria-label="collapsed ? t('nav.expandSidebar') : t('nav.collapseSidebar')"
          :aria-expanded="!collapsed"
          @click="toggleSidebar"
        >
          <AppIcon name="menu" :size="20" />
        </button>

        <nav class="flex w-full flex-col gap-1" :aria-label="t('shell.navigation')">
          <router-link
            v-for="item in primaryNavItems"
            :key="item.name"
            :to="item.route"
            class="relative flex h-10 w-full shrink-0 items-center gap-3 rounded-fluent-md px-3 text-body-1 font-medium text-neutral-foreground-2 no-underline transition-colors duration-fluent-faster ease-fluent-linear hover:bg-subtle-background-hover hover:text-neutral-foreground-1 active:bg-subtle-background-pressed focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-compound-brand-stroke"
            :class="[collapsed && 'justify-center px-0', isActive(item.route) && 'bg-subtle-background-selected']"
            :title="collapsed ? t(`nav.${item.name}`) : undefined"
            :aria-current="isActive(item.route) ? 'page' : undefined"
          >
            <span
              class="pointer-events-none absolute -left-2 top-1/2 h-4 w-[3px] -translate-y-1/2 rounded-fluent-sm bg-compound-brand-stroke transition-all duration-fluent-gentle ease-fluent-decelerate-max"
              :class="isActive(item.route) ? 'scale-y-100 opacity-100' : 'scale-y-0 opacity-0'"
              aria-hidden="true"
            />
            <AppIcon
              :name="iconMap[item.name] ?? 'file'"
              :size="20"
              :class="isActive(item.route) ? 'text-brand-foreground-1' : ''"
            />
            <span v-if="!collapsed" class="truncate">{{ t(`nav.${item.name}`) }}</span>
          </router-link>
        </nav>

        <nav class="mt-auto flex w-full flex-col gap-1 pt-2" :aria-label="t('shell.navigation')">
          <router-link
            v-for="item in secondaryNavItems"
            :key="item.name"
            :to="item.route"
            class="relative flex h-10 w-full shrink-0 items-center gap-3 rounded-fluent-md px-3 text-body-1 font-medium text-neutral-foreground-2 no-underline transition-colors duration-fluent-faster ease-fluent-linear hover:bg-subtle-background-hover hover:text-neutral-foreground-1 active:bg-subtle-background-pressed focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-compound-brand-stroke"
            :class="[collapsed && 'justify-center px-0', isActive(item.route) && 'bg-subtle-background-selected']"
            :title="collapsed ? t(`nav.${item.name}`) : undefined"
            :aria-current="isActive(item.route) ? 'page' : undefined"
          >
            <span
              class="pointer-events-none absolute -left-2 top-1/2 h-4 w-[3px] -translate-y-1/2 rounded-fluent-sm bg-compound-brand-stroke transition-all duration-fluent-gentle ease-fluent-decelerate-max"
              :class="isActive(item.route) ? 'scale-y-100 opacity-100' : 'scale-y-0 opacity-0'"
              aria-hidden="true"
            />
            <AppIcon
              :name="iconMap[item.name] ?? 'file'"
              :size="20"
              :class="isActive(item.route) ? 'text-brand-foreground-1' : ''"
            />
            <span v-if="!collapsed" class="truncate">{{ t(`nav.${item.name}`) }}</span>
          </router-link>
        </nav>
      </aside>

      <main
        class="app-canvas m-2 ml-1 flex min-w-0 flex-1 overflow-y-auto rounded-fluent-2xl bg-neutral-background-2 px-[var(--h-page-padding-x)] py-[var(--h-page-padding-y)]"
      >
        <router-view v-slot="{ Component }">
          <transition
            name="page"
            mode="out-in"
            :enter-from-class="pageDirection === 'right' ? 'page-from-right' : 'page-from-left'"
          >
            <component :is="Component" />
          </transition>
        </router-view>
      </main>
    </div>

    <footer
      class="flex h-8 shrink-0 items-center justify-between gap-4 border-t border-neutral-stroke-2 px-3.5 text-caption-1 text-neutral-foreground-2 select-none"
    >
      <div class="flex min-w-0 items-center gap-3.5">
        <span
          class="inline-flex h-5 shrink-0 items-center rounded-full border border-neutral-stroke-2 bg-neutral-background-3 px-2 text-caption-1 font-semibold text-neutral-foreground-2"
        >
          {{ versionText }}
        </span>
        <button
          type="button"
          class="inline-flex min-w-0 items-center gap-1.5 text-caption-1 text-neutral-foreground-2 transition-colors duration-fluent-faster ease-fluent-linear hover:text-neutral-foreground-1 disabled:cursor-default"
          :title="appStore.deviceId || t('shell.deviceId')"
          :disabled="!appStore.deviceId"
          @click="copyDeviceId"
        >
          <span class="truncate">{{ t("shell.deviceId") }}</span>
          <span class="font-mono">{{ deviceShort }}</span>
        </button>
      </div>
      <div class="flex shrink-0 items-center gap-3.5">
        <span class="inline-flex items-center gap-1.5 whitespace-nowrap">
          <span class="h-1.5 w-1.5 shrink-0 rounded-full" :class="statusDotClass" aria-hidden="true" />
          {{ t(`transfer.status.${transferStore.phase}`) }}
        </span>
        <span class="whitespace-nowrap">
          {{ t("shell.inboxCount", { count: inboxStore.items.length }) }}
        </span>
      </div>
    </footer>
  </div>
</template>

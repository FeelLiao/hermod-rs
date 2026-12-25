<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";

import { primaryNavItems, secondaryNavItems } from "../shared/nav";
import { appStore } from "@/stores/app";

const { t } = useI18n();
const route = useRoute();

const versionLine = computed(() => `Hermod ${appStore.version}`);
</script>

<template>
  <!-- Android 导航壳：顶部 App Bar（辅助入口）+ 底部导航（主功能）。 -->
  <div class="flex h-screen w-screen flex-col overflow-hidden">
    <header
      class="flex shrink-0 items-center justify-between px-4 py-3"
      style="background: var(--h-surface)"
    >
      <p class="text-sm font-semibold">{{ versionLine }}</p>
      <nav class="flex items-center gap-1" :aria-label="t('shell.navigation')">
        <router-link
          v-for="item in secondaryNavItems"
          :key="item.name"
          :to="item.route"
          class="flex items-center rounded-md px-2 py-1 text-base no-underline"
          :class="route.path === item.route ? 'font-semibold' : 'opacity-70'"
          :style="route.path === item.route ? 'color: var(--h-accent)' : ''"
          :aria-label="t(`nav.${item.name}`)"
          :title="t(`nav.${item.name}`)"
        >
          <span aria-hidden="true">{{ item.icon }}</span>
        </router-link>
      </nav>
    </header>
    <main class="flex-1 overflow-y-auto p-4">
      <router-view />
    </main>
    <nav class="flex shrink-0 justify-around border-t py-2" style="border-color: var(--h-outline)">
      <router-link
        v-for="item in primaryNavItems"
        :key="item.name"
        :to="item.route"
        class="flex flex-col items-center px-3 py-1 text-caption-1 no-underline"
        :class="route.path === item.route ? 'font-semibold' : 'opacity-70'"
        :style="route.path === item.route ? 'color: var(--h-accent)' : ''"
      >
        <span aria-hidden="true">{{ item.icon }}</span>
        <span>{{ t(`nav.${item.name}`) }}</span>
      </router-link>
    </nav>
  </div>
</template>

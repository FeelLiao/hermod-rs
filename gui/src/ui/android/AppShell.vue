<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";

import { navItems } from "../shared/nav";
import { appStore } from "@/stores/app";

const { t } = useI18n();
const route = useRoute();

const versionLine = computed(() => `Hermod ${appStore.version}`);
</script>

<template>
  <!-- Android 导航壳：顶部 App Bar + 底部导航（首期自绘，阶段 3 接 MTopAppBar/MNavigationBar 细化）。 -->
  <div class="flex h-screen w-screen flex-col overflow-hidden">
    <header
      class="flex shrink-0 items-center justify-between px-4 py-3"
      style="background: var(--h-surface)"
    >
      <p class="text-sm font-semibold">{{ versionLine }}</p>
    </header>
    <main class="flex-1 overflow-y-auto p-4">
      <router-view />
    </main>
    <nav
      class="flex shrink-0 justify-around border-t py-2"
      style="border-color: var(--h-outline)"
    >
      <router-link
        v-for="item in navItems"
        :key="item.name"
        :to="item.route"
        class="flex flex-col items-center px-3 py-1 text-[11px] no-underline"
        :class="route.path === item.route ? 'font-semibold' : 'opacity-70'"
        :style="route.path === item.route ? 'color: var(--h-accent)' : ''"
      >
        <span aria-hidden="true">{{ item.icon }}</span>
        <span>{{ t(`nav.${item.name}`) }}</span>
      </router-link>
    </nav>
  </div>
</template>

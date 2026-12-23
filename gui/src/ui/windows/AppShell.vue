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
  <!-- Windows 导航壳：左侧 NavigationView 风格（首期自绘，阶段 3 接 FvNavigationView 细化）。 -->
  <div class="flex h-screen w-screen overflow-hidden">
    <nav class="flex w-56 shrink-0 flex-col gap-1 p-3" style="background: var(--h-surface-alt)">
      <p class="px-3 pb-3 text-sm font-semibold">{{ versionLine }}</p>
      <router-link
        v-for="item in navItems"
        :key="item.name"
        :to="item.route"
        class="rounded-md px-3 py-2 text-sm no-underline"
        :class="route.path === item.route ? 'font-semibold' : 'opacity-75'"
        :style="route.path === item.route ? 'background: var(--h-hover); color: var(--h-accent)' : ''"
      >
        {{ t(`nav.${item.name}`) }}
      </router-link>
    </nav>
    <div class="flex-1 overflow-y-auto p-6">
      <router-view />
    </div>
  </div>
</template>

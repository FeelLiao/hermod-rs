<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";
import Icon from "../shared/Icon.vue";
import type { IconName } from "../shared/icons";
import { navItems } from "../shared/nav";
import { transferStore, isTransferBusy } from "@/stores/transfer";
import appIcon from "@/assets/icon-128.png";

const { t } = useI18n();
const route = useRoute();
const scroller = ref<HTMLElement>();
const main = navItems.filter(item => ['transfer', 'receive', 'devices', 'settings'].includes(item.name));
const tools = navItems.filter(item => ['diagnostics', 'about'].includes(item.name));
const icon: Record<string, IconName> = {
  transfer: 'send', receive: 'download', devices: 'devices', settings: 'settings',
  diagnostics: 'diagnostics', about: 'info',
};
const busy = computed(() => isTransferBusy(transferStore.phase));
const label = (name: string) => name === 'transfer' ? t('mobile.send') : t(`nav.${name}`);
watch(() => route.path, () => { if (scroller.value) scroller.value.scrollTop = 0; }, { flush: 'post' });
</script>

<template>
  <div class="md-shell flex min-w-0 flex-col overflow-hidden">
    <header class="md-bar flex shrink-0 items-center gap-2">
      <img :src="appIcon" alt="" width="32" height="32" class="shrink-0" />
      <span class="min-w-0 flex-1 truncate text-xl font-semibold tracking-tight">Hermod</span>
      <nav :aria-label="t('mobile.tools')" class="flex shrink-0">
        <router-link v-for="item in tools" :key="item.name" :to="item.route"
          class="md-tool grid size-12 place-items-center rounded-full" :aria-label="label(item.name)" :title="label(item.name)">
          <Icon :name="icon[item.name] ?? 'info'" :size="24" :stroke-width="1.8" />
        </router-link>
      </nav>
    </header>
    <div class="md-layout flex min-h-0 flex-1 flex-col">
      <main ref="scroller" class="md-content min-h-0 min-w-0 flex-1 overflow-y-auto overscroll-contain">
        <router-view v-slot="{ Component }">
          <Transition name="md-page"><component :is="Component" /></Transition>
        </router-view>
      </main>
      <nav :aria-label="t('shell.navigation')" class="md-navigation flex shrink-0 justify-evenly">
        <router-link v-for="item in main" :key="item.name" :to="item.route"
          class="md-destination flex min-w-0 flex-1 flex-col items-center justify-center gap-1">
          <span class="md-indicator relative grid h-8 w-14 place-items-center">
            <Icon :name="icon[item.name] ?? 'file'" :size="24" :stroke-width="1.8" />
            <span v-if="busy && item.name === 'transfer'" role="status" :aria-label="t(`transfer.status.${transferStore.phase}`)" class="md-busy" />
          </span>
          <span class="text-center text-xs leading-4">{{ label(item.name) }}</span>
        </router-link>
      </nav>
    </div>
  </div>
</template>

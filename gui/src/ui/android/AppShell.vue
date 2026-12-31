<script setup lang="ts">
import {throughput} from "@/ui/shared/format";
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";
import Icon from "../shared/Icon.vue";
import type { IconName } from "../shared/icons";
import { navItems } from "../shared/nav";
import { transferStore } from "@/stores/transfer";
import { activeTransferRoute } from "@/platform/transferNavigation";
import { usePageScroll } from "./usePageScroll";

const { t } = useI18n();
const route = useRoute();
const scroller = ref<HTMLElement>();
const main = navItems.filter(item => ['transfer', 'receive', 'devices', 'settings'].includes(item.name));
const secondary = computed(() => ['/diagnostics', '/about'].includes(route.path));
const icon: Record<string, IconName> = {
  transfer: 'send', receive: 'download', devices: 'devices', settings: 'settings',
  diagnostics: 'diagnostics', about: 'info',
};
const label = (name: string) => name === 'transfer' ? t('mobile.send') : t(`nav.${name}`);
const onDestinationClick = usePageScroll(scroller, () => route.path, activeTransferRoute);
</script>

<template>
  <div class="md-shell flex min-w-0 flex-col overflow-hidden">
    <div class="md-layout flex min-h-0 flex-1 flex-col">
      <div class="flex flex-col flex-1 min-h-0 min-w-0">
      <main ref="scroller" class="md-content min-h-0 min-w-0 flex-1 overflow-y-auto overscroll-contain">
        <!-- A shared scroll container must only lay out one destination at a time. -->
        <router-view />
      </main>
      <router-link v-if="activeTransferRoute && activeTransferRoute !== route.path" :to="activeTransferRoute" class="hm-live-link tnum">
        <Icon name="transfer" /> {{ t(transferStore.direction === 'send' ? 'mobile.send' : 'nav.receive') }}
        <span class="ml-auto">{{ transferStore.speed == null ? t('transfer.status.' + transferStore.phase) : throughput(transferStore.speed) }}</span>
        <Icon name="chevron-right" />
      </router-link>
      </div>
      <nav :aria-label="t('shell.navigation')" class="md-navigation flex shrink-0 justify-evenly">
        <router-link v-for="item in main" :key="item.name" :to="item.route"
          :class="{ 'md-parent': secondary && item.name === 'settings' }"
          @click="onDestinationClick(item.route)"
          class="md-destination flex min-w-0 flex-1 flex-col items-center justify-center gap-1">
          <span class="md-indicator relative grid h-8 w-14 place-items-center">
            <Icon :name="icon[item.name] ?? 'file'" :size="24" :stroke-width="1.8" />
            <span v-if="activeTransferRoute === item.route" aria-hidden="true" class="md-busy" />
          </span>
          <span class="text-center text-xs leading-4">{{ label(item.name) }}</span>
          <span v-if="activeTransferRoute === item.route" class="sr-only">{{ t(`transfer.status.${transferStore.phase}`) }}</span>
        </router-link>
      </nav>
    </div>
  </div>
</template>

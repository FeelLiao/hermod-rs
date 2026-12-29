<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";
import Icon from "../shared/Icon.vue";
import type { IconName } from "../shared/icons";
import { navItems } from "../shared/nav";
import { transferStore } from "@/stores/transfer";
import { activeTransferRoute } from "@/platform/transferNavigation";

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
const direction = ref(1);
const positions = new Map<string, number>();
watch(activeTransferRoute, path => {
  if (path === route.path && scroller.value) scroller.value.scrollTop = 0;
}, { flush: 'post' });
watch(() => route.path, (path, previous) => {
  positions.set(previous, scroller.value?.scrollTop ?? 0);
  const rank = (value: string) => navItems.findIndex(item => item.route === value);
  direction.value = rank(path) > rank(previous) ? 1 : -1;
});
function enterPage() {
  if (scroller.value) {
    scroller.value.scrollTop = activeTransferRoute.value === route.path ? 0 : positions.get(route.path) ?? 0;
  }
}
function onDestinationClick(path: string) {
  if (scroller.value && path === route.path) scroller.value.scrollTop = 0;
}
function leavePage(el: Element) {
  // Hold the previous viewport in place while the next page restores its scroll.
  (el as HTMLElement).inert = true;
  (el as HTMLElement).style.marginTop = `-${scroller.value?.scrollTop ?? 0}px`;
}
</script>

<template>
  <div class="md-shell flex min-w-0 flex-col overflow-hidden">
    <div class="md-layout flex min-h-0 flex-1 flex-col">
      <main ref="scroller" class="md-content min-h-0 min-w-0 flex-1 overflow-y-auto overscroll-contain" :style="{ '--md-direction': direction }">
        <router-view v-slot="{ Component }">
          <Transition name="md-page" @before-leave="leavePage" @enter="enterPage"><component :is="Component" /></Transition>
        </router-view>
      </main>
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

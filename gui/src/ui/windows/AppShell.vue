<script setup lang="ts">
import {throughput} from "@/ui/shared/format";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";
import AppIcon from "../shared/Icon.vue";
import type { IconName } from "../shared/icons";
import { navItems, primaryNavItems, secondaryNavItems } from "../shared/nav";
import { toast } from "../shared/toast";
import TitleBar from "./TitleBar.vue";
import { settingsStore } from '@/stores/settings';
import { appStore } from "@/stores/app";
import { inboxStore } from "@/stores/inbox";
import { transferStore } from "@/stores/transfer";
import { activeTransferRoute } from "@/platform/transferNavigation";
import { commands } from "@/bridge/commands";

const { t } = useI18n();
const route = useRoute();
const groups = [primaryNavItems, secondaryNavItems];
const icons: Record<string, IconName> = {
  transfer: "send", receive: "download", devices: "devices",
  settings: "settings", about: "info", diagnostics: "diagnostics",
};
const key = "hermod.sidebar.collapsed";
const wide = window.matchMedia("(min-width: 960px)");
const expanded = ref(wide.matches);
function adaptSidebar() { expanded.value = wide.matches; }
let preference: string | null = null;
try { preference = localStorage.getItem(key); } catch { /* session only */ }
if (preference === "0" || preference === "1") expanded.value = preference === "0";
else wide.addEventListener("change", adaptSidebar);
onBeforeUnmount(() => wide.removeEventListener("change", adaptSidebar));
function toggleSidebar() {
  wide.removeEventListener("change", adaptSidebar);
  expanded.value = !expanded.value;
  try { localStorage.setItem(key, expanded.value ? "0" : "1"); } catch { /* session only */ }
}

const rail = ref<HTMLElement>();
const canvas = ref<HTMLElement>();
const indicator = ref<number>();
const index = computed(() => navItems.findIndex(item => item.route === route.path));
const direction = ref("forward");
watch(index, (next, previous) => { direction.value = next >= previous ? "forward" : "back"; });

// Measure the actual target: the utilities group is bottom-aligned, not a fixed row offset.
function alignIndicator() {
  const link = rail.value?.querySelector<HTMLElement>('[aria-current="page"]');
  if (link && rail.value) {
    const box = link.getBoundingClientRect();
    indicator.value = box.top - rail.value.getBoundingClientRect().top + rail.value.scrollTop + box.height / 2;
  }
}
const observer = new ResizeObserver(alignIndicator);
onMounted(() => { if (rail.value) observer.observe(rail.value); });
onBeforeUnmount(() => observer.disconnect());
watch(index, alignIndicator, { flush: "post" });
function resetScroll() { if (canvas.value) canvas.value.scrollTop = 0; }
watch(activeTransferRoute, path => {
  if (path === route.path) resetScroll();
}, { flush: "post" });

const tone = computed(() => ({
  idle: "bg-neutral-foreground-3", preparing: "bg-brand-background", waiting: "bg-brand-background",
  transferring: "bg-brand-background", completed: "bg-success", failed: "bg-danger", cancelled: "bg-warning",
})[transferStore.phase]);
const status = computed(() => {
  if (transferStore.phase === "completed" && transferStore.direction) {
    return t(transferStore.direction === "receive" ? "transfer.received" : "transfer.sent");
  }
  return t(`transfer.status.${transferStore.phase}`);
});
const taskLabel = computed(() => {
  const action = t(transferStore.direction === "receive" ? "nav.receive" : "nav.transfer");
  return action + " · " + (transferStore.speed != null ? throughput(transferStore.speed) : status.value);
});
const addresses = ref<Awaited<ReturnType<typeof commands.localAddresses>>>({ ipv4: null, ipv6: null });
const showNetwork = computed(() => settingsStore.settings != null && !settingsStore.settings.hideNetwork);
watch(showNetwork, visible => { if (visible) void refreshAddresses(); });
const networkFields = computed(() => [
  { label: t('shell.ipv4'), value: addresses.value.ipv4 },
  { label: t('shell.ipv6'), value: addresses.value.ipv6 },
]);
let refreshing = false;
async function refreshAddresses() {
  if (refreshing || document.hidden || !showNetwork.value) return;
  refreshing = true;
  try {
    addresses.value = await commands.localAddresses();
  } catch {
    addresses.value = { ipv4: null, ipv6: null };
  } finally { refreshing = false; }
}
let refreshTimer: number;
onMounted(() => {
  void refreshAddresses();
  window.addEventListener('focus', refreshAddresses);
  window.addEventListener('online', refreshAddresses);
  window.addEventListener('offline', refreshAddresses);
  refreshTimer = window.setInterval(refreshAddresses, 30000);
});
onBeforeUnmount(() => {
  window.clearInterval(refreshTimer);
  window.removeEventListener('focus', refreshAddresses);
  window.removeEventListener('online', refreshAddresses);
  window.removeEventListener('offline', refreshAddresses);
});

async function copyValue(value: string | null) {
  if (!value) return;
  try {
    await navigator.clipboard.writeText(value);
    toast.success(t("common.copied"));
  } catch { toast.error(t("common.copyFailed")); }
}
</script>

<template>
  <div class="app-window flex size-full flex-col overflow-hidden bg-window-background text-neutral-foreground-1">
    <TitleBar />
    <div class="flex min-h-0 flex-1">
      <nav ref="rail" :aria-label="t('shell.navigation')" :data-expanded="expanded"
        class="win-rail relative flex shrink-0 flex-col gap-1 overflow-x-hidden overflow-y-auto px-2 pb-2 select-none">
        <button type="button" class="win-link w-10" :aria-expanded="expanded" @click="toggleSidebar"
          :title="t(expanded ? 'nav.collapseSidebar' : 'nav.expandSidebar')"
          :aria-label="t(expanded ? 'nav.collapseSidebar' : 'nav.expandSidebar')">
          <AppIcon name="menu" :size="20" />
        </button>
        <div v-for="(group, i) in groups" :key="i" class="flex flex-col gap-1" :class="i > 0 && 'mt-auto pt-3'">
          <router-link v-for="item in group" :key="item.name" :to="item.route" class="win-link"
            :aria-label="t(`nav.${item.name}`)" :title="expanded ? undefined : t(`nav.${item.name}`)">
            <AppIcon :name="icons[item.name] ?? 'file'" :size="20" />
            <span class="truncate">{{ t(`nav.${item.name}`) }}</span>
          </router-link>
        </div>
        <span v-if="indicator != null" aria-hidden="true" class="win-indicator pointer-events-none absolute top-0 left-2 h-4 rounded-full bg-compound-brand-stroke"
          :style="{ transform: `translateY(calc(${indicator}px - 50%))` }" />
      </nav>
      <main ref="canvas" class="app-canvas mx-2 ml-0 min-w-0 flex-1 overflow-x-hidden overflow-y-auto rounded-fluent-2xl px-(--h-page-padding-x) py-(--h-page-padding-y)">
        <router-view v-slot="{ Component }">
          <Transition :name="direction" @before-enter="resetScroll">
            <component :is="Component" />
          </Transition>
        </router-view>
      </main>
    </div>
    <footer class="flex min-h-9 shrink-0 flex-wrap items-center gap-x-3 px-3 text-caption-1 text-neutral-foreground-2 select-none">
      <router-link to="/about" class="rounded-fluent-md bg-subtle-background-selected px-2 py-0.5 font-medium max-lg:hidden" :title="t('nav.about')">{{ appStore.version ? `v${appStore.version}` : '—' }}</router-link>
      <template v-if="showNetwork">
      <button class="flex h-8 shrink-0 items-center gap-2 hover:text-neutral-foreground-1" :disabled="!appStore.deviceId" @click="copyValue(appStore.deviceId)"
        :title="`${t('shell.windowsId')}: ${appStore.deviceId || t('shell.unavailable')}`" :aria-label="`${t('common.copy')} ${t('shell.windowsId')}`">
        <AppIcon name="devices" /><span class="max-xl:hidden">{{ t('shell.deviceId') }}</span>
        <span class="font-mono">{{ appStore.deviceId ? appStore.deviceId.slice(0, 8) + '…' : '—' }}</span>
      </button>
      <button v-for="field in networkFields" :key="field.label" type="button"
        class="flex h-8 min-w-0 items-center gap-1.5 rounded-fluent-md px-1 enabled:hover:bg-subtle-background-hover"
        :title="`${field.label}: ${field.value || t('shell.unavailable')}`" :disabled="!field.value"
        :aria-label="`${t('common.copy')} ${field.label}: ${field.value || t('shell.unavailable')}`"
        @click="copyValue(field.value)">
        <span class="shrink-0 text-neutral-foreground-3">{{ field.label }}</span>
        <span class="truncate font-mono">{{ field.value || '—' }}</span>
      </button>
      </template>
      <div class="ml-auto min-w-0" role="status">
        <router-link v-if="activeTransferRoute" :to="activeTransferRoute" :title="taskLabel"
          class="flex min-h-8 items-center gap-1.5 rounded-fluent-md px-2 text-brand-foreground-1 hover:bg-subtle-background-hover"
          @click="resetScroll">
          <AppIcon :name="transferStore.direction === 'receive' ? 'download' : 'send'" />
          <span class="truncate">{{ taskLabel }}</span>
          <AppIcon name="chevron-right" :size="12" />
        </router-link>
        <span v-else class="flex items-center gap-2">
          <span class="size-1.5 shrink-0 rounded-full" :class="tone" />
          <span class="truncate">{{ status }}</span>
        </span>
      </div>
      <router-link to="/receive" class="flex shrink-0 items-center gap-2 hover:text-neutral-foreground-1">
        <AppIcon name="inbox" /><span class="max-lg:sr-only">{{ t('shell.inboxCount', { count: inboxStore.items.length }) }}</span><span class="lg:hidden" aria-hidden="true">{{ inboxStore.items.length }}</span>
      </router-link>
    </footer>
  </div>
</template>

<script setup lang="ts">
import { computed, ref, onMounted, onBeforeUnmount } from "vue";
import { useI18n } from "vue-i18n";
import { commands } from "@/bridge/commands";
import { settingsStore } from "@/stores/settings";
import { appStore } from "@/stores/app";
import Icon from "../shared/Icon.vue";
import { toast } from "../shared/toast";

const { t } = useI18n();
const info = ref<Awaited<ReturnType<typeof commands.networkInfo>>>();
const visible = computed(() => settingsStore.settings?.hideNetwork === false);
const dialog = ref<HTMLDialogElement>();
let timer: ReturnType<typeof setInterval>;
let busy = false;
async function refresh() {
  if (document.hidden || busy) return;
  busy = true;
  try {
    info.value = await commands.networkInfo();
  } catch {
    info.value = undefined;
  } finally {
    busy = false;
  }
}
onMounted(() => {
  if (!("__TAURI_INTERNALS__" in window)) return;
  void refresh();
  timer = setInterval(refresh, 8000);
  window.addEventListener("focus", refresh);
  document.addEventListener("visibilitychange", refresh);
});
onBeforeUnmount(() => {
  clearInterval(timer);
  window.removeEventListener("focus", refresh);
  document.removeEventListener("visibilitychange", refresh);
});
async function copy(text: string) {
  if (!visible.value) return;
  try {
    await navigator.clipboard.writeText(text);
    toast.success(t("common.copied"));
  } catch {
    toast.error(t("common.copyFailed"));
  }
}
const primary = computed(
  () => info.value?.addresses.find((ip) => ip.includes(".")) ?? info.value?.addresses[0],
);
</script>
<template>
  <button
    class="net"
    type="button"
    @click="
      refresh();
      dialog?.showModal();
    "
    aria-haspopup="dialog"
  >
    <Icon :name="info?.kind === 'wifi' ? 'wifi' : 'globe'" :size="20" />
    <strong>{{ info ? t("stats." + info.kind) : t("stats.network") }}</strong>
    <bdi class="truncate ml-auto">{{ visible ? primary || t("shell.unavailable") : t("stats.hidden") }}</bdi>
    <Icon name="chevron-down" :size="18" />
  </button>
  <dialog ref="dialog" :aria-label="t('stats.network')" @click.self="dialog?.close()">
    <section>
      <header>
        <h2>{{ t("stats.network") }}</h2>
        <button type="button" class="h-icon-btn" :aria-label="t('common.close')" @click="dialog?.close()">
          <Icon name="x" />
        </button>
      </header>
      <template v-if="visible">
        <button v-for="ip in info?.addresses" :key="ip" class="address" type="button" @click="copy(ip)">
          <span
            >{{ ip.includes(":") ? "IPv6" : "IPv4" }}<bdi>{{ ip }}</bdi></span
          ><Icon name="copy" />
        </button>
        <button v-if="appStore.deviceId" class="address" type="button" @click="copy(appStore.deviceId)">
          <span
            >{{ t("shell.deviceId") }}<bdi>{{ appStore.deviceId }}</bdi></span
          ><Icon name="copy" />
        </button>
      </template>
      <p v-else>{{ t("stats.hidden") }}</p>
      <p>
        {{ t("settings.fields.ipFamily") }} ·
        {{
          settingsStore.settings?.network.ipFamily === "v4"
            ? "IPv4"
            : settingsStore.settings?.network.ipFamily === "v6"
              ? "IPv6"
              : t("stats.auto")
        }}
      </p>
      <p>{{ t("stats.signal") }}</p>
    </section>
  </dialog>
</template>
<style scoped>
.net,
header,
.address {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  min-height: 48px;
}
.net {
  background: var(--md-surface-container);
  border-radius: 16px;
  padding: 8px 16px;
}
.net strong {
  font-weight: 550;
  flex-shrink: 0;
  color: var(--md-primary);
}
.net bdi {
  font-size: 13px;
}
dialog {
  position: fixed;
  inset: auto 0 0;
  margin: 0 auto;
  max-width: 520px;
  width: 100%;
  max-height: 90dvh;
  background: var(--md-surface-container-high);
  color: var(--md-on-surface);
  border: 0;
  border-radius: 28px 28px 0 0;
  padding: 0;
}
dialog[open] {
  animation: sheet-enter 0.23s var(--md-arrive);
}
dialog::backdrop {
  background: rgb(0 0 0/0.38);
}
section {
  padding: 18px 24px calc(24px + env(safe-area-inset-bottom));
}
header,
.address {
  justify-content: space-between;
}
h2 {
  font-size: 20px;
  font-weight: 550;
}
.address {
  text-align: start;
  padding-block: 9px;
  border-bottom: 1px solid var(--md-outline-variant);
  font-size: 13px;
  color: var(--md-on-surface-variant);
}
.address span {
  min-width: 0;
}
.address bdi {
  display: block;
  overflow-wrap: anywhere;
  font-size: 15px;
  color: var(--md-on-surface);
}
p {
  margin-top: 14px;
  color: var(--md-on-surface-variant);
  font-size: 14px;
}
@keyframes sheet-enter {
  from {
    opacity: 0.4;
    transform: translateY(18px);
  }
}
</style>

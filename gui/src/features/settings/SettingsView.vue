<script setup lang="ts">
import { computed, ref } from "vue";
import { useI18n } from "vue-i18n";

import { AppButton, AppCard, AppSwitch, AppTextField } from "@ui";
import { commands } from "@/bridge/commands";
import type { NetworkSettings, Settings } from "@/bridge/types";
import { applySettingsToStores, setLocale, settingsStore } from "@/stores/settings";

const { t, locale } = useI18n();

const settings = computed(() => settingsStore.settings);

// 信任表单本地草稿（保存前不落盘）
const serverUrl = ref("");
const fetchedFingerprint = ref<string | null>(null);
const manualFingerprint = ref("");
const fetching = ref(false);
const saveNotice = ref<string | null>(null);

function syncDraft(): void {
  const current = settings.value;
  if (!current) return;
  serverUrl.value = current.trust.server ?? "";
  fetchedFingerprint.value = current.trust.fingerprint;
  manualFingerprint.value = current.trust.fingerprint ?? "";
}

async function fetchFingerprint(): Promise<void> {
  const server = serverUrl.value.trim();
  if (!server) return;
  fetching.value = true;
  try {
    fetchedFingerprint.value = await commands.fetchServerFingerprint(server);
    manualFingerprint.value = fetchedFingerprint.value;
  } catch (error) {
    console.error(String(error));
    fetchedFingerprint.value = null;
  } finally {
    fetching.value = false;
  }
}

async function saveTrust(): Promise<void> {
  const server = serverUrl.value.trim();
  const fingerprint = manualFingerprint.value.trim();
  if (!server || !fingerprint) return;
  try {
    await commands.saveTrust(server, fingerprint);
    saveNotice.value = t("settings.saved");
    window.setTimeout(() => (saveNotice.value = null), 2000);
  } catch (error) {
    console.error(String(error));
  }
}

async function saveNetwork(patch: Partial<NetworkSettings>): Promise<void> {
  if (!settings.value) return;
  const next: Settings = structuredClone(toRaw(settings.value));
  Object.assign(next.network, patch);
  try {
    await commands.saveSettings(next);
    applySettingsToStores(next);
  } catch (error) {
    console.error(String(error));
    syncDraft();
  }
}

import { toRaw } from "vue";

async function resetSettings(): Promise<void> {
  try {
    const reset = await commands.resetSettings();
    applySettingsToStores(reset);
    syncDraft();
  } catch (error) {
    console.error(String(error));
  }
}

const network = computed(() => settings.value?.network);
</script>

<template>
  <section class="flex max-w-xl flex-col gap-6">
    <h1 class="text-xl font-semibold">{{ t("settings.title") }}</h1>

    <AppCard>
      <div class="flex flex-col gap-4">
        <h2 class="text-sm font-semibold">{{ t("settings.basic") }}</h2>
        <AppSwitch
          :model-value="locale === 'zh-CN'"
          :label="`${t('settings.language')}: 中文`"
          @update:model-value="(v: boolean) => v && setLocale('zh-CN')"
        />
        <AppSwitch
          :model-value="locale === 'en'"
          :label="`${t('settings.language')}: English`"
          @update:model-value="(v: boolean) => v && setLocale('en')"
        />
      </div>
    </AppCard>

    <AppCard>
      <div class="flex flex-col gap-3">
        <h2 class="text-sm font-semibold">{{ t("settings.trustTitle") }}</h2>
        <p class="text-xs opacity-60">{{ t("settings.trustHint") }}</p>
        <AppTextField
          :model-value="serverUrl"
          :label="t('settings.serverUrl')"
          @update:model-value="(v: string) => (serverUrl = v)"
        />
        <div>
          <AppButton variant="secondary" :disabled="fetching || serverUrl.trim().length === 0" @click="fetchFingerprint">
            {{ t("settings.fetchFingerprint") }}
          </AppButton>
        </div>
        <AppTextField
          v-if="fetchedFingerprint"
          :model-value="fetchedFingerprint"
          :label="t('settings.fingerprint')"
          :disabled="true"
        />
        <AppTextField
          :model-value="manualFingerprint"
          :label="t('settings.fingerprint')"
          @update:model-value="(v: string) => (manualFingerprint = v)"
        />
        <div class="flex items-center gap-3">
          <AppButton variant="primary" :disabled="serverUrl.trim().length === 0 || manualFingerprint.trim().length !== 64" @click="saveTrust">
            {{ t("settings.confirmTrust") }}
          </AppButton>
          <span v-if="saveNotice" class="text-xs" style="color: var(--h-accent)">{{ saveNotice }}</span>
        </div>
      </div>
    </AppCard>

    <AppCard>
      <details class="flex flex-col gap-3">
        <summary class="cursor-pointer text-sm font-semibold opacity-70">{{ t("settings.advanced") }}</summary>
        <div v-if="network" class="flex flex-col gap-3 text-sm">
          <div class="grid grid-cols-2 gap-x-4 gap-y-2">
            <label class="opacity-70">{{ t("settings.fields.ipFamily") }}</label>
            <select
              :value="network.ipFamily"
              class="rounded border px-2 py-1 text-sm"
              style="background: var(--h-surface); border-color: var(--h-outline)"
              @change="saveNetwork({ ipFamily: ($event.target as HTMLSelectElement).value as NetworkSettings['ipFamily'] })"
            >
              <option value="auto">auto</option>
              <option value="v4">v4</option>
              <option value="v6">v6</option>
            </select>
            <label class="opacity-70">{{ t("settings.fields.congestion") }}</label>
            <select
              :value="network.congestion"
              class="rounded border px-2 py-1 text-sm"
              style="background: var(--h-surface); border-color: var(--h-outline)"
              @change="saveNetwork({ congestion: ($event.target as HTMLSelectElement).value })"
            >
              <option value="auto">auto</option>
              <option value="bbr">bbr</option>
              <option value="cubic">cubic</option>
            </select>
            <label class="opacity-70">{{ t("settings.fields.profile") }}</label>
            <select
              :value="network.profile"
              class="rounded border px-2 py-1 text-sm"
              style="background: var(--h-surface); border-color: var(--h-outline)"
              @change="saveNetwork({ profile: ($event.target as HTMLSelectElement).value })"
            >
              <option value="auto">auto</option>
              <option value="lan">lan</option>
              <option value="wan">wan</option>
            </select>
            <label class="opacity-70">{{ t("settings.fields.streams") }}</label>
            <select
              :value="network.streams"
              class="rounded border px-2 py-1 text-sm"
              style="background: var(--h-surface); border-color: var(--h-outline)"
              @change="saveNetwork({ streams: ($event.target as HTMLSelectElement).value })"
            >
              <option value="auto">auto</option>
              <option v-for="n in 8" :key="n" :value="String(n)">{{ n }}</option>
            </select>
          </div>
          <p class="text-xs opacity-60">
            chunk {{ network.chunk }} · window {{ network.window }} · udp {{ network.udpBuffer }} ·
            slice {{ network.sliceSize }} · prefetch {{ network.prefetch }} ·
            keepalive {{ network.keepaliveSecs }}s · idle {{ network.idleTimeoutSecs }}s
          </p>
        </div>
      </details>
    </AppCard>

    <AppCard>
      <div class="flex flex-col gap-2">
        <AppButton variant="text" @click="resetSettings">{{ t("settings.reset") }}</AppButton>
        <p class="text-xs opacity-50">{{ t("settings.resetHint") }}</p>
      </div>
    </AppCard>
  </section>
</template>

<script setup lang="ts">
import { computed, ref, toRaw, watch } from "vue";
import { useI18n } from "vue-i18n";

import {
  AppButton,
  AppDialog,
  AppIcon,
  AppPageHeader,
  AppSegmented,
  AppSelect,
  AppTextField,
  toast,
} from "@ui";
import { commands } from "@/bridge/commands";
import type { NetworkSettings, Settings } from "@/bridge/types";
import type { AppLocale } from "@/i18n";
import { applySettingsToStores, setLocale, settingsStore } from "@/stores/settings";
import SettingsCard from "./SettingsCard.vue";
import NetworkEditor from "./NetworkEditor.vue";
import DesktopPreferences from "./DesktopPreferences.vue";

type LocaleMode = "system" | AppLocale;

const desktop = __HERMOD_PLATFORM__ === "windows";
const { t } = useI18n();
const settings = computed(() => settingsStore.settings);
const network = computed(() => settings.value?.network);

// 信任表单本地草稿（保存前不落盘）
const serverUrl = ref("");
const fetchedFingerprint = ref<string | null>(null);
const manualFingerprint = ref("");
const fetching = ref(false);
const savingTrust = ref(false);
const savingPreferences = ref(false);

const resetOpen = ref(false);
const resetting = ref(false);
const writing = computed(() => savingTrust.value || savingPreferences.value || resetting.value);

function syncDraft(): void {
  const current = settings.value;
  if (!current) return;
  serverUrl.value = current.trust.server ?? "";
  manualFingerprint.value = current.trust.fingerprint ?? "";
  fetchedFingerprint.value = null;
}

// 设置页可能在 bootstrap 完成前挂载：仅在首次拿到设置时回填一次草稿，
// 之后保存网络选项不会覆盖用户正在编辑的信任表单。
let draftInitialized = false;
watch(
  () => settingsStore.settings,
  (value) => {
    if (value && !draftInitialized) {
      draftInitialized = true;
      syncDraft();
    }
  },
  { immediate: true },
);

async function persistSettings(next: Settings): Promise<boolean> {
  savingPreferences.value = true;
  try {
    await commands.saveSettings(next);
    applySettingsToStores(next);
    return true;
  } catch (error) {
    toast.error(t("settings.saveFailed", { error: String(error) }));
    return false;
  } finally {
    savingPreferences.value = false;
  }
}

// ---------- 语言 ----------

const localeMode = computed<LocaleMode>(() => {
  const value = settingsStore.settings?.locale;
  return value === "zh-CN" || value === "en" ? value : "system";
});

const localeOptions = computed<{ value: LocaleMode; label: string }[]>(() => [
  { value: "system", label: t("settings.languageSystem") },
  { value: "zh-CN", label: "简体中文" },
  { value: "en", label: "English" },
]);

async function onLocaleChange(value: string): Promise<void> {
  if (writing.value) return;
  const nextLocale: AppLocale | null = value === "zh-CN" || value === "en" ? value : null;
  const rawPrevious = settingsStore.settings?.locale;
  const previous: AppLocale | null =
    rawPrevious === "zh-CN" || rawPrevious === "en" ? rawPrevious : null;
  setLocale(nextLocale);
  const current = settingsStore.settings;
  if (!current) return;
  const next: Settings = structuredClone(toRaw(current));
  next.locale = nextLocale;
  const saved = await persistSettings(next);
  if (!saved) {
    setLocale(previous);
    if (settingsStore.settings) settingsStore.settings.locale = previous;
  }
}

// ---------- 服务器信任 ----------

// An edited host must never inherit a previous host's fetched or saved fingerprint.
function editServer(value: string): void {
  if (value.trim() !== serverUrl.value.trim()) {
    fetchedFingerprint.value = null;
    manualFingerprint.value = "";
  }
  serverUrl.value = value;
}

const fingerprintTrimmed = computed(() => manualFingerprint.value.trim());
const fingerprintValid = computed(() => /^[0-9a-fA-F]{64}$/.test(fingerprintTrimmed.value));
const fingerprintError = computed(() =>
  fingerprintTrimmed.value.length > 0 && !fingerprintValid.value
    ? t("settings.fingerprintInvalid")
    : null,
);
const canSaveTrust = computed(
  () =>
    serverUrl.value.trim().length > 0 &&
    fingerprintValid.value &&
    !writing.value &&
    !fetching.value,
);

async function fetchFingerprint(): Promise<void> {
  const server = serverUrl.value.trim();
  if (!server || fetching.value) return;
  fetching.value = true;
  try {
    const fingerprint = await commands.fetchServerFingerprint(server);
    fetchedFingerprint.value = fingerprint;
    manualFingerprint.value = fingerprint;
  } catch (error) {
    fetchedFingerprint.value = null;
    toast.error(t("settings.fetchFailed", { error: String(error) }));
  } finally {
    fetching.value = false;
  }
}

async function saveTrust(): Promise<void> {
  if (!canSaveTrust.value) return;
  savingTrust.value = true;
  try {
    await commands.saveTrust(serverUrl.value.trim(), fingerprintTrimmed.value);
    fetchedFingerprint.value = null;
    if (settings.value) {
      settings.value.trust = { server: serverUrl.value.trim(), fingerprint: fingerprintTrimmed.value };
    }
    toast.success(t("settings.saved"));
    try {
      applySettingsToStores(await commands.getSettings());
      syncDraft();
    } catch {
      // 保存已成功；刷新失败时保留当前 store 状态。
    }
  } catch (error) {
    toast.error(t("settings.saveFailed", { error: String(error) }));
  } finally {
    savingTrust.value = false;
  }
}

// ---------- 网络选项 ----------

const ipFamilyOptions = computed(() => [
  { value: "auto", label: t("settings.optionAuto") },
  { value: "v4", label: "IPv4" },
  { value: "v6", label: "IPv6" },
]);

const congestionOptions = computed(() => [
  { value: "auto", label: t("settings.optionAuto") },
  { value: "bbr", label: "BBR" },
  { value: "cubic", label: "CUBIC" },
  { value: "newreno", label: "NewReno" },
]);

const profileOptions = computed(() => [
  { value: "auto", label: t("settings.optionAuto") },
  { value: "lan", label: "LAN" },
  { value: "wan", label: "WAN" },
]);

const streamOptions = computed(() => [
  { value: "auto", label: t("settings.optionAuto") },
  ...Array.from({ length: 8 }, (_, index) => ({
    value: String(index + 1),
    label: String(index + 1),
  })),
]);

const tuningRows = computed<{ label: string; value: string }[]>(() => {
  const current = network.value;
  if (!current) return [];
  return [
    { label: t("settings.fields.mtu"), value: current.mtu },
    { label: t("settings.fields.chunk"), value: String(current.chunk) },
    { label: t("settings.fields.window"), value: String(current.window) },
    { label: t("settings.fields.udpBuffer"), value: String(current.udpBuffer) },
    { label: t("settings.fields.sliceSize"), value: String(current.sliceSize) },
    { label: t("settings.fields.prefetch"), value: String(current.prefetch) },
    { label: t("settings.fields.keepaliveSecs"), value: String(current.keepaliveSecs) },
    { label: t("settings.fields.idleTimeoutSecs"), value: String(current.idleTimeoutSecs) },
  ];
});

async function savePreferences(patch: Partial<Settings>): Promise<boolean> {
  const current = settings.value;
  if (!current || writing.value) return false;
  const next: Settings = structuredClone(toRaw(current));
  return persistSettings(Object.assign(next, patch));
}

async function saveNetwork(patch: Partial<NetworkSettings>): Promise<boolean> {
  if (!network.value) return false;
  return savePreferences({ network: { ...network.value, ...patch } });
}

// ---------- 重置 ----------

function requestReset(): void {
  resetOpen.value = true;
}

function cancelReset(): void {
  if (resetting.value) return;
  resetOpen.value = false;
}

async function confirmReset(): Promise<void> {
  if (resetting.value) return;
  resetting.value = true;
  try {
    const reset = await commands.resetSettings();
    applySettingsToStores(reset);
    syncDraft();
    resetOpen.value = false;
    toast.success(t("settings.resetDone"));
  } catch (error) {
    toast.error(t("settings.saveFailed", { error: String(error) }));
  } finally {
    resetting.value = false;
  }
}

</script>

<template>
  <section class="h-page @container">
    <AppPageHeader :title="t('settings.title')" />

    <section class="flex flex-col gap-3">
      <h2 class="f-subtitle-2 m-0 text-neutral-foreground-1">{{ t("settings.basic") }}</h2>
      <div class="flex flex-col gap-2">
        <SettingsCard icon="globe" :title="t('settings.language')" :desc="t('settings.languageDesc')">
          <AppSelect
            class="w-full"
            :class="!desktop && '@md:hidden!'"
            :model-value="localeMode"
            :options="localeOptions"
            :aria-label="t('settings.language')"
            :disabled="writing"
            @update:model-value="onLocaleChange"
          />
          <AppSegmented
            v-if="!desktop"
            class="@max-md:hidden!"
            :disabled="writing"
            :model-value="localeMode"
            :options="localeOptions"
            :aria-label="t('settings.language')"
            @update:model-value="onLocaleChange"
          />
        </SettingsCard>
        <DesktopPreferences v-if="desktop && settings" :settings="settings" :disabled="writing" :save="savePreferences" />
        <SettingsCard icon="shield" :title="t('settings.trustTitle')" :desc="settings?.trust.server ?? t('settings.serverUrl')">
          <template #details>
            <div class="flex flex-col gap-4">
              <div class="flex flex-col items-end gap-2 @md:flex-row">
                <AppTextField
                  :model-value="serverUrl"
                  class="w-full min-w-0 @md:flex-1"
                  placeholder="wss://signal.example.com:4376"
                  :label="t('settings.serverUrl')"
                  :disabled="fetching || savingTrust"
                  @update:model-value="editServer"
                />
                <AppButton
                  variant="secondary"
                  :disabled="fetching || savingTrust || serverUrl.trim().length === 0"
                  @click="fetchFingerprint"
                >
                  <AppIcon name="refresh" :class="fetching && 'motion-safe:animate-spin'" />
                  {{ fetching ? t("settings.fetching") : t("settings.fetchFingerprint") }}
                </AppButton>
              </div>
              <AppTextField
                v-model="manualFingerprint"
                :label="t('settings.fingerprint')"
                :disabled="fetching || savingTrust"
                :error="fingerprintError"
                mono
              />
              <div v-if="fetchedFingerprint" class="text-caption-1" role="status">
                <p class="text-neutral-foreground-2">{{ t('settings.fetchedFingerprint') }}</p>
                <code class="select-all break-all">{{ fetchedFingerprint }}</code>
              </div>
              <div class="flex flex-wrap items-center justify-end gap-3">
                <p class="mr-auto flex-[1_1_16rem] text-caption-1 text-neutral-foreground-2">{{ t('settings.trustHint') }}</p>
                <AppButton variant="primary" :disabled="!canSaveTrust" @click="saveTrust">
                  <AppIcon name="shield" :size="16" />
                  {{ t("settings.confirmTrust") }}
                </AppButton>
              </div>
            </div>
          </template>
        </SettingsCard>
      </div>
    </section>

    <section v-if="network" class="flex flex-col gap-3">
      <h2 class="f-subtitle-2 m-0 text-neutral-foreground-1">{{ t("settings.advanced") }}</h2>
      <div class="flex flex-col gap-2">
        <SettingsCard
          icon="network"
          :title="t('settings.fields.ipFamily')"
          :desc="t('settings.ipFamilyDesc')"
        >
          <AppSelect
            :disabled="writing"
            class="w-full"
            :model-value="network.ipFamily"
            :options="ipFamilyOptions"
            :aria-label="t('settings.fields.ipFamily')"
            @update:model-value="
              (value: string) => saveNetwork({ ipFamily: value as NetworkSettings['ipFamily'] })
            "
          />
        </SettingsCard>

        <SettingsCard
          icon="transfer"
          :title="t('settings.fields.congestion')"
          :desc="t('settings.congestionDesc')"
        >
          <AppSelect
            :disabled="writing"
            class="w-full"
            :model-value="network.congestion"
            :options="congestionOptions"
            :aria-label="t('settings.fields.congestion')"
            @update:model-value="(value: string) => saveNetwork({ congestion: value })"
          />
        </SettingsCard>

        <SettingsCard
          icon="globe"
          :title="t('settings.fields.profile')"
          :desc="t('settings.profileDesc')"
        >
          <AppSelect
            :disabled="writing"
            class="w-full"
            :model-value="network.profile"
            :options="profileOptions"
            :aria-label="t('settings.fields.profile')"
            @update:model-value="(value: string) => saveNetwork({ profile: value })"
          />
        </SettingsCard>

        <SettingsCard
          icon="devices"
          :title="t('settings.fields.streams')"
          :desc="t('settings.streamsDesc')"
        >
          <AppSelect
            :disabled="writing"
            class="w-full"
            :model-value="network.streams"
            :options="streamOptions"
            :aria-label="t('settings.fields.streams')"
            @update:model-value="(value: string) => saveNetwork({ streams: value })"
          />
        </SettingsCard>

        <SettingsCard icon="settings" :title="t('settings.tuningTitle')" :desc="t('settings.tuningSubtitle')">
          <template #details>
            <NetworkEditor v-if="desktop" :network="network" :disabled="writing" :save="saveNetwork" />
            <div v-else class="grid grid-cols-[1fr_auto] gap-x-4 gap-y-2 @2xl:grid-cols-[1fr_auto_1fr_auto] @2xl:gap-x-8">
              <template v-for="row in tuningRows" :key="row.label">
                <span class="f-caption-1 text-neutral-foreground-2">{{ row.label }}</span>
                <span class="h-mono text-caption-1 tabular-nums text-neutral-foreground-1">
                  {{ row.value }}
                </span>
              </template>
            </div>
          </template>
        </SettingsCard>
      </div>
    </section>

    <section class="flex flex-col gap-3">
      <h2 class="f-subtitle-2 m-0 text-neutral-foreground-1">{{ t("settings.resetGroup") }}</h2>
      <SettingsCard icon="reset" :title="t('settings.reset')" :desc="t('settings.resetHint')">
        <AppButton variant="secondary" :disabled="writing || fetching" @click="requestReset">{{ t("settings.resetAction") }}</AppButton>
      </SettingsCard>
    </section>

    <AppDialog
      :open="resetOpen"
      :title="t('settings.resetConfirmTitle')"
      :confirm-text="t('settings.reset')"
      :cancel-text="t('common.cancel')"
      variant="danger"
      :busy="resetting"
      @update:open="(open: boolean) => { if (!open) cancelReset(); }"
      @confirm="confirmReset"
      @cancel="cancelReset"
    >
      <p class="f-body-1 m-0 text-neutral-foreground-2">{{ t("settings.resetConfirmHint") }}</p>
    </AppDialog>
  </section>
</template>

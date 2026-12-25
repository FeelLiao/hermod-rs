<script setup lang="ts">
import { computed, onBeforeUnmount, ref, toRaw, watch } from "vue";
import { useI18n } from "vue-i18n";

import {
  AppButton,
  AppDialog,
  AppExpander,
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

type LocaleMode = "system" | AppLocale;

const { t } = useI18n();
const settings = computed(() => settingsStore.settings);
const network = computed(() => settings.value?.network);

// 信任表单本地草稿（保存前不落盘）
const serverUrl = ref("");
const fetchedFingerprint = ref<string | null>(null);
const manualFingerprint = ref("");
const fetching = ref(false);
const savingTrust = ref(false);
const saveNotice = ref<string | null>(null);
let noticeTimer: ReturnType<typeof setTimeout> | null = null;

const resetOpen = ref(false);
const resetting = ref(false);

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
  try {
    await commands.saveSettings(next);
    applySettingsToStores(next);
    return true;
  } catch (error) {
    toast.error(t("settings.saveFailed", { error: String(error) }));
    return false;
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
    !savingTrust.value &&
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
    saveNotice.value = t("settings.saved");
    if (noticeTimer !== null) clearTimeout(noticeTimer);
    noticeTimer = setTimeout(() => {
      saveNotice.value = null;
      noticeTimer = null;
    }, 2000);
    toast.success(t("settings.saved"));
    try {
      applySettingsToStores(await commands.getSettings());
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

async function saveNetwork(patch: Partial<NetworkSettings>): Promise<void> {
  const current = settings.value;
  if (!current) return;
  const next: Settings = structuredClone(toRaw(current));
  Object.assign(next.network, patch);
  await persistSettings(next);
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

onBeforeUnmount(() => {
  if (noticeTimer !== null) clearTimeout(noticeTimer);
});
</script>

<template>
  <section class="h-page">
    <AppPageHeader
      :title="t('settings.title')"
      :description="t('settings.subtitle')"
      divider
    />

    <section class="flex flex-col gap-3">
      <h2 class="f-subtitle-2 m-0 text-neutral-foreground-1">{{ t("settings.basic") }}</h2>
      <div class="flex flex-col gap-2">
        <SettingsCard icon="globe" :title="t('settings.language')" :desc="t('settings.languageDesc')">
          <AppSegmented
            :model-value="localeMode"
            :options="localeOptions"
            :aria-label="t('settings.language')"
            @update:model-value="onLocaleChange"
          />
        </SettingsCard>
      </div>
    </section>

    <section class="flex flex-col gap-3">
      <h2 class="f-subtitle-2 m-0 text-neutral-foreground-1">{{ t("settings.trustTitle") }}</h2>
      <div class="flex flex-col gap-2">
        <SettingsCard icon="globe" :title="t('settings.serverUrl')" :desc="t('settings.trustHint')">
          <div class="flex w-[460px] max-w-full min-w-[240px] items-end gap-2 max-[760px]:w-full">
            <AppTextField
              v-model="serverUrl"
              class="min-w-0 flex-1"
              :placeholder="'https://signal.example.com'"
              :aria-label="t('settings.serverUrl')"
              :disabled="fetching"
            />
            <AppButton
              variant="secondary"
              :disabled="fetching || serverUrl.trim().length === 0"
              @click="fetchFingerprint"
            >
              <AppIcon name="refresh" :size="16" />
              {{ fetching ? t("settings.fetching") : t("settings.fetchFingerprint") }}
            </AppButton>
          </div>
        </SettingsCard>

        <div
          v-if="fetchedFingerprint"
          class="flex flex-col gap-1 rounded-fluent-xl border border-neutral-stroke-2 bg-neutral-background-1 p-4"
        >
          <span class="f-caption-1 text-neutral-foreground-2">
            {{ t("settings.fetchedFingerprint") }}
          </span>
          <code class="h-mono break-all text-caption-1 select-all text-neutral-foreground-1">
            {{ fetchedFingerprint }}
          </code>
        </div>

        <SettingsCard icon="shield" :title="t('settings.fingerprint')">
          <AppTextField
            v-model="manualFingerprint"
            class="w-[460px] max-w-full min-w-[240px]"
            :aria-label="t('settings.fingerprint')"
            :disabled="savingTrust"
            :error="fingerprintError"
            mono
          />
        </SettingsCard>

        <div class="flex flex-wrap items-center justify-end gap-3">
          <span
            v-if="saveNotice"
            class="mr-auto inline-flex items-center gap-1.5 text-caption-1 text-success"
            role="status"
          >
            <AppIcon name="success" :size="16" />
            {{ saveNotice }}
          </span>
          <AppButton variant="primary" :disabled="!canSaveTrust" @click="saveTrust">
            <AppIcon name="shield" :size="16" />
            {{ t("settings.confirmTrust") }}
          </AppButton>
        </div>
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
            :model-value="network.streams"
            :options="streamOptions"
            :aria-label="t('settings.fields.streams')"
            @update:model-value="(value: string) => saveNetwork({ streams: value })"
          />
        </SettingsCard>

        <div class="rounded-fluent-xl border border-neutral-stroke-2 bg-neutral-background-1 p-4">
          <AppExpander :title="t('settings.tuningTitle')" :subtitle="t('settings.tuningSubtitle')">
            <div class="grid grid-cols-[minmax(120px,max-content)_minmax(0,1fr)] gap-x-4 gap-y-2">
              <template v-for="row in tuningRows" :key="row.label">
                <span class="f-caption-1 text-neutral-foreground-2">{{ row.label }}</span>
                <span class="h-mono text-caption-1 tabular-nums text-neutral-foreground-1">
                  {{ row.value }}
                </span>
              </template>
            </div>
          </AppExpander>
        </div>
      </div>
    </section>

    <section class="flex flex-col gap-3">
      <h2 class="f-subtitle-2 m-0 text-neutral-foreground-1">{{ t("settings.reset") }}</h2>
      <SettingsCard icon="reset" :title="t('settings.reset')" :desc="t('settings.resetHint')">
        <AppButton variant="outline" @click="requestReset">{{ t("settings.reset") }}</AppButton>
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

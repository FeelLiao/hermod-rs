<script setup lang="ts">
import { computed, ref, toRaw, watch } from "vue";
import { useI18n } from "vue-i18n";

import {
  AppButton,
  AppDialog,
  AppIcon,
  AppPageHeader,
  AppSelect,
  AppSwitch,
  AppTextField,
  toast,
} from "@ui";
import { commands } from "@/bridge/commands";
import type { NetworkSettings, Settings, SignalProbe } from "@/bridge/types";
import type { AppLocale } from "@/i18n";
import { applySettingsToStores, setLocale, settingsStore } from "@/stores/settings";
import SettingsCard from "./SettingsCard.vue";
import NetworkEditor from "./NetworkEditor.vue";
import DesktopPreferences from "./DesktopPreferences.vue";
import MobileTheme from './MobileTheme.vue';

type LocaleMode = "system" | AppLocale;

const desktop = __HERMOD_PLATFORM__ === "windows";
const { t } = useI18n();
const settings = computed(() => settingsStore.settings);
const network = computed(() => settings.value?.network);

// 信任表单本地草稿（保存前不落盘）
const serverUrl = ref("");
const usePin = ref(false);
const fetchedFingerprint = ref<string | null>(null);
const manualFingerprint = ref("");
const fetching = ref(false);
const savingTrust = ref(false);
const savingPreferences = ref(false);
const checkingSignal = ref(false);
const probeErrors = ["configuration", "timeout", "dns", "network", "fingerprint", "tls", "webSocket", "identity", "protocol", "deviceControl"] as const;
const probeResult = ref<SignalProbe | (typeof probeErrors)[number] | "unknown" | null>(null);
const probeFailure = (error: unknown) => probeErrors.find(code => code === error) ?? "unknown";

const resetOpen = ref(false);
const resetting = ref(false);
const writing = computed(() => savingTrust.value || savingPreferences.value || resetting.value);

const savedEndpoint = computed(() => settings.value?.trust.server);
const savedPin = computed(() => settings.value?.trust.fingerprint);
watch([savedEndpoint, savedPin], () => { probeResult.value = null; });

async function checkSignaling(): Promise<void> {
  if (checkingSignal.value || writing.value || !settings.value) return;
  const endpoint = savedEndpoint.value;
  const pin = savedPin.value;
  checkingSignal.value = true;
  probeResult.value = null;
  try {
    probeResult.value = await commands.checkSignaling();
  } catch (error) {
    probeResult.value = probeFailure(error);
  } finally {
    if (endpoint !== savedEndpoint.value || pin !== savedPin.value) probeResult.value = null;
    checkingSignal.value = false;
  }
}

function syncDraft(): void {
  const current = settings.value;
  if (!current) return;
  serverUrl.value = current.trust.server ?? "";
  manualFingerprint.value = current.trust.fingerprint ?? "";
  usePin.value = !!manualFingerprint.value;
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
    (!usePin.value || fingerprintValid.value) &&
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
  } catch {
    fetchedFingerprint.value = null;
    toast.error(t("settings.fetchFailed"));
  } finally {
    fetching.value = false;
  }
}

async function saveTrust(): Promise<void> {
  if (!canSaveTrust.value) return;
  savingTrust.value = true;
  try {
    const fingerprint = usePin.value ? fingerprintTrimmed.value : null;
    await commands.saveTrust(serverUrl.value.trim(), fingerprint);
    fetchedFingerprint.value = null;
    if (settings.value) {
      settings.value.trust = { server: serverUrl.value.trim(), fingerprint };
    }
    toast.success(t("settings.saved"));
    try {
      applySettingsToStores(await commands.getSettings());
      syncDraft();
    } catch {
      // 保存已成功；刷新失败时保留当前 store 状态。
    }
  } catch (error) {
    toast.error(t("settings.saveFailed", { error: t(`settings.probe.${probeFailure(error)}`) }));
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
      <h2 class="md-section-title f-subtitle-2 m-0 text-neutral-foreground-1">{{ t("settings.basic") }}</h2>
      <MobileTheme v-if="!desktop && settings" :theme="settings.theme" :disabled="writing" @change="theme => savePreferences({ theme })" />
      <div class="md-settings-group flex flex-col gap-2">
        <SettingsCard icon="globe" :title="t('settings.language')" :desc="t('settings.languageDesc')">
          <AppSelect
            class="w-full"
            :model-value="localeMode"
            :options="localeOptions"
            :aria-label="t('settings.language')"
            :disabled="writing"
            @update:model-value="onLocaleChange"
          />
        </SettingsCard>
        <template v-if="!desktop && settings">
          <div class="md-setting bg-neutral-background-1">
            <AppSwitch
              icon="eye-off"
              :label="t('mobile.hideNetwork')"
              :description="t('mobile.hideNetworkHint')"
              :model-value="settings.hideNetwork"
              :disabled="writing"
              @update:model-value="value => savePreferences({ hideNetwork: value })"
            />
          </div>
          <div class="md-setting bg-neutral-background-1">
            <AppSwitch
              icon="motion"
              :label="t('mobile.reduceMotion')"
              :description="t('mobile.reduceMotionHint')"
              :model-value="settings.reduceMotion"
              :disabled="writing"
              @update:model-value="value => savePreferences({ reduceMotion: value })"
            />
          </div>
        </template>
        <DesktopPreferences v-if="desktop && settings" :settings="settings" :disabled="writing" :save="savePreferences" />
        <SettingsCard icon="shield" :title="t('settings.trustTitle')" :desc="(settings?.trust.server ?? t('settings.serverUrl')) + ' · ' + t('stats.signal')">
          <template #details>
            <section class="mb-4 flex flex-wrap items-center gap-3 border-b border-neutral-stroke-2 pb-4">
              <div class="min-w-0 flex-[1_1_14rem]">
                <p class="text-body-1 font-medium">{{ t("settings.probe.title") }}</p>
                <p class="text-caption-1 text-neutral-foreground-2">{{ t("settings.probe.scope") }}</p>
              </div>
              <AppButton variant="secondary" :disabled="!settings || checkingSignal || writing" @click="checkSignaling">
                <AppIcon name="globe" :size="16" />
                {{ t(checkingSignal ? 'settings.probe.checking' : 'settings.probe.action') }}
              </AppButton>
              <div role="status" aria-live="polite" :class="probeResult === null ? 'sr-only' : 'w-full text-sm'">
                <div v-if="probeResult && typeof probeResult === 'object'" class="flex flex-col gap-1 [overflow-wrap:anywhere]">
                  <p class="flex items-center gap-2 font-medium">
                    <AppIcon name="success" :size="16" />
                    {{ t('settings.probe.success', { ms: probeResult.latencyMs }) }}
                  </p>
                  <p><bdi>{{ probeResult.name }}</bdi> · {{ probeResult.version }} · {{ t('settings.probe.protocolVersion', { version: probeResult.protocol }) }}</p>
                  <p class="text-caption-1 text-neutral-foreground-2">
                    {{ t(probeResult.httpsVerified ? 'settings.probe.caOk' : 'settings.probe.pinOk') }}
                    <template v-if="probeResult.identityVerified"> · {{ t('settings.probe.identityOk') }}</template>
                    <template v-if="probeResult.deviceControl"> · {{ t('settings.probe.controlOk') }}</template>
                  </p>
                  <p v-if="!probeResult.deviceControl" class="text-danger">{{ t("settings.probe.deviceControl") }}</p>
                </div>
                <p v-else-if="probeResult" class="text-danger">{{ t(`settings.probe.${probeResult}`) }}</p>
              </div>
            </section>
            <div class="md-trust-form flex flex-col gap-4">
              <div class="flex flex-col items-end gap-2 @md:flex-row">
                <AppTextField
                  :model-value="serverUrl"
                  class="w-full min-w-0 @md:flex-1"
                  placeholder="wss://signal.example.com"
                  :label="t('settings.serverUrl')"
                  :disabled="fetching || savingTrust"
                  @update:model-value="editServer"
                />
                <AppButton
                  v-if="usePin"
                  variant="secondary"
                  :aria-label="t(fetching ? 'settings.fetching' : 'settings.fetchFingerprint')"
                  :disabled="fetching || savingTrust || serverUrl.trim().length === 0"
                  @click="fetchFingerprint"
                >
                  <AppIcon name="refresh" :class="fetching && 'motion-safe:animate-spin'" />
                  <span :class="!desktop && 'sr-only'">{{ fetching ? t("settings.fetching") : t("settings.fetchFingerprint") }}</span>
                </AppButton>
              </div>
              <AppSwitch v-model="usePin" :disabled="fetching || savingTrust"
                :label="t('settings.pinMode')" :description="t(usePin ? 'settings.trustHint' : 'settings.httpsHint')" />
              <AppTextField v-if="usePin"
                v-model="manualFingerprint"
                :label="t('settings.fingerprint')"
                :disabled="fetching || savingTrust"
                :error="fingerprintError"
                mono
              />
              <div v-if="usePin && fetchedFingerprint" class="text-caption-1" role="status">
                <p class="text-neutral-foreground-2">{{ t('settings.fetchedFingerprint') }}</p>
                <code class="select-all break-all">{{ fetchedFingerprint }}</code>
              </div>
              <div class="flex flex-wrap items-center justify-end gap-3">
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
      <h2 class="md-section-title f-subtitle-2 m-0 text-neutral-foreground-1">{{ t("settings.advanced") }}</h2>
      <div class="md-settings-group flex flex-col gap-2">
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
            <NetworkEditor :network="network" :disabled="writing" :save="saveNetwork" />
          </template>
        </SettingsCard>
      </div>
    </section>

    <section class="flex flex-col gap-3">
      <h2 class="md-section-title f-subtitle-2 m-0 text-neutral-foreground-1">{{ t("settings.resetGroup") }}</h2>
      <SettingsCard v-if="desktop" icon="reset" :title="t('settings.reset')" :desc="t('settings.resetHint')">
        <AppButton variant="secondary" :disabled="writing || fetching" @click="requestReset">{{ t("settings.resetAction") }}</AppButton>
      </SettingsCard>
      <button v-else type="button" class="md-reset" :disabled="writing || fetching" @click="requestReset">
        <AppIcon name="reset" :size="24" />{{ t('settings.reset') }}
      </button>
    </section>

    <nav v-if="!desktop" :aria-label="t('mobile.tools')" class="md-settings-group flex flex-col">
      <router-link v-for="item in (['diagnostics', 'about'] as const)" :key="item" :to="`/${item}`"
        class="md-setting flex min-h-16 items-center gap-4 bg-neutral-background-1 px-4 text-neutral-foreground-1">
        <AppIcon :name="item === 'about' ? 'info' : 'diagnostics'" :size="24" />
        <span class="flex-1">{{ t(`nav.${item}`) }}</span><AppIcon name="chevron-right" />
      </router-link>
    </nav>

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

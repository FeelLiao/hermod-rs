<script setup lang="ts">
import { computed, onBeforeUnmount, ref, toRaw, watch } from "vue";
import { useI18n } from "vue-i18n";

import {
  AppButton,
  AppCard,
  AppDialog,
  AppExpander,
  AppIcon,
  AppSegmented,
  AppSelect,
  AppTextField,
  toast,
} from "@ui";
import type { IconName } from "@ui";
import { commands } from "@/bridge/commands";
import type { NetworkSettings, Settings } from "@/bridge/types";
import type { AppLocale } from "@/i18n";
import { applySettingsToStores, setLocale, settingsStore } from "@/stores/settings";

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
const activeSection = ref("settings-basic");

const sections = computed<{ id: string; label: string; icon: IconName }[]>(() => [
  { id: "settings-basic", label: t("settings.basic"), icon: "globe" },
  { id: "settings-trust", label: t("settings.trustTitle"), icon: "shield" },
  { id: "settings-network", label: t("settings.advanced"), icon: "network" },
  { id: "settings-reset", label: t("settings.reset"), icon: "reset" },
]);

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

function gotoSection(id: string): void {
  activeSection.value = id;
  const target = document.getElementById(id);
  if (!target) return;
  const reduce = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;
  target.scrollIntoView({ behavior: reduce ? "auto" : "smooth", block: "start" });
}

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
  <section class="h-page settings-page">
    <header class="h-page-head">
      <div>
        <h1 class="h-title">{{ t("settings.title") }}</h1>
        <p class="h-page-sub">{{ t("settings.subtitle") }}</p>
      </div>
    </header>

    <div class="settings-layout">
      <aside class="settings-rail">
        <nav class="rail-nav" :aria-label="t('settings.title')">
          <button
            v-for="section in sections"
            :key="section.id"
            type="button"
            class="rail-item"
            :class="{ active: activeSection === section.id }"
            @click="gotoSection(section.id)"
          >
            <span v-if="activeSection === section.id" class="rail-indicator" aria-hidden="true" />
            <AppIcon :name="section.icon" :size="16" />
            <span class="rail-label">{{ section.label }}</span>
          </button>
        </nav>
      </aside>

      <div class="settings-content">
        <section id="settings-basic" class="settings-section">
          <h2 class="section-title">{{ t("settings.basic") }}</h2>
          <AppCard :padded="false">
            <div class="rows">
              <div class="setting-row">
                <span class="setting-icon">
                  <AppIcon name="globe" :size="16" />
                </span>
                <div class="setting-text">
                  <span class="setting-title">{{ t("settings.language") }}</span>
                  <span class="setting-desc">{{ t("settings.languageDesc") }}</span>
                </div>
                <div class="setting-control">
                  <AppSegmented
                    :model-value="localeMode"
                    :options="localeOptions"
                    :aria-label="t('settings.language')"
                    @update:model-value="onLocaleChange"
                  />
                </div>
              </div>
            </div>
          </AppCard>
        </section>

        <section id="settings-trust" class="settings-section">
          <h2 class="section-title">{{ t("settings.trustTitle") }}</h2>
          <AppCard>
            <p class="h-caption">{{ t("settings.trustHint") }}</p>

            <div class="trust-fetch">
              <AppTextField
                v-model="serverUrl"
                :label="t('settings.serverUrl')"
                :disabled="fetching"
                placeholder="https://signal.example.com"
                class="trust-server"
              />
              <AppButton
                variant="secondary"
                :disabled="fetching || serverUrl.trim().length === 0"
                @click="fetchFingerprint"
              >
                <AppIcon name="refresh" :size="14" />
                {{ fetching ? t("settings.fetching") : t("settings.fetchFingerprint") }}
              </AppButton>
            </div>

            <div v-if="fetchedFingerprint" class="fetched-block">
              <span class="fetched-label">{{ t("settings.fetchedFingerprint") }}</span>
              <code class="fetched-value h-mono">{{ fetchedFingerprint }}</code>
            </div>

            <AppTextField
              v-model="manualFingerprint"
              :label="t('settings.fingerprint')"
              :disabled="savingTrust"
              :error="fingerprintError"
              mono
            />

            <div class="trust-foot">
              <span v-if="saveNotice" class="inline-notice inline-notice--success" role="status">
                <AppIcon name="success" :size="14" />
                {{ saveNotice }}
              </span>
              <AppButton variant="primary" :disabled="!canSaveTrust" @click="saveTrust">
                <AppIcon name="shield" :size="14" />
                {{ t("settings.confirmTrust") }}
              </AppButton>
            </div>
          </AppCard>
        </section>

        <section v-if="network" id="settings-network" class="settings-section">
          <h2 class="section-title">{{ t("settings.advanced") }}</h2>
          <AppCard :padded="false">
            <div class="rows">
              <div class="setting-row">
                <span class="setting-icon">
                  <AppIcon name="network" :size="16" />
                </span>
                <div class="setting-text">
                  <span class="setting-title">{{ t("settings.fields.ipFamily") }}</span>
                  <span class="setting-desc">{{ t("settings.ipFamilyDesc") }}</span>
                </div>
                <div class="setting-control">
                  <AppSelect
                    :model-value="network.ipFamily"
                    :options="ipFamilyOptions"
                    :aria-label="t('settings.fields.ipFamily')"
                    @update:model-value="
                      (value: string) => saveNetwork({ ipFamily: value as NetworkSettings['ipFamily'] })
                    "
                  />
                </div>
              </div>

              <div class="setting-row">
                <span class="setting-icon">
                  <AppIcon name="transfer" :size="16" />
                </span>
                <div class="setting-text">
                  <span class="setting-title">{{ t("settings.fields.congestion") }}</span>
                  <span class="setting-desc">{{ t("settings.congestionDesc") }}</span>
                </div>
                <div class="setting-control">
                  <AppSelect
                    :model-value="network.congestion"
                    :options="congestionOptions"
                    :aria-label="t('settings.fields.congestion')"
                    @update:model-value="(value: string) => saveNetwork({ congestion: value })"
                  />
                </div>
              </div>

              <div class="setting-row">
                <span class="setting-icon">
                  <AppIcon name="globe" :size="16" />
                </span>
                <div class="setting-text">
                  <span class="setting-title">{{ t("settings.fields.profile") }}</span>
                  <span class="setting-desc">{{ t("settings.profileDesc") }}</span>
                </div>
                <div class="setting-control">
                  <AppSelect
                    :model-value="network.profile"
                    :options="profileOptions"
                    :aria-label="t('settings.fields.profile')"
                    @update:model-value="(value: string) => saveNetwork({ profile: value })"
                  />
                </div>
              </div>

              <div class="setting-row">
                <span class="setting-icon">
                  <AppIcon name="devices" :size="16" />
                </span>
                <div class="setting-text">
                  <span class="setting-title">{{ t("settings.fields.streams") }}</span>
                  <span class="setting-desc">{{ t("settings.streamsDesc") }}</span>
                </div>
                <div class="setting-control">
                  <AppSelect
                    :model-value="network.streams"
                    :options="streamOptions"
                    :aria-label="t('settings.fields.streams')"
                    @update:model-value="(value: string) => saveNetwork({ streams: value })"
                  />
                </div>
              </div>
            </div>

            <div class="tuning-wrap">
              <AppExpander :title="t('settings.tuningTitle')" :subtitle="t('settings.tuningSubtitle')">
                <div class="tuning-grid">
                  <template v-for="row in tuningRows" :key="row.label">
                    <span class="tuning-label">{{ row.label }}</span>
                    <span class="tuning-value h-mono tnum">{{ row.value }}</span>
                  </template>
                </div>
              </AppExpander>
            </div>
          </AppCard>
        </section>

        <section id="settings-reset" class="settings-section">
          <h2 class="section-title">{{ t("settings.reset") }}</h2>
          <AppCard :padded="false">
            <div class="rows">
              <div class="setting-row">
                <span class="setting-icon">
                  <AppIcon name="reset" :size="16" />
                </span>
                <div class="setting-text">
                  <span class="setting-title">{{ t("settings.reset") }}</span>
                  <span class="setting-desc">{{ t("settings.resetHint") }}</span>
                </div>
                <div class="setting-control">
                  <AppButton variant="outline" @click="requestReset">
                    {{ t("settings.reset") }}
                  </AppButton>
                </div>
              </div>
            </div>
          </AppCard>
        </section>
      </div>
    </div>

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
      <p class="dialog-hint">{{ t("settings.resetConfirmHint") }}</p>
    </AppDialog>
  </section>
</template>

<style scoped>
.settings-page {
  max-width: 1000px;
}

.settings-layout {
  display: grid;
  grid-template-columns: 190px minmax(0, 1fr);
  gap: 24px;
  align-items: start;
}

.settings-rail {
  position: sticky;
  top: 0;
  align-self: start;
}

.rail-nav {
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.rail-item {
  position: relative;
  display: flex;
  align-items: center;
  gap: 10px;
  height: 36px;
  padding: 0 10px 0 14px;
  border: none;
  border-radius: 6px;
  background: transparent;
  color: var(--h-foreground);
  font-size: 13px;
  font-weight: 500;
  text-align: left;
  cursor: pointer;
  transition: background-color var(--h-motion-fast) linear;
}

.rail-item:hover {
  background: var(--h-hover);
}

.rail-item.active {
  background: var(--h-accent-soft);
}

.rail-item.active :deep(.h-icon) {
  color: var(--h-accent);
}

.rail-item:focus-visible {
  outline: 2px solid var(--h-focus);
  outline-offset: -2px;
}

.rail-indicator {
  position: absolute;
  left: 0;
  top: 50%;
  width: 3px;
  height: 16px;
  border-radius: 2px;
  background: var(--h-accent);
  transform: translateY(-50%);
}

.rail-label {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.settings-content {
  display: flex;
  flex-direction: column;
  gap: 24px;
  min-width: 0;
}

.settings-section {
  display: flex;
  flex-direction: column;
  gap: 10px;
  scroll-margin-top: 4px;
}

.section-title {
  margin: 0;
  font-size: 16px;
  line-height: 22px;
  font-weight: 600;
  color: var(--h-foreground);
}

.rows {
  display: flex;
  flex-direction: column;
}

.setting-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px;
  padding: 12px 16px;
}

.setting-row + .setting-row {
  border-top: 1px solid var(--h-stroke);
}

.setting-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  flex-shrink: 0;
  border-radius: 6px;
  background: var(--h-control);
  color: var(--h-ink2);
}

.setting-text {
  display: flex;
  flex-direction: column;
  gap: 2px;
  flex: 1;
  min-width: 140px;
}

.setting-title {
  font-size: 13px;
  line-height: 18px;
  font-weight: 600;
}

.setting-desc {
  font-size: 12px;
  line-height: 16px;
  color: var(--h-ink2);
}

.setting-control {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-shrink: 0;
}

.trust-fetch {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  gap: 10px;
}

.trust-server {
  flex: 1;
  min-width: 220px;
}

.fetched-block {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 10px 12px;
  border-radius: 6px;
  border: 1px solid var(--h-stroke);
  background: var(--h-control);
}

.fetched-label {
  font-size: 12px;
  line-height: 16px;
  color: var(--h-ink2);
}

.fetched-value {
  font-size: 12px;
  line-height: 17px;
  color: var(--h-foreground);
  word-break: break-all;
  user-select: all;
}

.trust-foot {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: flex-end;
  gap: 12px;
}

.inline-notice {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  margin-right: auto;
  font-size: 12px;
  line-height: 16px;
}

.inline-notice--success {
  color: var(--h-success);
}

.tuning-wrap {
  padding: 4px 16px 14px;
  border-top: 1px solid var(--h-stroke);
}

.tuning-grid {
  display: grid;
  grid-template-columns: minmax(120px, max-content) minmax(0, 1fr);
  gap: 6px 16px;
}

.tuning-label {
  font-size: 12px;
  line-height: 17px;
  color: var(--h-ink2);
}

.tuning-value {
  font-size: 12px;
  line-height: 17px;
  color: var(--h-foreground);
}

.dialog-hint {
  margin: 0;
  font-size: 13px;
  line-height: 19px;
  color: var(--h-ink2);
}

@media (max-width: 900px) {
  .settings-layout {
    grid-template-columns: 1fr;
  }

  .settings-rail {
    display: none;
  }
}
</style>

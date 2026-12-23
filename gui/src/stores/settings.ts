import { reactive } from "vue";

import { i18n, persistLocale, type AppLocale } from "@/i18n";
import type { Settings } from "@/bridge/types";

export interface SettingsStore {
  settings: Settings | null;
}

export const settingsStore: SettingsStore = reactive({
  settings: null,
});

/** bootstrap / get_settings / save 之后统一灌入。 */
export function applySettingsToStores(settings: Settings): void {
  settingsStore.settings = settings;
  if (settings.locale === "zh-CN" || settings.locale === "en") {
    i18n.global.locale.value = settings.locale;
  }
}

/** 用户改语言：立即生效并持久化到 Rust 设置。 */
export function setLocale(locale: AppLocale | null): void {
  i18n.global.locale.value = locale ?? (navigator.language?.startsWith("zh") ? "zh-CN" : "en");
  if (settingsStore.settings) {
    settingsStore.settings.locale = locale;
  }
  // null（跟随系统）不写覆盖项；非 null 才持久化。
  if (locale !== null) persistLocale(locale);
}

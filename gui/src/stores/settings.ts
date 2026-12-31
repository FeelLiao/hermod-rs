import { reactive } from "vue";

import {
  clearPersistedLocale,
  i18n,
  persistLocale,
  systemLocale,
  type AppLocale,
} from "@/i18n";
import type { Settings } from "@/bridge/types";
import { setTheme } from "@/platform/colors";
import { toastState } from "@/ui/shared/toast";

export interface SettingsStore {
  settings: Settings | null;
}

export const settingsStore: SettingsStore = reactive({
  settings: null,
});

/** bootstrap / get_settings / save 之后统一灌入。 */
export function applySettingsToStores(settings: Settings): void {
  settingsStore.settings = settings;
  if (typeof document !== 'undefined') document.documentElement.toggleAttribute('data-reduce-motion', !!settings.reduceMotion);
  if (__HERMOD_PLATFORM__ === 'windows') {
    setTheme(settings.theme);
    toastState.quiet = !!settings.quiet;
  }
  if (settings.locale === "zh-CN" || settings.locale === "en") {
    i18n.global.locale.value = settings.locale;
  } else {
    i18n.global.locale.value = systemLocale();
    clearPersistedLocale();
  }
}

/** 用户改语言：立即生效并持久化到 Rust 设置。 */
export function setLocale(locale: AppLocale | null): void {
  i18n.global.locale.value = locale ?? systemLocale();
  if (settingsStore.settings) {
    settingsStore.settings.locale = locale;
  }
  // null（跟随系统）清除本地覆盖；非 null 才持久化。
  if (locale === null) clearPersistedLocale();
  else persistLocale(locale);
}

import { createI18n } from "vue-i18n";

import en from "./locales/en";
import zhCN from "./locales/zh-CN";

export type AppLocale = "zh-CN" | "en";

const LOCALE_KEY = "hermod.locale";

/** 跟随系统语言：按浏览器/系统语言选择中英文。 */
export function systemLocale(): AppLocale {
  const nav = navigator.language?.toLowerCase() ?? "en";
  return nav.startsWith("zh") ? "zh-CN" : "en";
}

/** 启动默认值：优先读取上次覆盖的语言；无覆盖则跟随系统。 */
function detectLocale(): AppLocale {
  try {
    const saved = localStorage.getItem(LOCALE_KEY);
    if (saved === "zh-CN" || saved === "en") return saved;
  } catch {
    // localStorage 不可用时退回系统语言。
  }
  return systemLocale();
}

export const i18n = createI18n({
  legacy: false,
  locale: detectLocale(),
  fallbackLocale: "en",
  messages: {
    "zh-CN": zhCN,
    en,
  },
});

export function persistLocale(locale: AppLocale): void {
  try {
    localStorage.setItem(LOCALE_KEY, locale);
  } catch {
    // 忽略持久化失败（仅影响下次启动的默认值）。
  }
}

/** 选择“跟随系统”时清除本地覆盖，下次启动回到系统语言。 */
export function clearPersistedLocale(): void {
  try {
    localStorage.removeItem(LOCALE_KEY);
  } catch {
    // 忽略清理失败。
  }
}

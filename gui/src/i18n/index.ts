import { createI18n } from "vue-i18n";

import en from "./locales/en";
import zhCN from "./locales/zh-CN";

export type AppLocale = "zh-CN" | "en";

const LOCALE_KEY = "hermod.locale";

/** 阶段 1：持久化用 localStorage 占位；阶段 2 改为 GUI settings.json（Rust 侧）。 */
function detectLocale(): AppLocale {
  try {
    const saved = localStorage.getItem(LOCALE_KEY);
    if (saved === "zh-CN" || saved === "en") return saved;
  } catch {
    // localStorage 不可用时退回系统语言。
  }
  const nav = navigator.language?.toLowerCase() ?? "en";
  return nav.startsWith("zh") ? "zh-CN" : "en";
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

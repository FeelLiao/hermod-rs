/** 系统颜色 token → CSS 变量映射（明暗模式 + 强调色跟随系统）。 */
import type { SystemColors } from "@/bridge/types";
import { modeStore } from "@/ui/shared/mode";

const TOKEN_VARS: Record<keyof SystemColors["tokens"], string> = {
  accent: "--h-accent",
  accentLight: "--h-accent-light",
  accentDark: "--h-accent-dark",
  background: "--h-background",
  foreground: "--h-foreground",
  surface: "--h-surface",
  surfaceAlt: "--h-surface-alt",
  onAccent: "--h-on-accent",
  outline: "--h-outline",
  hover: "--h-hover",
  pressed: "--h-pressed",
  disabled: "--h-disabled",
};

export function applySystemColors(payload: SystemColors): void {
  const root = document.documentElement;
  root.dataset.mode = payload.mode;
  modeStore.mode = payload.mode;
  for (const [key, variable] of Object.entries(TOKEN_VARS) as [keyof SystemColors["tokens"], string][]) {
    root.style.setProperty(variable, payload.tokens[key]);
  }
}

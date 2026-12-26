/** 系统颜色 token → CSS 变量映射（明暗模式 + 强调色跟随系统）。 */
import type { Settings, SystemColors } from "@/bridge/types";
import { modeStore } from "@/ui/shared/mode";

import { appPaletteVars, derivePalette, desktopAccent } from "./derive";

let system: SystemColors | undefined;
let preference: Settings['theme'] = 'system';

export function setTheme(theme: Settings['theme'] = 'system'): void {
  preference = theme;
  if (system) render(system);
  else setMode(theme === 'system' ? (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light') : theme);
}

function setMode(mode: SystemColors['mode']) {
  document.documentElement.dataset.mode = mode;
  document.documentElement.style.colorScheme = mode;
  modeStore.mode = mode;
}

export function applySystemColors(payload: SystemColors): void {
  system = payload;
  render(payload);
}

function render(payload: SystemColors) {
  const root = document.documentElement;
  const mode = preference === 'system' ? payload.mode : preference;
  const dark = mode === 'dark';
  // The WinRT foreground belongs to the OS theme, not a forced app theme.
  const palette = derivePalette(preference === 'system' ? payload : { mode, tokens: {
    ...payload.tokens, background: dark ? '#202020' : '#f3f3f3', foreground: dark ? '#ffffff' : '#242424',
    surface: dark ? '#292929' : '#ffffff', surfaceAlt: dark ? '#1f1f1f' : '#fafafa',
  }});
  setMode(mode);

  for (const [name, value] of Object.entries(appPaletteVars(palette))) {
    root.style.setProperty(name, value);
  }

  if (__HERMOD_PLATFORM__ === "windows") {
    const { ink, fill, label } = desktopAccent(palette.accent, mode);
    root.style.setProperty("--win-accent-ink", ink);
    root.style.setProperty("--win-accent-shade", label === "#ffffff" ? "black" : "white");
    root.style.setProperty("--h-accent", fill);
    root.style.setProperty("--h-on-accent", label);
  }
}

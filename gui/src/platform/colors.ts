/** 系统颜色 token → CSS 变量映射（明暗模式 + 强调色跟随系统）。 */
import type { SystemColors } from "@/bridge/types";
import { modeStore } from "@/ui/shared/mode";

import { appPaletteVars, derivePalette, parseHex, rgbTriplet } from "./derive";

export function applySystemColors(payload: SystemColors): void {
  const root = document.documentElement;
  const palette = derivePalette(payload);

  root.dataset.mode = payload.mode;
  root.style.colorScheme = payload.mode;
  modeStore.mode = payload.mode;

  for (const [name, value] of Object.entries(appPaletteVars(palette))) {
    root.style.setProperty(name, value);
  }

  // VFluent3 以 `rgb(var(--fv-primary-bgcolor))` 消费三元组。
  // 旧代码写入的 `--fv-accent-default` 在库中并不存在，已移除。
  const accent = parseHex(palette.accent);
  if (accent) {
    const triplet = rgbTriplet(accent);
    root.style.setProperty("--fv-primary-bgcolor", triplet);
    root.style.setProperty("--fv-primary-color", triplet);
  }
}

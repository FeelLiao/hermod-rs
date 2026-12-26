/**
 * 系统颜色 → 完整语义 token 的纯函数派生。
 * 与 platform/colors.ts 分离便于单元测试；不依赖 DOM / Vue store。
 *
 * 角色与 Fluent 2 语义对齐（见 GUI_UI_FLUENT2_PLAN.md §2–§3）：
 * 中性文字、禁用态、描边、遮罩、状态色按 @fluentui/tokens 的档位派生；
 * 强调色仍来自系统，半透明表面保留 Windows/Mica 层次。
 */
import type { SystemColors } from "@/bridge/types";

export interface Rgb {
  r: number;
  g: number;
  b: number;
}

export interface DerivedPalette {
  accent: string;
  accentLight: string;
  accentDark: string;
  background: string;
  foreground: string;
  surface: string;
  surfaceAlt: string;
  bg3: string;
  bg4: string;
  ink2: string;
  ink3: string;
  ink4: string;
  layer: string;
  layerStrong: string;
  control: string;
  controlHover: string;
  controlChecked: string;
  flyout: string;
  scrim: string;
  stroke: string;
  strokeStrong: string;
  strokeHover: string;
  strokeAccessible: string;
  outline: string;
  hover: string;
  pressed: string;
  selected: string;
  disabled: string;
  disabledFg: string;
  disabledBg: string;
  disabledStroke: string;
  onAccent: string;
  danger: string;
  dangerHover: string;
  dangerPressed: string;
  onDanger: string;
  dangerSoft: string;
  success: string;
  successSoft: string;
  warning: string;
  warningSoft: string;
  info: string;
  infoSoft: string;
  accentSoft: string;
  scrollThumb: string;
  scrollThumbHover: string;
  focus: string;
  /** 强调色 `r, g, b` 三元组，供 VFluent3 变量桥接。 */
  accentTriplet: string;
}

function clamp(value: number): number {
  return Math.max(0, Math.min(255, Math.round(value)));
}

export function parseHex(input: string): Rgb | null {
  const value = input.trim().replace(/^#/, "");
  if (!/^[0-9a-fA-F]{3}$|^[0-9a-fA-F]{6}$/.test(value)) return null;
  const full =
    value.length === 3
      ? value
          .split("")
          .map((ch) => ch + ch)
          .join("")
      : value;
  const r = Number.parseInt(full.slice(0, 2), 16);
  const g = Number.parseInt(full.slice(2, 4), 16);
  const b = Number.parseInt(full.slice(4, 6), 16);
  if (Number.isNaN(r) || Number.isNaN(g) || Number.isNaN(b)) return null;
  return { r, g, b };
}

export function toHex({ r, g, b }: Rgb): string {
  const hex = (n: number): string => clamp(n).toString(16).padStart(2, "0");
  return `#${hex(r)}${hex(g)}${hex(b)}`;
}

export function mix(a: Rgb, b: Rgb, t: number): Rgb {
  return {
    r: clamp(a.r + (b.r - a.r) * t),
    g: clamp(a.g + (b.g - a.g) * t),
    b: clamp(a.b + (b.b - a.b) * t),
  };
}

export function rgba(color: Rgb, alpha: number): string {
  return `rgba(${clamp(color.r)}, ${clamp(color.g)}, ${clamp(color.b)}, ${Math.max(0, Math.min(1, alpha)).toFixed(3)})`;
}

export function luminance({ r, g, b }: Rgb): number {
  return (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
}

/** 强调色的 r, g, b 三元组，用于 VFluent3 的 `rgb(var(--fv-*))` 变量。 */
export function rgbTriplet(color: Rgb): string {
  return `${clamp(color.r)}, ${clamp(color.g)}, ${clamp(color.b)}`;
}

const WHITE: Rgb = { r: 255, g: 255, b: 255 };
const BLACK: Rgb = { r: 0, g: 0, b: 0 };

/** WCAG relative luminance uses linear light, not the byte-weighted brightness above. */
export function contrast(a: Rgb, b: Rgb): number {
  const linear = (byte: number) => {
    const v = byte / 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  };
  const light = ({ r, g, b }: Rgb) => 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b) + 0.05;
  const ratio = light(a) / light(b);
  return Math.max(ratio, 1 / ratio);
}

/** Text on a neutral surface and a filled action require different accent shades. */
export function desktopAccent(hex: string, mode: SystemColors["mode"]) {
  const accent = parseHex(hex) ?? BLACK;
  const dark = mode === "dark";
  const base = dark ? { r: 51, g: 51, b: 51 } : { r: 235, g: 235, b: 235 };
  const towards = dark ? WHITE : BLACK;
  let ink = accent;
  for (let i = 1; i <= 20 && contrast(ink, base) < 4.5; i++) {
    ink = mix(accent, towards, i / 20);
  }
  const label = contrast(accent, WHITE) > contrast(accent, BLACK) ? WHITE : BLACK;
  const fill = contrast(accent, base) >= 3 ? accent : ink;
  const onFill = fill === accent ? label : dark ? BLACK : WHITE;
  return { ink: toHex(ink), fill: toHex(fill), label: toHex(onFill) };
}

/**
 * 把系统前景/背景混合成目标中性文字档位。
 * 混合比例按明暗校准，使常见 Windows 配色接近 Fluent 2
 * colorNeutralForeground2/3/4（#424242/#616161/#707070 与 #d6d6d6/#adadad/#999999）。
 */
function neutralText(foreground: Rgb, background: Rgb, dark: boolean, role: 2 | 3 | 4): Rgb {
  const ratios: Record<2 | 3 | 4, { light: number; dark: number }> = {
    2: { light: 0.18, dark: 0.13 },
    3: { light: 0.31, dark: 0.33 },
    4: { light: 0.39, dark: 0.42 },
  };
  const ratio = ratios[role][dark ? "dark" : "light"];
  return mix(foreground, background, ratio);
}

/** 从系统强调色/背景/前景派生全部语义角色（明暗两套规则）。 */
export function derivePalette(input: SystemColors): DerivedPalette {
  const tokens = input.tokens;
  const dark = input.mode === "dark";
  const accent = parseHex(tokens.accent) ?? (dark ? { r: 76, g: 194, b: 255 } : { r: 0, g: 103, b: 192 });
  const background = parseHex(tokens.background) ?? (dark ? { r: 32, g: 32, b: 32 } : { r: 243, g: 243, b: 243 });
  const foreground = parseHex(tokens.foreground) ?? (dark ? { r: 241, g: 242, b: 246 } : { r: 27, g: 28, b: 34 });
  const surface = parseHex(tokens.surface) ?? mix(background, dark ? BLACK : WHITE, 0.12);
  const surfaceAlt = parseHex(tokens.surfaceAlt) ?? mix(background, dark ? BLACK : WHITE, 0.04);

  const accentLight = mix(accent, WHITE, dark ? 0.16 : 0.18);
  const accentDark = mix(accent, BLACK, dark ? 0.22 : 0.16);
  const accentTriplet = rgbTriplet(accent);

  const ink2 = neutralText(foreground, background, dark, 2);
  const ink3 = neutralText(foreground, background, dark, 3);
  const ink4 = neutralText(foreground, background, dark, 4);

  // Fluent NeutralBackground3/4：在背景上再抬高/压低一档
  const bg3 = mix(background, dark ? BLACK : WHITE, dark ? 0.08 : 0.28);
  const bg4 = mix(background, dark ? BLACK : WHITE, dark ? 0.16 : 0.48);

  const layer = dark ? "rgba(255, 255, 255, 0.035)" : "rgba(255, 255, 255, 0.500)";
  const layerStrong = dark ? "rgba(255, 255, 255, 0.060)" : "rgba(255, 255, 255, 0.780)";
  const control = dark ? "rgba(255, 255, 255, 0.060)" : "rgba(255, 255, 255, 0.720)";
  const controlHover = dark ? "rgba(255, 255, 255, 0.085)" : "rgba(250, 250, 250, 0.550)";
  const controlChecked = dark ? "rgba(255, 255, 255, 0.120)" : "#ffffff";
  const flyout = rgba(dark ? mix(background, foreground, 0.04) : mix(background, WHITE, 0.72), 0.92);
  // Fluent colorBackgroundOverlay = rgba(0,0,0,.40) light / rgba(0,0,0,.50) dark
  const scrim = dark ? "rgba(0, 0, 0, 0.500)" : "rgba(0, 0, 0, 0.400)";

  // Fluent NeutralStroke1/2：默认描边与更浅的 subtle 描边
  const strokeStrong = rgba(foreground, dark ? 0.12 : 0.14);
  const stroke = rgba(foreground, dark ? 0.07 : 0.09);
  const strokeHover = rgba(foreground, dark ? 0.18 : 0.2);
  const strokeAccessible = toHex(ink3);

  // 中性交互状态（Fluent NeutralBackground1Hover/Pressed、SubtleBackground*）
  const hover = rgba(foreground, dark ? 0.055 : 0.04);
  const pressed = rgba(foreground, dark ? 0.03 : 0.07);
  const selected = rgba(foreground, dark ? 0.08 : 0.06);
  const disabled = rgba(foreground, 0.36);
  const disabledFg = rgba(foreground, dark ? 0.3 : 0.26);
  const disabledBg = rgba(foreground, dark ? 0.04 : 0.05);
  const disabledStroke = rgba(foreground, dark ? 0.12 : 0.1);

  const onAccent = luminance(accent) > 0.55 ? "#101010" : "#ffffff";

  // Fluent 全局调色板 red.primary = #d13438
  const danger = dark ? "#ff6a5c" : "#d13438";
  const dangerHover = dark ? "#ff8075" : "#bc2f32";
  const dangerPressed = dark ? "#e2564b" : "#9f282b";
  const onDanger = dark ? "#2a0400" : "#ffffff";
  const dangerSoft = dark ? "rgba(255, 106, 92, 0.14)" : "rgba(209, 52, 56, 0.10)";
  const success = dark ? "#6ccb5f" : "#107c10";
  const successSoft = dark ? "rgba(108, 203, 95, 0.14)" : "rgba(16, 124, 16, 0.10)";
  const warning = dark ? "#fce100" : "#9d5d00";
  const warningSoft = dark ? "rgba(252, 225, 0, 0.14)" : "rgba(157, 93, 0, 0.10)";
  const info = dark ? "#60cdff" : "#005fb8";
  const infoSoft = dark ? "rgba(96, 205, 255, 0.14)" : "rgba(0, 95, 184, 0.10)";
  const accentSoft = rgba(accent, dark ? 0.16 : 0.12);

  const scrollThumb = dark ? "rgba(255, 255, 255, 0.200)" : "rgba(0, 0, 0, 0.220)";
  const scrollThumbHover = dark ? "rgba(255, 255, 255, 0.340)" : "rgba(0, 0, 0, 0.380)";

  return {
    accent: toHex(accent),
    accentLight: toHex(accentLight),
    accentDark: toHex(accentDark),
    background: toHex(background),
    foreground: toHex(foreground),
    surface: toHex(surface),
    surfaceAlt: toHex(surfaceAlt),
    bg3: toHex(bg3),
    bg4: toHex(bg4),
    ink2: toHex(ink2),
    ink3: toHex(ink3),
    ink4: toHex(ink4),
    layer,
    layerStrong,
    control,
    controlHover,
    controlChecked,
    flyout,
    scrim,
    stroke,
    strokeStrong,
    strokeHover,
    strokeAccessible,
    outline: strokeStrong,
    hover,
    pressed,
    selected,
    disabled,
    disabledFg,
    disabledBg,
    disabledStroke,
    onAccent,
    danger,
    dangerHover,
    dangerPressed,
    onDanger,
    dangerSoft,
    success,
    successSoft,
    warning,
    warningSoft,
    info,
    infoSoft,
    accentSoft,
    scrollThumb,
    scrollThumbHover,
    focus: toHex(accent),
    accentTriplet,
  };
}

function camelToKebab(key: string): string {
  return key.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`);
}

/** 将派生色板写入 CSS 自定义属性（`--h-*`）。 */
export function appPaletteVars(palette: DerivedPalette): Record<string, string> {
  const vars: Record<string, string> = {};
  for (const [key, value] of Object.entries(palette)) {
    if (key === "accentTriplet") continue;
    vars[`--h-${camelToKebab(key)}`] = value;
  }
  return vars;
}

import { afterEach, describe, expect, it } from "vitest";

import { appPaletteVars, contrast, desktopAccent, derivePalette, parseHex, rgbTriplet, toHex } from "@/platform/derive";
import type { SystemColors } from "@/bridge/types";
import { clearToasts, dismissToast, toast, toastState } from "@/ui/shared/toast";

function systemColors(mode: "light" | "dark"): SystemColors {
  return {
    mode,
    tokens:
      mode === "light"
        ? {
            accent: "#0067c0",
            accentLight: "#0067c0",
            accentDark: "#0067c0",
            background: "#f3f3f3",
            foreground: "#1b1c22",
            surface: "#fbfbfb",
            surfaceAlt: "#f3f3f3",
            onAccent: "#ffffff",
            outline: "#c9c9c9",
            hover: "rgba(0, 0, 0, 0.04)",
            pressed: "rgba(0, 0, 0, 0.07)",
            disabled: "rgba(0, 0, 0, 0.36)",
          }
        : {
            accent: "#4cc2ff",
            accentLight: "#4cc2ff",
            accentDark: "#4cc2ff",
            background: "#202020",
            foreground: "#f1f2f6",
            surface: "#2b2b2b",
            surfaceAlt: "#202020",
            onAccent: "#00213b",
            outline: "#3d3d3d",
            hover: "rgba(255, 255, 255, 0.045)",
            pressed: "rgba(255, 255, 255, 0.03)",
            disabled: "rgba(255, 255, 255, 0.36)",
          },
  };
}

describe("color derivation", () => {
  it.each(["light", "dark"] as const)("keeps Windows accent roles legible in %s mode", mode => {
    const background = parseHex(mode === "dark" ? "#333333" : "#ebebeb")!;
    for (const color of ["#fff", "#000", "#0078d4", "#ffed00", "#8f35bd", "#a63215"]) {
      const { ink, fill, label } = desktopAccent(color, mode);
      expect(contrast(parseHex(ink)!, background)).toBeGreaterThanOrEqual(4.5);
      expect(contrast(parseHex(fill)!, parseHex(label)!)).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("parses 3/6 digit hex and formats back", () => {
    expect(parseHex("#abc")).toEqual({ r: 170, g: 187, b: 204 });
    expect(parseHex("#0067c0")).toEqual({ r: 0, g: 103, b: 192 });
    expect(parseHex("not-a-color")).toBeNull();
    expect(toHex({ r: 0, g: 103, b: 192 })).toBe("#0067c0");
    expect(rgbTriplet({ r: 0, g: 103, b: 192 })).toBe("0, 103, 192");
  });

  it("derives accent light/dark distinctly (fixes legacy equal values)", () => {
    const palette = derivePalette(systemColors("light"));
    expect(palette.accent).toBe("#0067c0");
    expect(palette.accentLight).not.toBe(palette.accent);
    expect(palette.accentDark).not.toBe(palette.accent);
    expect(palette.accentTriplet).toBe("0, 103, 192");
  });

  it("derives opposite theme roles for dark mode", () => {
    const light = derivePalette(systemColors("light"));
    const dark = derivePalette(systemColors("dark"));
    expect(light.layer).not.toBe(dark.layer);
    expect(light.danger).not.toBe(dark.danger);
    expect(dark.onAccent).toBe("#101010");
    expect(dark.ink2).not.toBe(dark.foreground);
    expect(dark.flyout.startsWith("rgba(")).toBe(true);
  });

  it("derives Fluent-aligned neutral text, overlay and disabled roles", () => {
    const light = derivePalette(systemColors("light"));
    const dark = derivePalette(systemColors("dark"));
    // ink3 不再是过于接近背景的浅灰（浅色下需 ≥4.5:1）
    expect(light.ink3).not.toBe("#8e92a0");
    expect(light.ink2).not.toBe("#5b5f6d");
    expect(light.ink4).toBeDefined();
    expect(light.scrim).toBe("rgba(0, 0, 0, 0.400)");
    expect(dark.scrim).toBe("rgba(0, 0, 0, 0.500)");
    expect(light.danger).toBe("#d13438");
    expect(light.disabledBg).toBeDefined();
    expect(light.disabledFg).toBeDefined();
    expect(light.selected).toBeDefined();
    expect(dark.surfaceAlt).not.toBe(light.surfaceAlt);
  });

  it("maps palette keys to kebab-case CSS variables", () => {
    const vars = appPaletteVars(derivePalette(systemColors("light")));
    expect(vars["--h-ink3"]).toBeDefined();
    expect(vars["--h-disabled-fg"]).toBeDefined();
    expect(vars["--h-stroke-accessible"]).toBeDefined();
    expect(vars["--h-scrim"]).toBe("rgba(0, 0, 0, 0.400)");
  });
});

describe("toast queue", () => {
  afterEach(() => {
    clearToasts();
  });

  it("pushes, caps and dismisses entries", () => {
    for (let i = 0; i < 6; i += 1) toast.info(`message ${i}`);
    expect(toastState.items.length).toBe(4);
    expect(toastState.items[0]?.message).toBe("message 2");
    const id = toastState.items[0]?.id;
    expect(id).toBeDefined();
    if (id !== undefined) dismissToast(id);
    expect(toastState.items.length).toBe(3);
  });
});

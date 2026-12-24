import { afterEach, describe, expect, it } from "vitest";

import { derivePalette, parseHex, rgbTriplet, toHex } from "@/platform/derive";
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

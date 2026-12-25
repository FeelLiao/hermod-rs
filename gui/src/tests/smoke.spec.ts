import { describe, expect, it } from "vitest";

import en from "@/i18n/locales/en";
import zhCN from "@/i18n/locales/zh-CN";
import { navItems, primaryNavItems, secondaryNavItems } from "@/ui/shared/nav";

describe("nav config", () => {
  it("covers the top-level pages with unique routes", () => {
    expect(navItems.map((n) => n.name)).toEqual([
      "transfer",
      "receive",
      "devices",
      "settings",
      "about",
      "diagnostics",
    ]);
    expect(primaryNavItems.map((n) => n.name)).toEqual(["transfer", "receive", "devices"]);
    expect(secondaryNavItems.map((n) => n.name)).toEqual(["settings", "about", "diagnostics"]);
    expect(new Set(navItems.map((n) => n.route)).size).toBe(navItems.length);
  });

  it("every nav item has an i18n key in both locales", () => {
    for (const item of navItems) {
      expect(zhCN.nav).toHaveProperty(item.name);
      expect(en.nav).toHaveProperty(item.name);
    }
  });
});

describe("locale parity", () => {
  it("zh-CN and en expose the same top-level sections", () => {
    expect(Object.keys(zhCN).sort()).toEqual(Object.keys(en).sort());
  });
});

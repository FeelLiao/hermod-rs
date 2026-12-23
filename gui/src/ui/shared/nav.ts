export interface NavItem {
  /** i18n key under `nav.`。 */
  name: string;
  route: string;
  /** Material Symbols 名称，仅 Android 端使用。 */
  icon: string;
}

/** 五大页面；两端导航壳共享此配置。 */
export const navItems: readonly NavItem[] = [
  { name: "transfer", route: "/transfer", icon: "swap_horiz" },
  { name: "inbox", route: "/inbox", icon: "inbox" },
  { name: "devices", route: "/devices", icon: "devices" },
  { name: "settings", route: "/settings", icon: "settings" },
  { name: "diagnostics", route: "/diagnostics", icon: "terminal" },
] as const;

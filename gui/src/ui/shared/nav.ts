export interface NavItem {
  /** i18n key under `nav.`. */
  name: string;
  route: string;
  /** Material Symbols 名称，仅 Android 端使用。 */
  icon: string;
}

/** 主功能导航：Windows 侧栏上半区 / Android 底部导航。 */
export const primaryNavItems: readonly NavItem[] = [
  { name: "transfer", route: "/transfer", icon: "swap_horiz" },
  { name: "receive", route: "/receive", icon: "inbox" },
  { name: "devices", route: "/devices", icon: "devices" },
] as const;

/** 辅助导航：Windows 侧栏左下角 / Android 顶部栏。 */
export const secondaryNavItems: readonly NavItem[] = [
  { name: "settings", route: "/settings", icon: "settings" },
  { name: "about", route: "/about", icon: "info" },
  { name: "diagnostics", route: "/diagnostics", icon: "terminal" },
] as const;

/** 全部页面（测试与搜索等按顺序遍历）。 */
export const navItems: readonly NavItem[] = [...primaryNavItems, ...secondaryNavItems];

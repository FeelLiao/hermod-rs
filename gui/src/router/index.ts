import { createRouter, createWebHistory } from "vue-router";

// 五大页面；Windows 左侧导航 / Android 底部导航共用此路由表。
export const router = createRouter({
  history: createWebHistory(),
  routes: [
    {
      path: "/",
      redirect: "/transfer",
    },
    {
      path: "/transfer",
      name: "transfer",
      component: () => import("@/features/transfer/TransferView.vue"),
    },
    {
      path: "/inbox",
      name: "inbox",
      component: () => import("@/features/inbox/InboxView.vue"),
    },
    {
      path: "/devices",
      name: "devices",
      component: () => import("@/features/devices/DevicesView.vue"),
    },
    {
      path: "/settings",
      name: "settings",
      component: () => import("@/features/settings/SettingsView.vue"),
    },
    {
      path: "/diagnostics",
      name: "diagnostics",
      component: () => import("@/features/diagnostics/DiagnosticsView.vue"),
    },
  ],
});

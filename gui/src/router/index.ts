import { createRouter, createWebHistory } from "vue-router";

// 主功能/辅助页面；Windows 左侧可折叠导航、Android 顶部+底部导航共用此路由表。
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
      path: "/receive",
      name: "receive",
      component: () => import("@/features/receive/ReceiveView.vue"),
    },
    {
      // 旧收件箱入口并入接收页，保留重定向以兼容旧链接。
      path: "/inbox",
      redirect: "/receive",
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
      path: "/about",
      name: "about",
      component: () => import("@/features/about/AboutView.vue"),
    },
    {
      path: "/diagnostics",
      name: "diagnostics",
      component: () => import("@/features/diagnostics/DiagnosticsView.vue"),
    },
    {
      path: "/:pathMatch(.*)*",
      redirect: "/transfer",
    },
  ],
});

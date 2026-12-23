import { createApp } from "vue";

import App from "@/app/App.vue";
import { initBridge } from "@/app/init";
import { i18n } from "@/i18n";
import { router } from "@/router";
import { installUI } from "@ui";
import "@/styles/main.css";

const app = createApp(App);
app.use(router);
app.use(i18n);
installUI(app);
app.mount("#app");

// bootstrap 快照 + 事件订阅（Rust 是权威状态）。
void initBridge().catch((error) => {
  console.error("bootstrap failed", error);
});

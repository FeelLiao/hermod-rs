import { fileURLToPath, URL } from "node:url";

import tailwindcss from "@tailwindcss/vite";
import vue from "@vitejs/plugin-vue";
import { defineConfig } from "vite";

// 构建平台：默认 windows；Android 由 GitHub Actions 用 VITE_PLATFORM=android 构建。
export type HermodPlatform = "windows" | "android";

const rawPlatform = process.env.VITE_PLATFORM ?? "windows";
if (rawPlatform !== "windows" && rawPlatform !== "android") {
  throw new Error(`Unknown VITE_PLATFORM: ${rawPlatform}`);
}
const platform = rawPlatform as HermodPlatform;

export default defineConfig({
  plugins: [vue(), tailwindcss()],
  resolve: {
    alias: {
      "@": fileURLToPath(new URL("./src", import.meta.url)),
      // 平台 UI 适配层：构建时按平台择一，另一个平台的组件库不进入产物。
      "@ui": fileURLToPath(new URL(`./src/ui/${platform}`, import.meta.url)),
    },
  },
  define: {
    __HERMOD_PLATFORM__: JSON.stringify(platform),
  },
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
  },
  build: {
    target: "es2022",
    sourcemap: false,
  },
});

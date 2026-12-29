import { cpSync, existsSync } from "node:fs";

// Tauri generates its own launcher assets on first init. Keep the other Android resources.
const source = new URL("../src-tauri/icons/android/", import.meta.url);
const target = new URL("../src-tauri/gen/android/app/src/main/res/", import.meta.url);
if (!existsSync(target)) {
  throw new Error("Run pnpm tauri android init before building the Android app.");
}
cpSync(source, target, { recursive: true });

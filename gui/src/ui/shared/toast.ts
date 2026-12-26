/** 全局 Toast 队列：替代 console.error / window.confirm 之外的静默失败反馈。 */
import { reactive } from "vue";

export type ToastTone = "success" | "error" | "warning" | "info";

export interface ToastItem {
  id: number;
  tone: ToastTone;
  message: string;
}

const MAX_TOASTS = 4;
const timers = new Map<number, ReturnType<typeof setTimeout>>();
let nextId = 1;

export const toastState = reactive<{ items: ToastItem[]; quiet: boolean }>({ items: [], quiet: false });

export function dismissToast(id: number): void {
  const index = toastState.items.findIndex((item) => item.id === id);
  if (index >= 0) toastState.items.splice(index, 1);
  const timer = timers.get(id);
  if (timer !== undefined) {
    clearTimeout(timer);
    timers.delete(id);
  }
}

function show(tone: ToastTone, message: string, duration = tone === "error" ? 6000 : 4000): number {
  if (toastState.quiet && (tone === 'info' || tone === 'success')) return 0;
  const id = nextId++;
  toastState.items.push({ id, tone, message });
  while (toastState.items.length > MAX_TOASTS) {
    const oldest = toastState.items[0];
    if (!oldest) break;
    dismissToast(oldest.id);
  }
  if (duration > 0) {
    timers.set(
      id,
      setTimeout(() => dismissToast(id), duration),
    );
  }
  return id;
}

export const toast = {
  success: (message: string): number => show("success", message),
  error: (message: string): number => show("error", message),
  warning: (message: string): number => show("warning", message),
  info: (message: string): number => show("info", message),
  dismiss: dismissToast,
};

/** 仅测试使用：清空队列与计时器。 */
export function clearToasts(): void {
  for (const id of [...timers.keys()]) dismissToast(id);
  timers.clear();
  toastState.items.splice(0);
}

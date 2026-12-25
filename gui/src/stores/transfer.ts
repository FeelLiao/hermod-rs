import { reactive } from "vue";

import type { ReceiptPayload, TransferPhase } from "@/bridge/types";

export interface TransferStore {
  phase: TransferPhase;
  /** 传输码（发送侧 on_ready 后由 Rust 事件下发）。 */
  code: string | null;
  fileName: string | null;
  bytes: number;
  total: number | null;
  speed: number | null;
  error: string | null;
  receipt: ReceiptPayload | null;
  /** 已选择/拖拽校验通过、待发送的文件。 */
  pendingFile: { path: string; name: string; size: number } | null;
}

export const transferStore = reactive<TransferStore>({
  phase: "idle",
  code: null,
  fileName: null,
  bytes: 0,
  total: null,
  speed: null,
  error: null,
  receipt: null,
  pendingFile: null,
});

const ACTIVE_PHASES: readonly TransferPhase[] = ["preparing", "waiting", "transferring"];
const FINISHED_PHASES: readonly TransferPhase[] = ["completed", "failed", "cancelled"];

/** 是否有进行中的传输任务。 */
export function isTransferBusy(phase: TransferPhase): boolean {
  return ACTIVE_PHASES.includes(phase);
}

/** 是否已进入终态（完成 / 失败 / 取消）。 */
export function isTransferFinished(phase: TransferPhase): boolean {
  return FINISHED_PHASES.includes(phase);
}

export function resetTransfer(): void {
  transferStore.phase = "idle";
  transferStore.code = null;
  transferStore.fileName = null;
  transferStore.bytes = 0;
  transferStore.total = null;
  transferStore.speed = null;
  transferStore.error = null;
  transferStore.receipt = null;
}

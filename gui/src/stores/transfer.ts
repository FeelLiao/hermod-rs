import { reactive } from "vue";

import type { ReceiptPayload, TransferPhase, TransferState } from "@/bridge/types";

export interface TransferStore {
  ipFamily: "IPv4" | "IPv6" | null;
  direction: TransferState["direction"];
  phase: TransferPhase;
  /** 传输码（发送侧 on_ready 后由 Rust 事件下发）。 */
  code: string | null;
  fileName: string | null;
  bytes: number;
  total: number | null;
  speed: number | null;
  error: string | null;
  receipt: ReceiptPayload | null;
}

export const transferStore = reactive<TransferStore>({
  ipFamily: null,
  direction: null,
  phase: "idle",
  code: null,
  fileName: null,
  bytes: 0,
  total: null,
  speed: null,
  error: null,
  receipt: null,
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

/** Snapshot and live events share the same fields. Rust omits empty optional fields. */
export function applyTransferState(state: TransferState): void {
  transferStore.ipFamily = state.ipFamily ?? null;
  transferStore.direction = state.direction;
  transferStore.phase = state.phase;
  transferStore.code = state.code ?? null;
  transferStore.fileName = state.file ?? null;
  transferStore.bytes = state.bytes;
  transferStore.total = state.total ?? null;
  transferStore.speed = state.speed ?? null;
  transferStore.error = state.error ?? null;
  transferStore.receipt = state.receipt ?? null;
}

export function showTransferStatus(direction: NonNullable<TransferState["direction"]>): boolean {
  return isTransferBusy(transferStore.phase) ||
    (transferStore.direction === direction && isTransferFinished(transferStore.phase));
}

export function resetTransfer(): void {
  transferStore.ipFamily = null;
  transferStore.direction = null;
  transferStore.phase = "idle";
  transferStore.code = null;
  transferStore.fileName = null;
  transferStore.bytes = 0;
  transferStore.total = null;
  transferStore.speed = null;
  transferStore.error = null;
  transferStore.receipt = null;
}

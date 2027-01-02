import { computed, reactive } from "vue";

import { i18n } from "@/i18n";
import type { ReceiptPayload, TransferPhase, TransferState } from "@/bridge/types";

export interface TransferStore {
  peerDeviceId: string | null;
  waitingSinceMs: number | null;
  errorCode: string | null;
  stage: TransferState["stage"];
  attempt: number;
  metrics: TransferState["metrics"];
  samples: { ms: number; rate: number; raw: number }[];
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
  peerDeviceId: null,
  waitingSinceMs: null,
  errorCode: null,
  stage: null,
  attempt: 0,
  samples: [],
  metrics: null,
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
  transferStore.peerDeviceId = state.peerDeviceId ?? null;
  transferStore.waitingSinceMs = state.waitingSinceMs ?? null;
  transferStore.errorCode = state.errorCode ?? null;
  transferStore.stage = state.stage ?? null;
  transferStore.attempt = state.attempt ?? 0;
  const m = state.metrics;
  if (!m || m.elapsedMs < (transferStore.metrics?.elapsedMs ?? 0)) transferStore.samples = [];
  if (m && state.phase === "transferring") {
    const samples = transferStore.samples;
    samples.push({ ms: m.elapsedMs, rate: state.speed ?? 0, raw: m.pack?.speed ?? 0 });
    while (samples.length > 245 || (samples[0] && samples[0].ms < m.elapsedMs - 60000)) samples.shift();
  }
  transferStore.metrics = m ?? null;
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
  return (
    isTransferBusy(transferStore.phase) ||
    (transferStore.direction === direction && isTransferFinished(transferStore.phase))
  );
}

export function resetTransfer(): void {
  transferStore.peerDeviceId = null;
  transferStore.waitingSinceMs = null;
  transferStore.errorCode = null;
  transferStore.stage = null;
  transferStore.attempt = 0;
  transferStore.metrics = null;
  transferStore.samples = [];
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

export const waitingPaused = computed(() => transferStore.phase === "failed"
  && (transferStore.errorCode === "WAIT_INTERRUPTED" || transferStore.errorCode === "WAIT_BACKGROUND_LIMIT"));

// Both shells and the in-page card must describe the same active task.
export const transferStatusTitle = computed(() => {
  const { t } = i18n.global;
  const { phase, stage, direction, peerDeviceId } = transferStore;
  if (waitingPaused.value) return t("transfer.waitPaused");
  if (isTransferBusy(phase)) {
    if (stage && stage !== "transferring" && stage !== "waiting") return t(`transfer.stages.${stage}`);
    if (peerDeviceId && (stage === "waiting" || phase === "waiting")) {
      return t(direction === "receive" ? "transfer.waitingSender" : "transfer.waitingReceiver");
    }
    if (phase === "transferring") return t(direction === "receive" ? "transfer.receiving" : "transfer.sending");
  }
  if (phase === "completed") return t(direction === "receive" ? "transfer.received" : "transfer.sent");
  return t(`transfer.status.${phase}`);
});

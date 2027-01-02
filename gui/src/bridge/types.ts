/** Tauri 命令/事件负载的统一类型（与 Rust 侧 serde camelCase 严格对应）。 */

export interface TrustSettings {
  server: string | null;
  fingerprint: string | null;
}

export interface SignalProbe {
  latencyMs: number;
  name: string;
  version: string;
  protocol: number;
  identityVerified: boolean;
  httpsVerified: boolean;
  deviceControl: boolean;
}

export interface NetworkSettings {
  ipFamily: "auto" | "v4" | "v6";
  mtu: string;
  congestion: string;
  profile: string;
  streams: string;
  chunk: number;
  window: number;
  udpBuffer: number;
  sliceSize: number;
  prefetch: number;
  keepaliveSecs: number;
  idleTimeoutSecs: number;
}

export interface Settings {
  version: number;
  theme: "system" | "light" | "dark";
  logLevel: "off" | "error" | "warn" | "info" | "debug" | "trace";
  reduceMotion: boolean;
  hideNetwork: boolean;
  quiet: boolean;
  exportDirectory: string | null;
  trust: TrustSettings;
  /** null = 跟随系统；"zh-CN" | "en" = 手动覆盖。 */
  locale: string | null;
  network: NetworkSettings;
}

export interface DeviceInfo {
  id: string;
  name: string;
  createdAt: number;
  updatedAt: number;
  /** pending | active | legacy */
  state: string;
}

export interface InboxEntry {
  archive?: boolean;
  id: string;
  fileName: string;
  storedName: string;
  size: number;
  sha256: string;
  receivedAt: number;
}

export type TransferPhase =
  | "idle"
  | "preparing"
  | "waiting"
  | "transferring"
  | "completed"
  | "failed"
  | "cancelled";

export interface ReceiptPayload {
  archive: boolean;
  inboxId: string | null;
  fileName: string;
  size: number;
  sha256: string;
}

export interface TransferMetrics {
  elapsedMs: number;
  peak: number;
  average: number;
  peerIp: string | null;
  localIp: string | null;
  routeHint: string | null;
  streams: number;
  congestion: string | null;
  rttMs: number | null;
  loss: number | null;
  pack: {
    bytes: number; speed: number; files: number; folders: number; skippedLinks?: number;
    filesPerSec: number; current: string; level: number; workers: number;
  } | null;
}

export interface TransferState {
  peerDeviceId?: string | null;
  waitingSinceMs?: number | null;
  errorCode?: string | null;
  stage?: "connecting" | "waiting" | "reconnecting" | "authenticating" | "direct" | "transferring" | null;
  attempt?: number | null;
  metrics?: TransferMetrics | null;
  ipFamily?: "IPv4" | "IPv6" | null;
  direction: "send" | "receive" | null;
  phase: TransferPhase;
  code: string | null;
  file: string | null;
  bytes: number;
  total: number | null;
  speed: number | null;
  error: string | null;
  receipt: ReceiptPayload | null;
}

export interface SendFileInfo {
  name: string;
  size: number | null;
  directory: boolean;
}

export interface ColorTokens {
  accent: string;
  accentLight: string;
  accentDark: string;
  background: string;
  foreground: string;
  surface: string;
  surfaceAlt: string;
  onAccent: string;
  outline: string;
  hover: string;
  pressed: string;
  disabled: string;
}

export interface SystemColors {
  mode: "light" | "dark";
  tokens: ColorTokens;
}

export interface Bootstrap {
  requiresPicker: boolean;
  version: string;
  dataDirectory: string | null;
  platform: string;
  settings: Settings;
  deviceId: string | null;
  contacts: DeviceInfo[];
  inbox: InboxEntry[];
  logs: string[];
  transfer: TransferState;
}

/** Tauri invoke 错误统一为字符串。 */
export type CommandError = string;

export type TransferPhase =
  | 'preparing_source'
  | 'connecting_signaling'
  | 'waiting_for_peer'
  | 'sending'
  | 'receiving'
  | 'completed'
  | 'cancelled'
  | 'failed';

export interface TransferSnapshot {
  phase: TransferPhase;
  phase_message: string;
  code: string | null;
  bytes: number;
  total: number | null;
  elapsed: number;
  done: boolean;
  cancelled: boolean;
  error: string | null;
  digest: string | null;
  rtt_ms: number | null;
  rate_bps: number | null;
  transport: string | null;
  received_id: string | null;
}

export interface TransferEvent {
  sequence: number;
  status: TransferSnapshot | null;
}

export interface Selection {
  id: string;
  name: string;
  size: number | null;
}

export interface ReceivedItem {
  id: string;
  name: string;
  size: number;
  sha256: string;
}

export interface GuiDeviceDto {
  device_id: string;
  name: string;
  created_at: number;
  updated_at: number;
  active: boolean;
}

export interface ApiConnection {
  transport: string;
  mtu: string;
  congestion: string;
  profile: string;
}

export interface ApiTuning {
  streams: number | null;
  chunk_bytes: number;
  window_bytes: number;
  udp_buffer_bytes: number;
  slice_bytes: number;
  prefetch: number;
  keepalive_secs: number;
  idle_timeout_secs: number;
}

export interface ApiSettings {
  version: number;
  connection: ApiConnection;
  tuning: ApiTuning;
  receive_transport: string;
  ip_family: string;
  server: string;
  words: number;
  verbose: string;
  quiet: boolean;
  theme: 'system' | 'light' | 'dark';
  language: 'system' | 'zh-CN' | 'en-US';
  destination: string | null;
}

export interface ApiBootstrap {
  device_id: string;
  version: string;
  ipv4: string[];
  ipv6: string[];
  platform: string;
  settings_saved: boolean;
  is_packaged: boolean;
  settings: ApiSettings;
}

export interface StartRequest {
  source_id: string | null;
  code: string | null;
  from_device: string | null;
  pair: boolean;
  text: string | null;
}

export type GuiErrorCode =
  | 'invalid_input'
  | 'busy'
  | 'not_found'
  | 'permission_denied'
  | 'untrusted_server'
  | 'network'
  | 'transfer'
  | 'storage'
  | 'internal';

export interface GuiError {
  code: GuiErrorCode;
  message: string;
  retryable: boolean;
}

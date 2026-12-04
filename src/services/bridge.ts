import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  ApiBootstrap,
  ApiSettings,
  GuiDeviceDto,
  GuiError,
  ReceivedItem,
  Selection,
  StartRequest,
  TransferEvent,
  TransferSnapshot,
} from '../types/hermod';

export function normalizeError(err: unknown): GuiError {
  if (err && typeof err === 'object' && 'code' in err && 'message' in err) {
    const e = err as { code?: unknown; message?: unknown; retryable?: unknown };
    return {
      code: (typeof e.code === 'string' ? e.code : 'internal') as GuiError['code'],
      message: typeof e.message === 'string' ? e.message : String(err),
      retryable: Boolean(e.retryable),
    };
  }
  if (typeof err === 'string') {
    try {
      const parsed = JSON.parse(err) as unknown;
      if (parsed && typeof parsed === 'object' && 'message' in parsed) {
        return normalizeError(parsed);
      }
    } catch {
      // plain string error
    }
    return { code: 'internal', message: err, retryable: false };
  }
  return {
    code: 'internal',
    message: err instanceof Error ? err.message : String(err),
    retryable: false,
  };
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (err) {
    throw normalizeError(err);
  }
}

export const bridge = {
  bootstrap: () => call<ApiBootstrap>('bootstrap'),
  status: () => call<TransferSnapshot | null>('get_status'),
  chooseSource: () => call<Selection | null>('choose_source'),
  start: (request: StartRequest) => call<void>('start_transfer', { request }),
  cancel: () => call<void>('cancel_transfer'),
  cancelFileOperation: () => call<void>('cancel_file_operation'),
  devices: () => call<GuiDeviceDto[]>('list_devices'),
  renameDevice: (deviceId: string, name: string) =>
    call<void>('rename_device', { deviceId, name }),
  removeDevice: (deviceId: string) => call<void>('remove_device', { deviceId }),
  inbox: () => call<ReceivedItem[]>('list_inbox'),
  chooseDestination: () => call<string | null>('choose_destination'),
  clearDestination: () => call<void>('clear_destination'),
  exportReceived: (id: string) => call<boolean>('export_received', { id }),
  removeReceived: (id: string) => call<void>('remove_received', { id }),
  probeServer: (server: string) => call<string>('probe_server', { server }),
  trustServer: (server: string, fingerprint: string) =>
    call<void>('trust_server', { server, fingerprint }),
  saveSettings: (settings: ApiSettings) => call<void>('save_settings', { settings }),
  logs: () => call<string[]>('get_logs'),
  syncWindowTheme: (theme: string) => call<void>('sync_window_theme', { theme }),
  confirmClose: () => call<void>('confirm_close'),
  isAndroidPlatform: () => call<boolean>('is_android_platform'),
  onStatus: (handler: (event: TransferEvent) => void): Promise<UnlistenFn> =>
    listen<TransferEvent>('transfer-status', (e) => handler(e.payload)),
  onCloseRequested: (handler: () => void): Promise<UnlistenFn> =>
    listen('close-requested', () => handler()),
};

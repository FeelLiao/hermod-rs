/** 类型化 invoke 封装；feature 层不得直接使用 Tauri 原始字符串。 */
import { invoke } from "@tauri-apps/api/core";

import type {
  Bootstrap,
  DeviceInfo,
  InboxEntry,
  SendFileInfo,
  Settings,
  SignalProbe,
  TransferState,
} from "./types";

export const commands = {
  bootstrap: (): Promise<Bootstrap> => invoke("bootstrap"),

  getSettings: (): Promise<Settings> => invoke("get_settings"),
  saveSettings: (settings: Settings): Promise<void> =>
    invoke("save_settings", { settings }),
  resetSettings: (): Promise<Settings> => invoke("reset_settings"),

  checkSignaling: (): Promise<SignalProbe> => invoke("check_signaling"),
  fetchServerFingerprint: (server: string): Promise<string> =>
    invoke("fetch_server_fingerprint", { server }),
  saveTrust: (server: string, fingerprint: string | null): Promise<void> =>
    invoke("save_trust", { server, fingerprint }),

  listDevices: (): Promise<DeviceInfo[]> => invoke("list_devices"),
  renameDevice: (id: string, name: string): Promise<void> =>
    invoke("rename_device", { id, name }),
  removeDevice: (id: string): Promise<boolean> => invoke("remove_device", { id }),

  takeShare: (): Promise<string[]> => invoke("take_share"),
  pickSendFiles: (): Promise<string[]> => invoke("pick_send_files"),
  pickSendFolder: (): Promise<string | null> => invoke("pick_send_folder"),
  cleanupSelection: (paths: string[]): Promise<void> => invoke("cleanup_selection", { paths }),
  networkInfo: (): Promise<{kind:string; addresses:string[]}> => invoke("android_network_info"),
  androidLocalNetwork: (): Promise<boolean> => invoke("android_local_network"),
  validateSendFile: (path: string, retry = false): Promise<SendFileInfo> =>
    invoke("validate_send_file", { path, retry }),

  startSend: (paths: string[], pair: boolean, zstdLevel: number, deviceId?: string): Promise<void> =>
    invoke("start_send", { paths, pair, zstdLevel, ...(deviceId && { deviceId }) }),
  startReceiveCode: (code: string, pair: boolean): Promise<void> =>
    invoke("start_receive_code", { code, pair }),
  startReceiveDevice: (id: string): Promise<void> =>
    invoke("start_receive_device", { id }),
  cancelTransfer: (): Promise<boolean> => invoke("cancel_transfer"),
  getTransferStatus: (): Promise<TransferState> => invoke("get_transfer_status"),

  listInbox: (): Promise<InboxEntry[]> => invoke("list_inbox"),
  pickExportDirectory: (): Promise<string | null> => invoke("pick_export_directory"),
  exportInboxItem: (id: string, raw: boolean): Promise<string | null> =>
    invoke("export_inbox_item", { id, raw }),
  deleteInboxItem: (id: string): Promise<boolean> =>
    invoke("delete_inbox_item", { id }),

  getLogs: (): Promise<string[]> => invoke("get_logs"),
  clearLogs: (): Promise<void> => invoke("clear_logs"),

  refreshSystemColors: (): Promise<void> => invoke("refresh_system_colors"),
  androidColors: (): Promise<{mode: 'light' | 'dark'; light: Record<string, string>; dark: Record<string, string>}> => invoke('android_colors'),

  localAddresses: (): Promise<{ ipv4: string | null; ipv6: string | null }> => invoke("local_addresses"),
};

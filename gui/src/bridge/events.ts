/** 类型化 listen 封装；负载类型与 Rust 事件结构一致。 */
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type {
  SystemColors,
  TransferState,
} from "./types";

export const events = {
  transferState: (handler: (payload: TransferState) => void): Promise<UnlistenFn> =>
    listen<TransferState>("transfer-state", (event) => handler(event.payload)),

  systemColorsChanged: (handler: (payload: SystemColors) => void): Promise<UnlistenFn> =>
    listen<SystemColors>("system-colors-changed", (event) =>
      handler(event.payload),
    ),

  inboxChanged: (handler: () => void): Promise<UnlistenFn> =>
    listen("inbox-changed", () => handler()),

  devicesChanged: (handler: () => void): Promise<UnlistenFn> =>
    listen("devices-changed", () => handler()),

  logsChanged: (handler: () => void): Promise<UnlistenFn> =>
    listen("logs-changed", () => handler()),

  /** Windows 单文件拖拽；路径进入与文件选择相同的校验流程。 */
  sendFileDropped: (handler: (payload: { path: string }) => void): Promise<UnlistenFn> =>
    listen<{ path: string }>("send-file-dropped", (event) =>
      handler(event.payload),
    ),
};

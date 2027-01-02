/** 类型化 listen 封装；负载类型与 Rust 事件结构一致。 */
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type {
  SystemColors,
  TransferState,
} from "./types";

export const events = {
  shareReady: (handler: () => void): Promise<UnlistenFn> => listen("share-ready", handler),

  backgroundUnavailable: (handler: () => void): Promise<UnlistenFn> =>
    listen("background-unavailable", handler),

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

  /** 拖入的一组文件或目录与系统选择器共用校验流程。 */
  sendFileDropped: (handler: (payload: { paths: string[] }) => void): Promise<UnlistenFn> =>
    listen<{ paths: string[] }>("send-file-dropped", (event) =>
      handler(event.payload),
    ),
};

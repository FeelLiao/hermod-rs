import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createSSRApp, h, ref } from "vue";
import { renderToString } from "vue/server-renderer";
import { invoke } from "@tauri-apps/api/core";
import { commands } from "@/bridge/commands";
import { i18n } from "@/i18n";
import {settingsStore} from "@/stores/settings";
import type {Settings} from "@/bridge/types";
import { appStore } from "@/stores/app";
import { applyTransferState, resetTransfer, transferStore } from "@/stores/transfer";
import { inboxStore } from "@/stores/inbox";
import { deviceOptions, devicesStore } from "@/stores/devices";
import { clearToasts, toastState } from "@/ui/shared/toast";
import { addItems, importShare, archive, clearSelection, compressionLevels, removeItem, selection, startSend } from "@/features/transfer/selection";
import SendPanel from "@/features/transfer/SendPanel.vue";
import TransferStatusCard from "@/features/transfer/TransferStatusCard.vue";
import ExportActions from "@/features/receive/ExportActions.vue";
import ReceiveView from "@/features/receive/ReceiveView.vue";
import { submitReceiveCode } from "@/features/receive/transferCode";
import { diagnosticReport } from "@/features/transfer/failure";

vi.mock("@tauri-apps/api/core", async importOriginal => ({
  ...await importOriginal<typeof import("@tauri-apps/api/core")>(),
  invoke: vi.fn(),
}));

const ipc = vi.mocked(invoke);
const android = __HERMOD_PLATFORM__ === "android";
const folder = "photos";
function sendEvent(phase: "preparing" | "waiting" | "failed" | "completed" | "cancelled") {
  applyTransferState({
    direction: "send", phase, code: phase === "waiting" ? "42-first-test-code" : null, file: folder,
    bytes: 0, total: null, speed: null, error: phase === "failed" ? "timeout" : null, receipt: null,
  });
}

beforeEach(() => {
  i18n.global.locale.value = "en";
  ipc.mockImplementation(async (command, args) => {
    if (command === "pick_send_files") return ["a.txt", "b.txt"];
    if (command === "pick_send_folder") return folder;
    if (command === "android_local_network") return true;
    if (command === "validate_send_file") {
      const { path } = args as { path: string };
      if (path === "missing") throw new Error("Unavailable");
      return { name: path, directory: path === folder, size: path === folder ? null : 1024 };
    }
    if (["cleanup_selection", "start_send", "export_inbox_item"].includes(command)) return null;
    throw new Error(`Unexpected command ${command}`);
  });
});

afterEach(() => {
  resetTransfer();
  inboxStore.items = [];
  devicesStore.devices = [];
  clearSelection();
  appStore.requiresPicker = android;
  clearToasts();
  ipc.mockReset();
});

describe("system shares", () => {
  it("stages a native share once without inheriting a recipient or auto-sending", async () => {
    appStore.requiresPicker = true;
    selection.recipient = "private";
    selection.pair = true;
    ipc.mockResolvedValueOnce(["one.txt", "two.txt", "one.txt"]);
    expect(await importShare()).toBe(true);
    expect(selection.items.map(item => item.path)).toEqual(["one.txt", "two.txt"]);
    expect(selection.recipient).toBe("");
    expect(selection.pair).toBe(false);
    ipc.mockResolvedValueOnce([]);
    expect(await importShare()).toBe(false);
    expect(ipc.mock.calls.filter(([cmd]) => cmd === "start_send")).toHaveLength(0);
  });

  it("does not consume pending shares while busy or accept an invalid partial batch", async () => {
    appStore.requiresPicker = true;
    sendEvent("waiting");
    expect(await importShare()).toBe(false);
    expect(ipc).not.toHaveBeenCalled();
    resetTransfer();
    ipc.mockResolvedValueOnce(["one.txt", "missing"]);
    await importShare();
    expect(selection.items).toHaveLength(0);
    expect(ipc).toHaveBeenCalledWith("cleanup_selection", { paths: ["one.txt", "missing"] });
  });
});

describe("paired device routes", () => {
  const device = { id: "abcdef0123456789abcdef0123456789", name: "Study laptop", createdAt: 1, updatedAt: 1, state: "active" };
  const status = () => renderToString(createSSRApp(TransferStatusCard).use(i18n));

  it("sends only to the chosen active device and never downgrades a retry to a code", async () => {
    devicesStore.devices = [device, { ...device, state: "legacy", id: "legacy" }, { ...device, state: "pending", id: "pending" }];
    expect(deviceOptions.value.map(item => item.value)).toEqual(["", device.id]);
    await addItems("files");
    selection.recipient = device.id;
    await startSend(true);
    expect(ipc).toHaveBeenCalledWith("start_send", { paths: ["a.txt", "b.txt"], pair: false, zstdLevel: 1, deviceId: device.id });
    sendEvent("waiting");
    sendEvent("failed");
    expect(selection.recipient).toBe(device.id);
    devicesStore.devices = [];
    const html = await renderToString(createSSRApp(SendPanel).use(i18n));
    expect(html).toContain("no longer paired");
    await startSend(false);
    expect(ipc.mock.calls.filter(([cmd]) => cmd === "start_send")).toHaveLength(1);
    clearSelection();
    expect(selection.recipient).toBe("");
  });

  it("shows a named waiting task, its elapsed time and reconnection without leaking a code", async () => {
    devicesStore.devices = [device];
    const waiting = { direction: "receive", phase: "waiting", peerDeviceId: device.id, waitingSinceMs: Date.now() - 63000,
      stage: "waiting", code: "unexpected-code", file: null, speed: null, error: null, receipt: null, bytes: 0, total: null } as const;
    applyTransferState(waiting);
    const html = await status();
    expect(html).toContain("Waiting for sender");
    expect(html).toContain("Stop waiting and go to Send");
    expect(html).toContain("Study laptop");
    expect(html).toContain("01:03");
    expect(html).not.toContain("unexpected-code");
    applyTransferState({ ...waiting, stage: "reconnecting", attempt: 3 });
    expect(await status()).toContain("Reconnect attempt 3");
    sendEvent("preparing");
    expect(transferStore.peerDeviceId).toBeNull();
    expect(transferStore.waitingSinceMs).toBeNull();
    expect(transferStore.attempt).toBe(0);
  });

  it("copies only approved status fields and drops unexpected values", () => {
    Object.assign(transferStore, { stage: "direct", attempt: 2, ipFamily: "IPv6", errorCode: "DIRECT_TIMEOUT",
      code: "private-code", peerDeviceId: device.id, fileName: "/private/file", error: "private message" });
    expect(JSON.parse(diagnosticReport("0.6.0", transferStore))).toEqual({
      version: "0.6.0", stage: "direct", retries: 2, family: "IPv6", code: "DIRECT_TIMEOUT",
    });
    Object.assign(transferStore, { stage: "secret", ipFamily: "::1", attempt: "private", errorCode: "constructor" });
    expect(JSON.parse(diagnosticReport("private", transferStore))).toEqual({ code: "UNKNOWN" });
  });

  it("keeps code transfers available when the platform cannot provide an ID", async () => {
    const previous = { bootstrapped: appStore.bootstrapped, deviceId: appStore.deviceId };
    try {
      Object.assign(appStore, { bootstrapped: true, deviceId: null });
      devicesStore.devices = [device];
      await addItems("files");
      const html = await renderToString(createSSRApp(SendPanel).use(i18n));
      expect(html).toContain("Read ID again");
      expect(html).not.toContain("Pair with this device");
      expect(deviceOptions.value.map(item => item.value)).toEqual([""]);
      await startSend(false);
      expect(ipc).toHaveBeenCalledWith("start_send", { paths: ["a.txt", "b.txt"], pair: false, zstdLevel: 1 });
    } finally {
      Object.assign(appStore, previous);
    }
  });

  it("distinguishes a paused wait from changed pairing and never retries in the background", async () => {
    const failed = { direction: "receive", phase: "failed", stage: "waiting", errorCode: "WAIT_INTERRUPTED",
      error: null, code: null, file: null, speed: null, receipt: null, bytes: 0, total: null } as const;
    applyTransferState(failed);
    expect(await status()).toContain("Waiting paused");
    applyTransferState({ ...failed, errorCode: "WAIT_BACKGROUND_LIMIT" });
    expect(await status()).toContain("background time limit");
    applyTransferState({ ...failed, errorCode: "PAIRING_CHANGED" });
    expect(await status()).toContain("Manage paired devices");
    expect(await status()).toContain("both ends");
    expect(ipc).not.toHaveBeenCalled();
  });

  it("explains structured errors without showing a raw transport exception or unrecognized code", async () => {
    const failed = { direction: "receive", phase: "failed", stage: "direct", errorCode: "DIRECT_TIMEOUT",
      error: "failed at 198.51.100.4", code: null, file: null, speed: null, receipt: null, bytes: 0, total: null } as const;
    applyTransferState(failed);
    expect(await status()).toContain("direct connection timed out");
    expect(await status()).not.toContain("198.51.100.4");
    applyTransferState({ ...failed, errorCode: "/private/file" });
    const html = await status();
    expect(html).not.toContain("/private/file");
    expect(html).toContain("UNKNOWN");
  });

  it("uses HTTPS trust without a stored fingerprint and can still send an explicit pin", async () => {
    const server = "wss://test.example";
    ipc.mockResolvedValueOnce(undefined);
    await commands.saveTrust(server, null);
    expect(ipc).toHaveBeenLastCalledWith("save_trust", { server, fingerprint: null });
    ipc.mockResolvedValueOnce(undefined);
    await commands.saveTrust(server, "a".repeat(64));
    expect(ipc).toHaveBeenLastCalledWith("save_trust", { server, fingerprint: "a".repeat(64) });
  });
});

describe("send selection", () => {
  it.skipIf(android)("offers only brokered selections in the Windows Store build", async () => {
    appStore.requiresPicker = true;
    const html = await renderToString(createSSRApp(SendPanel).use(i18n));
    expect(html).toContain("Choose files or folders");
    expect(html).not.toContain("Drop files");
    expect(await addItems(["ungranted"])).toBe(false);
    expect(ipc).not.toHaveBeenCalled();
    expect(toastState.items.at(-1)?.tone).toBe("warning");
    expect(await addItems("files")).toBe(true);
    clearSelection();
    expect(ipc).toHaveBeenCalledWith("cleanup_selection", { paths: ["a.txt", "b.txt"] });
  });

  it("appends both pickers and a dropped batch in order, ignoring duplicates", async () => {
    await addItems("files");
    await addItems("folder");
    await addItems(["b.txt", "c.txt", "c.txt"]);
    expect(selection.items.map(i => i.path)).toEqual(["a.txt", "b.txt", folder, "c.txt"]);
    expect(archive.value).toBe(true);
    expect(toastState.items.at(-1)?.tone).toBe("info");
    removeItem(1);
    selection.zstdLevel = -5;
    await startSend(true);
    expect(ipc).toHaveBeenCalledWith("start_send", { paths: ["a.txt", folder, "c.txt"], pair: true, zstdLevel: -5 });
    expect(ipc).toHaveBeenCalledWith("pick_send_folder");
    if (android) {
      expect(ipc).toHaveBeenCalledWith("android_local_network");
      expect(ipc).toHaveBeenCalledWith("cleanup_selection", { paths: ["b.txt"] });
      expect(ipc.mock.calls.filter(([cmd]) => cmd === "cleanup_selection")).toHaveLength(1);
    }
    sendEvent("completed");
    expect(selection.items).toHaveLength(0);
    expect(selection.zstdLevel).toBe(1);
  });

  it("treats one folder as an archive, and one user-provided .tar.zst as an ordinary file", async () => {
    await addItems("folder");
    expect(archive.value).toBe(true);
    await addItems(["personal.tar.zst"]);
    selection.zstdLevel = 9;
    removeItem(0);
    expect(archive.value).toBe(false);
    const html = await renderToString(createSSRApp(SendPanel).use(i18n));
    expect(html).toContain("personal.tar.zst");
    expect(html).not.toContain("Zstd");
    await startSend(false);
    expect(ipc).toHaveBeenCalledWith("start_send", { paths: ["personal.tar.zst"], pair: false, zstdLevel: 1 });
  });

  it("retains prior choices on cancellation and rejects partial batches", async () => {
    await addItems(["keep"]);
    ipc.mockResolvedValueOnce(null);
    expect(await addItems("folder")).toBe(false);
    ipc.mockResolvedValueOnce([]);
    expect(await addItems("files")).toBe(false);
    expect(await addItems(["keep", "good", "missing"])).toBe(false);
    expect(selection.items.map(i => i.path)).toEqual(["keep"]);
    if (android) expect(ipc).toHaveBeenCalledWith("cleanup_selection", { paths: ["good", "missing"] });
    clearSelection();
    if (android) expect(ipc).toHaveBeenCalledWith("cleanup_selection", { paths: ["keep"] });
    expect(selection.items).toEqual([]);
  });

  it("prevents duplicate submissions and blocks changes while native work is in flight", async () => {
    const selectionWork = addItems("files");
    expect(await addItems("folder")).toBe(false);
    await selectionWork;
    const send = startSend(true);
    await startSend(false);
    removeItem(0);
    await send;
    expect(ipc.mock.calls.filter(([cmd]) => cmd === "start_send")).toHaveLength(1);
    expect(ipc).toHaveBeenCalledWith("start_send", { paths: ["a.txt", "b.txt"], pair: true, zstdLevel: 1 });
    transferStore.phase = "waiting";
    expect(await addItems(["late"])).toBe(false);
  });

  it("retains the whole draft when the native sender rejects a submission", async () => {
    await addItems("folder");
    selection.zstdLevel = 6;
    const start = vi.spyOn(commands, "startSend").mockRejectedValueOnce(new Error("Busy"));
    try {
      await startSend(false);
      expect(selection.items.map(i => i.path)).toEqual([folder]);
      expect(selection.zstdLevel).toBe(6);
      expect(selection.submitting).toBe(false);
      expect(ipc.mock.calls.some(([cmd]) => cmd === "cleanup_selection")).toBe(false);
      expect(toastState.items.at(-1)?.tone).toBe("error");
    } finally {
      start.mockRestore();
    }
  });

  it.each(["completed", "cancelled"] as const)("retries a failed send and clears the draft on %s", async phase => {
    appStore.requiresPicker = true;
    await addItems("folder");
    selection.zstdLevel = -5;
    await startSend(true);
    sendEvent("waiting");
    sendEvent("failed");
    expect(transferStore.code).toBeNull();
    expect(selection.items.map(i => i.path)).toEqual([folder]);
    expect(selection.pair).toBe(true);
    expect(selection.zstdLevel).toBe(-5);
    const html = await renderToString(createSSRApp(SendPanel).use(i18n));
    expect(html).toContain("Retry with a new code");
    await startSend(selection.pair);
    expect(ipc.mock.calls.filter(([cmd]) => cmd === "validate_send_file")).toEqual([
      ["validate_send_file", { path: folder, retry: false }],
      ["validate_send_file", { path: folder, retry: true }],
    ]);
    expect(ipc.mock.calls.filter(([cmd]) => cmd === "start_send")).toHaveLength(2);
    expect(ipc).toHaveBeenLastCalledWith("start_send", { paths: [folder], pair: true, zstdLevel: -5 });
    sendEvent("preparing");
    sendEvent(phase);
    expect(selection.items).toEqual([]);
    expect(selection.pair).toBe(false);
    expect(selection.retry).toBe(false);
    expect(selection.zstdLevel).toBe(1);
    // Native code owns final cleanup. A second IPC could revoke a fresh selection.
    expect(ipc.mock.calls.some(([cmd]) => cmd === "cleanup_selection")).toBe(false);
  });

  it("stops a retry when a file has changed and releases retained grants on clear", async () => {
    appStore.requiresPicker = true;
    await addItems("files");
    await startSend(false);
    sendEvent("failed");
    ipc.mockResolvedValueOnce({ name: "a.txt", directory: true, size: null });
    await startSend(false);
    expect(ipc.mock.calls.filter(([cmd]) => cmd === "start_send")).toHaveLength(1);
    expect(selection.items).toHaveLength(2);
    expect(toastState.items.at(-1)?.tone).toBe("error");
    expect(toastState.items.at(-1)?.message).toContain("a.txt");
    ipc.mockRejectedValueOnce(new Error("WINDOWS_PICKER_REQUIRED"));
    await startSend(false);
    expect(ipc.mock.calls.filter(([cmd]) => cmd === "start_send")).toHaveLength(1);
    expect(selection.items).toHaveLength(2);
    clearSelection();
    expect(ipc).toHaveBeenLastCalledWith("cleanup_selection", { paths: ["a.txt", "b.txt"] });
    expect(selection.retry).toBe(false);
  });

  it("clears a one-time code when the native task accepts it and keeps rejected input editable", async () => {
    const input = ref("42-first-test-code");
    ipc.mockRejectedValueOnce(new Error("busy"));
    await expect(submitReceiveCode(input, false)).rejects.toThrow("busy");
    expect(input.value).toBe("42-first-test-code");
    ipc.mockResolvedValueOnce(null);
    await submitReceiveCode(input, true);
    expect(input.value).toBe("");
  });

  it("shows localized compression choices only for multi-item or folder selections", async () => {
    await addItems("files");
    await addItems("folder");
    const html = await renderToString(createSSRApp(SendPanel).use(i18n));
    expect(html).toContain("2 files · 1 folder");
    expect(html).toContain("Fast (default 1)");
    for (const locale of ["en", "zh-CN"] as const) {
      i18n.global.locale.value = locale;
      for (const level of compressionLevels) {
        expect(level).not.toBe(0);
        expect(level).toBeGreaterThanOrEqual(-5);
        expect(level).toBeLessThanOrEqual(9);
        expect(i18n.global.te(`transfer.levels.${level}`)).toBe(true);
      }
    }
  });
});

describe("streamed archives", () => {
 it("keeps transfer routes private when hidden and expires speed samples", async () => {
   const old = settingsStore.settings;
   try {
     settingsStore.settings = { hideNetwork: false } as Settings;
     for (let i = 0; i <= 260; i++)
       applyTransferState({
         direction: "send",
         phase: "transferring",
         ipFamily: "IPv4",
         bytes: 300,
         file: "source.tar.zst",
         code: null,
         error: null,
         receipt: null,
         total: null,
         speed: 12345678,
         metrics: {
           localIp: "192.168.2.7",
           peerIp: "192.168.2.9",
           routeHint: null,
           elapsedMs: i * 250,
           average: 20,
           peak: 23,
           rttMs: 2,
           loss: 0,
           streams: 1,
           congestion: "bbr",
           pack: {
             level: 1,
             workers: 2,
             files: 32,
             folders: 4,
             bytes: 1200,
             speed: 56000000,
             filesPerSec: 8,
             current: "demo.ts",
           },
         },
       });
     const view = () => renderToString(createSSRApp(TransferStatusCard).use(i18n));
     const shown = await view();
     expect(shown).toContain("12.3 MB/s");
     expect(shown).toContain("56.0 MB/s");
     expect(shown.indexOf("192.168.2.7")).toBeGreaterThan(0);
     expect(shown.indexOf("192.168.2.7")).toBeLessThan(shown.indexOf("192.168.2.9"));
     expect(transferStore.samples).toHaveLength(241);
     settingsStore.settings.hideNetwork = true;
     expect(await view()).not.toContain("192.168.");
     resetTransfer();
     expect(transferStore.samples).toHaveLength(0);
   } finally {
     settingsStore.settings = old;
   }
 });

  it.each(["IPv4", "IPv6"] as const)("shows the negotiated %s path and clears it for the next transfer", async ipFamily => {
    for (const direction of ["send", "receive"] as const) {
      for (const phase of ["transferring", "completed"] as const) {
        applyTransferState({ direction, phase, ipFamily, bytes: 128, file: "photos.tar.zst",
          total: null, error: null, code: null, speed: 64, receipt: null });
        const html = await renderToString(createSSRApp(TransferStatusCard).use(i18n));
        expect(html).toContain(ipFamily);
      }
      resetTransfer();
      expect(transferStore.ipFamily).toBeNull();
    }
  });

  it("does not offer to unpack a sent archive", async () => {
    transferStore.phase = "completed";
    transferStore.direction = "send";
    transferStore.receipt = { archive: true, inboxId: null, fileName: "sent.tar.zst", size: 4096, sha256: "abc" };
    const html = await renderToString(createSSRApp(TransferStatusCard).use(i18n));
    expect(html).toContain("sent.tar.zst");
    expect(html).not.toContain(i18n.global.t("inbox.archiveHint"));
  });

  it("renders the completed archive and inbox entry without starting extraction", async () => {
    const file = { archive: true, fileName: "project.tar.zst", size: 4096, sha256: "abc" };
    transferStore.phase = "completed";
    transferStore.direction = "receive";
    transferStore.receipt = { ...file, inboxId: "42" };
    inboxStore.items = [{ ...file, id: "42", storedName: file.fileName, receivedAt: 123 }];
    const app = createSSRApp(ReceiveView).use(i18n);
    if (android) {
      // Mobile headers read the current route solely to show the Settings back button.
      const { routeLocationKey, START_LOCATION } = await import("vue-router");
      app.provide(routeLocationKey, { ...START_LOCATION, path: "/receive" });
    }
    const html = await renderToString(app);
    expect(html.match(/Extract to folder · project\.tar\.zst/g)).toHaveLength(2);
    expect(html.match(/Save archive · project\.tar\.zst/g)).toHaveLength(2);
    expect(ipc).not.toHaveBeenCalled();
  });

  it.each(["send", "receive"] as const)("shows actual throughput without inventing a total for %s", async direction => {
    Object.assign(transferStore, { phase: "transferring", direction, total: null, bytes: 2048, speed: 1024 });
    const html = await renderToString(createSSRApp(TransferStatusCard).use(i18n));
    expect(html).toContain("2 KiB");
    expect(html).toContain("1 KiB/s");
    expect(html).not.toContain("aria-valuenow");
    expect(html).not.toContain("/ 0 B");
  });

  it("keeps extraction opt-in and available only for marked archives", async () => {
    for (const marked of [false, true]) {
      const html = await renderToString(createSSRApp({
        render: () => h(ExportActions, { id: "42", archive: marked, fileName: "notes.tar.zst", exporting: null }),
      }).use(i18n));
      expect(html.includes("Extract to folder")).toBe(marked);
      expect(html.includes("Save archive")).toBe(marked);
    }
    expect(ipc).not.toHaveBeenCalled();
    await commands.exportInboxItem("42", false);
    await commands.exportInboxItem("42", true);
    expect(ipc).toHaveBeenCalledWith("export_inbox_item", { id: "42", raw: false });
    expect(ipc).toHaveBeenCalledWith("export_inbox_item", { id: "42", raw: true });
  });
});

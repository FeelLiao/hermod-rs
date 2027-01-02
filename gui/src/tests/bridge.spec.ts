// 附加测试：格式化、i18n 完整性、store 行为（阶段 5 加固）。
import { describe, expect, it } from "vitest";

import en from "@/i18n/locales/en";
import zhCN from "@/i18n/locales/zh-CN";
import { duration, formatBytes, throughput } from "@/ui/shared/format";
import { navItems } from "@/ui/shared/nav";
import type { TransferState } from "@/bridge/types";
import { applyTransferState, resetTransfer, showTransferStatus, transferStore } from "@/stores/transfer";
import { isTransferCode } from "@/features/receive/transferCode";

describe("formatBytes", () => {
  it("distinguishes sub-second transfers and decimal network rates", () => {
    expect(duration(499)).toBe("499 ms");
    expect(duration(3723000)).toBe("01:02:03");
    expect(throughput(125000000)).toBe("125.0 MB/s");
    expect(throughput(125000000, true)).toBe("1000.0 Mbps");
    expect(throughput(4096)).toBe("4.1 kB/s");
  });
  it("uses binary units and rounds to one decimal", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1024)).toBe("1 KiB");
    expect(formatBytes(1536)).toBe("1.5 KiB");
    expect(formatBytes(5 * 1024 * 1024)).toBe("5 MiB");
    expect(formatBytes(1024 ** 4)).toBe("1 TiB");
  });

  it("ignores invalid input", () => {
    expect(formatBytes(Number.NaN)).toBe("0 B");
    expect(formatBytes(-5)).toBe("0 B");
  });
});

describe("i18n completeness", () => {
  it("keeps all failure codes, connection stages and server checks localized", () => {
    expect(Object.keys(en.failures)).toEqual(Object.keys(zhCN.failures));
    expect(Object.keys(en.transfer.stages)).toEqual(Object.keys(zhCN.transfer.stages));
    expect(Object.keys(en.settings.probe)).toEqual(Object.keys(zhCN.settings.probe));
  });

  it("covers every nav item in both locales", () => {
    for (const item of navItems) {
      expect(zhCN.nav[item.name as keyof typeof zhCN.nav]).toBeTruthy();
      expect(en.nav[item.name as keyof typeof en.nav]).toBeTruthy();
    }
  });

  it("exposes transfer status keys for all phases", () => {
    const phases = ["idle", "preparing", "waiting", "transferring", "completed", "failed", "cancelled"];
    for (const phase of phases) {
      expect(zhCN.transfer.status[phase as keyof typeof zhCN.transfer.status]).toBeTruthy();
      expect(en.transfer.status[phase as keyof typeof en.transfer.status]).toBeTruthy();
    }
  });
});

describe("transferStore mirror", () => {
  it("reflects rust-driven state and resets cleanly", () => {
    resetTransfer();
    const state: TransferState = {
      direction: "send",
      phase: "waiting",
      code: "58685-fact-lash-knee",
      file: "a.bin",
      bytes: 0,
      total: 100,
      speed: null,
      error: null,
      receipt: null,
    };
    applyTransferState(state);
    expect(transferStore.code).toBe("58685-fact-lash-knee");
    expect(showTransferStatus("receive")).toBe(true);
    applyTransferState({ ...state, phase: "completed", code: null });
    expect(showTransferStatus("receive")).toBe(false);
    expect(showTransferStatus("send")).toBe(true);
    applyTransferState({ ...state, phase: "completed", direction: "receive", code: null });
    expect(showTransferStatus("receive")).toBe(true);
    expect(showTransferStatus("send")).toBe(false);
    resetTransfer();
    expect(transferStore.direction).toBeNull();
    expect(transferStore.phase).toBe("idle");
    expect(transferStore.code).toBeNull();
  });
});

describe("transfer code input", () => {
  it.each([" 58685-fact-lash-knee ", "0-one-two-three", "65535-one-two-three-four"])("accepts %s", code => {
    expect(isTransferCode(code)).toBe(true);
  });
  it.each(["", "1-two", "1--two-three", "65536-one-two-three", "abc-one-two-three", "1-one two-three-four"])("rejects %s", code => {
    expect(isTransferCode(code)).toBe(false);
  });
});

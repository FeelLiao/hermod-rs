// 附加测试：格式化、i18n 完整性、store 行为（阶段 5 加固）。
import { describe, expect, it } from "vitest";

import en from "@/i18n/locales/en";
import zhCN from "@/i18n/locales/zh-CN";
import { formatBytes } from "@/ui/shared/format";
import { navItems } from "@/ui/shared/nav";
import type { TransferState } from "@/bridge/types";
import { resetTransfer, transferStore } from "@/stores/transfer";

describe("formatBytes", () => {
  it("uses binary units and rounds to one decimal", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(1024)).toBe("1 KB");
    expect(formatBytes(1536)).toBe("1.5 KB");
    expect(formatBytes(5 * 1024 * 1024)).toBe("5 MB");
    expect(formatBytes(1024 ** 4)).toBe("1 TB");
  });

  it("ignores invalid input", () => {
    expect(formatBytes(Number.NaN)).toBe("0 B");
    expect(formatBytes(-5)).toBe("0 B");
  });
});

describe("i18n completeness", () => {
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
      phase: "waiting",
      code: "58685-fact-lash-knee",
      file: "a.bin",
      bytes: 0,
      total: 100,
      speed: null,
      error: null,
      receipt: null,
    };
    // 模拟 init.ts 中的镜像逻辑（与事件订阅同构）。
    transferStore.phase = state.phase;
    transferStore.code = state.code;
    transferStore.fileName = state.file;
    transferStore.total = state.total;
    expect(transferStore.code).toBe("58685-fact-lash-knee");
    resetTransfer();
    expect(transferStore.phase).toBe("idle");
    expect(transferStore.code).toBeNull();
  });
});

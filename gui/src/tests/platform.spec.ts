import { h } from "vue";
import { renderToString } from "vue/server-renderer";
import { afterEach, describe, expect, it } from "vitest";
import { activeTransferRoute } from "@/platform/transferNavigation";
import { resetTransfer, transferStore } from "@/stores/transfer";
import AndroidProgress from "@/ui/android/AppProgress.vue";
import WindowsProgress from "@/ui/windows/AppProgress.vue";

describe("transfer navigation", () => {
  afterEach(resetTransfer);

  it("points to the originating page only while a transfer is active", () => {
    transferStore.phase = "preparing";
    transferStore.direction = null;
    expect(activeTransferRoute.value).toBeNull();
    transferStore.direction = "receive";
    expect(activeTransferRoute.value).toBe("/receive");
    transferStore.phase = "transferring";
    expect(activeTransferRoute.value).toBe("/receive");
    transferStore.phase = "completed";
    expect(activeTransferRoute.value).toBeNull();
    transferStore.direction = "send";
    transferStore.phase = "waiting";
    expect(activeTransferRoute.value).toBe("/transfer");
    transferStore.phase = "failed";
    expect(activeTransferRoute.value).toBeNull();
  });
});

describe("transfer progress accessibility", () => {
  it("renders Android progress at its actual width before any animations run", async () => {
    for (const value of [0, 63, 100]) {
      const html = await renderToString(h(AndroidProgress, { value }));
      expect(html).toContain(`width:${value}%`);
    }
    const waiting = await renderToString(h(AndroidProgress, { value: null }));
    expect(waiting).toContain("md-progress-wait");
    expect(waiting).not.toContain("md-progress-fill");
  });

  for (const [platform, component] of Object.entries({ Android: AndroidProgress, Windows: WindowsProgress })) {
    it(`labels both known and unknown progress on ${platform}`, async () => {
      for (const value of [null, 36]) {
        const html = await renderToString(h(component, { "aria-label": "Transfer progress", value }));
        const element = html.match(/<[^>]+role="progressbar"[^>]*>/)?.[0] ?? "";
        expect(element).toContain('aria-label="Transfer progress"');
        if (value == null) expect(element).not.toContain("aria-valuenow");
        else expect(element).toContain('aria-valuenow="36"');
      }
    });
  }
});

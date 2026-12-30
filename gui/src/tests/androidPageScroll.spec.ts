import { effectScope, nextTick, ref, watch } from "vue";
import { afterEach, describe, expect, it } from "vitest";
import { usePageScroll } from "@/ui/android/usePageScroll";

describe("Android tab scrolling", () => {
  const path = ref("/transfer");
  const active = ref<string | null>(null);
  const scroller = ref({ scrollTop: 145 });
  let scope: ReturnType<typeof effectScope>;

  function mount() {
    path.value = "/transfer";
    active.value = null;
    scroller.value.scrollTop = 145;
    scope = effectScope();
    return scope.run(() => {
      const reselect = usePageScroll(scroller, () => path.value, active);
      // Simulate the browser clamping scrollTop when replacing a tall page with a short one.
      watch(path, () => { scroller.value.scrollTop = 0; });
      return reselect;
    })!;
  }

  afterEach(() => scope.stop());

  it("preserves each tab's position across layout changes and rapid navigation", async () => {
    mount();
    path.value = "/receive";
    await nextTick();
    expect(scroller.value.scrollTop).toBe(0);
    scroller.value.scrollTop = 82;
    path.value = "/settings";
    path.value = "/transfer";
    await nextTick();
    expect(scroller.value.scrollTop).toBe(145);
    path.value = "/receive";
    await nextTick();
    expect(scroller.value.scrollTop).toBe(82);
  });

  it("only resets on reselecting the current tab", () => {
    const reselect = mount();
    reselect("/receive");
    expect(scroller.value.scrollTop).toBe(145);
    reselect("/transfer");
    expect(scroller.value.scrollTop).toBe(0);
  });

  it("reveals the active transfer on start and return without moving other tabs", async () => {
    mount();
    active.value = "/transfer";
    await nextTick();
    expect(scroller.value.scrollTop).toBe(0);
    scroller.value.scrollTop = 75;
    path.value = "/receive";
    await nextTick();
    scroller.value.scrollTop = 90;
    active.value = null;
    await nextTick();
    active.value = "/transfer";
    await nextTick();
    expect(scroller.value.scrollTop).toBe(90);
    path.value = "/transfer";
    await nextTick();
    expect(scroller.value.scrollTop).toBe(0);
  });
});

import { watch, type Ref } from "vue";

export function usePageScroll(
  scroller: Ref<Pick<HTMLElement, "scrollTop"> | undefined>,
  currentPath: () => string,
  activeTransfer: Readonly<Ref<string | null>>,
) {
  const positions = new Map<string, number>();
  // Read the outgoing position before a shorter replacement page clamps it.
  watch(currentPath, (_, previous) => {
    positions.set(previous, scroller.value?.scrollTop ?? 0);
  });
  // Restore only after the destination has its own layout, before the next paint.
  watch(currentPath, path => {
    if (scroller.value) scroller.value.scrollTop = path === activeTransfer.value ? 0 : positions.get(path) ?? 0;
  }, { flush: "post" });

  function revealPageTop(path: string | null) {
    if (scroller.value && path === currentPath()) scroller.value.scrollTop = 0;
  }
  watch(activeTransfer, revealPageTop, { flush: "post" });
  return revealPageTop;
}

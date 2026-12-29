import { computed } from "vue";
import { isTransferBusy, transferStore } from "@/stores/transfer";

// Transfer status can be viewed on both pages. Only mark the one that started it.
export const activeTransferRoute = computed(() => {
  if (!isTransferBusy(transferStore.phase)) return null;
  if (transferStore.direction === "send") return "/transfer";
  if (transferStore.direction === "receive") return "/receive";
  return null;
});

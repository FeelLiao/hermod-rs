import { reactive } from "vue";

export const logsStore = reactive({
  entries: [] as string[],
});

import { reactive } from "vue";

import type { InboxEntry } from "@/bridge/types";

export const inboxStore = reactive({
  items: [] as InboxEntry[],
});

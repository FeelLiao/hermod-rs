import type { Ref } from "vue";
import { commands } from "@/bridge/commands";

/** Check the channel and separators locally, leaving word verification to the peer. */
export function isTransferCode(code: string): boolean {
  const [channel, ...words] = code.trim().split("-");
  return !!channel && /^\d+$/.test(channel) && Number(channel) <= 65535 &&
    words.length >= 3 && words.every(word => word.length > 0 && !/\s/.test(word));
}

/** A one-time code may be consumed even if the transfer later fails. */
export async function submitReceiveCode(input: Ref<string>, pair: boolean) {
  const code = input.value.trim();
  await commands.startReceiveCode(code, pair);
  if (input.value.trim() === code) input.value = "";
}

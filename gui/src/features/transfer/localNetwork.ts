import { commands } from "@/bridge/commands";
import { i18n } from "@/i18n";
import { toast } from "@/ui/shared/toast";

/** Public IPv6 can still work if Android denies LAN access. */
export async function checkLocalNetwork(): Promise<void> {
  if (__HERMOD_PLATFORM__ !== "android") return;
  if (!await commands.androidLocalNetwork().catch(() => false)) {
    toast.warning(i18n.global.t("mobile.lanDenied"));
  }
}

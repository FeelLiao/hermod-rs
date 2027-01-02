import { i18n } from "@/i18n";
import en from "@/i18n/locales/en";
import type { TransferStore } from "@/stores/transfer";

// Never render raw transport errors, which may contain addresses, paths or codes.
export function safeErrorCode(code: unknown): string {
  return typeof code === "string" && Object.hasOwn(en.failures, code) ? code : "UNKNOWN";
}

export function transferFailure(code: unknown): string {
  return i18n.global.t(`failures.${safeErrorCode(code)}`);
}

// Build an allowlisted report instead of redacting a serialized event or log.
export function diagnosticReport(version: string, state: TransferStore): string {
  const { stage, ipFamily, attempt, errorCode } = state;
  return JSON.stringify({
    version: /^\d+\.\d+\.\d+$/.test(version) ? version : undefined,
    stage: stage && Object.hasOwn(en.transfer.stages, stage) ? stage : undefined,
    family: ipFamily === "IPv4" || ipFamily === "IPv6" ? ipFamily : undefined,
    retries: Number.isSafeInteger(attempt) && attempt >= 0 ? attempt : undefined,
    code: safeErrorCode(errorCode),
  });
}

import type { Outcome, ProviderDetail, StartErrorCode } from "../types/agent";
import type { AiProvider } from "./aiKeysClient";
import * as copy from "./agentCopy";

/**
 * The lines the Ask bar derives from a refused start and a finished run.
 */

/** `null` for the two codes the bar's setup lines already say (the wired bar asks again). */
export function startErrorLine(code: StartErrorCode, provider: AiProvider | null): string | null {
  switch (code) {
    case "empty_question":
      return copy.EMPTY_QUESTION_LINE;
    case "question_too_long":
      return copy.QUESTION_TOO_LONG_LINE;
    case "busy":
      return copy.AGENT_BUSY_LINE;
    case "not_found":
      return copy.NOT_FOUND_LINE;
    case "unknown_engine":
      return copy.UNKNOWN_ENGINE_LINE;
    case "not_scanned_yet":
      return copy.NOT_SCANNED_LINE;
    case "store_unreadable":
      return copy.STORE_UNREADABLE_LINE;
    case "not_saved":
      return copy.NOT_SAVED_LINE;
    case "no_executable":
      return copy.NO_EXECUTABLE_LINE;
    case "no_model":
      return copy.NO_MODEL_LINE;
    // `prepare` asked the provider for its models and was refused or could not reach it: the failed-run lines.
    case "authentication_failed":
    case "rate_limited":
    case "provider_error":
    case "unreachable":
      return provider ? copy.failedLine(code, copy.providerName(provider)) : copy.FAILED_LINE;
    case "no_key":
    case "settings_unreadable":
      return null;
    default:
      return copy.FAILED_LINE;
  }
}

export function outcomeLine(o: Outcome, turns: number | null, tokens: number | null, provider: AiProvider | null): string {
  switch (o.kind) {
    case "answered":
      return copy.answeredLine(turns, tokens);
    case "tokens_reached":
      return copy.tokensReachedLine;
    case "turns_reached":
      return copy.turnsReachedLine;
    case "cancelled":
      return copy.CANCELLED_LINE;
    case "timed_out":
      return copy.TIMED_OUT_LINE;
    case "failed":
      if (!provider) return copy.FAILED_LINE;
      return o.detail && isBusyStatus(o.detail) ? copy.providerBusyLine(o.detail.http_status, copy.providerName(provider)) : copy.failedLine(o.code, copy.providerName(provider));
  }
}

/** 429 or 503: the provider is busy, so asking the same thing again may work. */
const isBusyStatus = (d: ProviderDetail) => d.http_status === 429 || d.http_status === 503;

/** The provider's own words for a failed reply: its message, else its status; blanks count as absent. Plain text, untrusted. */
export const providerText = (d: ProviderDetail | undefined) => d?.message?.trim() || d?.status?.trim() || null;

/** When a thread began, for the history menu: "Today", "Yesterday", else the date (the year only when it is not this one). */
export function threadTimeLabel(startedMs: number, now: number): string {
  const day = (ms: number) => new Date(ms).setHours(0, 0, 0, 0);
  const apart = Math.round((day(now) - day(startedMs)) / 86_400_000);
  if (apart === 0) return copy.ASK_TODAY;
  if (apart === 1) return copy.ASK_YESTERDAY;
  const sameYear = new Date(startedMs).getFullYear() === new Date(now).getFullYear();
  return new Intl.DateTimeFormat("en", sameYear ? { month: "short", day: "numeric" } : { year: "numeric", month: "short", day: "numeric" }).format(startedMs);
}

/** The local clock under an answer, "2:14 pm". Built from parts: the locale's own spacing before "PM" is a narrow no-break space. */
export function answerTimeLabel(ms: number): string {
  const part = (type: string) => new Intl.DateTimeFormat("en-US", { hour: "numeric", minute: "2-digit" }).formatToParts(ms).find((p) => p.type === type)?.value ?? "";
  return `${part("hour")}:${part("minute")} ${part("dayPeriod").toLowerCase()}`;
}

/** The same instant in full, local: "Wednesday, December 2, 2026 at 2:14:07 PM". */
export const answerTimeTitle = (ms: number) => new Date(ms).toLocaleString("en-US", { dateStyle: "full", timeStyle: "medium" });

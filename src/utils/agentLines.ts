import type { AgentSetup, Outcome, ProviderDetail, StartErrorCode } from "../types/agent";
import type { AiProvider } from "./aiKeysClient";
import * as copy from "./agentCopy";

/**
 * The lines the Agent surfaces derive from the setup, a refused start and a finished run. Moved out of
 * AgentPanel.tsx so the Ask bar and the panel say the same thing from one place.
 */

/** The line, whether Ask may run, and whether no provider has a key, from one walk, so they cannot disagree.
 *  A provider with no model stored names itself alone: the run picks a default. */
export function setupState(s: AgentSetup): { line: string | null; ready: boolean; noKey: boolean } {
  if (s.selected === null) return { line: copy.NO_KEY_LINE, ready: false, noKey: true };
  if (s.busy) return { line: copy.AGENT_BUSY_LINE, ready: false, noKey: false };
  const model = s.providers.find((p) => p.provider === s.selected)?.model ?? null;
  return { line: copy.readyLine(model, copy.providerName(s.selected)), ready: true, noKey: false };
}

/** `null` for the two codes the setup line already says (the wired panel asks it again). */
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
export const isBusyStatus = (d: ProviderDetail) => d.http_status === 429 || d.http_status === 503;

/** The provider's own words for a failed reply: its message, else its status. Plain text, untrusted. */
export const providerText = (d: ProviderDetail | undefined) => d?.message || d?.status || null;

/** When a thread began, for the history menu: "Today", "Yesterday", else the date (the year only when it is not this one). */
export function threadTimeLabel(startedMs: number, now: number): string {
  const day = (ms: number) => new Date(ms).setHours(0, 0, 0, 0);
  const apart = Math.round((day(now) - day(startedMs)) / 86_400_000);
  if (apart === 0) return copy.ASK_TODAY;
  if (apart === 1) return copy.ASK_YESTERDAY;
  const sameYear = new Date(startedMs).getFullYear() === new Date(now).getFullYear();
  return new Intl.DateTimeFormat("en", sameYear ? { month: "short", day: "numeric" } : { year: "numeric", month: "short", day: "numeric" }).format(startedMs);
}

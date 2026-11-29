/**
 * The overview card's strings and its one ordering
 * (docs/plans/2026-11-26-overview-card.md, "Strings", approved by Karthik as
 * written in round 14 q5, 2026-11-26). The engine section's lines are
 * `switchCopy`'s and stay there: `engineStripHeadline`, `budgetCaption` (by
 * way of `engineBandFigures`), `MEASURE_ALL_CAPTION`. No engine name is
 * written here; every figure is the backend's.
 */

import type { EngineContext } from "../types/engineContext";
import type { AuthState, EngineStatus, SettingsFile } from "../types/engineStatus";
import { headlineBudget, NO_TOKEN_FIGURE, NOT_MEASURED_FIGURE } from "./switchCopy";
import type { SkillBudget } from "../types/skillBudget";

/** The first section's head and its caption. Every figure under it is an
 *  engine's `on_tokens_measured`. */
export const ENGINES_HEAD = "Engines";
export const ENGINES_CAPTION = "tokens every session";

/** A repository card's first section: the engines that reach it, by count. */
export const ENGINE_COUNTS_HEAD = "By engine";

/** The row above the engines, which picks none of them. */
export const ALL_ENGINES = "All engines";

/** The second section's head with All engines picked (round 14 q2). */
export const STORE_HEAD = "The global store";

/** The content cap's button: its tooltip and its accessible name, by what
 *  a press does. ⌘E is the shortcut that does the same. */
export function overviewButtonLabel(open: boolean): string {
  return open ? "Hide overview  ⌘E" : "Show overview  ⌘E";
}

/** The store total, as the old summary's backend-owned figure. */
export function storeAssetsLabel(n: number): string {
  return `${n.toLocaleString("en-US")} ${n === 1 ? "asset" : "assets"}`;
}

/**
 * A token figure short enough for an 80px cell: 13598 is "13.6k". One
 * decimal from a thousand up, and millions from the point where the
 * thousands would round to "1000.0k".
 */
export function compactTokens(n: number): string {
  if (n < 1000) return String(n);
  if (n < 999_950) return `${(n / 1000).toFixed(1)}k`;
  return `${(n / 1_000_000).toFixed(1)}M`;
}

/** An engine row's value: "≈ 13.6k", or "Not measured" where
 *  `headlineBudget` finds no figure (servers on and none measured). The same
 *  figure as the headline when the engine is picked. */
export function engineRowValue(ctx: EngineContext): string {
  const tokens = headlineBudget(ctx);
  return tokens === null ? NOT_MEASURED_FIGURE : `≈ ${compactTokens(tokens)}`;
}

/**
 * The engines as the card lists them: heaviest `on_tokens_measured` first,
 * the engines with no figure after every one with a figure (a true zero
 * included), and a tie broken by name. A sort, not a count: no figure is
 * added up here. Returns a new array.
 */
export function rankEngines(engines: EngineContext[]): EngineContext[] {
  return [...engines].sort((a, b) => {
    const ta = headlineBudget(a);
    const tb = headlineBudget(b);
    if (ta !== tb) {
      if (ta === null) return 1;
      if (tb === null) return -1;
      return tb - ta;
    }
    return a.engine_name.localeCompare(b.engine_name);
  });
}

/** The Skills row's figure for an engine: Claude Code's listing budget. A
 *  missing figure is checked first, before `at_most` and `over_cap` are read.
 *  With no figure it says "Not measured" where Hanger tried or has not heard
 *  yet, and "No token figure" once the budgets are `loaded` and this engine
 *  has no entry: only Claude Code's skills have one. */
export function skillsFigure(
  budget: SkillBudget | undefined,
  loaded = false
): { value: string; measured: boolean; overCap: boolean } {
  if (!budget) return { value: loaded ? NO_TOKEN_FIGURE : NOT_MEASURED_FIGURE, measured: false, overCap: false };
  if (budget.estimated_tokens === null) return { value: NOT_MEASURED_FIGURE, measured: false, overCap: false };
  const figure = `≈ ${compactTokens(budget.estimated_tokens)}`;
  return { value: budget.at_most ? `at most ${figure}` : figure, measured: true, overCap: budget.over_cap };
}

/** The tooltip on a "No token figure" cell: it is the token cost that is not
 *  measured, whatever the engine holds of the kind. `kindNoun` is lower case
 *  ("skills"). */
export function noTokenFigureTitle(engineName: string, kindNoun: string): string {
  return `Hanger doesn't measure the token cost of ${engineName}'s ${kindNoun}.`;
}

export const SKILLS_FIGURE_TITLE =
  "What Claude Code lists for your skills at the start of a session. Skill bodies load only when a skill is used.";
export const SKILLS_OVER_CAP_NOTE = "Some descriptions are left out.";

/* The Status rows (T19, docs/plans/2026-11-28-naming-round.md, "P7"). The
   engine's name is `EngineStatus.engine_name` from the backend, never typed
   here. */

export const STATUS_VERSION = "Version";
export const STATUS_SIGN_IN = "Sign-in";
export const STATUS_SETTINGS = "Settings";
export const UPDATE_MARK = "Update available";
export const COPY_COMMAND = "Copy this command";
export const OPEN_IN_EDITOR = "Open in editor";
export const SETTINGS_MISSING = "No file yet";
export const SETTINGS_UNREADABLE = "Can't open";
export const UPDATE_CHECKS_OFF = "Update checks are off";
export const NOT_FOUND = "Not found";
export const VERSION_NOT_REPORTED = "Not reported";
/** The closed line, where a bare "Not reported" would not say of what. */
export const VERSION_NOT_REPORTED_LINE = "Version not reported";

/** `chatgpt`, `api_key` and `claude.ai` are the tokens the CLIs print; any
 *  other value is never shown raw. */
export function signInLine(auth: AuthState): string {
  if (auth.state === "signed_out") return "Not signed in";
  if (auth.state === "not_reported") return "Not reported";
  switch (auth.method) {
    case "chatgpt":
      return "Signed in with ChatGPT";
    case "api_key":
      return "Signed in with an API key";
    case "claude.ai":
      return "Signed in with a Claude account";
    default:
      return "Signed in";
  }
}

/** The signed alternative: true whether the engine has no command or ran one
 *  and said nothing, which the reply cannot tell apart. */
export function notReportedTooltip(engineName: string): string {
  return `${engineName} didn't say whether you're signed in.`;
}

/** The ruled tooltip names the binary; the reply does not carry it. */
export const NOT_FOUND_TOOLTIP = "Hanger looked where your terminal looks and didn't find it.";

export function versionValue(s: EngineStatus): string {
  if (!s.installed) return NOT_FOUND;
  return s.version ?? VERSION_NOT_REPORTED;
}

const STABLE = " on the stable channel";

/** The webview's call, not the backend's: the backend reads the cached latest
 *  whatever `checks_on` says, so a user who turned checks off still gets
 *  `update_available: true`. */
export function showsUpdate(s: EngineStatus, checksOn: boolean): boolean {
  return checksOn && s.update_available;
}

/** What the update check says beside the version; `null` draws nothing. */
export function updateState(s: EngineStatus, checksOn: boolean): string | null {
  if (!s.installed) return null;
  if (!checksOn) return UPDATE_CHECKS_OFF;
  if (s.latest === null) return null;
  const stable = s.channel === "stable" ? STABLE : "";
  return s.update_available ? `${s.latest} is available${stable}` : `Up to date${stable}`;
}

/** The closed Status line. */
export function statusLine(s: EngineStatus, checksOn: boolean): string {
  const state = updateState(s, checksOn);
  const version = s.installed && s.version === null ? VERSION_NOT_REPORTED_LINE : versionValue(s);
  return state === null ? version : `${version} · ${state}`;
}

/** The open Version row's update line when there is no command to show. */
export function updateNoCommand(latest: string): string {
  return `${latest} is available. Update it the way you installed it.`;
}

export function checkedTooltip(ms: number): string {
  return `Checked ${new Date(ms).toLocaleString("en-US", { dateStyle: "medium", timeStyle: "short" })}`;
}

export function changedTooltip(f: SettingsFile): string | undefined {
  return f.modified_ms === null
    ? undefined
    : `Changed ${new Date(f.modified_ms).toLocaleString("en-US", { dateStyle: "medium", timeStyle: "short" })}`;
}

export const REFRESH = "Refresh";
export const REFRESHING = "Refreshing…";
export function refreshTooltip(checksOn: boolean): string {
  return checksOn
    ? "Reads each CLI's version and sign-in again, and asks npm for the newest versions."
    : "Reads each CLI's version and sign-in again. Update checks are off, so Hanger asks npm nothing.";
}

/** Settings' "Update checks" row. */
export const UPDATE_CHECKS_LABEL = "Update checks";
export const UPDATE_CHECKS_DESCRIPTION =
  "Once a day, Hanger asks the npm registry for the newest version of each engine CLI it can check. The request carries nothing about your Mac; the registry sees your IP address, as any website does. Off means Hanger sends no request at all, even when you press Refresh.";

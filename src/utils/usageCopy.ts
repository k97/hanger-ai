import type { NotShown, UnusedAssets } from "../types/usage";
import { categoryNoun, joinNames } from "./prose";
import type { CategoryType } from "../components/CategoryFilterCards";

/** Usage counting's strings, signed off by the owner on 2026-12-03 (docs/plans/2026-12-03-usage-slice1-count.md, "Strings");
 *  the switch's description again on 2026-12-07 (docs/plans/2026-12-07-usage-unused-loosen-opencode.md, Global Constraints). */
export const USAGE_SWITCH_DESCRIPTION =
  "Claude Code: skills, MCP servers and subagents. Codex: MCP servers. OpenCode: skills and subagents. Other engines are not counted. If you turn this back on, calls made while it was off are counted too, as long as the engine still keeps them.";

/** Drawn under the count switch. The owner's own pick, 2026-12-03 (docs/plans/2026-12-03-usage-slice1-decisions-4.md).
 *  What is kept: docs/telemetry.md, "What is kept". */
export const USAGE_KEEPS_LINE =
  "Hanger keeps the name and time of each call and the session's folder, not what was said. None of it is sent anywhere.";

/* The Usage section's strings, from the "Strings" table of docs/plans/2026-12-03-usage-slice2-show.md. Signed off by
 * the owner on 2026-12-04 (docs/plans/2026-12-03-usage-slice2-decisions.md, "Round 5"). */
export type UsageNoun = "skill" | "subagent" | "server";

export const USAGE_HEAD = "Usage";
export const USAGE_CALLS = "Calls";
export const USAGE_SESSIONS = "Sessions";
export const USAGE_LAST_CALL = "Last call";
export const USAGE_SUBAGENT_CALLS = "Requests for this subagent";
export const USAGE_NOT_COUNTED = "Not counted";
export const USAGE_NO_FIGURE_NOW = "No figure now";
export const USAGE_NOTHING_HELD_YET = "No call data yet";
export const USAGE_PRELOADED = "A subagent preloads this skill, so it is not listed as unused.";
export const USAGE_OFF = "Counting is off";
export const USAGE_OFF_HINT = "Turn it on in Settings → Data.";
export const USAGE_NOT_READ_YET = "Session files not all read yet";

/** Day and short month, in the order the user's locale puts them. */
export const usageDay = (ms: number) => new Date(ms).toLocaleDateString(undefined, { day: "numeric", month: "short" });

export const usageSince = (ms: number) => `since ${usageDay(ms)}`;

export function usageLastDay(ms: number): string {
  const on = new Date(ms).toDateString();
  const calendar = new Date();
  if (on === calendar.toDateString()) return "Today";
  calendar.setDate(calendar.getDate() - 1);
  return on === calendar.toDateString() ? "Yesterday" : usageDay(ms);
}

export const usageLastRepo = (repo: string) => `in ${repo}`;

export const usageSkillSplit = (byModel: number, typed: number) =>
  `${byModel} by the model, ${typed} typed as a command`;

/** `count` is the reply's tool count, left out when null; it can be under `called`. */
export function usageTools(called: number, count: number | null): string {
  const used = called === 1 ? "1 tool called" : `${called} tools called`;
  return count === null ? used : `${used} · ${count} listed`;
}

export function usageEngineFigure(calls: number, sinceMs: number | null, unread: boolean): string {
  const since = sinceMs === null ? "" : ` ${usageSince(sinceMs)}`;
  return `${calls}${since}${unread ? ", may be incomplete" : ""}`;
}

/** The "{engines}" of the strings below: "A", "A or B", "A, B or C". */
const orNames = (names: string[]) =>
  names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} or ${names.slice(-1)}`;

export const usageNoCalls = (engines: string[]) => `No calls from ${orNames(engines)}`;

export const usageNothingHeld = (engines: string[]) => `Hanger holds no calls from ${orNames(engines)} yet.`;

export function usageUncounted(engines: string[], noun: UsageNoun): string {
  const [first] = engines;
  return engines.length === 1
    ? `${first} loads this ${noun}, and Hanger does not count ${noun} calls in ${first}.`
    : `${joinNames(engines)} load this ${noun}, and Hanger does not count ${noun} calls in them.`;
}

/* The "Unused in 30 days" filter on Global. The chip's words were signed off on 2026-12-03, the rest on 2026-12-04
 * (the decisions file, "Round 5"). */
export const USAGE_UNUSED = "Unused in 30 days";
/** The overview card's action row, signed off by the owner on 2026-12-03. `total` is the backend's figure. */
export const usageReviewUnused = (total: number) => `Review unused assets · ${total}`;
export const USAGE_SHOW = "Show";
export const USAGE_EVERYTHING = "Everything";
export const USAGE_REMOVE_FILTER = "Remove filter";
export const USAGE_NOTHING_TO_REVIEW = "Nothing to review.";
export const USAGE_RULES_NOT_COUNTED = "Hanger does not count rules.";

/** Why the choice is disabled; `null` when it is not. `""` is disabled with nothing to say: no reply yet, or a
 *  failed one, and none of the reasons would be true of that. */
export function unusedDisabledReason(reply: UnusedAssets | null): string | null {
  switch (reply?.state) {
    case "ready":
      return null;
    case "off":
      return "Counting is off.";
    case "pending":
      return "Waiting for the session files to be read.";
    case "blocked":
      return "Hanger can't read all the session files.";
    case "short_history":
      return reply.held_since_ms === null
        ? "Needs 30 days of calls."
        : `Needs 30 days of calls. Hanger's count goes back to ${usageDay(reply.held_since_ms)}.`;
    default:
      return "";
  }
}

/** The line under the chip. With no row drawn under it, its first sentence is left out. A part the backend counts as
 *  zero is dropped, and with all three so is "Not shown". `""`: nothing to draw. */
export function unusedLine(engines: string[], { uncounted, waiting, newer }: NotShown, rowsDrawn: boolean): string {
  const parts = [
    uncounted !== 0 && `${uncounted} loaded where Hanger does not count these calls`,
    waiting !== 0 && `${waiting} waiting on 30 days of calls or on session files Hanger can't read`,
    newer !== 0 && `${newer} newer than 30 days`,
  ].filter(Boolean);
  const counted = rowsDrawn && `Hanger counted no calls to these from ${orNames(engines)} in 30 days.`;
  const left = parts.length > 0 && `Not shown: ${parts.join("; ")}.`;
  return [counted, left].filter(Boolean).join(" ");
}

/** The note after the line, one per kind whose listed rows have loaders Hanger does not count for that kind. Signed off
 *  2026-12-07; the kind named since, so an engine counted for one kind (Codex, servers) is not called unseen for another.
 *  The list's length picks a wording; no figure is drawn. */
export function usageUncountedLoaders(engines: string[], kind: CategoryType): string {
  const who =
    engines.length === 1
      ? `${engines[0]} also loads`
      : engines.length === 2
        ? `${engines[0]} and ${engines[1]} also load`
        : `${engines[0]} and other engines also load`;
  return `${who} some of these ${categoryNoun(kind)}. Hanger doesn't count ${categoryNoun(kind, "one")} calls there.`;
}

/* A repository card's "Its assets, called here" (docs/ipc.md entry 80). Signed off 2026-12-04 (the decisions file,
 * "Round 5"). */
export const USAGE_CALLED_HERE = "Its assets, called here";
export const USAGE_CALLED_HERE_NOTE = "Calls recorded with a working folder in this repository, on this Mac.";
export const USAGE_NESTED_NOTE = "Calls in a repository linked inside it are counted there.";

/** A row's figure, the backend's count. */
export function usageCallsHere(calls: number): string {
  if (calls === 0) return "No calls";
  if (calls === 1) return "1 call";
  return `${calls} calls`;
}

export const usageHeldOnlySince = (engine: string, ms: number) => `Hanger holds ${engine} calls only since ${usageDay(ms)}.`;

export const usageNotReadNow = (engines: string[]) => `Calls from ${joinNames(engines)} may be incomplete.`;

/** The rows are named where the sentence stays clear: one engine with one or two of them, or several with one. */
export function usageAlsoLoads(engines: string[], names: string[]): string {
  const which = names.length > 2 || (engines.length > 1 && names.length > 1) ? "some of these" : joinNames(names);
  const who = engines.length === 1 ? `${engines[0]} also loads` : `${joinNames(engines)} also load`;
  return `${who} ${which}. Hanger does not count those calls.`;
}

/* A long read of the session files, in the foot line, Settings → Data and the Usage section (docs/ipc.md entry 81).
 * Signed off 2026-12-04 (the decisions file, "Round 5"). */
export const USAGE_READING = "Reading session files";
export const USAGE_FIRST_READ_NOTE = "Figures appear when the first read finishes.";
export const usagePercent = (percent: number) => `${percent}%`;
export const usageReadingNewer = (percent: number) => `Catching up on session files · ${usagePercent(percent)}`;
/** The foot line's one line: a first read, or a later one. */
export const usageReadingLine = (percent: number, firstReadDone: boolean) =>
  firstReadDone ? usageReadingNewer(percent) : `${USAGE_READING} · ${usagePercent(percent)}`;

import { joinNames } from "./prose";

/** Usage counting's strings, signed off by the owner on 2026-12-03 (docs/plans/2026-12-03-usage-slice1-count.md, "Strings"). */
export const USAGE_SWITCH_DESCRIPTION =
  "Claude Code: skills, MCP servers and subagents. Codex: MCP servers. Other engines are not counted. If you turn this back on, calls made while it was off are counted too, as long as the session files are still there.";

/** Drawn under the count switch. The owner's own pick, 2026-12-03 (docs/plans/2026-12-03-usage-slice1-decisions-4.md).
 *  What is kept: docs/telemetry.md, "What is kept". */
export const USAGE_KEEPS_LINE =
  "Hanger keeps the name and time of each call and the session's folder, not what was said. None of it is sent anywhere.";

/* The Usage section's strings, from the "Strings" table of docs/plans/2026-12-03-usage-slice2-show.md. Drafts,
 * awaiting sign-off. */
export type UsageNoun = "skill" | "subagent" | "server";

export const USAGE_HEAD = "Usage";
export const USAGE_CALLS = "Calls";
export const USAGE_SESSIONS = "Sessions";
export const USAGE_LAST_CALL = "Last call";
export const USAGE_SUBAGENT_CALLS = "Started as a subagent of this type";
export const USAGE_NOT_COUNTED = "Not counted";
export const USAGE_NOTHING_HELD_YET = "Nothing held yet";
export const USAGE_PRELOADED = "A subagent preloads this skill, so it is not listed as unused.";
export const USAGE_OFF = "Counting is off";
export const USAGE_OFF_HINT = "Turn it on in Settings → Data.";
export const USAGE_NOT_READ_YET = "Session files not read yet";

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

export function usageTools(called: number, count: number | null): string {
  // More names called than the server lists now: "of its {n}" would be false, so the count is left out.
  if (count !== null && called <= count) return `${called} of its ${count} tools called`;
  return called === 1 ? "1 tool called" : `${called} tools called`;
}

export function usageEngineFigure(calls: number, sinceMs: number | null, unread: boolean): string {
  const since = sinceMs === null ? "" : ` ${usageSince(sinceMs)}`;
  return `${calls}${since}${unread ? ", not read now" : ""}`;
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

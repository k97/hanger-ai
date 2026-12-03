/** Usage counting's strings, signed off by the owner on 2026-12-03 (docs/plans/2026-12-03-usage-slice1-count.md, "Strings"). */
export const USAGE_SWITCH_DESCRIPTION =
  "Claude Code: skills, MCP servers and subagents. Codex: MCP servers. Other engines are not counted. If you turn this back on, calls made while it was off are counted too, as long as the session files are still there.";

/** Drawn under the count switch. The owner's own pick, 2026-12-03 (docs/plans/2026-12-03-usage-slice1-decisions-4.md).
 *  What is kept: docs/telemetry.md, "What is kept". */
export const USAGE_KEEPS_LINE =
  "Hanger keeps the name and time of each call and the session's folder, not what was said. None of it is sent anywhere.";

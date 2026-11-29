/**
 * Every string the Agent panel shows. The lines are the naming draft's,
 * verbatim ("P8 (track B)" in docs/plans/2026-11-28-naming-round.md); the
 * labels Agent, Ask and About are Karthik's (docs/plans/2026-11-28-phaseB-surface-layout.md).
 * Lines marked "new" were written for the panel and wait for his word.
 * Names and engines are the backend's, never the model's text.
 */

/** Mirrors of the Rust limits the lines quote; `agentCopy.test.ts` reads the
 *  Rust source and fails when one moves. */
export const QUESTION_CAP = 2000; // agent/run.rs QUESTION_CAP
export const MIN_CLAUDE = "2.1.332"; // agent/run.rs MIN_CLAUDE
export const MAX_TOKENS = 200_000; // agent/runner.rs TOKEN_CAP
export const MAX_TURNS = 12; // agent/runner.rs TURN_CAP
export const RUN_TIMEOUT_MINUTES = 10; // agent/run.rs RUN_TIMEOUT

/** The engines the agent can run through (agent/run.rs AGENT_ENGINES). */
export const AGENT_ENGINES = [{ id: "claude-code", name: "Claude Code" }] as const;
export const engineName = (id: string) => AGENT_ENGINES.find((e) => e.id === id)?.name ?? id;

export const AGENT_LABEL = "Agent";
export const AGENT_ABOUT_LABEL = "About";
export const AGENT_PICKER_LABEL = "Run with";
export const AGENT_PICKER_EMPTY = "Pick an engine to run the agent.";
export const AGENT_ASK = "Ask";
export const AGENT_CANCEL = "Cancel";
export const AGENT_QUESTION_PLACEHOLDER = "Ask about your engines, skills, rules or MCP servers";
export const AGENT_QUESTION_LABEL = "Question";

export const notInstalledLine = (engine: string) => `Hanger can't find ${engine} on this Mac. The agent runs through it.`;
export const needsUpdateLine = (engine: string, version: string | null) =>
  `${engine}${version ? ` ${version}` : ""} is too old for the agent. It needs ${MIN_CLAUDE} or later.`;
/** Changed (0.9.1): the line now leads into the export line below it, which `KEY_EXPORT_LINE` and `NO_KEY_NOTE` carry. */
export const NO_KEY_LINE =
  "The agent needs an ANTHROPIC_API_KEY, and Hanger can't see one in your login shell. Add this line to your shell profile:";
export const subscriptionLine = (engine: string) =>
  `You're signed in to ${engine} with a subscription. The agent needs an API key. Add this line to your shell profile:`;
/** New (0.9.1). A literal placeholder, never a key: Hanger neither reads nor accepts one here. */
export const KEY_EXPORT_LINE = "export ANTHROPIC_API_KEY=<your key>";
export const NO_KEY_NOTE = "Hanger reads it from your login shell when a run starts and doesn't keep it.";
export const COPY_LABEL = "Copy";
export const COPIED_LABEL = "Copied";
export const readyLine = (engine: string) => `Ready. The agent runs through ${engine} with your API key.`;
export const AGENT_BUSY_LINE = "The agent is already answering a question.";
export const EMPTY_QUESTION_LINE = "Type a question first.";
export const QUESTION_TOO_LONG_LINE = `Questions can be up to ${QUESTION_CAP} characters.`;

/** New. A readiness answer that never came; "Check again" asks once more. */
export const READINESS_FAILED_LINE = "Hanger couldn't check whether the agent can run.";
/** New. `set_preference` refused the engine pick. */
export const PICK_FAILED_LINE = "Hanger couldn't save that choice.";
export const CHECK_AGAIN = "Check again";
/** New (0.9.1). The first readiness ask is out; the status area was blank, with Ask disabled and nothing saying why. */
export const READINESS_PENDING_LINE = "Checking whether the agent can run.";
/** New (0.9.1). The store holding the engine pick would not open: not the same as no pick. */
export const SETTINGS_UNREADABLE_LINE = "Hanger couldn't read its settings.";
/** New (0.9.1). A check that timed out says it couldn't check, not "too old" or "no key". */
export const versionUnknownLine = (engine: string) => `Hanger couldn't check ${engine}'s version.`;
export const subscriptionUnknownLine = (engine: string) => `Hanger couldn't check whether you're signed in to ${engine}.`;
/** New. A reference in an answer that the backend no longer knows. */
export const UNAVAILABLE_LINE = "Not available now";

export const AGENT_RUNNING = "Working";
/** The "turns only" form is new: the draft's bare "Answered." dropped a count the stream did give. The
 *  token figure is what the provider reported (naming round, A4: Hanger knows no prices, so no dollars). */
export const answeredLine = (turns: number | null, tokens: number | null) => {
  if (turns === null) return "Answered.";
  const n = `${turns} ${turns === 1 ? "turn" : "turns"}`;
  return tokens === null ? `Answered. ${n}.` : `Answered. ${n}, ${tokens.toLocaleString("en-US")} tokens.`;
};
export const tokensReachedLine = `Stopped at the ${MAX_TOKENS.toLocaleString("en-US")}-token limit before it finished.`;
export const turnsReachedLine = `Stopped after ${MAX_TURNS} turns before it finished.`;
export const CANCELLED_LINE = "Cancelled. Anything it filed stays waiting until you decide on it or it expires.";
export const TIMED_OUT_LINE = `Stopped after ${RUN_TIMEOUT_MINUTES} minutes.`;
export const FAILED_LINE = "Didn't finish.";

/** New. A start the backend refused before any run began; each says what is true of that refusal. */
export const NOT_FOUND_LINE = "Hanger has no scan record for that, so it can't be asked about.";
export const UNKNOWN_ENGINE_LINE = "Hanger doesn't know that engine.";
export const NOT_SCANNED_LINE = "Hanger hasn't finished a scan yet. Ask again once it has.";
export const STORE_UNREADABLE_LINE = "Hanger couldn't read its own scan results.";
/** New (naming round, Agent screen). The provider listed no model Hanger can run. */
export const NO_MODEL_LINE = "Hanger couldn't find a model to use. Pick one in Settings.";
export const NOT_SAVED_LINE = "Hanger couldn't write the files a run needs, so nothing started.";
export const NO_EXECUTABLE_LINE = "Hanger couldn't find its own program, which the agent needs to read your engines.";

export function failedLine(code: string, engine: string): string {
  switch (code) {
    case "unexpected_tool":
      return `Stopped because ${engine} tried a tool Hanger didn't offer.`;
    case "unreadable_stream":
      return `Hanger couldn't read what ${engine} sent back.`;
    case "unreadable_answer":
      return "The answer didn't match the format Hanger accepts, so it isn't shown.";
    default:
      return FAILED_LINE;
  }
}

/** Hanger's own titles for its tools (mcp_server/strings.rs, the second field
 *  of each tool). A tool this table doesn't know reads as the generic line,
 *  never as the raw id. */
export const TOOL_TITLES: Record<string, string> = {
  list_engines: "Engines on this Mac",
  engine_context: "An engine's MCP servers",
  find_assets: "Find skills, rules, subagents and servers",
  reach: "Which engines read an asset",
  findings: "Broken links and parse failures",
  propose_server_switch: "Ask to switch a server on or off",
  propose_skill_switch: "Ask to switch a skill on or off",
  propose_undo: "Ask to undo an approved change",
  propose_preset_load: "Ask to load a preset",
  propose_server_add: "Ask to copy a server to an engine",
  propose_server_remove: "Ask to remove a server from an engine",
  propose_registry_add: "Ask to add a server from the MCP Registry",
  get_proposal: "Where a proposal stands",
};
export const toolTitle = (tool: string) => TOOL_TITLES[tool] ?? "Reading Hanger";

// Signed by Karthik, 2026-11-28 (docs/plans/2026-11-28-phaseB-surface-layout.md).
export const ASK_ABOUT_MACHINE = "Ask about my machine";
export const OPENS_AGENT_TAB = "Opens the Agent tab";
export const askAboutLine = (name: string) => `Ask about ${name}`;

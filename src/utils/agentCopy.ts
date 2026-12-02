/**
 * Every string the Ask bar and the Agent's answers show. The signed copy is "0.9.2 Agent providers
 * and AI keys: strings" > "The Agent screen" (with its "Kept as signed" and
 * "Retired" lists); the lines of "Addendum: who asks" in docs/plans/2026-11-28-naming-round.md
 * (main checkout, added 2026-11-30) are per its rulings A11 to A21, decided under the standing
 * order and not yet signed; the older lines are that file's "P8 (track B)"
 * and the labels in docs/plans/2026-11-28-phaseB-surface-layout.md. Nothing here
 * is invented: a line the table lacks is a concern to report, not a string to add.
 * Names and providers are the backend's. A search's words (`stepLine`) are the person's own, checked in Rust.
 */
import { PROVIDER_NAMES } from "./aiKeysCopy";
import type { AiProvider } from "./aiKeysClient";

/** Mirrors of the Rust limits the lines quote; `agentCopy.test.ts` reads the
 *  Rust source and fails when one moves. */
export const QUESTION_CAP = 2000; // agent/run.rs QUESTION_CAP
export const MAX_TOKENS = 200_000; // agent/runner.rs TOKEN_CAP
export const MAX_TURNS = 12; // agent/runner.rs TURN_CAP
export const RUN_TIMEOUT_MINUTES = 10; // agent/run.rs RUN_TIMEOUT

export const providerName = (id: AiProvider) => PROVIDER_NAMES[id];

export const AGENT_LABEL = "Agent";
export const AGENT_PICKER_LABEL = "Run with";
/** The model menu's first row and the chip before any pick (Karthik's words, 2026-12-02 page feedback). */
export const AUTO_LABEL = "Auto";
/** The chip with no key saved: the menu behind it holds the way to add one. */
export const SELECT_MODEL_LABEL = "Select model";
/** The picker's search field: its placeholder and its name. First-time label, owner sign-off pending (2026-12-02). */
export const SEARCH_MODELS_LABEL = "Search models";
/** The picker's rail slot that lists every vendor's models; a vendor's own button filters to that vendor. */
export const ALL_VENDORS_LABEL = "All";
/** The search palette's no-match line, also the picker's: one string, so the two cannot drift. */
export const noMatchesLine = (query: string) => `Nothing matches \u201C${query}\u201D.`;
/** The Auto row's second line: the model Auto runs now. */
export const autoUsesLine = (model: string) => `Uses ${model}`;

/** Signed (The Agent screen): no provider has a key. The button leads to Settings' AI keys section. */
export const NO_KEY_LINE = "Add an AI key in Settings to use the Agent.";
export const OPEN_SETTINGS_LABEL = "Open Settings";

export const AGENT_BUSY_LINE = "The agent is already answering a question.";
export const EMPTY_QUESTION_LINE = "Type a question first.";
export const QUESTION_TOO_LONG_LINE = `Questions can be up to ${QUESTION_CAP} characters.`;

/** Kept as signed: a setup answer that never came; "Check again" asks once more. */
export const READINESS_FAILED_LINE = "Hanger couldn't check whether the agent can run.";
export const PICK_FAILED_LINE = "Hanger couldn't save that choice.";
export const CHECK_AGAIN = "Check again";
export const READINESS_PENDING_LINE = "Checking whether the agent can run.";
export const SETTINGS_UNREADABLE_LINE = "Hanger couldn't read its settings.";
/** Kept: a reference in an answer that the backend no longer knows. */
export const UNAVAILABLE_LINE = "Not available now";

export const AGENT_RUNNING = "Working";
/** The steps group's header once a run is over: the run's measured time, from its started event to its finished
 *  event, to the nearest second; a run under a second says so rather than "0s". */
export function workedLine(ms: number): string {
  if (ms < 1000) return "Worked for under 1s";
  const total = Math.round(ms / 1000);
  const m = Math.floor(total / 60);
  const s = total % 60;
  if (m === 0) return `Worked for ${s}s`;
  return s === 0 ? `Worked for ${m}m` : `Worked for ${m}m ${s}s`;
}
/** The same header for a turn read back from disk, which keeps its tool steps but not its time. */
export const stepsLine = (n: number) => `${n} ${n === 1 ? "step" : "steps"}`;
export const ASK_COPY_ANSWER = "Copy answer";
export const ASK_COPIED = "Copied";
/** The label and tip of the button on a fenced block in an answer; it copies that block's text only. */
export const ASK_COPY_CODE = "Copy code";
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

/** A start the backend refused before any run began; each says what is true of that refusal. */
export const NOT_FOUND_LINE = "Hanger has no scan record for that, so it can't be asked about.";
export const UNKNOWN_ENGINE_LINE = "Hanger doesn't know that engine.";
export const NOT_SCANNED_LINE = "Hanger hasn't finished a scan yet. Ask again once it has.";
export const STORE_UNREADABLE_LINE = "Hanger couldn't read its own scan results.";
export const NO_MODEL_LINE = "Hanger couldn't find a model to use. Pick one in Settings.";
export const NOT_SAVED_LINE = "Hanger couldn't write the files a run needs, so nothing started.";
export const NO_EXECUTABLE_LINE = "Hanger couldn't find its own program, which the agent needs to read your engines.";

/** The line for a failed run, or for a start `prepare` refused with the provider's own code. Any other code, an
 *  MCP child's included, is `Didn't finish.` */
export function failedLine(code: string, provider: string): string {
  switch (code) {
    case "authentication_failed":
      return `${provider} didn't accept the key. Check it in Settings.`;
    case "rate_limited":
      return `${provider} is limiting requests. Try again in a minute.`;
    case "provider_error":
      return `${provider} returned an error.`;
    case "unreachable":
      return `Hanger couldn't reach ${provider}.`;
    case "refused":
      return `${provider} declined to answer that.`;
    case "no_answer":
      return `${provider} ended without an answer.`;
    case "no_model":
      return NO_MODEL_LINE;
    case "unexpected_tool":
      return `Stopped because ${provider} tried a tool Hanger didn't offer.`;
    case "unreadable_answer":
      return "The answer didn't match the format Hanger accepts, so it isn't shown.";
    default:
      return FAILED_LINE;
  }
}

/** A failed reply the provider itself called busy (HTTP 503) or rate-limited (429). The runner has already tried
 *  once more by then, so this is the line for a second refusal; keyed on the status, not on the code, because a 503
 *  arrives as `provider_error`. A 429 promises nothing: it can be a daily quota that asking again will not lift. */
export function providerBusyLine(httpStatus: number, provider: string): string {
  return httpStatus === 429 ? `${provider} is limiting requests right now.` : `${provider} is busy right now. Trying again may work.`;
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
  search_skills: "Search for skills",
  propose_install_skill: "Ask to install a skill",
};
export const toolTitle = (tool: string) => TOOL_TITLES[tool] ?? "Reading Hanger";
/** A step's line: its title, and the words a search went out with when it has them ("Search for skills · terraform"). */
export const stepLine = (tool: string, detail?: string | null) => (detail ? `${toolTitle(tool)} · ${detail}` : toolTitle(tool));

// Signed by Karthik, 2026-11-28 (docs/plans/2026-11-28-phaseB-surface-layout.md).
export const MY_MACHINE = "My machine";
export const ASK_ABOUT_MACHINE = "Ask about my machine";
export const OPENS_ASK_BAR = "Opens the Ask bar";
export const ASK_OPEN_KEY = "⌘J";
export const ASK_NEW_CHAT_KEY = "⌘N";
export const ASK_SCROLL_BOTTOM_LABEL = "Scroll to bottom";
export const askAboutLine = (name: string) => `Ask about ${name}`;

// The Ask bar's suggested questions (askSuggestions.ts). Each is a question the Agent's tools can answer
// (mcp_server/strings.rs; the tool behind each is listed in the task 3 report).
export const ASK_Q_BROKEN = "What's broken?";
export const ASK_Q_BROKEN_MACHINE = "What's broken on this Mac?";
export const ASK_Q_FIX_FIRST = "What should I fix first?";
export const ASK_Q_UNPARSED = "Which files couldn't Hanger parse?";
export const ASK_Q_COSTLIEST_SERVERS = "Which MCP servers cost the most tokens?";
export const ASK_Q_SERVERS_OFF = "Which MCP servers are switched off?";
export const ASK_Q_SERVERS_SHARED = "Which MCP servers are set up in more than one engine?";
/** Where the Skills list's Find on GitHub row used to be: the way in to the Agent's skill search. Awaiting sign-off. */
export const ASK_Q_FIND_SKILL = "Which skills could I add?";
export const ASK_Q_ASSET_INTACT = "Is this still intact, or has it drifted?";
export const ASK_Q_ASSET_REMOVE = "Which engines would lose this if I remove it?";
export const ASK_Q_SERVER_ENGINES = "Which engines have this server switched on?";
export const ASK_Q_SERVER_TOOLS = "How many tools does it expose?";
export const ASK_Q_SERVER_COST = "What does this server cost in tokens?";
export const askQAssetReadBy = (noun: "skill" | "rule" | "subagent") => `Which engines read this ${noun}?`;
export const askQEngineServers = (engine: string) => `Which MCP servers does ${engine} have, and are they on?`;
export const askQEngineBroken = (engine: string) => `What's broken for ${engine}?`;
export const askQRepoUnparsed = (repo: string) => `Which files in ${repo} couldn't Hanger parse?`;

// The Ask bar (AskBarView.tsx). The placeholder is the same at rest and with a thread open.
export const ASK_PLACEHOLDER = "Ask about your setup, or ask Hanger to change it";
/** The field while a run is live: it stays editable, and Enter and Send wait for the run to end. */
export const ASK_LIVE_PLACEHOLDER = "Type your next question while this answers";
export const ASK_SEND_LABEL = "Send";
export const ASK_STOP_LABEL = "Stop";
export const ASK_NEW_CHAT_LABEL = "New chat";
export const ASK_EXPAND_LABEL = "Expand";
export const ASK_COLLAPSE_LABEL = "Collapse";
export const ASK_HISTORY_LABEL = "Recent chats";
export const ASK_ALL_SUGGESTIONS = "All suggestions";
export const ASK_NO_CHATS_LINE = "No chats to show";
export const ASK_TRY_AGAIN = "Try again";
export const ASK_TODAY = "Today";
export const ASK_YESTERDAY = "Yesterday";
export const askSubjectLine = (name: string) => `About ${name}`;
/** `Answer.shortened`: Hanger cut or dropped text to stay under its cap (ipc.md, AgentEvent Schema). */
export const ASK_SHORTENED_LINE = "Part of this answer was left out because it ran too long.";
export const ASK_THREAD_FAILED_LINE = "Hanger couldn't open that chat.";

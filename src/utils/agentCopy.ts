/**
 * Every string the Agent panel shows. The signed copy is "0.9.2 Agent providers
 * and AI keys: strings" > "The Agent screen" (with its "Kept as signed" and
 * "Retired" lists) and "Addendum: who asks" in docs/plans/2026-11-28-naming-round.md
 * (main checkout, added 2026-11-30); the older lines are that file's "P8 (track B)"
 * and the labels in docs/plans/2026-11-28-phaseB-surface-layout.md. Nothing here
 * is invented: a line the table lacks is a concern to report, not a string to add.
 * Names and providers are the backend's, never the model's text.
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
export const AGENT_ABOUT_LABEL = "About";
export const AGENT_PICKER_LABEL = "Run with";
export const AGENT_ASK = "Ask";
export const AGENT_CANCEL = "Cancel";
export const AGENT_QUESTION_PLACEHOLDER = "Ask about your engines, skills, rules or MCP servers";
export const AGENT_QUESTION_LABEL = "Question";

/** Signed (The Agent screen): no provider has a key. The button leads to Settings' AI keys section. */
export const NO_KEY_LINE = "Add an AI key in Settings to use the Agent.";
export const OPEN_SETTINGS_LABEL = "Open Settings";
/** Signed. `model` is the stored pick; with none stored the line names the provider alone (the "Using {Provider}."
 *  line the controller added to the naming-round addendum for Task 12; the run picks a default). */
export const readyLine = (model: string | null, provider: string) => (model === null ? `Using ${provider}.` : `Using ${model} from ${provider}.`);
export const EMPTY_CONVERSATION_TITLE = "Ask a question";
export const EMPTY_CONVERSATION_LINE = "The Agent answers from what Hanger has scanned on this Mac.";
/** Signed: the labels on the two sides of the conversation are `You` and `Agent` (`AGENT_LABEL`). */
export const YOU_LABEL = "You";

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
 *  arrives as `provider_error`. */
export function providerBusyLine(httpStatus: number, provider: string): string {
  return httpStatus === 429 ? `${provider} is limiting requests right now. Trying again may work.` : `${provider} is busy right now. Trying again may work.`;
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
export const ASK_PLACEHOLDER = "Ask anything";
/** The field while a run is live: it stays editable, and Enter and Send wait for the run to end. */
export const ASK_LIVE_PLACEHOLDER = "Type your next question while this answers";
export const ASK_SEND_LABEL = "Send";
export const ASK_STOP_LABEL = "Stop";
export const ASK_NEW_CHAT_LABEL = "New chat";
export const ASK_EXPAND_LABEL = "Expand";
export const ASK_COLLAPSE_LABEL = "Collapse";
export const ASK_HISTORY_LABEL = "Chat history";
export const ASK_ALL_SUGGESTIONS = "All suggestions";
export const ASK_NO_CHATS_LINE = "No chats yet";
export const ASK_TRY_AGAIN = "Try again";
export const ASK_TODAY = "Today";
export const ASK_YESTERDAY = "Yesterday";
export const askSubjectLine = (name: string) => `About ${name}`;
/** `Answer.shortened`: Hanger cut or dropped text to stay under its cap (ipc.md, AgentEvent Schema). */
export const ASK_SHORTENED_LINE = "Part of this answer was left out because it ran too long.";
export const ASK_THREAD_FAILED_LINE = "Hanger couldn't open that chat.";

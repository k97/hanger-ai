/**
 * What Hanger's agent commands send and receive: `get_agent_setup`,
 * `set_agent_provider`, `start_agent_run` and its `Channel<AgentEvent>`,
 * `cancel_agent_run` (docs/ipc.md entries 57, 58, 65, 66), and the thread
 * commands `list_agent_threads` and `get_agent_thread` (entries 67, 68).
 * Entry 56, `get_agent_readiness`, is gone.
 *
 * A hand-written mirror of `agent::run` (`Subject`), `agent::models`
 * (`AgentSetup`), `agent::event` (`AgentEvent`, `Outcome`) and `agent::answer`
 * (`Answer`, `Block`) and `agent::thread` (`ThreadSummary`, `ThreadTurn`).
 * Every Rust enum is a union on its serde tag. The
 * Channel's payload and the setup reply are parsed here, at the boundary, so a
 * shape the backend never sends cannot reach a component.
 */

import { AI_PROVIDERS, isState, type AiProvider, type KeyState } from "../utils/aiKeysClient";

export type Subject =
  | { kind: "machine" }
  | { kind: "engine"; engine_id: string }
  | { kind: "asset"; asset_id: string };

/** Blocks carry ids, never names: the UI resolves the names from the backend. */
export type Block =
  | { kind: "text"; text: string }
  | { kind: "asset"; asset_id: string }
  | { kind: "engine"; engine_id: string }
  | { kind: "proposal"; proposal_id: string };

export interface Answer {
  blocks: Block[];
  /** Text was cut, or a block dropped, for lack of room. Rust sends the key only when true; absent reads as false. */
  shortened: boolean;
}

export type Outcome =
  | { kind: "answered" }
  | { kind: "tokens_reached" }
  | { kind: "turns_reached" }
  | { kind: "cancelled" }
  | { kind: "timed_out" }
  | { kind: "failed"; code: string; detail?: ProviderDetail };

/** What the provider said about a failed reply, already cleaned in Rust: the key and key-shaped
 *  strings are gone and each text is at most 200 characters. Absent when no reply was read
 *  (`unreachable`, a refusal, the MCP child's own codes). Show it as plain text. */
export interface ProviderDetail {
  http_status: number;
  /** The provider's own error status or type, or a reply's finish reason. */
  status?: string;
  message?: string;
}

export type AgentEvent =
  | { kind: "started"; run_id: string }
  /** Hanger's own tool name. `detail` is a search's words as Hanger sent them: model text, but only the person's own
   *  words, checked in Rust (docs/ipc.md entry 57). Draw it as text. */
  | { kind: "tool_called"; tool: string; detail?: string }
  | { kind: "proposal_filed"; proposal_id: string }
  | { kind: "answered"; answer: Answer }
  | { kind: "finished"; outcome: Outcome; turns: number | null; tokens: number | null };

/** One row of the history list (docs/ipc.md entry 67), mapped from snake_case. */
export interface ThreadSummary {
  threadId: string;
  title: string;
  startedMs: number;
}

/** One turn of a reopened thread (entry 68): what a finished run kept, in the shape the run's events build. */
export interface ThreadTurn {
  runId: string;
  question: string;
  toolCalls: string[];
  answer: Answer | null;
  outcome: Outcome;
}

/** `get_agent_setup`'s `Err` when the store holding the preferences will not open. */
export const SETTINGS_UNREADABLE = "settings_unreadable";

/** What `openThread` rejects with when `get_agent_thread` answers with a shape the backend never builds. */
export const THREAD_UNREADABLE = "thread_unreadable";

/** What `get_agent_setup` answers (docs/ipc.md entry 66): where each provider's key comes from
 *  (never the key), the model stored for it, the provider a run would use, and whether one is live. */
export interface AgentSetup {
  providers: { provider: AiProvider; state: KeyState; model: string | null }[];
  selected: AiProvider | null;
  busy: boolean;
}

/** `start_agent_run`'s `Err` strings (docs/ipc.md entry 57), plus `unknown`
 *  for any string the document does not list. */
export const START_ERROR_CODES = [
  "empty_question",
  "question_too_long",
  "settings_unreadable",
  "busy",
  "no_key",
  "no_model",
  "authentication_failed",
  "rate_limited",
  "provider_error",
  "unreachable",
  "unknown_engine",
  "not_found",
  "not_scanned_yet",
  "store_unreadable",
  "not_saved",
  "no_executable",
  "bad_thread",
] as const;
export type StartErrorCode = (typeof START_ERROR_CODES)[number] | "unknown";

export function startErrorCode(err: unknown): StartErrorCode {
  return START_ERROR_CODES.find((c) => c === err) ?? "unknown";
}

type Rec = Record<string, unknown>;
const isRec = (v: unknown): v is Rec => typeof v === "object" && v !== null && !Array.isArray(v);
const isStr = (v: unknown): v is string => typeof v === "string";
const isNumOrNull = (v: unknown): v is number | null => v === null || (typeof v === "number" && Number.isFinite(v));

function parseBlock(v: unknown): Block | null {
  if (!isRec(v)) return null;
  switch (v.kind) {
    case "text":
      return isStr(v.text) ? { kind: "text", text: v.text } : null;
    case "asset":
      return isStr(v.asset_id) ? { kind: "asset", asset_id: v.asset_id } : null;
    case "engine":
      return isStr(v.engine_id) ? { kind: "engine", engine_id: v.engine_id } : null;
    case "proposal":
      return isStr(v.proposal_id) ? { kind: "proposal", proposal_id: v.proposal_id } : null;
    default:
      return null;
  }
}

function parseDetail(v: unknown): { detail?: ProviderDetail } {
  if (!isRec(v) || typeof v.http_status !== "number" || !Number.isFinite(v.http_status)) return {};
  return {
    detail: {
      http_status: v.http_status,
      ...(isStr(v.status) ? { status: v.status } : {}),
      ...(isStr(v.message) ? { message: v.message } : {}),
    },
  };
}

function parseOutcome(v: unknown): Outcome | null {
  if (!isRec(v)) return null;
  switch (v.kind) {
    case "answered":
    case "tokens_reached":
    case "turns_reached":
    case "cancelled":
    case "timed_out":
      return { kind: v.kind };
    case "failed":
      if (!isStr(v.code)) return null;
      return { kind: "failed", code: v.code, ...parseDetail(v.detail) };
    default:
      return null;
  }
}

/** `null` for an answer with one bad block, or a `shortened` that is present and not a boolean. */
function parseAnswer(v: unknown): Answer | null {
  if (!isRec(v) || !Array.isArray(v.blocks)) return null;
  if (v.shortened !== undefined && typeof v.shortened !== "boolean") return null;
  const blocks = v.blocks.map(parseBlock);
  return blocks.every((b) => b !== null) ? { blocks, shortened: v.shortened === true } : null;
}

/** `null` for anything that is not an event the backend sends, so an unknown
 *  kind is dropped and never half-drawn. An answer with one bad block is
 *  dropped whole: Rust validated it as a unit. */
export function parseAgentEvent(v: unknown): AgentEvent | null {
  if (!isRec(v)) return null;
  switch (v.kind) {
    case "started":
      return isStr(v.run_id) ? { kind: "started", run_id: v.run_id } : null;
    case "tool_called":
      if (!isStr(v.tool)) return null;
      // Rust sends at most 80 characters; a longer or non-text detail is not one it built, so only the call is kept.
      return isStr(v.detail) && v.detail.length <= 200 ? { kind: "tool_called", tool: v.tool, detail: v.detail } : { kind: "tool_called", tool: v.tool };
    case "proposal_filed":
      return isStr(v.proposal_id) ? { kind: "proposal_filed", proposal_id: v.proposal_id } : null;
    case "answered": {
      const answer = parseAnswer(v.answer);
      return answer ? { kind: "answered", answer } : null;
    }
    case "finished": {
      const outcome = parseOutcome(v.outcome);
      return outcome && isNumOrNull(v.turns) && isNumOrNull(v.tokens)
        ? { kind: "finished", outcome, turns: v.turns, tokens: v.tokens }
        : null;
    }
    default:
      return null;
  }
}

/** `null` for a reply the backend does not build: three providers in order, a stored model that is text or
 *  null, and a pick that is null or a provider holding a key. */
export function parseAgentSetup(v: unknown): AgentSetup | null {
  if (!isRec(v) || typeof v.busy !== "boolean" || !Array.isArray(v.providers) || v.providers.length !== AI_PROVIDERS.length) return null;
  const providers: AgentSetup["providers"] = [];
  for (const [i, row] of v.providers.entries()) {
    const provider = AI_PROVIDERS[i];
    if (!isRec(row) || row.provider !== provider || !isState(row.state)) return null;
    if (row.model !== null && !isStr(row.model)) return null;
    providers.push({ provider, state: row.state, model: row.model });
  }
  if (v.selected === null) return { providers, selected: null, busy: v.busy };
  const held = providers.find((p) => p.provider === v.selected);
  return held && held.state !== "none" ? { providers, selected: held.provider, busy: v.busy } : null;
}

/** `list_agent_threads`' reply: `[]` for anything but an array, and a row the backend never builds is dropped
 *  (the list is only a way back in, so a bad row costs one entry). */
export function parseThreadList(v: unknown): ThreadSummary[] {
  if (!Array.isArray(v)) return [];
  return v.flatMap((row) =>
    isRec(row) && isStr(row.thread_id) && isStr(row.title) && typeof row.started_ms === "number" && Number.isFinite(row.started_ms)
      ? [{ threadId: row.thread_id, title: row.title, startedMs: row.started_ms }]
      : [],
  );
}

function parseThreadTurn(v: unknown): ThreadTurn | null {
  if (!isRec(v) || !isStr(v.run_id) || !isStr(v.question) || !Array.isArray(v.tool_calls) || !v.tool_calls.every(isStr)) return null;
  const outcome = parseOutcome(v.outcome);
  const answer = v.answer === null ? null : parseAnswer(v.answer);
  if (!outcome || (v.answer !== null && !answer)) return null;
  return { runId: v.run_id, question: v.question, toolCalls: v.tool_calls, answer, outcome };
}

/** `get_agent_thread`'s reply, whole or `null`: a turn dropped from the middle would show a conversation that
 *  never happened, so one bad turn spoils the thread. */
export function parseThreadTurns(v: unknown): ThreadTurn[] | null {
  if (!Array.isArray(v)) return null;
  const turns = v.map(parseThreadTurn);
  return turns.every((t) => t !== null) ? turns : null;
}

/**
 * What Hanger's agent commands send and receive: `get_agent_readiness`,
 * `start_agent_run` and its `Channel<AgentEvent>`, `cancel_agent_run`
 * (docs/ipc.md entries 56 to 58).
 *
 * A hand-written mirror of `agent::run` (`Subject`, `AgentReadiness`),
 * `agent::event` (`AgentEvent`, `Outcome`) and `agent::answer` (`Answer`,
 * `Block`). Every Rust enum is a union on its serde tag. The Channel's
 * payload and the readiness reply are parsed here, at the boundary, so a
 * shape the backend never sends cannot reach a component.
 */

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
}

export type Outcome =
  | { kind: "answered" }
  | { kind: "tokens_reached" }
  | { kind: "turns_reached" }
  | { kind: "cancelled" }
  | { kind: "timed_out" }
  | { kind: "failed"; code: string };

export type AgentEvent =
  | { kind: "started"; run_id: string }
  /** Hanger's own tool name, never the model's text. */
  | { kind: "tool_called"; tool: string }
  | { kind: "proposal_filed"; proposal_id: string }
  | { kind: "answered"; answer: Answer }
  | { kind: "finished"; outcome: Outcome; turns: number | null; tokens: number | null };

/** What asking the engine for its version came to (docs/ipc.md entry 56).
 *  `unknown` is a timeout or an unreadable answer, never "too old". */
export type VersionCheck = { kind: "known"; version: string; ok: boolean } | { kind: "unknown" };

/** Whether the engine is signed in with a subscription; `unknown` is a sign-in
 *  command that gave no result in time, never "no". */
export type Subscription = "yes" | "no" | "unknown";

/** A readiness with nothing to report beyond whether a run is live: no engine
 *  picked, or the pick is not installed (`readiness` returns early). Nothing
 *  was asked, so `version` and `subscription` are `null`. */
interface Unreached {
  installed: false;
  version: null;
  key: "none";
  subscription: null;
  busy: boolean;
}

/** `get_agent_readiness`'s `Err` when the store holding the engine pick will not open. */
export const SETTINGS_UNREADABLE = "settings_unreadable";

export type AgentReadiness =
  | ({ engine_id: null } & Unreached)
  | ({ engine_id: string } & Unreached)
  | {
      engine_id: string;
      installed: true;
      version: VersionCheck;
      key: "shell" | "none";
      subscription: Subscription;
      busy: boolean;
    };

/** `start_agent_run`'s `Err` strings (docs/ipc.md entry 57), plus `unknown`
 *  for any string the document does not list. */
export const START_ERROR_CODES = [
  "empty_question",
  "question_too_long",
  "no_engine",
  "not_installed",
  "needs_update",
  "version_unknown",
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
      return isStr(v.code) ? { kind: "failed", code: v.code } : null;
    default:
      return null;
  }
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
      return isStr(v.tool) ? { kind: "tool_called", tool: v.tool } : null;
    case "proposal_filed":
      return isStr(v.proposal_id) ? { kind: "proposal_filed", proposal_id: v.proposal_id } : null;
    case "answered": {
      if (!isRec(v.answer) || !Array.isArray(v.answer.blocks)) return null;
      const blocks = v.answer.blocks.map(parseBlock);
      return blocks.every((b) => b !== null) ? { kind: "answered", answer: { blocks } } : null;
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

function parseVersion(v: unknown): VersionCheck | null {
  if (!isRec(v)) return null;
  if (v.kind === "unknown") return { kind: "unknown" };
  return v.kind === "known" && isStr(v.version) && typeof v.ok === "boolean" ? { kind: "known", version: v.version, ok: v.ok } : null;
}

/** `null` for a reply that is not one of the shapes `readiness` builds. */
export function parseReadiness(v: unknown): AgentReadiness | null {
  if (!isRec(v) || typeof v.busy !== "boolean") return null;
  const { engine_id, installed, version, key, subscription, busy } = v;
  if (engine_id !== null && !isStr(engine_id)) return null;
  if (installed === false) {
    const empty = version === null && key === "none" && subscription === null;
    return empty ? { engine_id, installed, version, key, subscription, busy } : null;
  }
  const checked = parseVersion(version);
  if (
    installed === true &&
    isStr(engine_id) &&
    checked !== null &&
    (key === "shell" || key === "none") &&
    (subscription === "yes" || subscription === "no" || subscription === "unknown")
  ) {
    return { engine_id, installed, version: checked, key, subscription, busy };
  }
  return null;
}

/**
 * The streaming `AgentEvent` frames as the backend's serde produces them (plan section 5,
 * docs/plans/2026-12-01-ask-streaming-and-ai-elements.md): raw snake_case JSON, typed `unknown`, so a test sends
 * them through `parseAgentEvent` or the Channel the way the wire does and can never hand the reducer a shape its
 * producer does not build. This is the ONE place those shapes are written down for the webview's tests; a test
 * that needs a frame takes it from here and does not spell a second copy.
 *
 * Written from section 5, not recorded: the Rust producer is built in parallel, and these are reconciled against
 * its `event.rs` when the two branches meet. Where section 5 is silent the narrowest reading is used, and it is
 * named beside the frame.
 */

export const started = (run_id = "run-1"): unknown => ({ kind: "started", run_id });
/** `turn` counts replies from 1; a retry of the same request is not a new turn. */
export const turnStarted = (turn: number): unknown => ({ kind: "turn_started", turn });
/** Coalesced preview text of one turn: already through the backend's `clean_text`, and never empty. */
export const textDelta = (turn: number, text: string): unknown => ({ kind: "text_delta", turn, text });
export const toolCalled = (tool: string): unknown => ({ kind: "tool_called", tool });
/** `ok` is `!is_error`; no result text ever rides. */
export const toolFinished = (tool: string, ok: boolean, ms: number): unknown => ({ kind: "tool_finished", tool, ok, ms });
/** `calls` counts Hanger tools run for that reply, never `submit_answer`. */
export const turnEnded = (turn: number, calls: number): unknown => ({ kind: "turn_ended", turn, calls });
/** Rust sends `shortened` only when true; this builder leaves the key out otherwise. */
export const answered = (blocks: unknown[], shortened = false): unknown => ({ kind: "answered", answer: { blocks, ...(shortened ? { shortened: true } : {}) } });
export const finished = (outcome: unknown, turns: number | null, tokens: number | null, ttft_ms: number | null, worked_ms: number): unknown => ({
  kind: "finished",
  outcome,
  turns,
  tokens,
  ttft_ms,
  worked_ms,
});

export const textBlock = (text: string): unknown => ({ kind: "text", text });
export const engineBlock = (engine_id: string): unknown => ({ kind: "engine", engine_id });

/** The shape of a reply with no tool calls: prose in one turn, then `submit_answer` carrying the same text (contract F). */
export const PROSE_ANSWER = "Two engines read it. Claude Code and Codex.";

/** A tool-using first reply that narrated, then a final reply in contract F. Every frame is in the order section 5 sends it. */
export const NARRATED_THEN_ANSWER: unknown[] = [
  started(),
  turnStarted(1),
  textDelta(1, "Let me check the engines."),
  toolCalled("list_engines"),
  toolFinished("list_engines", true, 42),
  turnEnded(1, 1),
  turnStarted(2),
  textDelta(2, "Two engines read it."),
  textDelta(2, " Claude Code and Codex."),
  turnEnded(2, 0),
  answered([textBlock(PROSE_ANSWER), engineBlock("claude-code")]),
  finished({ kind: "answered" }, 2, 1500, 820, 4200),
];

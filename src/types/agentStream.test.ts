import { describe, it, expect } from "vitest";
import { parseAgentEvent, parseThreadTurns } from "./agent";
import { NARRATED_THEN_ANSWER, answered, finished, textBlock, textDelta, toolFinished, turnEnded, turnStarted } from "../__tests__/fixtures/agentStreamEvents";

// The streaming kinds of plan section 5, read at the boundary. Every frame is built by the fixtures file,
// which writes the producer's raw JSON, never by a typed literal.

describe("parseAgentEvent, the streaming kinds", () => {
  it("reads every frame of a streamed run in the order the backend sends it", () => {
    const kinds = NARRATED_THEN_ANSWER.map((raw) => parseAgentEvent(raw)?.kind);
    expect(kinds).toEqual(["started", "turn_started", "text_delta", "tool_called", "tool_finished", "turn_ended", "turn_started", "text_delta", "text_delta", "turn_ended", "answered", "finished"]);
  });

  it("reads each new kind into its fields", () => {
    expect(parseAgentEvent(turnStarted(2))).toEqual({ kind: "turn_started", turn: 2 });
    expect(parseAgentEvent(textDelta(1, "Hi\n\nthere"))).toEqual({ kind: "text_delta", turn: 1, text: "Hi\n\nthere" });
    expect(parseAgentEvent(toolFinished("reach", false, 7))).toEqual({ kind: "tool_finished", tool: "reach", ok: false, ms: 7 });
    expect(parseAgentEvent(turnEnded(3, 0))).toEqual({ kind: "turn_ended", turn: 3, calls: 0 });
  });

  it("reads the two figures a finished event gains, a null ttft_ms included", () => {
    expect(parseAgentEvent(finished({ kind: "answered" }, 2, 900, 640, 3100))).toEqual({
      kind: "finished",
      outcome: { kind: "answered" },
      turns: 2,
      tokens: 900,
      ttft_ms: 640,
      worked_ms: 3100,
    });
    expect(parseAgentEvent(finished({ kind: "answered" }, 1, null, null, 0))).toMatchObject({ ttft_ms: null, worked_ms: 0 });
  });

  it("still reads a finished event from a backend that does not send the two figures yet, and leaves them absent", () => {
    // Today's producer. A parser that required them would drop every finish and leave the run on "running" for good.
    const old = parseAgentEvent({ kind: "finished", outcome: { kind: "answered" }, turns: 1, tokens: 5 });
    expect(old).toEqual({ kind: "finished", outcome: { kind: "answered" }, turns: 1, tokens: 5 });
    expect(old).not.toHaveProperty("worked_ms");
  });

  it("drops a turn that is not a whole number from 1", () => {
    for (const turn of [0, -1, 1.5, "1", null, undefined]) {
      expect(parseAgentEvent({ kind: "turn_started", turn }), `turn_started ${String(turn)}`).toBeNull();
      expect(parseAgentEvent({ kind: "text_delta", turn, text: "x" }), `text_delta ${String(turn)}`).toBeNull();
      expect(parseAgentEvent({ kind: "turn_ended", turn, calls: 0 }), `turn_ended ${String(turn)}`).toBeNull();
    }
  });

  it("drops a text_delta whose text is missing or not text", () => {
    expect(parseAgentEvent({ kind: "text_delta", turn: 1 })).toBeNull();
    expect(parseAgentEvent({ kind: "text_delta", turn: 1, text: 4 })).toBeNull();
  });

  it("drops a tool_finished with ok that is not a boolean, an ms that is not a whole non-negative number, or no tool", () => {
    expect(parseAgentEvent({ kind: "tool_finished", tool: "t", ok: "yes", ms: 1 })).toBeNull();
    expect(parseAgentEvent({ kind: "tool_finished", tool: "t", ok: true, ms: -1 })).toBeNull();
    expect(parseAgentEvent({ kind: "tool_finished", tool: "t", ok: true, ms: 1.5 })).toBeNull();
    expect(parseAgentEvent({ kind: "tool_finished", ok: true, ms: 1 })).toBeNull();
  });

  it("drops a turn_ended whose calls is negative or fractional", () => {
    expect(parseAgentEvent({ kind: "turn_ended", turn: 1, calls: -1 })).toBeNull();
    expect(parseAgentEvent({ kind: "turn_ended", turn: 1, calls: 0.5 })).toBeNull();
    expect(parseAgentEvent({ kind: "turn_ended", turn: 1 })).toBeNull();
  });

  it("drops a finished event whose new figures are present and wrong", () => {
    const base = { kind: "finished", outcome: { kind: "answered" }, turns: 1, tokens: 1 };
    expect(parseAgentEvent({ ...base, worked_ms: "4" })).toBeNull();
    expect(parseAgentEvent({ ...base, worked_ms: null })).toBeNull();
    expect(parseAgentEvent({ ...base, worked_ms: -5 })).toBeNull();
    expect(parseAgentEvent({ ...base, worked_ms: 5, ttft_ms: "1" })).toBeNull();
    expect(parseAgentEvent({ ...base, worked_ms: 5, ttft_ms: -1 })).toBeNull();
  });

  it("keeps the answer's own parsing: one bad block drops the whole event", () => {
    expect(parseAgentEvent(answered([textBlock("x"), { kind: "table" }]))).toBeNull();
  });
});

describe("parseThreadTurns, worked_ms", () => {
  const turn = (extra: Record<string, unknown>) => ({ run_id: "r", question: "q", tool_calls: [], answer: null, outcome: { kind: "cancelled" }, ...extra });

  it("reads the time a stored turn took, and leaves it out when the file has none", () => {
    expect(parseThreadTurns([turn({ worked_ms: 12400 })])?.[0]).toMatchObject({ workedMs: 12400 });
    expect(parseThreadTurns([turn({ worked_ms: null })])?.[0]).not.toHaveProperty("workedMs");
    // An older file: the field was never written.
    expect(parseThreadTurns([turn({})])?.[0]).not.toHaveProperty("workedMs");
  });

  it("spoils the thread for a worked_ms that is present and not a non-negative whole number", () => {
    expect(parseThreadTurns([turn({ worked_ms: "9" })])).toBeNull();
    expect(parseThreadTurns([turn({ worked_ms: -1 })])).toBeNull();
  });
});

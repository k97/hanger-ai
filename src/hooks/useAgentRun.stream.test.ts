// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, renderHook } from "@testing-library/react";
import { reduceRun, useAgentRun, type RunState } from "./useAgentRun";
import type { AgentSetup, Subject } from "../types/agent";
import { parseAgentEvent } from "../types/agent";
import {
  NARRATED_THEN_ANSWER,
  PROSE_ANSWER,
  answered,
  engineBlock,
  finished,
  started,
  textBlock,
  textDelta,
  toolCalled,
  toolFinished,
  turnEnded,
  turnStarted,
} from "../__tests__/fixtures/agentStreamEvents";

// The streaming kinds, reduced (T2b.11 of docs/plans/2026-12-01-ask-streaming-and-ai-elements.md). Every event
// goes through the Channel as raw JSON from the fixtures file, so the reducer is only ever given what
// `parseAgentEvent` lets through. Whether a frame is painted once per animation frame is a claim about the
// browser; here `requestAnimationFrame` is a queue the test drains by hand, which proves the hook asks for one
// frame and applies the batch in it, not that a screen was repainted once.

const invoke = vi.fn();
let channel: { onmessage: (raw: unknown) => void } | null = null;
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: unknown) => invoke(cmd, args),
  Channel: class {
    onmessage: (raw: unknown) => void = () => {};
    constructor() {
      // eslint-disable-next-line @typescript-eslint/no-this-alias
      channel = this;
    }
  },
}));

const READY: AgentSetup = {
  providers: [
    { provider: "anthropic", state: "keychain", model: "model-a" },
    { provider: "openai", state: "none", model: null },
    { provider: "gemini", state: "none", model: null },
  ],
  selected: "anthropic",
  auto: false,
  busy: false,
};
const MACHINE: Subject = { kind: "machine" };

let frames: Map<number, FrameRequestCallback>;
let nextFrame: number;
const drainFrames = () =>
  act(() => {
    const due = [...frames.entries()];
    frames.clear();
    for (const [, cb] of due) cb(0);
  });
const emit = (raw: unknown) => act(() => channel!.onmessage(raw));
const emitAll = (raws: unknown[]) => raws.forEach(emit);

beforeEach(() => {
  invoke.mockReset();
  channel = null;
  frames = new Map();
  nextFrame = 0;
  vi.stubGlobal("requestAnimationFrame", (cb: FrameRequestCallback) => {
    frames.set(++nextFrame, cb);
    return nextFrame;
  });
  vi.stubGlobal("cancelAnimationFrame", (id: number) => void frames.delete(id));
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "get_agent_setup") return READY;
    if (cmd === "start_agent_run") return "run-1";
    return null;
  });
});
afterEach(() => vi.unstubAllGlobals());

async function asked() {
  const view = renderHook(() => useAgentRun());
  await act(async () => {
    await view.result.current.refreshSetup();
  });
  await act(async () => {
    await view.result.current.ask("which engines read it?", MACHINE);
  });
  return view;
}
const run = (view: Awaited<ReturnType<typeof asked>>) => view.result.current.turns[view.result.current.turns.length - 1].run;
const preview = (view: Awaited<ReturnType<typeof asked>>) => {
  const r = run(view);
  return r.phase === "running" ? r.preview : undefined;
};

describe("reduceRun, the streaming kinds, in order", () => {
  const reduce = (events: unknown[], from: RunState = { phase: "starting" }) =>
    events.reduce<RunState>((state, raw) => {
      const event = parseAgentEvent(raw);
      if (!event) throw new Error(`the fixture frame did not parse: ${JSON.stringify(raw)}`);
      return reduceRun(state, event);
    }, from);

  it("opens a preview at the first text of a turn and appends the rest of that turn to it", () => {
    const s = reduce([started(), turnStarted(1), textDelta(1, "Two engines"), textDelta(1, " read it.")]);
    expect(s).toMatchObject({ phase: "running", preview: { turn: 1, text: "Two engines read it." } });
  });

  it("keeps the line breaks the backend sent, so a paragraph does not collapse", () => {
    const s = reduce([started(), textDelta(1, "One.\n\n"), textDelta(1, "Two.")]);
    expect(s).toMatchObject({ preview: { text: "One.\n\nTwo." } });
  });

  it("replaces an earlier turn's preview when a later turn's text starts (a nudged reply)", () => {
    const s = reduce([started(), textDelta(1, "I will check."), turnEnded(1, 0), turnStarted(2), textDelta(2, "Here is the answer.")]);
    expect(s).toMatchObject({ preview: { turn: 2, text: "Here is the answer." } });
  });

  it("keeps a turn that ended with no tool calls as the preview: it may be the answer", () => {
    const s = reduce([started(), textDelta(1, "Two engines read it."), turnEnded(1, 0)]);
    expect(s).toMatchObject({ preview: { text: "Two engines read it." } });
    expect((s as { narration?: unknown[] }).narration ?? []).toEqual([]);
  });

  it("moves a turn that ran tools into the steps group, where it sat among the tool calls", () => {
    const s = reduce([started(), toolCalled("find_assets"), textDelta(2, "Now the engines."), toolCalled("reach"), toolFinished("reach", true, 9), turnEnded(2, 1)]);
    expect(s).toMatchObject({ toolCalls: ["find_assets", "reach"] });
    expect((s as { preview?: unknown }).preview).toBeUndefined();
    // It began after one tool call and before the other: that is where the group draws it.
    expect((s as { narration?: unknown[] }).narration).toEqual([{ at: 1, text: "Now the engines." }]);
  });

  it("does not file a narration that is only whitespace", () => {
    const s = reduce([started(), textDelta(1, " \n"), toolCalled("reach"), turnEnded(1, 1)]);
    expect((s as { narration?: unknown[] }).narration ?? []).toEqual([]);
  });

  it("leaves the preview alone for an end of a turn it does not hold", () => {
    const s = reduce([started(), textDelta(2, "Second."), turnEnded(1, 3)]);
    expect(s).toMatchObject({ preview: { turn: 2, text: "Second." } });
  });

  it("replaces the preview with the validated answer in the same step, never appending", () => {
    const s = reduce([started(), textDelta(1, PROSE_ANSWER), turnEnded(1, 0), answered([textBlock(PROSE_ANSWER), engineBlock("claude-code")])]);
    expect((s as { preview?: unknown }).preview).toBeUndefined();
    expect(s).toMatchObject({ answer: { blocks: [{ kind: "text", text: PROSE_ANSWER }, { kind: "engine", engine_id: "claude-code" }] } });
  });

  it("shows the validated text and not the preview's when the model rephrased it in the call", () => {
    const s = reduce([started(), textDelta(1, "Roughly two."), answered([textBlock("Exactly two engines.")])]);
    expect(s).toMatchObject({ answer: { blocks: [{ text: "Exactly two engines." }] } });
    expect(JSON.stringify(s)).not.toContain("Roughly two.");
  });

  it("keeps the prose a text-less call arrives with, because the answer already carries it", () => {
    // Ruling 13: the backend leads the validated answer with the reply's prose, so the replace is all there is to do.
    const s = reduce([started(), textDelta(1, "Claude Code reads it."), turnEnded(1, 0), answered([textBlock("Claude Code reads it."), engineBlock("claude-code")])]);
    expect(s).toMatchObject({ answer: { blocks: [{ kind: "text", text: "Claude Code reads it." }, { kind: "engine" }] } });
  });

  it("ignores text that arrives after the answer", () => {
    const s = reduce([started(), answered([textBlock("Done.")]), textDelta(2, "late")]);
    expect((s as { preview?: unknown }).preview).toBeUndefined();
  });

  it.each([
    ["cancelled", { kind: "cancelled" }],
    ["failed", { kind: "failed", code: "unreachable" }],
    ["timed out", { kind: "timed_out" }],
    ["tokens reached", { kind: "tokens_reached" }],
    ["turns reached", { kind: "turns_reached" }],
  ])("drops the preview of a run that ends %s, and keeps no answer", (_label, outcome) => {
    const s = reduce([started(), textDelta(1, "Half an answ"), finished(outcome, 1, null, 300, 900)]);
    expect(s).toMatchObject({ phase: "finished", answer: null });
    expect(JSON.stringify(s)).not.toContain("Half an answ");
  });

  it("keeps the steps group's narration when the run finishes, and not the preview", () => {
    const s = reduce(NARRATED_THEN_ANSWER);
    expect(s).toMatchObject({ phase: "finished", toolCalls: ["list_engines"], narration: [{ at: 0, text: "Let me check the engines." }] });
    expect((s as { preview?: unknown }).preview).toBeUndefined();
  });

  it("reads turn_started and tool_finished without changing the run", () => {
    const base = reduce([started(), textDelta(1, "x")]);
    expect(reduce([turnStarted(2)], base)).toBe(base);
    expect(reduce([toolFinished("reach", false, 3)], base)).toBe(base);
  });
});

describe("the hook, applying text once a frame", () => {
  it("holds deltas until the frame and applies them together", async () => {
    const view = await asked();
    emit(started());
    emit(turnStarted(1));
    emit(textDelta(1, "Two "));
    emit(textDelta(1, "engines "));
    emit(textDelta(1, "read it."));
    expect(preview(view)).toBeUndefined();
    expect(frames.size).toBe(1);
    drainFrames();
    expect(preview(view)).toEqual({ turn: 1, text: "Two engines read it.", at: 0 });
  });

  it("applies waiting text before the event that follows it, so narration is filed where it was said", async () => {
    const view = await asked();
    // All three arrive inside one frame: the text, the call that followed it, and the end of that reply.
    emitAll([started(), textDelta(1, "Let me check."), toolCalled("list_engines"), turnEnded(1, 1)]);
    expect(preview(view)).toBeUndefined();
    expect(run(view)).toMatchObject({ narration: [{ at: 0, text: "Let me check." }], toolCalls: ["list_engines"] });
    drainFrames();
    expect(preview(view)).toBeUndefined();
  });

  it("cannot bring the preview back with a frame that lands after the answer", async () => {
    const view = await asked();
    emitAll([started(), textDelta(1, "Two engines read it."), answered([textBlock(PROSE_ANSWER)])]);
    expect(preview(view)).toBeUndefined();
    const r = run(view);
    expect(r).toMatchObject({ phase: "running", answer: { blocks: [{ text: PROSE_ANSWER }] } });
    // The frame that was asked for is now a no-op: it cannot bring the preview back.
    drainFrames();
    expect(preview(view)).toBeUndefined();
  });

  it("cannot bring the preview back with a frame that lands after a stop", async () => {
    const view = await asked();
    emitAll([started(), textDelta(1, "Half an answ"), finished({ kind: "cancelled" }, 1, null, 120, 800)]);
    drainFrames();
    expect(run(view)).toMatchObject({ phase: "finished", outcome: { kind: "cancelled" }, answer: null });
    expect(JSON.stringify(run(view))).not.toContain("Half an answ");
  });

  it("measures the run by the backend's worked_ms when it sends one, and by arrival times when it does not", async () => {
    vi.useFakeTimers();
    try {
      const view = await asked();
      vi.setSystemTime(1_000);
      emit(started());
      vi.setSystemTime(8_000);
      emit(finished({ kind: "answered" }, 1, 10, null, 3_100));
      expect(view.result.current.turns[0].workedMs).toBe(3_100);
      await act(async () => {
        await view.result.current.ask("again", MACHINE);
      });
      vi.setSystemTime(10_000);
      emit(started());
      vi.setSystemTime(12_500);
      emit({ kind: "finished", outcome: { kind: "answered" }, turns: 1, tokens: 1 });
      expect(view.result.current.turns[1].workedMs).toBe(2_500);
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("the hook, a thread that moves", () => {
  it("shows no preview on the next question, after a stop", async () => {
    const view = await asked();
    emitAll([started(), textDelta(1, "Half an answ"), finished({ kind: "cancelled" }, 1, null, 120, 800)]);
    await act(async () => {
      await view.result.current.ask("again", MACHINE);
    });
    emit(started("run-2"));
    expect(view.result.current.turns).toHaveLength(2);
    expect(run(view)).toMatchObject({ phase: "running" });
    expect(preview(view)).toBeUndefined();
    expect(JSON.stringify(view.result.current.turns[0].run)).not.toContain("Half an answ");
  });

  it("holds no preview after New chat", async () => {
    const view = await asked();
    emitAll([started(), textDelta(1, PROSE_ANSWER), answered([textBlock(PROSE_ANSWER)]), finished({ kind: "answered" }, 1, 5, 100, 400)]);
    act(() => void view.result.current.newThread());
    expect(view.result.current.turns).toEqual([]);
  });

  it("opens a stored thread with its measured time and no preview", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_agent_setup") return READY;
      if (cmd === "get_agent_thread")
        return [{ run_id: "old", question: "q", tool_calls: ["reach"], answer: { blocks: [{ kind: "text", text: "a" }] }, outcome: { kind: "answered" }, worked_ms: 12_400 }];
      return null;
    });
    const view = renderHook(() => useAgentRun());
    await act(async () => {
      await view.result.current.openThread("7f0e6d8a-0000-4000-8000-000000000001");
    });
    expect(view.result.current.turns[0]).toMatchObject({ workedMs: 12_400 });
    expect(view.result.current.turns[0].run).toMatchObject({ phase: "finished", toolCalls: ["reach"] });
    expect((view.result.current.turns[0].run as { preview?: unknown }).preview).toBeUndefined();
  });
});

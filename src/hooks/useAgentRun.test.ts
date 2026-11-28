// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { renderHook, act } from "@testing-library/react";
import { useAgentRun, reduceRun, type RunState } from "./useAgentRun";
import type { AgentReadiness, Subject } from "../types/agent";

// A unit-level mock of the Tauri API: logic only, not UI evidence.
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

const READY: AgentReadiness = {
  engine_id: "claude-code",
  installed: true,
  version: "2.1.340",
  version_ok: true,
  key: "shell",
  signed_in_with_subscription: false,
  busy: false,
};
const MACHINE: Subject = { kind: "machine" };
const calls = (cmd: string) => invoke.mock.calls.filter(([c]) => c === cmd);
const emit = (raw: unknown) => act(() => channel!.onmessage(raw));
const flush = () => act(async () => {});

function backend(over: Record<string, () => unknown> = {}) {
  invoke.mockImplementation(async (cmd: string) => {
    if (over[cmd]) return over[cmd]();
    if (cmd === "get_agent_readiness") return READY;
    if (cmd === "start_agent_run") return "run-1";
    return null;
  });
}

beforeEach(() => {
  invoke.mockReset();
  channel = null;
  backend();
});
afterEach(() => vi.useRealTimers());

describe("readiness", () => {
  it("is asked once on mount and again when the subject changes, nowhere else", async () => {
    const { result, rerender } = renderHook(({ s }) => useAgentRun(s), { initialProps: { s: MACHINE as Subject } });
    await flush();
    expect(result.current.readiness).toEqual(READY);
    expect(calls("get_agent_readiness")).toHaveLength(1);

    rerender({ s: { kind: "machine" } }); // an equal subject is not a change
    await flush();
    expect(calls("get_agent_readiness")).toHaveLength(1);

    rerender({ s: { kind: "engine", engine_id: "claude-code" } });
    await flush();
    expect(calls("get_agent_readiness")).toHaveLength(2);
  });

  it("has no timer or poll: a minute passes and the count does not move", async () => {
    vi.useFakeTimers();
    renderHook(() => useAgentRun(MACHINE));
    await flush();
    expect(calls("get_agent_readiness")).toHaveLength(1);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(60_000);
    });
    expect(calls("get_agent_readiness")).toHaveLength(1);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("keeps null, and says it failed, for a reply the backend never builds", async () => {
    backend({ get_agent_readiness: () => ({ engine_id: 7 }) });
    const { result } = renderHook(() => useAgentRun(MACHINE));
    await flush();
    expect(result.current.readiness).toBeNull();
    expect(result.current.readinessFailed).toBe(true);
  });

  it("drops a slow answer for the subject it has left", async () => {
    let release: (r: AgentReadiness) => void = () => {};
    const slow = new Promise<AgentReadiness>((r) => (release = r));
    const fast: AgentReadiness = { ...READY, busy: true };
    invoke.mockImplementation(async (cmd: string) =>
      cmd === "get_agent_readiness" ? (calls("get_agent_readiness").length === 1 ? slow : fast) : null
    );
    const { result, rerender } = renderHook(({ s }) => useAgentRun(s), { initialProps: { s: MACHINE as Subject } });
    rerender({ s: { kind: "asset", asset_id: "a" } });
    await flush();
    await act(async () => release(READY));
    expect(result.current.readiness).toEqual(fast);
  });
});

describe("start", () => {
  it("sends the subject, the question and a Channel, then folds the events into one state", async () => {
    const subject: Subject = { kind: "engine", engine_id: "claude-code" };
    const { result } = renderHook(() => useAgentRun(subject));
    await flush();
    await act(async () => {
      await result.current.start("what reaches figma?");
    });
    const [, args] = calls("start_agent_run")[0] as [string, { subject: Subject; question: string; onEvent: unknown }];
    expect(args.subject).toEqual(subject);
    expect(args.question).toBe("what reaches figma?");
    expect(args.onEvent).toBe(channel);
    expect(result.current.run).toEqual({ phase: "starting" });

    emit({ kind: "started", run_id: "run-1" });
    emit({ kind: "tool_called", tool: "list_engines" });
    emit({ kind: "tool_called", tool: "reach" });
    emit({ kind: "proposal_filed", proposal_id: "p1" });
    expect(result.current.run).toEqual({ phase: "running", runId: "run-1", toolCalls: ["list_engines", "reach"], filedProposalIds: ["p1"], answer: null });

    const answer = { blocks: [{ kind: "text", text: "Two." }] };
    emit({ kind: "answered", answer });
    emit({ kind: "finished", outcome: { kind: "answered" }, turns: 4, cost_usd_estimate: 0.12 });
    expect(result.current.run).toEqual({ phase: "finished", outcome: { kind: "answered" }, turns: 4, costUsdEstimate: 0.12, answer });
  });

  it("drops an event it cannot parse and goes on", async () => {
    const { result } = renderHook(() => useAgentRun(MACHINE));
    await act(async () => {
      await result.current.start("q");
    });
    emit({ kind: "started", run_id: "r" });
    emit({ kind: "thinking", text: "hmm" });
    emit({ kind: "tool_called", tool: 5 });
    expect(result.current.run).toMatchObject({ phase: "running", toolCalls: [] });
  });

  it.each(["no_key", "busy", "not_found", "question_too_long"])("maps the documented code %s", async (code) => {
    backend({ start_agent_run: () => Promise.reject(code) });
    const { result } = renderHook(() => useAgentRun(MACHINE));
    await act(async () => {
      await result.current.start("q");
    });
    expect(result.current.startError).toBe(code);
    expect(result.current.run).toEqual({ phase: "idle" });
  });

  it("folds a code it does not know, and clears the error on the next start", async () => {
    let fail = true;
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "start_agent_run" && fail) throw "disk on fire";
      return cmd === "get_agent_readiness" ? READY : "run-2";
    });
    const { result } = renderHook(() => useAgentRun(MACHINE));
    await act(async () => {
      await result.current.start("q");
    });
    expect(result.current.startError).toBe("unknown");
    fail = false;
    await act(async () => {
      await result.current.start("q");
    });
    expect(result.current.startError).toBeNull();
  });

  it("ignores a finished run's channel once another run has started", async () => {
    const { result } = renderHook(() => useAgentRun(MACHINE));
    await act(async () => {
      await result.current.start("one");
    });
    const first = channel!;
    emit({ kind: "started", run_id: "run-1" });
    emit({ kind: "finished", outcome: { kind: "answered" }, turns: 1, cost_usd_estimate: null });
    await act(async () => {
      await result.current.start("two");
    });
    act(() => first.onmessage({ kind: "started", run_id: "run-1" }));
    expect(result.current.run).toEqual({ phase: "starting" });
  });

  it("does not start a second run over a live one", async () => {
    const { result } = renderHook(() => useAgentRun(MACHINE));
    await act(async () => {
      await result.current.start("one");
    });
    await act(async () => {
      await result.current.start("two");
    });
    expect(calls("start_agent_run")).toHaveLength(1);
  });
});

describe("cancel", () => {
  it("calls cancel_agent_run with the live run's id", async () => {
    const { result } = renderHook(() => useAgentRun(MACHINE));
    await act(async () => {
      await result.current.start("q");
    });
    emit({ kind: "started", run_id: "run-9" });
    await act(async () => {
      await result.current.cancel();
    });
    expect(calls("cancel_agent_run")).toEqual([["cancel_agent_run", { runId: "run-9" }]]);
  });

  it("does nothing with no run, and swallows not_running", async () => {
    const { result } = renderHook(() => useAgentRun(MACHINE));
    await act(async () => {
      await result.current.cancel();
    });
    expect(calls("cancel_agent_run")).toHaveLength(0);
    backend({ cancel_agent_run: () => Promise.reject("not_running") });
    await act(async () => {
      await result.current.start("q");
    });
    emit({ kind: "started", run_id: "r" });
    await act(async () => {
      await result.current.cancel();
    });
    expect(calls("cancel_agent_run")).toHaveLength(1);
  });
});

describe("reduceRun", () => {
  const idle: RunState = { phase: "idle" };
  it("ignores a run's events when no run is live", () => {
    expect(reduceRun(idle, { kind: "tool_called", tool: "x" })).toBe(idle);
    expect(reduceRun(idle, { kind: "started", run_id: "r" })).toBe(idle);
    expect(reduceRun(idle, { kind: "finished", outcome: { kind: "cancelled" }, turns: null, cost_usd_estimate: null })).toBe(idle);
  });
  it("finishes a run that never reported started, with no answer", () => {
    expect(reduceRun({ phase: "starting" }, { kind: "finished", outcome: { kind: "failed", code: "unreadable_stream" }, turns: null, cost_usd_estimate: null })).toEqual({
      phase: "finished",
      outcome: { kind: "failed", code: "unreadable_stream" },
      turns: null,
      costUsdEstimate: null,
      answer: null,
    });
  });
});

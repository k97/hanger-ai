// @vitest-environment happy-dom
import { StrictMode } from "react";
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { renderHook, act } from "@testing-library/react";
import { useAgentRun, reduceRun, type RunState } from "./useAgentRun";
import type { AgentSetup, Subject } from "../types/agent";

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

const READY: AgentSetup = {
  providers: [
    { provider: "anthropic", state: "keychain", model: "model-a" },
    { provider: "openai", state: "shell", model: null },
    { provider: "gemini", state: "none", model: null },
  ],
  selected: "anthropic",
  auto: false,
  busy: false,
};
const MACHINE: Subject = { kind: "machine" };
const calls = (cmd: string) => invoke.mock.calls.filter(([c]) => c === cmd);
const emit = (raw: unknown) => act(() => channel!.onmessage(raw));
const flush = () => act(async () => {});
// The hook never asks the setup itself: the caller does, when the person first needs it.
async function mountAsked(options?: Parameters<typeof renderHook>[1]) {
  const view = renderHook(() => useAgentRun(), options);
  await act(async () => {
    await view.result.current.refreshSetup();
  });
  return view;
}

function backend(over: Record<string, () => unknown> = {}) {
  invoke.mockImplementation(async (cmd: string) => {
    if (over[cmd]) return over[cmd]();
    if (cmd === "get_agent_setup") return READY;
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

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const THREAD = "7f0e6d8a-0000-4000-8000-000000000001";
const ENGINE: Subject = { kind: "engine", engine_id: "claude-code" };
const startArgs = (i: number) => calls("start_agent_run")[i][1] as { subject: Subject; question: string; threadId: string | null; onEvent: unknown };
const finish = (outcome: unknown = { kind: "answered" }) => emit({ kind: "finished", outcome, turns: 1, tokens: null });
const stored = (n: number) => ({
  run_id: `old-${n}`,
  question: `earlier question ${n}`,
  tool_calls: ["reach"],
  answer: { blocks: [{ kind: "text", text: `earlier answer ${n}` }] },
  outcome: { kind: "answered" },
});

describe("setup", () => {
  it("is not asked on mount, and asked only by refreshSetup and a pick: not on a run, not on a thread move, and not on a timer", async () => {
    vi.useFakeTimers();
    const { result } = renderHook(() => useAgentRun());
    await flush();
    expect(result.current.setup).toBeNull();
    expect(calls("get_agent_setup")).toHaveLength(0);
    await act(async () => {
      await result.current.refreshSetup();
    });
    expect(result.current.setup).toEqual(READY);
    expect(calls("get_agent_setup")).toHaveLength(1);
    await act(async () => {
      await result.current.ask("q", MACHINE);
    });
    emit({ kind: "started", run_id: "r" });
    finish();
    act(() => void result.current.newThread());
    await act(async () => {
      await vi.advanceTimersByTimeAsync(60_000);
    });
    expect(calls("get_agent_setup")).toHaveLength(1);
    expect(vi.getTimerCount()).toBe(0);
  });

  it("keeps null, and says it failed, for a reply the backend never builds", async () => {
    backend({ get_agent_setup: () => ({ providers: [], selected: null, auto: true, busy: false }) });
    const { result } = await mountAsked();
    expect(result.current.setup).toBeNull();
    expect(result.current.setupFailed).toBe(true);
  });

  it("clears the stale setup when a later ask rejects", async () => {
    const { result } = await mountAsked();
    expect(result.current.setup).toEqual(READY);
    backend({ get_agent_setup: () => Promise.reject("no_executable") });
    await act(async () => {
      await result.current.refreshSetup();
    });
    expect(result.current.setup).toBeNull();
    expect(result.current.setupFailed).toBe(true);
  });

  it("tells a store that will not open from any other failed ask", async () => {
    backend({ get_agent_setup: () => Promise.reject("settings_unreadable") });
    const { result } = await mountAsked();
    expect(result.current.setupFailed).toBe(true);
    expect(result.current.settingsUnreadable).toBe(true);
    backend({ get_agent_setup: () => Promise.reject("no_executable") });
    await act(async () => {
      await result.current.refreshSetup();
    });
    expect(result.current.settingsUnreadable).toBe(false);
    backend();
    await act(async () => {
      await result.current.refreshSetup();
    });
    expect(result.current.setupFailed).toBe(false);
    expect(result.current.settingsUnreadable).toBe(false);
  });

  it("a refresh while an ask is in flight reuses it; once it has answered, the next refresh asks again", async () => {
    let release: (r: AgentSetup) => void = () => {};
    invoke.mockImplementation(async (cmd: string) => (cmd === "get_agent_setup" ? new Promise<AgentSetup>((r) => (release = r)) : null));
    const { result } = renderHook(() => useAgentRun());
    // The bar asks again at once on a change of screen, so a second call finds the first ask still in flight.
    let first: Promise<void> = Promise.resolve();
    let second: Promise<void> = Promise.resolve();
    act(() => {
      first = result.current.refreshSetup();
      second = result.current.refreshSetup();
    });
    expect(calls("get_agent_setup")).toHaveLength(1);
    await act(async () => {
      release(READY);
      await Promise.all([first, second]);
    });
    expect(result.current.setup).toEqual(READY);
    backend();
    await act(async () => {
      await result.current.refreshSetup();
    });
    expect(calls("get_agent_setup")).toHaveLength(2);
  });

  it("under StrictMode, whose simulated remount runs the cleanup, an ask made after mounting still lands", async () => {
    let release: (r: AgentSetup) => void = () => {};
    invoke.mockImplementation(async (cmd: string) => (cmd === "get_agent_setup" ? new Promise<AgentSetup>((r) => (release = r)) : null));
    const { result } = renderHook(() => useAgentRun(), { wrapper: StrictMode });
    act(() => void result.current.refreshSetup());
    await act(async () => release(READY));
    expect(result.current.setup).toEqual(READY);
  });

  it("a pick made while an ask is in flight asks again: the answer in flight predates the pick", async () => {
    let release: (r: AgentSetup) => void = () => {};
    invoke.mockImplementation(async (cmd: string) => (cmd === "get_agent_setup" ? (calls("get_agent_setup").length === 1 ? new Promise<AgentSetup>((r) => (release = r)) : { ...READY, selected: "openai" }) : null));
    const { result } = renderHook(() => useAgentRun());
    act(() => void result.current.refreshSetup());
    await act(async () => {
      await result.current.pickProvider("openai");
    });
    expect(calls("get_agent_setup")).toHaveLength(2);
    await act(async () => release(READY));
    expect(result.current.setup?.selected).toBe("openai");
  });

  it("keeps the later answer when an earlier ask comes back after it", async () => {
    let release: (r: AgentSetup) => void = () => {};
    const slow = new Promise<AgentSetup>((r) => (release = r));
    const fast: AgentSetup = { ...READY, busy: true };
    invoke.mockImplementation(async (cmd: string) =>
      cmd === "get_agent_setup" ? (calls("get_agent_setup").length === 1 ? slow : fast) : null
    );
    const { result } = renderHook(() => useAgentRun());
    act(() => void result.current.refreshSetup());
    // A pick is the ask that starts while the first is pending: a refresh would share it, a pick asks afresh.
    await act(async () => {
      await result.current.pickProvider("openai");
    });
    await flush();
    await act(async () => release(READY));
    expect(result.current.setup).toEqual(fast);
  });

  it("pickProvider writes the pick, then asks again; a refused pick rejects and still asks again", async () => {
    const { result } = await mountAsked();
    await act(async () => {
      await result.current.pickProvider("openai");
    });
    expect(calls("set_agent_provider")).toEqual([["set_agent_provider", { provider: "openai" }]]);
    expect(calls("get_agent_setup")).toHaveLength(2);
    backend({ set_agent_provider: () => Promise.reject("no_key") });
    await act(async () => {
      await expect(result.current.pickProvider("gemini")).rejects.toBe("no_key");
    });
    expect(calls("get_agent_setup")).toHaveLength(3);
  });

  it("pickModel writes the model for its vendor, then asks the setup again; a refused one rejects and still asks again", async () => {
    const { result } = await mountAsked();
    await act(async () => {
      await result.current.pickModel("openai", "model-b2");
    });
    expect(calls("set_ai_model")).toEqual([["set_ai_model", { provider: "openai", model: "model-b2" }]]);
    expect(calls("set_agent_provider")).toEqual([]);
    expect(calls("get_agent_setup")).toHaveLength(2);
    backend({ set_ai_model: () => Promise.reject("invalid_model") });
    await act(async () => {
      await expect(result.current.pickModel("openai", "bad")).rejects.toBe("invalid_model");
    });
    expect(calls("get_agent_setup")).toHaveLength(3);
  });

  it("a pick survives a run: the run's end neither asks the setup again nor overwrites the pick", async () => {
    let selected: AgentSetup["selected"] = "anthropic";
    backend({
      get_agent_setup: () => ({ ...READY, selected }),
      set_agent_provider: () => {
        selected = "openai";
        return null;
      },
    });
    const { result } = renderHook(() => useAgentRun());
    await flush();
    await act(async () => {
      await result.current.pickProvider("openai");
    });
    expect(result.current.setup?.selected).toBe("openai");
    const asks = calls("get_agent_setup").length;
    // The stored value moves behind the hook's back: only a fresh ask could show it, and none may happen.
    selected = "gemini" as never;
    await act(async () => {
      await result.current.ask("q", MACHINE);
    });
    emit({ kind: "started", run_id: "r" });
    emit({ kind: "answered", answer: { blocks: [{ kind: "text", text: "A" }] } });
    finish();
    await flush();
    expect(result.current.turns[0].run).toMatchObject({ phase: "finished" });
    expect(result.current.setup?.selected).toBe("openai");
    expect(calls("get_agent_setup")).toHaveLength(asks);
  });

  it("writes no provider of its own: asking, finishing, a new thread and an opened thread leave set_agent_provider alone", async () => {
    backend({ get_agent_thread: () => [stored(1)] });
    const { result } = renderHook(() => useAgentRun());
    await flush();
    await act(async () => {
      await result.current.ask("q", MACHINE);
    });
    emit({ kind: "started", run_id: "r" });
    finish();
    act(() => void result.current.newThread());
    await act(async () => {
      await result.current.openThread(THREAD);
    });
    expect(calls("set_agent_provider")).toHaveLength(0);
  });
});

describe("ask", () => {
  it("sends the subject read at ask time, the question, the thread id and a Channel, then folds the events into the turn", async () => {
    const { result } = await mountAsked();
    await act(async () => {
      await result.current.ask("what reaches figma?", ENGINE);
    });
    const args = startArgs(0);
    expect(args.subject).toEqual(ENGINE);
    expect(args.question).toBe("what reaches figma?");
    expect(args.threadId).toMatch(UUID);
    expect(args.onEvent).toBe(channel);
    expect(result.current.threadId).toBe(args.threadId);
    expect(result.current.live).toBe(true);
    expect(result.current.turns).toHaveLength(1);
    expect(result.current.turns[0]).toMatchObject({ question: "what reaches figma?", provider: "anthropic", run: { phase: "starting" } });

    emit({ kind: "started", run_id: "run-1" });
    emit({ kind: "tool_called", tool: "list_engines" });
    emit({ kind: "tool_called", tool: "reach" });
    emit({ kind: "proposal_filed", proposal_id: "p1" });
    expect(result.current.turns[0].run).toEqual({ phase: "running", runId: "run-1", toolCalls: ["list_engines", "reach"], filedProposalIds: ["p1"], answer: null });

    const answer = { blocks: [{ kind: "text", text: "Two." }], shortened: false };
    emit({ kind: "answered", answer });
    finish();
    expect(result.current.turns[0].run).toEqual({ phase: "finished", outcome: { kind: "answered" }, turns: 1, tokens: null, toolCalls: ["list_engines", "reach"], filedProposalIds: ["p1"], answer });
    expect(result.current.live).toBe(false);
  });

  it("mints the thread id on the first ask and sends the same one with the second", async () => {
    const { result } = renderHook(() => useAgentRun());
    expect(result.current.threadId).toBeNull();
    await act(async () => {
      await result.current.ask("one", MACHINE);
    });
    emit({ kind: "started", run_id: "run-1" });
    finish();
    await act(async () => {
      await result.current.ask("two", MACHINE);
    });
    expect(startArgs(0).threadId).toMatch(UUID);
    expect(startArgs(1).threadId).toBe(startArgs(0).threadId);
    expect(result.current.turns.map((t) => t.question)).toEqual(["one", "two"]);
    expect(new Set(result.current.turns.map((t) => t.key)).size).toBe(2);
  });

  it("measures a run from its started event to its finished event, and says nothing for a run it never saw start", async () => {
    // Only the clock is faked: act() and the channel still run on real timers.
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(new Date(2026, 11, 1, 9, 0, 0));
    const { result } = renderHook(() => useAgentRun());
    await act(async () => {
      await result.current.ask("first", MACHINE);
    });
    // The wait before `started` (the backend preparing the run) is not the run's work.
    vi.setSystemTime(new Date(2026, 11, 1, 9, 0, 2));
    emit({ kind: "started", run_id: "run-1" });
    expect(result.current.turns[0].startedAt).toBe(new Date(2026, 11, 1, 9, 0, 2).getTime());
    expect(result.current.turns[0].workedMs).toBeUndefined();
    vi.setSystemTime(new Date(2026, 11, 1, 9, 0, 14, 300));
    finish();
    expect(result.current.turns[0].workedMs).toBe(12_300);

    // A run the backend ended before it started has no measured time to report.
    await act(async () => {
      await result.current.ask("second", MACHINE);
    });
    emit({ kind: "finished", outcome: { kind: "failed", code: "unreachable" }, turns: null, tokens: null });
    expect(result.current.turns[1].workedMs).toBeUndefined();
  });

  it("gives a turn read back from disk no duration", async () => {
    backend({ get_agent_thread: () => [stored(1)] });
    const { result } = renderHook(() => useAgentRun());
    await act(async () => {
      await result.current.openThread(THREAD);
    });
    expect(result.current.turns[0].workedMs).toBeUndefined();
    expect(result.current.turns[0].startedAt).toBeUndefined();
  });

  it("stamps a turn with the moment its answer arrived in the webview, and a turn that never got one has none", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(new Date(2026, 11, 2, 14, 14, 0));
    const { result } = renderHook(() => useAgentRun());
    await act(async () => {
      await result.current.ask("first", MACHINE);
    });
    emit({ kind: "started", run_id: "run-1" });
    expect(result.current.turns[0].answeredAt).toBeUndefined();
    vi.setSystemTime(new Date(2026, 11, 2, 14, 14, 9));
    emit({ kind: "answered", answer: { blocks: [{ kind: "text", text: "Three." }] } });
    vi.setSystemTime(new Date(2026, 11, 2, 14, 15, 0));
    finish();
    expect(result.current.turns[0].answeredAt).toBe(new Date(2026, 11, 2, 14, 14, 9).getTime());
    await act(async () => {
      await result.current.ask("second", MACHINE);
    });
    emit({ kind: "finished", outcome: { kind: "failed", code: "unreachable" }, turns: null, tokens: null });
    expect(result.current.turns[1].answeredAt).toBeUndefined();
  });

  it("gives a turn read back from disk the time its run ended, and none when the backend sent none", async () => {
    backend({ get_agent_thread: () => [{ ...stored(1), ended_ms: 1_800_000_000_000 }, { ...stored(2), ended_ms: null }, stored(3)] });
    const { result } = renderHook(() => useAgentRun());
    await act(async () => {
      await result.current.openThread(THREAD);
    });
    expect(result.current.turns.map((t) => t.answeredAt)).toEqual([1_800_000_000_000, undefined, undefined]);
  });

  it("drops an event it cannot parse and goes on", async () => {
    const { result } = renderHook(() => useAgentRun());
    await act(async () => {
      await result.current.ask("q", MACHINE);
    });
    emit({ kind: "started", run_id: "r" });
    emit({ kind: "thinking", text: "hmm" });
    emit({ kind: "tool_called", tool: 5 });
    expect(result.current.turns[0].run).toMatchObject({ phase: "running", toolCalls: [] });
  });

  it.each(["no_key", "busy", "not_found", "question_too_long", "bad_thread"])("maps the documented code %s and leaves no turn behind", async (code) => {
    backend({ start_agent_run: () => Promise.reject(code) });
    const { result } = renderHook(() => useAgentRun());
    await act(async () => {
      await result.current.ask("q", MACHINE);
    });
    expect(result.current.startError).toBe(code);
    expect(result.current.turns).toEqual([]);
    expect(result.current.live).toBe(false);
  });

  it("folds a code it does not know, and clears the error on the next ask", async () => {
    let fail = true;
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "start_agent_run" && fail) throw "disk on fire";
      return cmd === "get_agent_setup" ? READY : "run-2";
    });
    const { result } = renderHook(() => useAgentRun());
    await act(async () => {
      await result.current.ask("q", MACHINE);
    });
    expect(result.current.startError).toBe("unknown");
    fail = false;
    await act(async () => {
      await result.current.ask("q", MACHINE);
    });
    expect(result.current.startError).toBeNull();
  });

  it("ignores a finished run's channel once another run has started", async () => {
    const { result } = renderHook(() => useAgentRun());
    await act(async () => {
      await result.current.ask("one", MACHINE);
    });
    const first = channel!;
    emit({ kind: "started", run_id: "run-1" });
    finish();
    await act(async () => {
      await result.current.ask("two", MACHINE);
    });
    act(() => first.onmessage({ kind: "started", run_id: "run-1" }));
    expect(result.current.turns[1].run).toEqual({ phase: "starting" });
    expect(result.current.turns[0].run).toMatchObject({ phase: "finished" });
  });

  it("lets only one of two asks in the same tick through", async () => {
    const { result } = renderHook(() => useAgentRun());
    await act(async () => {
      await Promise.all([result.current.ask("one", MACHINE), result.current.ask("two", MACHINE)]);
    });
    expect(calls("start_agent_run")).toHaveLength(1);
    expect(result.current.turns).toHaveLength(1);
  });
});

describe("the subject", () => {
  it("is read at each ask: another subject asked while a run is live is ignored and cancels nothing", async () => {
    const { result } = renderHook(() => useAgentRun());
    await act(async () => {
      await result.current.ask("one", MACHINE);
    });
    emit({ kind: "started", run_id: "run-A" });
    await act(async () => {
      await result.current.ask("two", { kind: "asset", asset_id: "a-1" });
    });
    expect(calls("start_agent_run")).toHaveLength(1);
    expect(calls("cancel_agent_run")).toHaveLength(0);
    expect(result.current.turns).toHaveLength(1);
    expect(result.current.turns[0].run).toMatchObject({ phase: "running", runId: "run-A" });
    finish();
    await act(async () => {
      await result.current.ask("three", { kind: "asset", asset_id: "a-1" });
    });
    expect(startArgs(0).subject).toEqual(MACHINE);
    expect(startArgs(1).subject).toEqual({ kind: "asset", asset_id: "a-1" });
    expect(startArgs(1).question).toBe("three");
    expect(calls("cancel_agent_run")).toHaveLength(0);
  });
});

describe("unmounting", () => {
  // React 19 shows nothing of a state set after unmount, so "drops later events" cannot be seen from outside;
  // what can be seen is the cancel.
  it("cancels the run in flight", async () => {
    const { result, unmount } = renderHook(() => useAgentRun());
    await act(async () => {
      await result.current.ask("q", MACHINE);
    });
    act(() => channel!.onmessage({ kind: "started", run_id: "run-U" }));
    unmount();
    expect(calls("cancel_agent_run")).toEqual([["cancel_agent_run", { runId: "run-U" }]]);
  });

  it("cancels nothing when no run is live", async () => {
    const { result, unmount } = renderHook(() => useAgentRun());
    await act(async () => {
      await result.current.ask("q", MACHINE);
    });
    emit({ kind: "started", run_id: "r" });
    finish();
    unmount();
    expect(calls("cancel_agent_run")).toHaveLength(0);
  });
});

describe("stop", () => {
  it("calls cancel_agent_run with the live run's id", async () => {
    const { result } = renderHook(() => useAgentRun());
    await act(async () => {
      await result.current.ask("q", MACHINE);
    });
    emit({ kind: "started", run_id: "run-9" });
    await act(async () => {
      await result.current.stop();
    });
    expect(calls("cancel_agent_run")).toEqual([["cancel_agent_run", { runId: "run-9" }]]);
  });

  it("does nothing with no run, and swallows not_running", async () => {
    const { result } = renderHook(() => useAgentRun());
    await act(async () => {
      await result.current.stop();
    });
    expect(calls("cancel_agent_run")).toHaveLength(0);
    backend({ cancel_agent_run: () => Promise.reject("not_running") });
    await act(async () => {
      await result.current.ask("q", MACHINE);
    });
    emit({ kind: "started", run_id: "r" });
    await act(async () => {
      await result.current.stop();
    });
    expect(calls("cancel_agent_run")).toHaveLength(1);
  });
});

describe("newThread", () => {
  it("is refused while a run is live: it returns false and changes nothing", async () => {
    const { result } = renderHook(() => useAgentRun());
    await act(async () => {
      await result.current.ask("q", MACHINE);
    });
    emit({ kind: "started", run_id: "r" });
    const id = result.current.threadId;
    let took = true;
    act(() => {
      took = result.current.newThread();
    });
    expect(took).toBe(false);
    expect(result.current.threadId).toBe(id);
    expect(result.current.turns).toHaveLength(1);
    expect(result.current.live).toBe(true);
  });

  it("otherwise clears the turns and the thread id and returns true; the next ask starts another thread", async () => {
    const { result } = renderHook(() => useAgentRun());
    await act(async () => {
      await result.current.ask("one", MACHINE);
    });
    emit({ kind: "started", run_id: "r" });
    finish();
    const id = result.current.threadId;
    let took = false;
    act(() => {
      took = result.current.newThread();
    });
    expect(took).toBe(true);
    expect(result.current.turns).toEqual([]);
    expect(result.current.threadId).toBeNull();
    await act(async () => {
      await result.current.ask("two", MACHINE);
    });
    expect(startArgs(1).threadId).toMatch(UUID);
    expect(startArgs(1).threadId).not.toBe(id);
  });

  it("clears a start error with the thread it belonged to, and an ask in the same tick starts the new one", async () => {
    backend({ start_agent_run: () => Promise.reject("no_key") });
    const { result } = renderHook(() => useAgentRun());
    await act(async () => {
      await result.current.ask("q", MACHINE);
    });
    expect(result.current.startError).toBe("no_key");
    const failedThread = startArgs(0).threadId;
    backend(); // the next start goes through
    await act(async () => {
      result.current.newThread();
      await result.current.ask("q2", MACHINE);
    });
    expect(result.current.startError).toBeNull();
    expect(calls("start_agent_run")).toHaveLength(2);
    expect(startArgs(1).threadId).toMatch(UUID);
    expect(startArgs(1).threadId).not.toBe(failedThread);
    expect(result.current.turns.map((t) => t.question)).toEqual(["q2"]);
  });
});

describe("openThread", () => {
  it("loads the persisted turns as finished runs, adopts the thread id and lets the next ask continue it", async () => {
    backend({ get_agent_thread: () => [stored(1), { ...stored(2), answer: null, outcome: { kind: "failed", code: "unreachable" }, tool_calls: [] }] });
    const { result } = renderHook(() => useAgentRun());
    await flush();
    await act(async () => {
      await result.current.openThread(THREAD);
    });
    expect(calls("get_agent_thread")).toEqual([["get_agent_thread", { threadId: THREAD }]]);
    expect(result.current.threadId).toBe(THREAD);
    expect(result.current.turns.map((t) => [t.question, t.provider])).toEqual([["earlier question 1", null], ["earlier question 2", null]]);
    expect(result.current.turns[0].run).toEqual({
      phase: "finished",
      outcome: { kind: "answered" },
      turns: null,
      tokens: null,
      toolCalls: ["reach"],
      filedProposalIds: [],
      answer: { blocks: [{ kind: "text", text: "earlier answer 1" }], shortened: false },
    });
    expect(result.current.turns[1].run).toMatchObject({ phase: "finished", outcome: { kind: "failed", code: "unreachable" }, answer: null, toolCalls: [] });
    expect(result.current.live).toBe(false);

    await act(async () => {
      await result.current.ask("and now?", MACHINE);
    });
    expect(startArgs(0).threadId).toBe(THREAD);
    expect(result.current.turns.map((t) => t.question)).toEqual(["earlier question 1", "earlier question 2", "and now?"]);
  });

  it("is refused while a run is live, and does not even ask the backend", async () => {
    const { result } = renderHook(() => useAgentRun());
    await act(async () => {
      await result.current.ask("q", MACHINE);
    });
    emit({ kind: "started", run_id: "r" });
    const id = result.current.threadId;
    await act(async () => {
      await result.current.openThread(THREAD);
    });
    expect(calls("get_agent_thread")).toHaveLength(0);
    expect(result.current.threadId).toBe(id);
    expect(result.current.turns).toHaveLength(1);
  });

  it.each([
    ["a refused load", () => Promise.reject("bad_thread"), "bad_thread"],
    ["a reply that is not a thread", () => [{ run_id: 3 }], "thread_unreadable"],
  ])("leaves the current thread as it was and rejects on %s", async (_name, reply, code) => {
    const { result } = renderHook(() => useAgentRun());
    await act(async () => {
      await result.current.ask("q", MACHINE);
    });
    emit({ kind: "started", run_id: "r" });
    finish();
    const id = result.current.threadId;
    backend({ get_agent_thread: reply as () => unknown });
    await act(async () => {
      await expect(result.current.openThread(THREAD)).rejects.toBe(code);
    });
    expect(result.current.threadId).toBe(id);
    expect(result.current.turns.map((t) => t.question)).toEqual(["q"]);
  });

  it("drops a load that a newer act has overtaken", async () => {
    let release: (v: unknown) => void = () => {};
    const slow = new Promise((r) => (release = r));
    backend({ get_agent_thread: () => slow });
    const { result } = renderHook(() => useAgentRun());
    let opening: Promise<void> = Promise.resolve();
    act(() => {
      opening = result.current.openThread(THREAD);
    });
    await act(async () => {
      await result.current.ask("typed meanwhile", MACHINE);
    });
    const id = result.current.threadId;
    await act(async () => {
      release([stored(1)]);
      await opening.catch(() => {});
    });
    expect(result.current.threadId).toBe(id);
    expect(result.current.turns.map((t) => t.question)).toEqual(["typed meanwhile"]);
  });
});

describe("listThreads", () => {
  it("asks list_agent_threads and hands back the mapped rows", async () => {
    backend({ list_agent_threads: () => [{ thread_id: THREAD, title: "T", started_ms: 9 }] });
    const { result } = renderHook(() => useAgentRun());
    expect(await result.current.listThreads()).toEqual([{ threadId: THREAD, title: "T", startedMs: 9 }]);
  });
});

describe("reduceRun", () => {
  const idle: RunState = { phase: "idle" };
  it("ignores a run's events when no run is live", () => {
    expect(reduceRun(idle, { kind: "tool_called", tool: "x" })).toBe(idle);
    expect(reduceRun(idle, { kind: "started", run_id: "r" })).toBe(idle);
    expect(reduceRun(idle, { kind: "finished", outcome: { kind: "cancelled" }, turns: null, tokens: null })).toBe(idle);
  });
  it("takes started only from starting", () => {
    const running: RunState = { phase: "running", runId: "a", toolCalls: ["x"], filedProposalIds: [], answer: null };
    expect(reduceRun(running, { kind: "started", run_id: "b" })).toBe(running);
    expect(reduceRun({ phase: "starting" }, { kind: "started", run_id: "b" })).toMatchObject({ phase: "running", runId: "b" });
  });
  it("finishes a run that never reported started, with no answer", () => {
    expect(reduceRun({ phase: "starting" }, { kind: "finished", outcome: { kind: "failed", code: "unreadable_stream" }, turns: null, tokens: null })).toEqual({
      phase: "finished",
      outcome: { kind: "failed", code: "unreadable_stream" },
      turns: null,
      tokens: null,
      toolCalls: [],
      filedProposalIds: [],
      answer: null,
    });
  });
});

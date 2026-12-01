// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, renderHook } from "@testing-library/react";
import { useAgentRun } from "./useAgentRun";
import type { AgentSetup, Subject } from "../types/agent";

// The product events the Agent's run, stop, new chat, history and provider pick send. The hook is the one place
// each happens, so these run the real hook with only the Tauri boundary and PostHog's `capture` replaced.
const ph = vi.hoisted(() => ({ configured: true, capture: vi.fn() }));
vi.mock("../posthog", () => ({
  default: { capture: ph.capture },
  get isPostHogConfigured() {
    return ph.configured;
  },
}));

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
    { provider: "anthropic", state: "keychain", model: "claude-haiku-4-5" },
    { provider: "openai", state: "shell", model: null },
    { provider: "gemini", state: "none", model: null },
  ],
  selected: "anthropic",
  auto: false,
  busy: false,
};
const MACHINE: Subject = { kind: "machine" };
const THREAD = "7f0e6d8a-0000-4000-8000-000000000001";
const SENTINEL_Q = "SENTINEL-QUESTION";
const SENTINEL_MSG = "SENTINEL-PROVIDER-MESSAGE";
const SENTINEL_ANSWER = "SENTINEL-ANSWER-TEXT";
const emit = (raw: unknown) => act(() => channel!.onmessage(raw));
const events = (name: string) => ph.capture.mock.calls.filter(([n]) => n === name).map(([, props]) => props);
const names = () => ph.capture.mock.calls.map(([n]) => n);

function backend(over: Record<string, () => unknown> = {}) {
  invoke.mockImplementation(async (cmd: string) => {
    if (over[cmd]) return over[cmd]();
    if (cmd === "get_agent_setup") return READY;
    if (cmd === "start_agent_run") return "run-1";
    return null;
  });
}
async function mountAsked() {
  const view = renderHook(() => useAgentRun());
  await act(async () => {
    await view.result.current.refreshSetup();
  });
  return view;
}
async function runWith(finished: unknown, answer?: unknown) {
  const view = await mountAsked();
  await act(async () => {
    await view.result.current.ask(SENTINEL_Q, MACHINE);
  });
  emit({ kind: "started", run_id: "run-1" });
  emit({ kind: "tool_called", tool: "SENTINEL-TOOL" });
  if (answer) emit({ kind: "answered", answer });
  emit(finished);
  return view;
}

beforeEach(() => {
  invoke.mockReset();
  ph.capture.mockReset();
  ph.configured = true;
  channel = null;
  backend();
});
afterEach(() => vi.useRealTimers());

describe("the Agent's events", () => {
  it("sends ask_finished once for an answer, with the provider, the stored model, the figures and whether it was cut short", async () => {
    await runWith(
      { kind: "finished", outcome: { kind: "answered" }, turns: 2, tokens: 345 },
      { blocks: [{ kind: "text", text: SENTINEL_ANSWER }], shortened: true },
    );
    expect(events("ask_finished")).toEqual([
      { provider: "anthropic", model: "claude-haiku-4-5", outcome: "answered", turns: 2, tokens: 345, shortened: true },
    ]);
  });

  it("says shortened is false for an answer that was whole, and leaves the figures out when the run did not report them", async () => {
    await runWith({ kind: "finished", outcome: { kind: "answered" }, turns: null, tokens: null }, { blocks: [{ kind: "text", text: "ok" }], shortened: false });
    expect(events("ask_finished")).toEqual([{ provider: "anthropic", model: "claude-haiku-4-5", outcome: "answered", shortened: false }]);
  });

  it("sends the failure code and the HTTP status of a failed run, never what the provider said", async () => {
    await runWith({
      kind: "finished",
      outcome: { kind: "failed", code: "rate_limited", detail: { http_status: 429, status: "SENTINEL-STATUS", message: SENTINEL_MSG } },
      turns: 1,
      tokens: 9,
    });
    expect(events("ask_finished")).toEqual([
      { provider: "anthropic", model: "claude-haiku-4-5", outcome: "failed", failure: "rate_limited", http_status: 429, turns: 1, tokens: 9, shortened: false },
    ]);
  });

  it("names a cut-off, a timeout and a cancel by the outcome the run reported", async () => {
    for (const kind of ["tokens_reached", "turns_reached", "timed_out", "cancelled"]) {
      ph.capture.mockReset();
      await runWith({ kind: "finished", outcome: { kind }, turns: 1, tokens: 1 });
      expect(events("ask_finished")).toHaveLength(1);
      expect(events("ask_finished")[0]).toMatchObject({ outcome: kind });
      expect(events("ask_finished")[0]).not.toHaveProperty("failure");
    }
  });

  it("sends ask_finished as failed with the start code when the backend refuses the run, since no finished event will come", async () => {
    backend({
      start_agent_run: () => {
        throw "no_key";
      },
    });
    const view = await mountAsked();
    await act(async () => {
      await view.result.current.ask(SENTINEL_Q, MACHINE);
    });
    expect(events("ask_finished")).toEqual([{ provider: "anthropic", model: "claude-haiku-4-5", outcome: "failed", failure: "no_key" }]);
  });

  it("sends ask_stopped on a stop, once, and nothing when no run is live", async () => {
    const view = await mountAsked();
    await act(async () => {
      await view.result.current.stop();
    });
    expect(events("ask_stopped")).toEqual([]);
    await act(async () => {
      await view.result.current.ask(SENTINEL_Q, MACHINE);
    });
    emit({ kind: "started", run_id: "run-1" });
    await act(async () => {
      await view.result.current.stop();
    });
    expect(events("ask_stopped")).toEqual([{}]);
  });

  it("sends ask_new_chat when a thread is cleared, and nothing for a thread that was never started or a live run", async () => {
    const view = await mountAsked();
    act(() => {
      view.result.current.newThread();
    });
    expect(events("ask_new_chat")).toEqual([]);
    await act(async () => {
      await view.result.current.ask(SENTINEL_Q, MACHINE);
    });
    emit({ kind: "started", run_id: "run-1" });
    act(() => {
      view.result.current.newThread();
    });
    expect(events("ask_new_chat")).toEqual([]);
    emit({ kind: "finished", outcome: { kind: "answered" }, turns: 1, tokens: 1 });
    act(() => {
      view.result.current.newThread();
    });
    expect(events("ask_new_chat")).toEqual([{}]);
  });

  it("sends ask_history_opened once a past thread has loaded, and nothing when it will not load", async () => {
    backend({
      get_agent_thread: () => [
        { run_id: "old-1", question: "SENTINEL-HISTORY-QUESTION", tool_calls: [], answer: { blocks: [{ kind: "text", text: "SENTINEL-HISTORY-ANSWER" }] }, outcome: { kind: "answered" } },
      ],
    });
    const view = await mountAsked();
    await act(async () => {
      await view.result.current.openThread(THREAD);
    });
    expect(events("ask_history_opened")).toEqual([{}]);

    ph.capture.mockReset();
    backend({ get_agent_thread: () => "not a thread" });
    await act(async () => {
      await view.result.current.openThread(THREAD).catch(() => {});
    });
    expect(events("ask_history_opened")).toEqual([]);
  });

  it("sends ai_provider_picked after the backend accepts the pick, and nothing after a refusal", async () => {
    const view = await mountAsked();
    await act(async () => {
      await view.result.current.pickProvider("openai");
    });
    expect(events("ai_provider_picked")).toEqual([{ provider: "openai" }]);

    ph.capture.mockReset();
    backend({
      set_agent_provider: () => {
        throw "no_key";
      },
    });
    await act(async () => {
      await view.result.current.pickProvider("gemini").catch(() => {});
    });
    expect(events("ai_provider_picked")).toEqual([]);
  });

  it("sends no ai_provider_picked for Auto: it names no provider, and the event's one field is a provider", async () => {
    const view = await mountAsked();
    await act(async () => {
      await view.result.current.pickProvider("auto");
    });
    expect(ph.capture.mock.calls.filter(([e]) => e === "ai_provider_picked")).toEqual([]);
    expect(invoke.mock.calls.filter(([c]) => c === "set_agent_provider")).toEqual([["set_agent_provider", { provider: "auto" }]]);
  });

  it("sends ai_model_picked after the backend accepts the model, and nothing after a refusal", async () => {
    const view = await mountAsked();
    await act(async () => {
      await view.result.current.pickModel("openai", "gpt-sample");
    });
    expect(events("ai_model_picked")).toEqual([{ provider: "openai", model: "gpt-sample" }]);
    expect(events("ai_provider_picked")).toEqual([]);

    ph.capture.mockReset();
    backend({
      set_ai_model: () => {
        throw "invalid_model";
      },
    });
    await act(async () => {
      await view.result.current.pickModel("openai", "bad model").catch(() => {});
    });
    expect(events("ai_model_picked")).toEqual([]);
  });

  it("lets no question, answer, tool line, provider message or thread id into any property of any event", async () => {
    await runWith(
      { kind: "finished", outcome: { kind: "failed", code: "provider_error", detail: { http_status: 500, status: "SENTINEL-STATUS", message: SENTINEL_MSG } }, turns: 1, tokens: 1 },
      { blocks: [{ kind: "text", text: SENTINEL_ANSWER }], shortened: false },
    );
    expect(names().length).toBeGreaterThan(0);
    const wire = JSON.stringify(ph.capture.mock.calls);
    for (const s of [SENTINEL_Q, SENTINEL_MSG, SENTINEL_ANSWER, "SENTINEL-STATUS", "SENTINEL-TOOL", "run-1", "turn-"]) expect(wire).not.toContain(s);
    expect(wire).not.toMatch(/[0-9a-f]{8}-[0-9a-f]{4}-/);
  });

  it("sends nothing at all when PostHog is not configured", async () => {
    ph.configured = false;
    const view = await runWith({ kind: "finished", outcome: { kind: "answered" }, turns: 1, tokens: 1 });
    await act(async () => {
      await view.result.current.pickProvider("openai");
    });
    act(() => {
      view.result.current.newThread();
    });
    expect(ph.capture).not.toHaveBeenCalled();
  });
});

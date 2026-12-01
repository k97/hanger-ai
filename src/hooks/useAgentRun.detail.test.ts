// @vitest-environment happy-dom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { act, renderHook } from "@testing-library/react";
import { reduceRun, useAgentRun, type RunState } from "./useAgentRun";
import type { AgentSetup, Subject } from "../types/agent";

// The words of a search (plan 2026-12-01 S1.4) ride beside the tool names, in a separate list, so every
// state a test or a reopened chat builds without it keeps meaning what it meant.
const ph = vi.hoisted(() => ({ capture: vi.fn() }));
vi.mock("../posthog", () => ({ default: { capture: ph.capture }, isPostHogConfigured: true }));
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

const running = (over: Partial<Extract<RunState, { phase: "running" }>> = {}): RunState => ({ phase: "running", runId: "r", toolCalls: [], filedProposalIds: [], answer: null, ...over });

describe("reduceRun: the words of a tool call", () => {
  it("keeps each call's detail in step with its tool, null where there was none", () => {
    let s = running();
    s = reduceRun(s, { kind: "tool_called", tool: "list_engines" });
    s = reduceRun(s, { kind: "tool_called", tool: "search_skills", detail: "terraform" });
    s = reduceRun(s, { kind: "tool_called", tool: "search_skills" });
    expect(s).toMatchObject({ toolCalls: ["list_engines", "search_skills", "search_skills"], toolDetails: [null, "terraform", null] });
  });

  it("adds no list to a run that never searched", () => {
    const s = reduceRun(reduceRun(running(), { kind: "tool_called", tool: "list_engines" }), { kind: "tool_called", tool: "reach" });
    expect(Object.keys(s)).not.toContain("toolDetails");
  });

  it("pads a state that had calls and no details, so a detail lands on its own call", () => {
    const s = reduceRun(running({ toolCalls: ["list_engines"] }), { kind: "tool_called", tool: "search_skills", detail: "pdf" });
    expect(s).toMatchObject({ toolCalls: ["list_engines", "search_skills"], toolDetails: [null, "pdf"] });
  });

  it("carries the details into the finished state, and adds none to a run that had none", () => {
    const withDetail = reduceRun(reduceRun(running(), { kind: "tool_called", tool: "search_skills", detail: "pdf" }), { kind: "finished", outcome: { kind: "answered" }, turns: 1, tokens: 1 });
    expect(withDetail).toMatchObject({ phase: "finished", toolCalls: ["search_skills"], toolDetails: ["pdf"] });
    const without = reduceRun(running({ toolCalls: ["list_engines"] }), { kind: "finished", outcome: { kind: "answered" }, turns: 1, tokens: 1 });
    expect(Object.keys(without)).not.toContain("toolDetails");
  });
});

describe("the words of a search never reach PostHog", () => {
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
  beforeEach(() => {
    invoke.mockReset();
    ph.capture.mockReset();
    channel = null;
    invoke.mockImplementation(async (cmd: string) => (cmd === "get_agent_setup" ? READY : cmd === "start_agent_run" ? "run-1" : null));
  });

  it("sends the run's usual events and none of them holds the query", async () => {
    const view = renderHook(() => useAgentRun());
    await act(async () => {
      await view.result.current.refreshSetup();
    });
    await act(async () => {
      await view.result.current.ask("find a skill for SENTINEL-QUERY", MACHINE);
    });
    const emit = (raw: unknown) => act(() => channel!.onmessage(raw));
    emit({ kind: "started", run_id: "run-1" });
    emit({ kind: "tool_called", tool: "search_skills", detail: "SENTINEL-QUERY" });
    emit({ kind: "finished", outcome: { kind: "answered" }, turns: 2, tokens: 10 });
    expect(ph.capture.mock.calls.map(([n]) => n)).toContain("ask_finished");
    expect(JSON.stringify(ph.capture.mock.calls)).not.toContain("SENTINEL-QUERY");
  });
});

// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import AskBar from "./AskBar";
import type { AgentSetup, Subject } from "../types/agent";
import { askSuggestions, type AskContext } from "../utils/askSuggestions";
import { ASK_TRY_AGAIN } from "../utils/agentCopy";

// The Ask bar's own events: opening, sending, expanding. The bar is rendered whole over the real hook, with only
// the Tauri boundary and PostHog's `capture` replaced, so each event is seen where the person's act happens.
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
    { provider: "openai", state: "none", model: null },
    { provider: "gemini", state: "none", model: null },
  ],
  selected: "anthropic",
  auto: false,
  busy: false,
};
const MACHINE: Subject = { kind: "machine" };
const CONTEXT: AskContext = { screen: "global", selection: { kind: "none" } };
const SENTINEL_Q = "SENTINEL-QUESTION";
const base = {
  hidden: false,
  navKey: "recent",
  focusRequest: 0,
  context: CONTEXT,
  subject: MACHINE,
  subjectName: "my machine",
  resolveAsset: () => null,
  resolveEngine: () => null,
  pending: null,
  onDecide: () => {},
  isBusy: () => false,
  onOpenSettings: () => {},
};
type Props = Parameters<typeof AskBar>[0];

const flush = () => act(async () => {});
const emit = (raw: unknown) => act(() => channel!.onmessage(raw));
const events = (name: string) => ph.capture.mock.calls.filter(([n]) => n === name).map(([, props]) => props);
const mount = async (over: Partial<Props> = {}) => {
  const view = render(<AskBar {...base} {...over} />);
  await flush();
  return { ...view, again: async (next: Partial<Props>) => { view.rerender(<AskBar {...base} {...over} {...next} />); await flush(); } };
};
const field = () => screen.getByRole("textbox", { name: "Ask about your setup, or ask Hanger to change it" }) as HTMLTextAreaElement;
const type = (text: string) => fireEvent.change(field(), { target: { value: text } });
const submit = async (text: string) => {
  type(text);
  fireEvent.keyDown(field(), { key: "Enter" });
  await flush();
  emit({ kind: "started", run_id: "run-1" });
};
const finish = () => emit({ kind: "finished", outcome: { kind: "answered" }, turns: 1, tokens: 5 });

beforeEach(() => {
  vi.spyOn(navigator, "platform", "get").mockReturnValue("MacIntel");
  invoke.mockReset();
  ph.capture.mockReset();
  ph.configured = true;
  channel = null;
  invoke.mockImplementation(async (cmd: string) => ({ get_agent_setup: READY, start_agent_run: "run-1", list_agent_threads: [] })[cmd] ?? null);
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("ask_opened", () => {
  it("says pill when the field is focused, and fires once however many handlers hear the same act", async () => {
    await mount();
    act(() => field().focus());
    await flush();
    expect(events("ask_opened")).toEqual([{ surface: "pill", screen: "recent" }]);
  });

  it("says shortcut for Command J, and does not fire again while the bar stays open", async () => {
    await mount();
    fireEvent.keyDown(window, { key: "j", metaKey: true });
    await flush();
    fireEvent.keyDown(window, { key: "j", metaKey: true });
    expect(events("ask_opened")).toEqual([{ surface: "shortcut", screen: "recent" }]);
  });

  it("says palette for a focus request from the shell, and names the screen the bar is on", async () => {
    const view = await mount({ navKey: "/Users/someone/private-repo" });
    await view.again({ focusRequest: 1 });
    expect(events("ask_opened")).toEqual([{ surface: "palette", screen: "repo" }]);
  });

  it("fires again when the bar is opened a second time after it closed", async () => {
    await mount();
    fireEvent.keyDown(window, { key: "j", metaKey: true });
    await flush();
    fireEvent.keyDown(window, { key: "Escape" });
    await flush();
    fireEvent.keyDown(window, { key: "j", metaKey: true });
    await flush();
    expect(events("ask_opened")).toHaveLength(2);
  });
});

describe("ask_sent", () => {
  it("says typed, with no earlier turns and not full screen, and carries nothing of the question", async () => {
    await mount();
    act(() => field().focus());
    await flush();
    await submit(SENTINEL_Q);
    expect(events("ask_sent")).toEqual([{ provider: "anthropic", source: "typed", earlier_turns: 0, full_screen: false }]);
  });

  it("says suggestion for a suggested question", async () => {
    await mount();
    act(() => field().focus());
    await flush();
    fireEvent.click(screen.getByRole("button", { name: askSuggestions(CONTEXT)[0].text }));
    await flush();
    expect(events("ask_sent")).toEqual([{ provider: "anthropic", source: "suggestion", earlier_turns: 0, full_screen: false }]);
  });

  it("says retry for the Try again after a failure", async () => {
    await mount();
    act(() => field().focus());
    await flush();
    await submit("first");
    emit({ kind: "finished", outcome: { kind: "failed", code: "unreachable" }, turns: null, tokens: null });
    await flush();
    fireEvent.click(screen.getByRole("button", { name: ASK_TRY_AGAIN }));
    await flush();
    expect(events("ask_sent").map((p) => (p as { source: string }).source)).toEqual(["typed", "retry"]);
    expect(events("ask_sent")[1]).toMatchObject({ earlier_turns: 1 });
  });

  it("says retry for the Try again under an answer, and sends the same question on the same thread", async () => {
    await mount();
    act(() => field().focus());
    await flush();
    await submit("first");
    emit({ kind: "answered", answer: { blocks: [{ kind: "text", text: "Two." }], shortened: false } });
    finish();
    await flush();
    fireEvent.click(screen.getByRole("button", { name: ASK_TRY_AGAIN }));
    await flush();
    expect(events("ask_sent").map((p) => (p as { source: string }).source)).toEqual(["typed", "retry"]);
    const sent = invoke.mock.calls.filter(([c]) => c === "start_agent_run").map(([, a]) => a as { question: string; threadId: string });
    expect(sent.map((a) => a.question)).toEqual(["first", "first"]);
    expect(sent[1].threadId).toBe(sent[0].threadId);
  });

  it("counts a copied answer with no properties: neither the answer's text nor its length goes out", async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    await mount();
    act(() => field().focus());
    await flush();
    await submit(SENTINEL_Q);
    emit({ kind: "answered", answer: { blocks: [{ kind: "text", text: "SENTINEL-ANSWER" }], shortened: false } });
    finish();
    await flush();
    fireEvent.click(screen.getByRole("button", { name: "Copy answer" }));
    await flush();
    expect(writeText).toHaveBeenCalledWith("SENTINEL-ANSWER");
    expect(events("ask_answer_copied")).toEqual([{}]);
    expect(JSON.stringify(ph.capture.mock.calls)).not.toContain("SENTINEL-ANSWER");
  });

  it("sends nothing while a run is live, since the second ask never starts", async () => {
    await mount();
    act(() => field().focus());
    await flush();
    await submit("first");
    type("second");
    fireEvent.keyDown(field(), { key: "Enter" });
    await flush();
    expect(events("ask_sent")).toHaveLength(1);
  });
});

describe("ask_expanded", () => {
  it("fires on the toggle with the screen state it moved to, both ways", async () => {
    await mount();
    act(() => field().focus());
    await flush();
    await submit("first");
    finish();
    await flush();
    fireEvent.click(screen.getByRole("button", { name: "Expand" }));
    await flush();
    fireEvent.click(screen.getByRole("button", { name: "Collapse" }));
    await flush();
    expect(events("ask_expanded")).toEqual([{ full_screen: true }, { full_screen: false }]);
  });

  it("fires when Esc steps back from full screen, and a send in full screen says so", async () => {
    await mount();
    act(() => field().focus());
    await flush();
    await submit("first");
    finish();
    await flush();
    fireEvent.click(screen.getByRole("button", { name: "Expand" }));
    await flush();
    await submit("typed in full screen");
    expect(events("ask_sent")[1]).toEqual({ provider: "anthropic", source: "typed", earlier_turns: 1, full_screen: true });
    finish();
    fireEvent.keyDown(window, { key: "Escape" });
    await flush();
    expect(events("ask_expanded")).toEqual([{ full_screen: true }, { full_screen: false }]);
  });
});

describe("privacy and configuration", () => {
  it("lets no question text, its length or any thread id into any property of any event the bar sends", async () => {
    await mount();
    act(() => field().focus());
    await flush();
    await submit(SENTINEL_Q);
    finish();
    await flush();
    expect(ph.capture.mock.calls.length).toBeGreaterThan(2);
    const wire = JSON.stringify(ph.capture.mock.calls);
    expect(wire).not.toContain(SENTINEL_Q);
    expect(wire).not.toContain(String(SENTINEL_Q.length));
    expect(wire).not.toMatch(/[0-9a-f]{8}-[0-9a-f]{4}-/);
  });

  it("sends nothing when PostHog is not configured", async () => {
    ph.configured = false;
    await mount();
    act(() => field().focus());
    await flush();
    await submit("a question");
    finish();
    await flush();
    expect(ph.capture).not.toHaveBeenCalled();
  });
});

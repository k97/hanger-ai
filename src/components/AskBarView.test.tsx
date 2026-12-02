// @vitest-environment happy-dom
import { createRef } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AskBarView, type AskBarViewProps } from "./AskBarView";
import type { Turn } from "../hooks/useAgentRun";
import type { AgentSetup, Answer, Outcome } from "../types/agent";
import type { PendingProposals, Preview } from "../types/mcpProposals";
import * as copy from "../utils/agentCopy";

afterEach(cleanup);

const NONE = [
  { provider: "anthropic", state: "none", model: null },
  { provider: "openai", state: "none", model: null },
  { provider: "gemini", state: "none", model: null },
] as const;
const ONE: AgentSetup = { providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, NONE[1], NONE[2]], selected: "anthropic", auto: false, busy: false };
const TWO: AgentSetup = {
  providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, { provider: "openai", state: "shell", model: "model-b" }, NONE[2]],
  selected: "openai",
  auto: false,
  busy: false,
};
const NO_KEY: AgentSetup = { providers: [...NONE], selected: null, auto: true, busy: false };

const answer = (text: string, shortened = false): Answer => ({ blocks: [{ kind: "text", text }], shortened });
const done = (key: string, question: string, a: Answer | null, outcome: Outcome = { kind: "answered" }, tools: string[] = []): Turn => ({
  key,
  question,
  provider: "anthropic",
  run: { phase: "finished", outcome, turns: 2, tokens: 1500, toolCalls: tools, filedProposalIds: [], answer: a },
});
const running = (key: string, question: string): Turn => ({
  key,
  question,
  provider: "anthropic",
  run: { phase: "running", runId: "r1", toolCalls: ["list_engines"], filedProposalIds: [], answer: null },
});

const SUGGESTIONS = [
  { id: "broken", text: "What's broken?" },
  { id: "servers-off", text: "Which MCP servers are switched off?" },
];
const ALL = [...SUGGESTIONS, { id: "servers-shared", text: "Which MCP servers are set up in more than one engine?" }];

function props(over: Partial<AskBarViewProps> = {}): AskBarViewProps {
  return {
    open: true,
    expanded: false,
    subjectName: "my machine",
    setup: ONE,
    setupFailed: false,
    turns: [],
    startError: null,
    question: "",
    suggestions: SUGGESTIONS,
    allSuggestions: ALL,
    threads: [],
    now: new Date(2026, 10, 30, 12).getTime(),
    fieldRef: createRef<HTMLTextAreaElement>(),
    resolveAsset: () => null,
    resolveEngine: () => null,
    pending: null,
    onDecide: vi.fn(),
    isBusy: () => false,
    onOpenSettings: vi.fn(),
    onOpen: vi.fn(),
    onQuestion: vi.fn(),
    onSend: vi.fn(),
    onStop: vi.fn(),
    onNewChat: vi.fn(),
    onToggleExpand: vi.fn(),
    onOpenThread: vi.fn(),
    onPick: vi.fn(),
    onRetry: vi.fn(),
    onCheckAgain: vi.fn(),
    ...over,
  };
}
const draw = (over: Partial<AskBarViewProps> = {}) => {
  const p = props(over);
  render(<AskBarView {...p} />);
  return p;
};
const field = () => screen.getByRole("textbox", { name: "Ask about your setup, or ask Hanger to change it" }) as HTMLTextAreaElement;
const THREADS = [
  { threadId: "t1", title: "Which skills are broken", startedMs: new Date(2026, 10, 30, 8).getTime() },
  { threadId: "t2", title: "Servers on Codex", startedMs: new Date(2026, 10, 29, 20).getTime() },
  { threadId: "t3", title: "Older question", startedMs: new Date(2026, 9, 2, 9).getTime() },
];

describe("AskBarView, at rest", () => {
  it("is the field alone: the constant placeholder, the shortcut hint, no card, chips, picker or Send", () => {
    draw({ open: false });
    expect(field().placeholder).toBe("Ask about your setup, or ask Hanger to change it");
    expect(screen.getByText("⌘J").tagName).toBe("KBD");
    expect(screen.queryByTestId("ask-card")).toBeNull();
    expect(screen.queryByText("What's broken?")).toBeNull();
    expect(screen.queryByRole("button", { name: "Send" })).toBeNull();
    expect(screen.queryByTestId("ask-provider")).toBeNull();
  });

  it("opens when the surface is clicked, and when the field takes focus", () => {
    const p = draw({ open: false });
    fireEvent.click(screen.getByTestId("ask-surface"));
    fireEvent.focus(field());
    expect(p.onOpen).toHaveBeenCalledTimes(2);
  });

  it("does not call onOpen for a click while already open", () => {
    const p = draw();
    fireEvent.click(screen.getByTestId("ask-surface"));
    expect(p.onOpen).not.toHaveBeenCalled();
  });
});

describe("AskBarView, focused with nothing sent", () => {
  it("shows the suggestions as chips; a chip click sends its text at once", () => {
    const p = draw();
    fireEvent.click(screen.getByRole("button", { name: "Which MCP servers are switched off?" }));
    expect(p.onSend).toHaveBeenCalledWith("Which MCP servers are switched off?");
    expect(p.onSend).toHaveBeenCalledTimes(1);
  });

  it("draws each chip as bare text with a leading icon: no border, no fill, ink-2 going to ink-1", () => {
    draw();
    const chip = screen.getByRole("button", { name: "Which MCP servers are switched off?" });
    const classes = chip.className.split(/\s+/);
    expect(classes.some((c) => c === "border" || c.startsWith("border-"))).toBe(false);
    expect(classes.some((c) => c === "rounded-pill" || (c.startsWith("bg-") && !c.startsWith("hover:")))).toBe(false);
    expect(classes).toContain("text-ink-2");
    expect(classes).toContain("hover:text-ink-1");
    expect(chip.querySelector("svg")?.getAttribute("aria-hidden")).toBe("true");
  });

  it("keeps the chips to one row: the list wraps inside a one-chip height and clips the rest", () => {
    draw();
    const list = screen.getByRole("button", { name: "What's broken?" }).parentElement as HTMLElement;
    const classes = list.className.split(/\s+/);
    expect(classes).toContain("h-7");
    expect(classes).toContain("flex-wrap");
    expect(classes).toContain("overflow-hidden");
    expect(classes).not.toContain("max-h-[62px]");
  });

  it("draws no history icon when there are no threads, and one when there is a thread", () => {
    draw();
    expect(screen.queryByRole("button", { name: "Recent chats" })).toBeNull();
    cleanup();
    draw({ threads: THREADS });
    expect(screen.getByRole("button", { name: "Recent chats" })).toBeTruthy();
  });

  it("lists every question that fits the screen under All suggestions, and a pick sends it", () => {
    const p = draw();
    fireEvent.click(screen.getByRole("button", { name: "All suggestions" }));
    const menu = screen.getByRole("menu", { name: "All suggestions" });
    const items = within(menu).getAllByRole("menuitem").map((i) => i.textContent);
    expect(items).toEqual(ALL.map((s) => s.text));
    fireEvent.click(within(menu).getByRole("menuitem", { name: ALL[2].text }));
    expect(p.onSend).toHaveBeenCalledWith(ALL[2].text);
  });

  it("holds the chips back until the setup says the agent can run", () => {
    draw({ setup: null });
    expect((screen.getByRole("button", { name: "What's broken?" }) as HTMLButtonElement).disabled).toBe(true);
    expect(screen.getByRole("status").textContent).toBe(copy.READINESS_PENDING_LINE);
  });

  it("shows the field's own controls: the provider as text for one key, Send at the right", () => {
    draw();
    expect(screen.getByTestId("ask-provider").textContent).toContain("model-a");
    expect(screen.getByRole("button", { name: "Send" })).toBeTruthy();
  });

  it("makes the provider a model menu for two keys, and a pick reaches the host with both names", () => {
    const p = draw({ setup: TWO, models: { anthropic: { models: ["model-a", "model-a2"], selected: "model-a" }, openai: { models: ["model-b"], selected: "model-b" } } });
    fireEvent.click(screen.getByRole("button", { name: "Run with OpenAI" }));
    fireEvent.click(screen.getByRole("option", { name: "model-a" }));
    expect(p.onPick).toHaveBeenCalledWith("anthropic", "model-a");
  });
});

describe("AskBarView, expanded", () => {
  const turns = [done("turn-1", "What reads this?", answer("Three engines read it."), { kind: "answered" }, ["reach"])];

  it("draws the header, the log with the question and the answer, and the foot", () => {
    draw({ turns, threads: THREADS });
    expect(screen.getByText("About my machine")).toBeTruthy();
    const log = screen.getByRole("log");
    expect(within(log).getByText("What reads this?")).toBeTruthy();
    expect(within(log).getByText("Three engines read it.")).toBeTruthy();
    // The finished turn's tool steps sit in a closed group: its header says how many, and a click lists them.
    expect(within(log).queryByText(copy.toolTitle("reach"))).toBeNull();
    fireEvent.click(within(log).getByRole("button", { name: copy.stepsLine(1) }));
    expect(within(log).getByText(copy.toolTitle("reach"))).toBeTruthy();
    expect(screen.queryByText("What's broken?")).toBeNull();
    expect(screen.getByRole("button", { name: "New chat" })).toBeTruthy();
  });

  it("pins the newest question as the list's anchor", () => {
    draw({ turns: [...turns, done("turn-2", "And the rules?", answer("Two."))] });
    expect(document.querySelector('[data-anchor-key="turn-1"]')).not.toBeNull();
    expect(document.querySelector('[data-anchor-key="turn-2"]')).not.toBeNull();
  });

  it("reports the outcome as the one polite status line", () => {
    draw({ turns });
    const status = screen.getByRole("status");
    expect(status.getAttribute("aria-live")).toBe("polite");
    expect(status.textContent).toBe(copy.answeredLine(2, 1500));
  });

  it("toggles full screen: Expand, then Collapse, and calls the host", () => {
    const p = draw({ turns });
    fireEvent.click(screen.getByRole("button", { name: "Expand" }));
    expect(p.onToggleExpand).toHaveBeenCalledTimes(1);
    cleanup();
    draw({ turns, expanded: true });
    expect(screen.getByRole("button", { name: "Collapse" })).toBeTruthy();
    expect(screen.getByRole("log").className).toContain("flex-1");
  });

  it("starts a new chat from the header button", () => {
    const p = draw({ turns });
    fireEvent.click(screen.getByRole("button", { name: "New chat" }));
    expect(p.onNewChat).toHaveBeenCalledTimes(1);
  });

  it("lists past chats with a relative time and opens the one picked", () => {
    const p = draw({ turns, threads: THREADS });
    fireEvent.click(screen.getByRole("button", { name: "Recent chats" }));
    const menu = screen.getByRole("menu", { name: "Recent chats" });
    const rows = within(menu).getAllByRole("menuitem");
    expect(rows.map((r) => r.textContent)).toEqual(["Which skills are brokenToday", "Servers on CodexYesterday", "Older questionOct 2"]);
    fireEvent.click(rows[1]);
    expect(p.onOpenThread).toHaveBeenCalledWith("t2");
  });

  it("says there are no chats yet when the list is empty", () => {
    draw({ turns, threads: [] });
    fireEvent.click(screen.getByRole("button", { name: "Recent chats" }));
    expect(within(screen.getByRole("menu")).getByText("No chats to show")).toBeTruthy();
  });

  it("draws the Answer's shortened line, and only for a shortened answer", () => {
    draw({ turns });
    expect(screen.queryByText(copy.ASK_SHORTENED_LINE)).toBeNull();
    cleanup();
    draw({ turns: [done("turn-1", "q", answer("Cut.", true))] });
    expect(screen.getByText(copy.ASK_SHORTENED_LINE)).toBeTruthy();
  });

  it("draws model text as literal text, never as markup or a link", () => {
    const hostile = '<b>x</b> and [a link](https://example.com) <img src=x onerror=boom>';
    draw({ turns: [done("turn-1", hostile, answer(hostile))] });
    const log = screen.getByRole("log");
    expect(log.querySelector("b, a, img")).toBeNull();
    // The question is plain text. The answer is read as markdown (P4): its link is text and an address, its tags are text.
    expect(within(log).getByText(hostile)).toBeTruthy();
    const answerText = screen.getByTestId("ask-answer").textContent;
    expect(answerText).toBe("<b>x</b> and a link (https://example.com) <img src=x onerror=boom>");
    expect(within(screen.getByTestId("ask-answer")).queryByRole("button")).toBeNull();
  });

  it("names a reference through the host's resolvers, and draws a missing one as not available", () => {
    const refs: Answer = { blocks: [{ kind: "engine", engine_id: "codex" }, { kind: "asset", asset_id: "gone" }], shortened: false };
    draw({ turns: [done("turn-1", "q", refs)], resolveEngine: (id) => (id === "codex" ? { name: "Codex" } : null) });
    expect(screen.getByText("Codex")).toBeTruthy();
    expect(screen.getByText(copy.UNAVAILABLE_LINE)).toBeTruthy();
  });

  it("puts a proposal the run filed inside the card, between the list and the field", () => {
    const proposal = {
      id: "p1", at_ms: 1, expires_at_ms: 2, asked_by: "Claude Code", undo: false, name: "Claude Code", to: "off",
      target: { kind: "read", tool: "engine_context", engine_id: "claude-code" }, change: { type: "nothing" },
    } as unknown as Preview;
    const pending: PendingProposals = { proposals: [proposal], count: 1 };
    const t = done("turn-1", "q", answer("a"));
    if (t.run.phase === "finished") t.run.filedProposalIds = ["p1"];
    draw({ turns: [t], pending });
    const band = screen.getByTestId("proposal-band");
    expect(screen.getByTestId("ask-card").contains(band)).toBe(true);
    expect(screen.getByRole("log").contains(band)).toBe(false);
  });
});

describe("AskBarView, a run in flight", () => {
  const turns = [running("turn-1", "What reads this?")];

  it("turns Send into Stop, which stops the run and keeps the field editable", () => {
    const p = draw({ turns, question: "next" });
    expect(screen.queryByRole("button", { name: "Send" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Stop" }));
    expect(p.onStop).toHaveBeenCalledTimes(1);
    expect(field().disabled).toBe(false);
    expect(field().placeholder).toBe(copy.ASK_LIVE_PLACEHOLDER);
  });

  it("does nothing on Enter while live", () => {
    const p = draw({ turns, question: "next" });
    fireEvent.keyDown(field(), { key: "Enter" });
    expect(p.onSend).not.toHaveBeenCalled();
  });

  it("shows the tool line and the working status, and no chips", () => {
    draw({ turns });
    expect(screen.getByText(copy.toolTitle("list_engines"))).toBeTruthy();
    expect(screen.getByRole("status").textContent).toBe(copy.AGENT_RUNNING);
    expect(screen.queryByRole("button", { name: "All suggestions" })).toBeNull();
  });

  it("holds Stop while the run has not started, without dropping focus", () => {
    const p = draw({ turns: [{ key: "turn-1", question: "q", provider: "anthropic", run: { phase: "starting" } }] });
    const stop = screen.getByRole("button", { name: "Stop" });
    expect(stop.getAttribute("aria-disabled")).toBe("true");
    fireEvent.click(stop);
    expect(p.onStop).not.toHaveBeenCalled();
  });

  it("disables New chat and History while live", () => {
    draw({ turns, threads: THREADS });
    expect((screen.getByRole("button", { name: "New chat" }) as HTMLButtonElement).disabled).toBe(true);
    expect((screen.getByRole("button", { name: "Recent chats" }) as HTMLButtonElement).disabled).toBe(true);
  });
});

describe("AskBarView, the field", () => {
  it("sends the trimmed text on Enter, and on Cmd+Enter", () => {
    const p = draw({ question: "  what reads this  " });
    fireEvent.keyDown(field(), { key: "Enter" });
    fireEvent.keyDown(field(), { key: "Enter", metaKey: true });
    expect(p.onSend).toHaveBeenNthCalledWith(1, "what reads this");
    expect(p.onSend).toHaveBeenNthCalledWith(2, "what reads this");
  });

  it("leaves Shift+Enter to the field, and ignores an IME's Enter", () => {
    const p = draw({ question: "q" });
    const shift = fireEvent.keyDown(field(), { key: "Enter", shiftKey: true });
    expect(shift).toBe(true); // not prevented: the browser inserts the newline
    fireEvent.keyDown(field(), { key: "Enter", isComposing: true });
    fireEvent.keyDown(field(), { key: "Enter", keyCode: 229 });
    expect(p.onSend).not.toHaveBeenCalled();
  });

  it("sends nothing for an empty or blank question, and disables Send", () => {
    const p = draw({ question: "   " });
    fireEvent.keyDown(field(), { key: "Enter" });
    expect(p.onSend).not.toHaveBeenCalled();
    expect((screen.getByRole("button", { name: "Send" }) as HTMLButtonElement).disabled).toBe(true);
  });

  // The bar does not gate Send on `setup.busy`: a real conflict comes back as the `busy` start error and says so.
  it("keeps Send enabled while the setup says a run is live, and sends", () => {
    const p = draw({ setup: { ...ONE, busy: true }, question: "hello" });
    const send = screen.getByRole("button", { name: "Send" }) as HTMLButtonElement;
    expect(send.disabled).toBe(false);
    fireEvent.click(send);
    expect(p.onSend).toHaveBeenCalledWith("hello");
  });

  it("says so when the backend answers a start with busy", () => {
    draw({ setup: { ...ONE, busy: true }, startError: "busy" });
    expect(screen.getByRole("status").textContent).toBe(copy.AGENT_BUSY_LINE);
  });

  it("enables Send for a question and sends on a click", () => {
    const p = draw({ question: "hello" });
    fireEvent.click(screen.getByRole("button", { name: "Send" }));
    expect(p.onSend).toHaveBeenCalledWith("hello");
  });

  it("refuses a question over the cap: the line shows, Send is disabled, Enter sends nothing", () => {
    const p = draw({ question: "x".repeat(copy.QUESTION_CAP + 1) });
    expect(screen.getByRole("status").textContent).toContain(copy.QUESTION_TOO_LONG_LINE);
    expect((screen.getByRole("button", { name: "Send" }) as HTMLButtonElement).disabled).toBe(true);
    fireEvent.keyDown(field(), { key: "Enter" });
    expect(p.onSend).not.toHaveBeenCalled();
    cleanup();
    const ok = draw({ question: "x".repeat(copy.QUESTION_CAP) });
    fireEvent.keyDown(field(), { key: "Enter" });
    expect(ok.onSend).toHaveBeenCalledTimes(1);
  });

  it("counts a question in characters, not UTF-16 units", () => {
    const p = draw({ question: "😀".repeat(copy.QUESTION_CAP) });
    fireEvent.keyDown(field(), { key: "Enter" });
    expect(p.onSend).toHaveBeenCalledTimes(1);
  });
});

describe("AskBarView, no key and the setup", () => {
  it("says there is no key, offers Settings, and makes the field read-only with its placeholder unchanged", () => {
    const p = draw({ setup: NO_KEY });
    expect(field().readOnly).toBe(true);
    expect(field().getAttribute("aria-disabled")).toBe("true");
    expect(field().placeholder).toBe("Ask about your setup, or ask Hanger to change it");
    expect(screen.getByRole("status").textContent).toBe(copy.NO_KEY_LINE);
    expect(screen.queryByRole("button", { name: "What's broken?" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
    expect(p.onOpenSettings).toHaveBeenCalledTimes(1);
  });

  it("says so when the setup could not be read, and Check again asks once more", () => {
    const p = draw({ setup: null, setupFailed: true });
    expect(screen.getByRole("status").textContent).toBe(copy.READINESS_FAILED_LINE);
    fireEvent.click(screen.getByRole("button", { name: "Check again" }));
    expect(p.onCheckAgain).toHaveBeenCalledTimes(1);
  });

  it("names the unreadable store instead when that is why", () => {
    draw({ setup: null, setupFailed: true, settingsUnreadable: true });
    expect(screen.getByRole("status").textContent).toBe(copy.SETTINGS_UNREADABLE_LINE);
  });
});

describe("AskBarView, errors and outcomes", () => {
  it("offers Try again after a failed last turn, in the warn colour, and it asks again", () => {
    const p = draw({ turns: [done("turn-1", "q", null, { kind: "failed", code: "rate_limited" })] });
    const status = screen.getByRole("status");
    expect(status.textContent).toBe(copy.failedLine("rate_limited", "Anthropic"));
    expect(status.querySelector("p")!.className).toContain("text-state-warning");
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(p.onRetry).toHaveBeenCalledTimes(1);
  });

  const failed = (detail: { http_status: number; status?: string; message?: string } | undefined, code = "provider_error"): Turn =>
    done("turn-1", "q", null, { kind: "failed", code, ...(detail ? { detail } : {}) });

  it("says a 503 calmly, shows the provider's message under it, and offers Try again", () => {
    const p = draw({ turns: [failed({ http_status: 503, status: "UNAVAILABLE", message: "The model is overloaded." })] });
    const status = screen.getByRole("status");
    const lines = status.querySelectorAll("p");
    expect(lines).toHaveLength(2);
    expect(lines[0].textContent).toBe(copy.providerBusyLine(503, "Anthropic"));
    expect(lines[0].className).toContain("text-state-warning");
    expect(lines[1].textContent).toBe("The model is overloaded.");
    expect(lines[1].className).toContain("text-ink-2");
    expect(lines[1].getAttribute("title")).toBe("The model is overloaded.");
    expect(status.textContent).not.toContain("503");
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(p.onRetry).toHaveBeenCalledTimes(1);
  });

  it("says a 429 with only a status the same way, and falls back to the status text", () => {
    draw({ turns: [failed({ http_status: 429, status: "RESOURCE_EXHAUSTED" }, "rate_limited")] });
    const lines = screen.getByRole("status").querySelectorAll("p");
    expect(lines[0].textContent).toBe(copy.providerBusyLine(429, "Anthropic"));
    expect(lines[1].textContent).toBe("RESOURCE_EXHAUSTED");
    expect(screen.getByRole("button", { name: "Try again" })).toBeTruthy();
  });

  it("keeps the failed line for a 401, shows its message, and offers no Try again", () => {
    draw({ turns: [failed({ http_status: 401, message: "invalid x-api-key" }, "authentication_failed")] });
    const lines = screen.getByRole("status").querySelectorAll("p");
    expect(lines[0].textContent).toBe(copy.failedLine("authentication_failed", "Anthropic"));
    expect(lines[1].textContent).toBe("invalid x-api-key");
    expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
  });

  it.each([
    [500, "provider_error"],
    [400, "provider_error"],
    [404, "provider_error"],
    [200, "provider_error"],
  ])("offers Try again for a %i the provider answered, since only a rejected key stays rejected", (http_status, code) => {
    draw({ turns: [failed({ http_status, message: "something the provider said" }, code)] });
    expect(screen.getByRole("button", { name: "Try again" })).toBeTruthy();
  });

  it("offers no Try again for a rejected key even when the provider sent no detail", () => {
    draw({ turns: [failed(undefined, "authentication_failed")] });
    expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
  });

  it("draws no second line when the detail carries neither message nor status", () => {
    draw({ turns: [failed({ http_status: 503 })] });
    expect(screen.getByRole("status").querySelectorAll("p")).toHaveLength(1);
  });

  it("leaves a failure with no detail as it was: the code's line and Try again", () => {
    draw({ turns: [failed(undefined, "unreachable")] });
    const status = screen.getByRole("status");
    expect(status.querySelectorAll("p")).toHaveLength(1);
    expect(status.textContent).toBe(copy.failedLine("unreachable", "Anthropic"));
    expect(screen.getByRole("button", { name: "Try again" })).toBeTruthy();
  });

  it("renders a hostile provider message as text, inside the one live region", () => {
    draw({ turns: [failed({ http_status: 401, message: "<b>x</b><img src=x>" }, "authentication_failed")] });
    const status = screen.getByRole("status");
    expect(screen.getAllByRole("status")).toHaveLength(1);
    expect(status.querySelector("b, img")).toBeNull();
    expect(status.textContent).toContain("<b>x</b><img src=x>");
  });

  // happy-dom lays out nothing, so "two lines" cannot be measured here: this pins the class that clamps it.
  it("clamps a long provider message to two lines and keeps the whole text in the title", () => {
    const long = "word ".repeat(40).trim();
    draw({ turns: [failed({ http_status: 503, message: long })] });
    const line = screen.getByRole("status").querySelectorAll("p")[1];
    expect(line.className).toContain("line-clamp-2");
    expect(line.getAttribute("title")).toBe(long);
  });

  // P1 changed the middle case: an answer now carries its own Try again, in the actions row under it.
  it("offers Try again after a cancelled turn and under an answer, and not after a limited one", () => {
    draw({ turns: [done("turn-1", "q", null, { kind: "cancelled" })] });
    expect(screen.getByRole("button", { name: "Try again" })).toBeTruthy();
    cleanup();
    draw({ turns: [done("turn-1", "q", answer("a"))] });
    expect(screen.getByRole("button", { name: "Try again" })).toBeTruthy();
    cleanup();
    draw({ turns: [done("turn-1", "q", answer("a"), { kind: "turns_reached" })] });
    expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
  });

  it("says when a chat from the history would not open", () => {
    draw({ threadFailed: true });
    expect(screen.getByRole("status").textContent).toBe(copy.ASK_THREAD_FAILED_LINE);
  });

  it("draws a refused start as one warn line, and not as a banner or an alert", () => {
    draw({ startError: "not_scanned_yet" });
    expect(screen.getByRole("status").textContent).toBe(copy.NOT_SCANNED_LINE);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("draws nothing for the two codes the setup line already says", () => {
    draw({ startError: "no_key" });
    expect(screen.getByRole("status").textContent).toBe("");
  });

  it("notes an earlier turn that did not finish, inline, without a second live region", () => {
    draw({ turns: [done("turn-1", "q1", null, { kind: "cancelled" }), done("turn-2", "q2", answer("a"))] });
    expect(screen.getByRole("log").textContent).toContain(copy.CANCELLED_LINE);
    expect(screen.getAllByRole("status")).toHaveLength(1);
    // Only the newest answer carries Try again (P1); the earlier, cancelled turn does not.
    expect(screen.getAllByRole("button", { name: "Try again" })).toHaveLength(1);
  });
});

const worked = (t: Turn, ms: number): Turn => ({ ...t, workedMs: ms });
const working = (tools: string[], answer: Answer | null = null): Turn => ({
  key: "turn-1",
  question: "What reads this?",
  provider: "anthropic",
  run: { phase: "running", runId: "r1", toolCalls: tools, filedProposalIds: [], answer },
});
const steps = () => screen.getByTestId("ask-steps");
const stepsButton = (name: string | RegExp) => screen.getByRole("button", { name });

describe("AskBarView, the steps group", () => {
  it("shows a shimmering Working header, open, with a line for each tool step while the run works", () => {
    draw({ turns: [working(["list_engines", "reach"])] });
    const header = stepsButton(copy.AGENT_RUNNING);
    expect(header.getAttribute("aria-expanded")).toBe("true");
    expect(within(steps()).getByText(copy.AGENT_RUNNING).className).toContain("animate-shimmer");
    expect(within(steps()).getByText(copy.toolTitle("list_engines"))).toBeTruthy();
    expect(within(steps()).getByText(copy.toolTitle("reach"))).toBeTruthy();
  });

  it("shows the Working line alone, with nothing to open, before the first tool step", () => {
    draw({ turns: [working([])] });
    expect(within(steps()).getByText(copy.AGENT_RUNNING).className).toContain("animate-shimmer");
    expect(screen.queryByRole("button", { name: copy.AGENT_RUNNING })).toBeNull();
  });

  it("shows the same line while the run has not started", () => {
    draw({ turns: [{ key: "turn-1", question: "q", provider: "anthropic", run: { phase: "starting" } }] });
    expect(within(steps()).getByText(copy.AGENT_RUNNING).className).toContain("animate-shimmer");
  });

  it("says Worked for the measured time once finished, closed, and opens and closes on a click", () => {
    draw({ turns: [worked(done("turn-1", "q", answer("Three."), { kind: "answered" }, ["reach"]), 12_400)] });
    const header = stepsButton("Worked for 12s");
    expect(header.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByText(copy.toolTitle("reach"))).toBeNull();
    expect(within(steps()).getByText("Worked for 12s").className).not.toContain("animate-shimmer");
    fireEvent.click(header);
    expect(header.getAttribute("aria-expanded")).toBe("true");
    expect(screen.getByText(copy.toolTitle("reach"))).toBeTruthy();
    fireEvent.click(header);
    expect(header.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByText(copy.toolTitle("reach"))).toBeNull();
  });

  it.each([
    [0, "Worked for under 1s"],
    [59_400, "Worked for 59s"],
    [65_000, "Worked for 1m 5s"],
    [120_000, "Worked for 2m"],
  ])("words %i ms as %s", (ms, line) => {
    draw({ turns: [worked(done("turn-1", "q", answer("a"), { kind: "answered" }, ["reach"]), ms)] });
    expect(stepsButton(line)).toBeTruthy();
  });

  it("closes itself when the answer arrives during the run, and a click before then keeps it as the person left it", () => {
    const { rerender } = render(<AskBarView {...props({ turns: [working(["reach"])] })} />);
    expect(stepsButton(copy.AGENT_RUNNING).getAttribute("aria-expanded")).toBe("true");
    rerender(<AskBarView {...props({ turns: [working(["reach"], answer("Three."))] })} />);
    expect(stepsButton(copy.AGENT_RUNNING).getAttribute("aria-expanded")).toBe("false");
    cleanup();

    const again = render(<AskBarView {...props({ turns: [working(["reach"])] })} />);
    fireEvent.click(stepsButton(copy.AGENT_RUNNING)); // the person closes it while it works
    again.rerender(<AskBarView {...props({ turns: [working(["reach"], answer("Three."))] })} />);
    expect(stepsButton(copy.AGENT_RUNNING).getAttribute("aria-expanded")).toBe("false");
    cleanup();

    const kept = render(<AskBarView {...props({ turns: [working(["reach"], answer("Three."))] })} />);
    fireEvent.click(stepsButton(copy.AGENT_RUNNING)); // opens it once the answer is there
    kept.rerender(<AskBarView {...props({ turns: [worked(done("turn-1", "q", answer("Three."), { kind: "answered" }, ["reach"]), 3000)] })} />);
    expect(stepsButton("Worked for 3s").getAttribute("aria-expanded")).toBe("true");
  });

  it("says how many steps a turn read back from disk had, since it has no duration", () => {
    draw({ turns: [done("turn-1", "q1", answer("a"), { kind: "answered" }, ["reach", "find_assets"]), done("turn-2", "q2", answer("b"), { kind: "answered" }, ["reach"])] });
    expect(stepsButton("2 steps")).toBeTruthy();
    expect(stepsButton("1 step")).toBeTruthy();
  });

  it("draws no group for a finished turn that used no tools", () => {
    draw({ turns: [worked(done("turn-1", "q", answer("a")), 1000)] });
    expect(screen.queryByTestId("ask-steps")).toBeNull();
  });

  it("draws no group for a refused start, and none under a failed run that never reached a tool", () => {
    draw({ turns: [done("turn-1", "q", null, { kind: "failed", code: "unreachable" })] });
    expect(screen.queryByTestId("ask-steps")).toBeNull();
  });

  it("announces the run once, in the status line, without drawing a second Working line on screen", () => {
    draw({ turns: [working(["reach"])] });
    const status = screen.getByRole("status");
    expect(status.textContent).toBe(copy.AGENT_RUNNING);
    expect(status.querySelector("p")!.className).toContain("sr-only");
  });
});

describe("AskBarView, the answer's actions", () => {
  const SOURCE = "A <b>bold</b> claim.";
  const twoTexts: Answer = {
    blocks: [
      { kind: "text", text: "First." },
      { kind: "asset", asset_id: "a1" },
      { kind: "text", text: SOURCE },
    ],
    shortened: false,
  };
  const writeText = vi.fn();
  afterEach(() => {
    vi.useRealTimers();
    writeText.mockReset();
  });
  const withClipboard = (impl: () => Promise<void> = () => Promise.resolve()) => {
    writeText.mockImplementation(impl);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
  };

  it("copies the answer's text blocks, joined by a blank line, and none of its reference names", async () => {
    withClipboard();
    const onCopied = vi.fn();
    draw({ turns: [done("turn-1", "q", twoTexts)], resolveAsset: () => ({ name: "writing-great-skills", kind: "skill" }), onCopied });
    expect(screen.getByText("writing-great-skills")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: copy.ASK_COPY_ANSWER }));
    await waitFor(() => expect(writeText).toHaveBeenCalledTimes(1));
    expect(writeText).toHaveBeenCalledWith(`First.\n\n${SOURCE}`);
    expect(await screen.findByRole("button", { name: copy.ASK_COPIED })).toBeTruthy();
    expect(onCopied).toHaveBeenCalledTimes(1);
  });

  it("goes back to Copy answer after two seconds", async () => {
    withClipboard();
    vi.useFakeTimers();
    draw({ turns: [done("turn-1", "q", answer("Three."))] });
    fireEvent.click(screen.getByRole("button", { name: copy.ASK_COPY_ANSWER }));
    await act(async () => {});
    expect(screen.getByRole("button", { name: copy.ASK_COPIED })).toBeTruthy();
    act(() => void vi.advanceTimersByTime(1900));
    expect(screen.getByRole("button", { name: copy.ASK_COPIED })).toBeTruthy();
    act(() => void vi.advanceTimersByTime(200));
    expect(screen.getByRole("button", { name: copy.ASK_COPY_ANSWER })).toBeTruthy();
  });

  it("says Copied only when the write went through", async () => {
    withClipboard(() => Promise.reject(new Error("denied")));
    const onCopied = vi.fn();
    draw({ turns: [done("turn-1", "q", answer("Three."))], onCopied });
    fireEvent.click(screen.getByRole("button", { name: copy.ASK_COPY_ANSWER }));
    await waitFor(() => expect(writeText).toHaveBeenCalled());
    await Promise.resolve();
    expect(screen.queryByRole("button", { name: copy.ASK_COPIED })).toBeNull();
    expect(onCopied).not.toHaveBeenCalled();
  });

  // The label swap once made the row shrink and Try again jump about 32px (c04, 2026-12-01). The buttons are icons now: the
  // copy button is a fixed 26px square in both states, and its name is exactly one label at a time. Class contract:
  // happy-dom lays nothing out, so the unmoved neighbour needs a real frame.
  it("holds the copy button at one fixed size through the swap, and its name is exactly one label at a time", async () => {
    withClipboard();
    draw({ turns: [done("turn-1", "q", answer("Three."))] });
    const button = () => screen.getByRole("button", { name: /^Cop/ });
    expect(button().getAttribute("aria-label")).toBe(copy.ASK_COPY_ANSWER);
    expect(button().className).toContain("size-[26px]");
    fireEvent.click(button());
    await waitFor(() => expect(button().getAttribute("aria-label")).toBe(copy.ASK_COPIED));
    expect(button().className).toContain("size-[26px]");
    expect(screen.getAllByRole("button", { name: /^Cop/ })).toHaveLength(1);
    expect(button().textContent).toBe("");
  });

  it("asks the same question again from the last answer's Try again", () => {
    const p = draw({ turns: [done("turn-1", "q", answer("Three."))] });
    fireEvent.click(screen.getByRole("button", { name: copy.ASK_TRY_AGAIN }));
    expect(p.onRetry).toHaveBeenCalledTimes(1);
  });

  it("hangs the time its answer was produced on the last answer's row, and none on a turn that has no time", () => {
    const at = new Date(2026, 11, 2, 14, 14).getTime();
    draw({ turns: [{ ...done("turn-1", "q1", answer("One.")), answeredAt: at - 60_000 }, { ...done("turn-2", "q2", answer("Two.")), answeredAt: at }] });
    const times = screen.getByTestId("ask-card").querySelectorAll("time");
    expect(times).toHaveLength(1);
    expect(times[0].getAttribute("datetime")).toBe(new Date(at).toISOString());
    expect(times[0].textContent).toBe("2:14 pm");
    cleanup();
    draw({ turns: [done("turn-1", "q1", answer("One."))] });
    expect(screen.getByTestId("ask-card").querySelector("time")).toBeNull();
  });

  it("offers the actions under the last answer only, never an earlier one or a live run", () => {
    draw({ turns: [done("turn-1", "q1", answer("One.")), done("turn-2", "q2", answer("Two."))] });
    expect(screen.getAllByRole("button", { name: copy.ASK_COPY_ANSWER })).toHaveLength(1);
    expect(screen.getAllByRole("button", { name: copy.ASK_TRY_AGAIN })).toHaveLength(1);
    cleanup();
    draw({ turns: [working(["reach"], answer("Three."))] });
    expect(screen.queryByRole("button", { name: copy.ASK_COPY_ANSWER })).toBeNull();
    expect(screen.queryByRole("button", { name: copy.ASK_TRY_AGAIN })).toBeNull();
  });

  it("offers Try again but no Copy for an answer made only of references", () => {
    draw({ turns: [done("turn-1", "q", { blocks: [{ kind: "asset", asset_id: "a1" }], shortened: false })] });
    expect(screen.queryByRole("button", { name: copy.ASK_COPY_ANSWER })).toBeNull();
    expect(screen.getByRole("button", { name: copy.ASK_TRY_AGAIN })).toBeTruthy();
  });

  it("draws model text as elements made from data: markup in an answer makes none, and Copy puts the raw string on the clipboard", async () => {
    withClipboard();
    const hostile = `<img src=x onerror="steal(1)"><script>steal(2)</script> **not bold** [a](javascript:steal(3))`;
    draw({ turns: [worked(done("turn-1", "q", answer(hostile), { kind: "answered" }, ["reach"]), 4000)] });
    const log = screen.getByRole("log");
    // `**not bold**` is markdown now (P4) and makes a strong; a tag, a script and a javascript: link still make nothing.
    expect(log.querySelector("img, script, a, b")).toBeNull();
    expect(within(screen.getByTestId("ask-answer")).getByText("not bold").tagName).toBe("STRONG");
    expect(screen.getByTestId("ask-answer").textContent).toContain(`<img src=x onerror="steal(1)"><script>steal(2)</script>`);
    fireEvent.click(screen.getByRole("button", { name: copy.ASK_COPY_ANSWER }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith(hostile));
  });
});

describe("AskBarView, placement and names", () => {
  // happy-dom lays nothing out, so this reads the class contract that puts the bar where Granola's sits: a
  // click-through wrapper pinned 40px up (bottom-10, over the pane's 30px foot line) and centred, a surface at min(100% - 16px, 43rem), and one z
  // below the palette and the dialogs (z-[100]), the menus (z-50) and the approval band's interactions. Whether
  // that looks right is for the screenshot.
  it("pins a pointer-transparent wrapper 40px from the bottom, under the overlays", () => {
    draw({ open: false });
    const wrap = screen.getByTestId("ask-bar");
    for (const c of ["absolute", "inset-x-0", "bottom-10", "z-20", "flex", "justify-center", "pointer-events-none"]) expect(wrap.className.split(" ")).toContain(c);
    const surface = screen.getByTestId("ask-surface");
    for (const c of ["pointer-events-auto", "w-[min(100%-1rem,43rem)]", "shadow-overlay"]) expect(surface.className.split(" ")).toContain(c);
  });

  it("is a pill at rest and a plane open", () => {
    draw({ open: false });
    expect(screen.getByTestId("ask-surface").className).toContain("rounded-pill");
    cleanup();
    draw();
    expect(screen.getByTestId("ask-surface").className).toContain("rounded-plane");
  });

  it("names every icon-only button", () => {
    draw({ turns: [done("turn-1", "q", answer("a"))], threads: THREADS });
    for (const name of ["Recent chats", "New chat", "Expand", "Send"]) {
      const b = screen.getByRole("button", { name }) as HTMLButtonElement;
      expect(b.textContent).toBe("");
    }
  });

  it("gives the field its name and its shortcut", () => {
    draw({ open: false });
    expect(field().getAttribute("aria-keyshortcuts")).toBe("Meta+J");
    expect(field().getAttribute("data-ask-field")).not.toBeNull();
  });
});

describe("AskBarView, the live region and the scroll pill", () => {
  it("keeps one status region mounted when the card is closed, and says nothing in it", () => {
    draw({ open: false, setup: null });
    const status = screen.getByRole("status");
    expect(status.getAttribute("aria-live")).toBe("polite");
    expect(status.textContent).toBe("");
  });

  it("keeps the same single region when the card is open with nothing to say", () => {
    draw({ open: true });
    expect(screen.getAllByRole("status")).toHaveLength(1);
    expect(screen.getByRole("status").textContent).toBe("");
  });

  it("clicking the field itself opens a closed bar that has no key", () => {
    const p = draw({ open: false, setup: NO_KEY });
    fireEvent.click(field());
    expect(p.onOpen).toHaveBeenCalledTimes(1);
    // happy-dom bubbles a click on a disabled control, so the click above passes for a `disabled` field too and
    // cannot catch the regression. WKWebView sends none, so the field must be readOnly and aria-disabled instead:
    // these two assertions are what guard it, and what a real window does is for the screenshot.
    expect(field().readOnly).toBe(true);
    expect(field().getAttribute("aria-disabled")).toBe("true");
    expect(field().disabled).toBe(false);
  });

  const below = () => {
    const log = screen.getByRole("log");
    Object.defineProperty(log, "scrollHeight", { configurable: true, value: 1000 });
    Object.defineProperty(log, "clientHeight", { configurable: true, value: 300 });
    log.scrollTop = 0;
    fireEvent.scroll(log);
  };
  const pill = () => screen.queryByRole("button", { name: copy.ASK_SCROLL_BOTTOM_LABEL });

  it("shows the scroll-to-bottom pill for a finished answer that runs below the view", () => {
    draw({ turns: [done("a", "Q?", answer("A."))] });
    below();
    expect(pill()).not.toBeNull();
  });

  // Forced by P2b-1 (plan section 7.3, T2b.12): the pill was hidden while a run was live because "live" meant a few tool
  // lines. With text streaming below the fold it is the only sign that more is arriving, so it shows.
  it("shows the pill while a run is live", () => {
    draw({ turns: [running("a", "Q?")] });
    below();
    expect(pill()).not.toBeNull();
  });

  it("names the shortcuts from the copy constants", () => {
    draw({ open: false });
    expect(screen.getByText(copy.ASK_OPEN_KEY)).toBeTruthy();
  });
});

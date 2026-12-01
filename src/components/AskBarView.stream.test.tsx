// @vitest-environment happy-dom
import { createRef } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { AskBarView, type AskBarViewProps } from "./AskBarView";
import type { Narration, Preview, Turn } from "../hooks/useAgentRun";
import type { AgentSetup, Answer } from "../types/agent";
import * as copy from "../utils/agentCopy";

// The streaming preview in the Ask bar (T2b.12 of docs/plans/2026-12-01-ask-streaming-and-ai-elements.md).
// happy-dom lays out and paints nothing, so what is pinned here is structure: which element holds the text,
// which class and attribute sit on it, what the status line says and which controls exist. That the caret
// blinks, that reduced motion stops it, that the question stays pinned while the text grows, that the pill
// appears, and what a screen reader says as the text arrives all need a real window (docs/ask-streaming screenshots).

afterEach(cleanup);

const ONE: AgentSetup = {
  providers: [
    { provider: "anthropic", state: "keychain", model: "model-a" },
    { provider: "openai", state: "none", model: null },
    { provider: "gemini", state: "none", model: null },
  ],
  selected: "anthropic",
  auto: false,
  busy: false,
};
const PROSE = "Two engines read it. Claude Code and Codex.";

const live = (over: { toolCalls?: string[]; preview?: Preview; narration?: Narration[]; answer?: Answer | null } = {}): Turn => ({
  key: "turn-1",
  question: "What reads this?",
  provider: "anthropic",
  run: { phase: "running", runId: "r1", toolCalls: [], filedProposalIds: [], answer: null, ...over },
});
const streaming = (text: string, over: { toolCalls?: string[]; narration?: Narration[] } = {}) => live({ ...over, preview: { turn: 1, text, at: over.toolCalls?.length ?? 0 } });
const answerOf = (blocks: Answer["blocks"]): Answer => ({ blocks, shortened: false });
const settled = (blocks: Answer["blocks"]): Turn => ({
  key: "turn-1",
  question: "What reads this?",
  provider: "anthropic",
  workedMs: 4200,
  run: { phase: "finished", outcome: { kind: "answered" }, turns: 2, tokens: 1500, toolCalls: [], filedProposalIds: [], answer: answerOf(blocks) },
});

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
    suggestions: [],
    allSuggestions: [],
    threads: [],
    now: 0,
    fieldRef: createRef<HTMLTextAreaElement>(),
    resolveAsset: () => null,
    resolveEngine: (id) => (id === "claude-code" ? { name: "Claude Code" } : null),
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
const draw = (turn: Turn) => render(<AskBarView {...props({ turns: [turn] })} />);
const redraw = (view: ReturnType<typeof draw>, turn: Turn) => view.rerender(<AskBarView {...props({ turns: [turn] })} />);
const answerBox = () => screen.getByTestId("ask-answer");
const firstP = () => answerBox().querySelector("p") as HTMLElement;
const caret = () => answerBox().querySelector("[data-ask-caret]");
const log = () => screen.getByRole("log");
const steps = () => screen.getByTestId("ask-steps");

describe("AskBarView, the preview", () => {
  it("draws the text of a reply that is still arriving in the answer's slot, as text", () => {
    draw(streaming(PROSE));
    expect(answerBox().textContent).toBe(PROSE);
    expect(firstP().className).toContain("whitespace-pre-wrap");
  });

  it("draws markup in the preview as the characters it was written with", () => {
    draw(streaming("A <b>bold</b> claim <img src=x onerror=boom>"));
    expect(firstP().textContent).toBe("A <b>bold</b> claim <img src=x onerror=boom>");
    expect(answerBox().querySelector("b, img")).toBeNull();
  });

  it("draws no answer element before any text has arrived", () => {
    draw(live());
    expect(screen.queryByTestId("ask-answer")).toBeNull();
  });

  it("puts a caret at the end of the text while it streams, and takes it away with the answer", () => {
    const view = draw(streaming(PROSE));
    expect(caret()).not.toBeNull();
    expect(caret()!.getAttribute("aria-hidden")).toBe("true");
    expect(caret()!.className).toContain("animate-caret");
    // The caret is not part of what a reader or a copy of the text sees.
    expect(firstP().textContent).toBe(PROSE);
    redraw(view, settled([{ kind: "text", text: PROSE }]));
    expect(caret()).toBeNull();
  });

  it("keeps the same answer box when the validated answer carries the same text, so the slot is not redrawn", () => {
    const view = draw(streaming(PROSE));
    const before = answerBox();
    const firstBefore = firstP();
    redraw(view, settled([{ kind: "text", text: PROSE }, { kind: "engine", engine_id: "claude-code" }]));
    // The answer box persists and the words are identical. The first paragraph's element is NOT preserved: it was the
    // preview's own <p>, and the validated answer is AskText's div > p (P4), so React remounts it. Before P4 this test
    // pinned "the same paragraph element, so nothing is redrawn"; that guarantee is gone while the preview stays plain,
    // and the `not.toBe` below is the tripwire: when P3 sends the preview through AskText, restore the old pin
    // (`expect(firstP()).toBe(firstBefore)`) and delete this line. Streaming is dark today, so no person sees the swap.
    expect(answerBox()).toBe(before);
    expect(answerBox().textContent).toContain(PROSE);
    expect(firstP().textContent).toBe(PROSE);
    expect(firstP()).not.toBe(firstBefore);
    // The chip arrives under the text.
    expect(within(answerBox()).getByText("Claude Code")).toBeTruthy();
  });

  it("reads markdown in the validated answer only: the reply still arriving stays plain text", () => {
    const LIST = "- one\n- two";
    const view = draw(streaming(LIST));
    expect(answerBox().querySelector("ul")).toBeNull();
    expect(firstP().textContent).toBe(LIST);
    redraw(view, settled([{ kind: "text", text: LIST }]));
    expect(answerBox().querySelectorAll("li")).toHaveLength(2);
  });

  it("keeps a newline in the reply still arriving as it is, in a pre-wrapped paragraph with no br", () => {
    draw(streaming("one\ntwo"));
    expect(firstP().textContent).toBe("one\ntwo");
    expect(firstP().className).toContain("whitespace-pre-wrap");
    expect(answerBox().querySelector("br")).toBeNull();
  });

  it("shows the validated text in the same box when the model rephrased it in the call", () => {
    const view = draw(streaming("Roughly two."));
    const before = answerBox();
    redraw(view, settled([{ kind: "text", text: "Exactly two engines." }]));
    // Same note as "keeps the same answer box…" above (the first-paragraph guarantee is gone while the preview stays
    // plain; before P4 this test pinned `expect(firstP()).toBe(before)`, the same paragraph element with new words).
    // P3 must restore that pin when the preview goes through AskText, and must key AskText's error boundary on a
    // fault, not on the text: `key={text}` remounts the parsed subtree, and the paragraph, at every streamed delta.
    // No assertion here can turn red for it today (a rephrased text remounts either way), so this is a note, not a tripwire.
    expect(answerBox()).toBe(before);
    expect(answerBox().textContent).toBe("Exactly two engines.");
    expect(answerBox().textContent).not.toContain("Roughly");
  });

  it("offers no Copy answer or Try again on a preview, and offers both on the validated answer", () => {
    const view = draw(streaming(PROSE));
    expect(screen.queryByRole("button", { name: copy.ASK_COPY_ANSWER })).toBeNull();
    expect(screen.queryByRole("button", { name: copy.ASK_TRY_AGAIN })).toBeNull();
    redraw(view, settled([{ kind: "text", text: PROSE }]));
    expect(screen.getByRole("button", { name: copy.ASK_COPY_ANSWER })).toBeTruthy();
    expect(screen.getByRole("button", { name: copy.ASK_TRY_AGAIN })).toBeTruthy();
  });

  it("ignores a preview that a run which is over somehow carries", () => {
    // The reducer never builds one (it drops the preview at `finished`); the view must not depend on that.
    const over = { phase: "finished", outcome: { kind: "cancelled" }, turns: 1, tokens: null, toolCalls: [], filedProposalIds: [], answer: null, preview: { turn: 1, text: PROSE, at: 0 } };
    draw({ ...live(), run: over as unknown as Turn["run"] });
    expect(screen.queryByTestId("ask-answer")).toBeNull();
  });
});

describe("AskBarView, what a screen reader is told while text streams", () => {
  it("marks the log busy while a preview streams, so the words are not read as they arrive", () => {
    draw(streaming(PROSE));
    expect(log().getAttribute("aria-busy")).toBe("true");
  });

  it("does not mark it busy before text, or after the answer", () => {
    const view = draw(live());
    expect(log().getAttribute("aria-busy")).not.toBe("true");
    redraw(view, streaming(PROSE));
    expect(log().getAttribute("aria-busy")).toBe("true");
    redraw(view, settled([{ kind: "text", text: PROSE }]));
    expect(log().getAttribute("aria-busy")).not.toBe("true");
  });

  it("keeps the preview out of the status line: it says Working once, and the outcome at the end", () => {
    const view = draw(streaming(PROSE));
    const status = screen.getByRole("status");
    expect(status.textContent).toBe(copy.AGENT_RUNNING);
    expect(status.textContent).not.toContain("Two engines");
    redraw(view, settled([{ kind: "text", text: PROSE }]));
    expect(screen.getByRole("status").textContent).not.toContain("Two engines");
  });
});

describe("AskBarView, the steps group beside a preview", () => {
  it("shimmers the Working line until the first text arrives, and not after", () => {
    const view = draw(live({ toolCalls: ["reach"] }));
    expect(within(steps()).getByText(copy.AGENT_RUNNING).className).toContain("animate-shimmer");
    redraw(view, streaming(PROSE, { toolCalls: ["reach"] }));
    expect(within(steps()).getByText(copy.AGENT_RUNNING).className).not.toContain("animate-shimmer");
  });

  it("shimmers again when the text that arrived turns out to be narration and leaves the slot", () => {
    const view = draw(streaming("Let me check.", { toolCalls: ["reach"] }));
    expect(within(steps()).getByText(copy.AGENT_RUNNING).className).not.toContain("animate-shimmer");
    redraw(view, live({ toolCalls: ["reach"], narration: [{ at: 0, text: "Let me check." }] }));
    expect(within(steps()).getByText(copy.AGENT_RUNNING).className).toContain("animate-shimmer");
    expect(screen.queryByTestId("ask-answer")).toBeNull();
  });

  it("closes the group when the first text arrives, as it does for an answer", () => {
    const view = draw(live({ toolCalls: ["reach"] }));
    expect(screen.getByRole("button", { name: copy.AGENT_RUNNING }).getAttribute("aria-expanded")).toBe("true");
    redraw(view, streaming(PROSE, { toolCalls: ["reach"] }));
    expect(screen.getByRole("button", { name: copy.AGENT_RUNNING }).getAttribute("aria-expanded")).toBe("false");
  });

  it("lists a narrated reply's text among the tool lines, where it was said, the last after the last tool", () => {
    draw(live({ toolCalls: ["find_assets", "reach"], narration: [{ at: 1, text: "Now the engines." }, { at: 2, text: "Nearly there." }] }));
    const text = steps().textContent!;
    const at = (needle: string) => text.indexOf(needle);
    expect(at(copy.toolTitle("find_assets"))).toBeGreaterThanOrEqual(0);
    expect(at(copy.toolTitle("find_assets"))).toBeLessThan(at("Now the engines."));
    expect(at("Now the engines.")).toBeLessThan(at(copy.toolTitle("reach")));
    expect(at(copy.toolTitle("reach"))).toBeLessThan(at("Nearly there."));
  });

  it("draws narration as the characters it was written with, and counts steps by tool calls alone", () => {
    draw({ ...settled([{ kind: "text", text: PROSE }]), run: { phase: "finished", outcome: { kind: "answered" }, turns: 2, tokens: 1, toolCalls: ["reach"], filedProposalIds: [], answer: answerOf([{ kind: "text", text: PROSE }]), narration: [{ at: 0, text: "<i>checking</i>" }] }, workedMs: undefined });
    expect(screen.getByRole("button", { name: copy.stepsLine(1) })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: copy.stepsLine(1) }));
    expect(steps().textContent).toContain("<i>checking</i>");
    expect(steps().querySelector("i")).toBeNull();
  });
});

describe("AskBarView, the scroll pill while a run is live", () => {
  const below = () => {
    Object.defineProperty(log(), "scrollHeight", { configurable: true, value: 1000 });
    Object.defineProperty(log(), "clientHeight", { configurable: true, value: 300 });
    log().scrollTop = 0;
    fireEvent.scroll(log());
  };
  const pill = () => screen.queryByRole("button", { name: copy.ASK_SCROLL_BOTTOM_LABEL });

  it("shows while the answer streams below the view, with a mark that more is arriving", () => {
    draw(streaming(PROSE));
    below();
    expect(pill()).not.toBeNull();
    expect(pill()!.querySelector("[data-live-dot]")).not.toBeNull();
  });

  it("carries no such mark once the run is over", () => {
    draw(settled([{ kind: "text", text: PROSE }]));
    below();
    expect(pill()).not.toBeNull();
    expect(pill()!.querySelector("[data-live-dot]")).toBeNull();
  });
});

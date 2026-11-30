// @vitest-environment happy-dom
import { createRef } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { AskBarView, type AskBarViewProps } from "./AskBarView";
import type { Turn } from "../hooks/useAgentRun";
import type { AgentSetup } from "../types/agent";

// The composer's structure: one group, the field above, one toolbar row below holding the provider at the left and
// Send (Stop while live) last. happy-dom lays nothing out, so this pins the DOM contract only. Alignment, spacing,
// the toolbar's single line and the bar's clearance of the pane's foot line are NOT proven here; they need a
// screenshot of the real app.

afterEach(cleanup);

const NONE = [
  { provider: "anthropic", state: "none", model: null },
  { provider: "openai", state: "none", model: null },
  { provider: "gemini", state: "none", model: null },
] as const;
const ONE: AgentSetup = { providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, NONE[1], NONE[2]], selected: "anthropic", busy: false };
const TWO: AgentSetup = {
  providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, { provider: "openai", state: "shell", model: "model-b" }, NONE[2]],
  selected: "openai",
  busy: false,
};
const answered: Turn = {
  key: "turn-1",
  question: "q",
  provider: "anthropic",
  run: { phase: "finished", outcome: { kind: "answered" }, turns: 1, tokens: 10, toolCalls: [], filedProposalIds: [], answer: { blocks: [{ kind: "text", text: "a" }], shortened: false } },
};
const running: Turn = {
  key: "turn-2",
  question: "q2",
  provider: "anthropic",
  run: { phase: "running", runId: "r1", toolCalls: [], filedProposalIds: [], answer: null },
};

function props(over: Partial<AskBarViewProps> = {}): AskBarViewProps {
  return {
    open: true, expanded: false, subjectName: "my machine", setup: ONE, setupFailed: false, turns: [], startError: null, question: "",
    suggestions: [], allSuggestions: [], threads: [], now: 0, fieldRef: createRef<HTMLTextAreaElement>(),
    resolveAsset: () => null, resolveEngine: () => null, pending: null, onDecide: vi.fn(), isBusy: () => false, onOpenSettings: vi.fn(),
    onOpen: vi.fn(), onQuestion: vi.fn(), onSend: vi.fn(), onStop: vi.fn(), onNewChat: vi.fn(), onToggleExpand: vi.fn(), onOpenThread: vi.fn(),
    onPick: vi.fn(), onRetry: vi.fn(), onCheckAgain: vi.fn(), ...over,
  };
}
const draw = (over: Partial<AskBarViewProps> = {}) => {
  const p = props(over);
  const r = render(<AskBarView {...p} />);
  return { p, ...r };
};
const field = () => screen.getByRole("textbox", { name: "Ask about your setup" }) as HTMLTextAreaElement;
const toolbar = () => document.querySelector('[data-align="block-end"]') as HTMLElement;
const controls = (el: HTMLElement) => within(el).getAllByRole("button");
const lastControl = (el: HTMLElement) => controls(el)[controls(el).length - 1];

describe("AskBarView, the composer's two rows", () => {
  it("is one group: the field above, a toolbar row below, and the field is not in the toolbar", () => {
    draw();
    const group = field().closest('[role="group"]') as HTMLElement;
    expect(group).not.toBeNull();
    expect(group.contains(toolbar())).toBe(true);
    expect(toolbar().contains(field())).toBe(false);
    expect(field().compareDocumentPosition(toolbar()) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("holds Send as the last control of the toolbar", () => {
    draw();
    const last = lastControl(toolbar());
    expect(last.getAttribute("aria-label")).toBe("Send");
  });

  it("puts the provider in the toolbar, not beside the field, with Send after it", () => {
    draw();
    const provider = screen.getByTestId("ask-provider");
    expect(toolbar().contains(provider)).toBe(true);
    expect(field().parentElement!.contains(provider)).toBe(false);
    expect(provider.compareDocumentPosition(lastControl(toolbar())) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("puts the provider menu's trigger first in the toolbar and Send last, for two keys", () => {
    draw({ setup: TWO });
    const all = controls(toolbar());
    expect(all[0].getAttribute("aria-label")).toBe("Run with OpenAI");
    expect(lastControl(toolbar()).getAttribute("aria-label")).toBe("Send");
  });

  it("replaces Send with Stop at the end of the toolbar while a run is live", () => {
    draw({ turns: [running] });
    expect(within(toolbar()).queryByRole("button", { name: "Send" })).toBeNull();
    expect(lastControl(toolbar()).getAttribute("aria-label")).toBe("Stop");
  });

  it("keeps the same two rows in the expanded card, with no hard rule above the composer", () => {
    draw({ turns: [answered], expanded: true });
    const group = field().closest('[role="group"]') as HTMLElement;
    expect(group.contains(toolbar())).toBe(true);
    const form = field().closest("form") as HTMLElement;
    expect(form.className).not.toContain("border-t");
    expect(group.className).not.toContain("border-t");
  });

  it("has no toolbar at rest: the pill is the field and the shortcut hint", () => {
    draw({ open: false });
    expect(toolbar()).toBeNull();
    expect(screen.getByText("⌘J")).toBeTruthy();
  });

  it("keeps the same field element when the card opens, so focus survives", () => {
    const p = props({ open: false });
    const { rerender } = render(<AskBarView {...p} />);
    const before = field();
    rerender(<AskBarView {...p} open />);
    expect(field()).toBe(before);
  });

  it("sends once from Send, and Enter still sends while Shift+Enter does not", () => {
    const { p } = draw({ question: "hello" });
    fireEvent.click(screen.getByRole("button", { name: "Send" }));
    expect(p.onSend).toHaveBeenCalledTimes(1);
    expect(p.onSend).toHaveBeenCalledWith("hello");
    fireEvent.keyDown(field(), { key: "Enter", shiftKey: true });
    expect(p.onSend).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(field(), { key: "Enter" });
    expect(p.onSend).toHaveBeenCalledTimes(2);
  });
});

describe("AskBarView, the bar's lift", () => {
  it("sits 40px up, clear of the pane's 30px foot line, and no longer at 16px", () => {
    draw();
    const wrap = screen.getByTestId("ask-bar").className.split(" ");
    expect(wrap).toContain("bottom-10");
    expect(wrap).not.toContain("bottom-4");
  });
});

// Full screen is the expanded state: it fills the content column, one centred reading column, the same composer.
// Column width, centring, the scroll pill's place and the composer sitting at the foot are layout and are NOT proven
// here (happy-dom lays nothing out); they need a screenshot of the real app.
describe("AskBarView, full screen", () => {
  const SUGGESTIONS = [{ id: "broken", text: "What's broken?" }];
  const full = (over: Partial<AskBarViewProps> = {}) => draw({ turns: [answered], expanded: true, suggestions: SUGGESTIONS, ...over });

  it("fills the content column instead of floating 40px up", () => {
    full();
    const wrap = screen.getByTestId("ask-bar").className.split(" ");
    for (const c of ["absolute", "inset-x-0", "top-9", "bottom-0", "z-20", "pointer-events-auto"]) expect(wrap).toContain(c);
    expect(wrap).not.toContain("bottom-10");
    const surface = screen.getByTestId("ask-surface").className;
    expect(surface).not.toContain("shadow-overlay");
    expect(surface).not.toContain("rounded-plane");
  });

  it("is a slim top row: History at the left, then New chat and Collapse, and no subject line", () => {
    const { p } = full({ threads: [{ threadId: "t1", title: "Earlier", startedMs: 0 }] });
    const names = screen.getAllByRole("button").map((b) => b.getAttribute("aria-label"));
    expect(names.indexOf("Recent chats")).toBeLessThan(names.indexOf("New chat"));
    expect(names.indexOf("New chat")).toBeLessThan(names.indexOf("Collapse"));
    expect(screen.queryByText("About my machine")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Collapse" }));
    expect(p.onToggleExpand).toHaveBeenCalledTimes(1);
  });

  it("caps the reading column and the composer at the same width, centred", () => {
    full();
    const log = screen.getByRole("log");
    expect(log.className).toContain("flex-1");
    expect(log.className).not.toContain("h-80");
    const column = screen.getByTestId("ask-answer").closest(".max-w-\\[44rem\\]") as HTMLElement;
    expect(column.className).toContain("mx-auto");
    const form = field().closest("form") as HTMLElement;
    expect(form.className).toContain("max-w-[44rem]");
    expect(form.className).toContain("mx-auto");
  });

  it("keeps the same two-row composer, Send last", () => {
    full();
    expect(toolbar()).not.toBeNull();
    expect(lastControl(toolbar()).getAttribute("aria-label")).toBe("Send");
  });

  it("shows no suggestion chips, even for an empty thread, and keeps the way back out", () => {
    full({ turns: [] });
    expect(screen.queryByText("What's broken?")).toBeNull();
    expect(screen.getByRole("button", { name: "Collapse" })).toBeTruthy();
  });

  it("is not full when closed or not expanded", () => {
    draw({ turns: [answered], expanded: false });
    expect(screen.getByTestId("ask-bar").className).toContain("bottom-10");
    cleanup();
    draw({ open: false, expanded: true, turns: [answered] });
    expect(screen.getByTestId("ask-bar").className).toContain("bottom-10");
  });
});

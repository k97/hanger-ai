// @vitest-environment happy-dom
import { createRef } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { AskBarView, type AskBarViewProps } from "./AskBarView";
import type { Turn } from "../hooks/useAgentRun";
import type { AgentSetup } from "../types/agent";

// The composer's structure: one group, the field above, one toolbar row below holding the provider chip and Send (Stop
// while live) together at the right edge, the chip immediately left of the button. happy-dom lays nothing out, so this pins the DOM contract only. Alignment, spacing,
// the toolbar's single line and the bar's clearance of the pane's foot line are NOT proven here; they need a
// screenshot of the real app.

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
const NONE_SETUP: AgentSetup = { providers: [NONE[0], NONE[1], NONE[2]], selected: null, auto: true, busy: false };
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
const field = () => screen.getByRole("textbox", { name: "Ask about your setup, or ask Hanger to change it" }) as HTMLTextAreaElement;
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

  it("holds the provider chip and Send together at the right edge, the chip immediately before the button", () => {
    draw({ setup: TWO });
    const bar = toolbar();
    expect(bar.children).toHaveLength(1);
    const group = bar.firstElementChild as HTMLElement;
    expect(group.className.split(/\s+/)).toContain("ml-auto");
    const chip = screen.getByTestId("ask-provider");
    const send = screen.getByRole("button", { name: "Send" });
    expect(group.contains(chip)).toBe(true);
    expect(group.contains(send)).toBe(true);
    const inOrder = Array.from(group.querySelectorAll<HTMLElement>("button"));
    expect(inOrder.indexOf(send)).toBe(inOrder.indexOf(chip) + 1);
  });

  it("keeps the chip beside Stop while a run is live (disabled, still in place)", () => {
    draw({ setup: TWO, turns: [running] });
    const group = toolbar().firstElementChild as HTMLElement;
    const inOrder = Array.from(group.querySelectorAll("button"));
    expect(inOrder.map((b) => b.getAttribute("aria-label"))).toEqual(["Run with OpenAI", "Stop"]);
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

// D8: the layout effect writes the field's height from its scrollHeight; a flex item with a 0% basis in the open card's
// auto-height column ignores that height, so the field stayed one line tall and clipped. happy-dom lays nothing out:
// this pins the class contract only (the open field sizes from its own height and caps at six lines, the pill's field
// still takes the row). That the box really grows is for a screenshot of the real app.
describe("AskBarView, the field's growth", () => {
  const classes = () => field().className.split(" ");

  it("sizes the open field from its own height, not a flex basis, and caps it at six lines", () => {
    draw();
    expect(classes()).toContain("flex-none");
    expect(classes()).not.toContain("flex-1");
    // 12px padding either side and 20px leading: six lines is 144px.
    expect(classes()).toContain("max-h-36");
  });

  it("sizes the full-screen field the same way", () => {
    draw({ turns: [answered], expanded: true });
    expect(classes()).toContain("flex-none");
    expect(classes()).not.toContain("flex-1");
  });

  it("keeps the pill's field filling its row", () => {
    draw({ open: false });
    expect(classes()).toContain("flex-1");
    expect(classes()).not.toContain("flex-none");
  });
});

// D6: the no-key line and Open Settings began 9px left of the field's text. The text sits at the form's padding, the group's
// 1px border and the field's p-3: 18px in the card (px-1.25, the glass pass's concentric padding), 25px in full screen
// (px-3). A class contract (happy-dom lays nothing out); the alignment itself needs a frame.
describe("AskBarView, the status lines' left edge", () => {
  const INSET = "px-[18px]";
  const FULL_INSET = "px-[25px]";

  it("starts the no-key line and Open Settings at the field's text, in the card", () => {
    draw({ setup: NONE_SETUP });
    expect((field().closest("form") as HTMLElement).className).toContain("px-1.25");
    expect(field().className.split(" ")).toContain("p-3");
    expect(screen.getByRole("status").className.split(" ")).toContain(INSET);
    const actions = screen.getByRole("button", { name: "Open Settings" }).parentElement as HTMLElement;
    expect(actions.className.split(" ")).toContain(INSET);
    expect(screen.getByRole("status").className).not.toContain("px-4");
    expect(actions.className).not.toContain("px-4");
  });

  it("does the same in full screen", () => {
    draw({ setup: NONE_SETUP, turns: [answered], expanded: true });
    expect(screen.getByRole("status").className.split(" ")).toContain(FULL_INSET);
    expect((screen.getByRole("button", { name: "Open Settings" }).parentElement as HTMLElement).className.split(" ")).toContain(FULL_INSET);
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

  it("shows no suggestion chips once there is a thread, and keeps the way back out", () => {
    full();
    expect(screen.queryByText("What's broken?")).toBeNull();
    expect(screen.getByRole("button", { name: "Collapse" })).toBeTruthy();
  });

  // The empty chat used to be a blank column with the field in it. Where the row sits on screen is a screenshot's question.
  describe("with nothing asked yet", () => {
    it("shows the chips row above the field, in the reading column, and keeps the way back out", () => {
      full({ turns: [] });
      const chips = screen.getByTestId("ask-chips");
      expect(within(chips).getByText("What's broken?")).toBeTruthy();
      expect(chips.compareDocumentPosition(field()) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
      expect(chips.closest(".max-w-\\[44rem\\]")).not.toBeNull();
      expect(screen.getByRole("button", { name: "Collapse" })).toBeTruthy();
    });

    it("sends a chip's text as asked, and does not repeat History beside the header's", () => {
      const { p } = full({ turns: [], threads: [{ threadId: "t1", title: "Earlier", startedMs: 0 }] });
      fireEvent.click(within(screen.getByTestId("ask-chips")).getByText("What's broken?"));
      expect(p.onSend).toHaveBeenCalledWith("What's broken?");
      expect(screen.getAllByRole("button", { name: "Recent chats" })).toHaveLength(1);
    });

    it("draws no chips when there is no key to run them", () => {
      full({ turns: [], setup: NONE_SETUP });
      expect(screen.queryByTestId("ask-chips")).toBeNull();
    });
  });

  it("is not full when closed or not expanded", () => {
    draw({ turns: [answered], expanded: false });
    expect(screen.getByTestId("ask-bar").className).toContain("bottom-10");
    cleanup();
    draw({ open: false, expanded: true, turns: [answered] });
    expect(screen.getByTestId("ask-bar").className).toContain("bottom-10");
  });
});

// Hairlines and one surface step. happy-dom paints nothing, so this pins the class contract; that the borders read as
// 1px and the greys match in both themes needs a screenshot of the real app.
describe("AskBarView, borders and surfaces", () => {
  const THICK = /(^|:)(border-[2-9]|border-[xytblr]-[2-9]|ring|ring-[\w[\]./-]+|outline-[2-9])$/;
  const tokens = (el: Element) => el.className.toString().split(/\s+/).filter(Boolean);
  const states: [string, Partial<AskBarViewProps>][] = [
    ["idle pill", { open: false }],
    ["focused with chips", { suggestions: [{ id: "a", text: "What's broken?" }] }],
    ["open card", { turns: [answered] }],
    ["full screen", { turns: [answered], expanded: true }],
    ["no key", { setup: NONE_SETUP }],
    ["start error", { startError: "unreachable" }],
  ];

  it.each(states)("draws no border, ring or outline thicker than 1px anywhere in the %s", (_n, over) => {
    draw(over);
    for (const el of Array.from(screen.getByTestId("ask-bar").querySelectorAll("*"))) {
      expect(tokens(el).filter((c) => THICK.test(c)), el.outerHTML.slice(0, 80)).toEqual([]);
    }
  });

  it("gives the outer surface and the inner group the same resting border token, and no mismatched line-2", () => {
    draw();
    const surface = tokens(screen.getByTestId("ask-surface"));
    const group = tokens(field().closest('[role="group"]') as HTMLElement);
    expect(surface).toContain("border-line");
    expect(group).toContain("border-line");
    expect(group).not.toContain("border-line-2");
    expect(surface).not.toContain("focus-within:border-ink-3");
  });

  it("steps the focused field's border by one token on the inner group when open, and on the pill when closed", () => {
    draw();
    expect(tokens(field().closest('[role="group"]') as HTMLElement)).toContain("focus-within:border-line-2");
    expect(tokens(screen.getByTestId("ask-surface"))).not.toContain("focus-within:border-line-2");
    cleanup();
    draw({ open: false });
    expect(tokens(screen.getByTestId("ask-surface"))).toContain("focus-within:border-line-2");
  });

  it("sets the field one surface step off the card: the group is plane, the glass (the page token at alpha) is the card, the field paints nothing", () => {
    draw();
    expect(tokens(screen.getByTestId("ask-surface"))).toContain("ask-glass");
    expect(tokens(field().closest('[role="group"]') as HTMLElement)).toContain("bg-plane");
    expect(tokens(field())).toContain("bg-transparent");
    expect(tokens(field())).not.toContain("bg-page");
  });
});

// The provider control is a chip: the provider's mark, then the stored model's name (the provider's own name when none is
// stored). happy-dom cannot show the mark, the truncation of a long model id or the chip's height; those need a screenshot.
describe("AskBarView, the provider chip", () => {
  const cls = (el: Element) => el.className.toString().split(/\s+/);
  const GEMINI_ONLY: AgentSetup = { providers: [NONE[0], NONE[1], { provider: "gemini", state: "keychain", model: null }], selected: "gemini", auto: false, busy: false };

  it("is the model menu's button for one key too: the mark, then the model's name, a chevron", () => {
    draw();
    const chip = screen.getByTestId("ask-provider");
    expect(chip.tagName).toBe("BUTTON");
    expect(chip.textContent).toContain("model-a");
    expect(chip.querySelector("svg[data-brand='claude_ai']")).not.toBeNull();
    expect(chip.querySelectorAll("svg")).toHaveLength(2);
    for (const c of ["h-8", "rounded-control", "text-base-app", "text-ink-2", "inline-flex"]) expect(cls(chip)).toContain(c);
    expect(cls(chip)).not.toContain("h-7");
    expect(cls(chip).some((c) => c === "border" || c.startsWith("border-"))).toBe(false);
  });

  it("falls back to the provider's name when no model is stored, and draws Gemini's mark", () => {
    draw({ setup: GEMINI_ONLY });
    const chip = screen.getByTestId("ask-provider");
    expect(chip.textContent).toBe("Gemini");
    expect(chip.querySelector("svg[data-brand='gemini']")).not.toBeNull();
  });

  it("draws a neutral icon for OpenAI, which the brand sprite has no mark for", () => {
    draw({ setup: { ...TWO, selected: "openai" } });
    const chip = screen.getByRole("button", { name: "Run with OpenAI" });
    expect(chip.querySelector("[data-brand]")).toBeNull();
    expect(chip.querySelectorAll("svg").length).toBeGreaterThanOrEqual(2);
  });

  it("is the same chip as a menu for two keys: mark, model, chevron, the same look and the same name", () => {
    draw({ setup: TWO });
    const chip = screen.getByRole("button", { name: "Run with OpenAI" });
    expect(chip.textContent).toContain("model-b");
    expect(chip.querySelectorAll("svg")).toHaveLength(2);
    for (const c of ["h-8", "rounded-control", "text-base-app", "text-ink-2", "inline-flex"]) expect(cls(chip)).toContain(c);
    expect(cls(chip)).not.toContain("h-7");
    expect(cls(chip).some((c) => c === "border" || c.startsWith("border-"))).toBe(false);
  });

  it("follows the pick: the mark and the label change with the selected provider", () => {
    const p = props({ setup: TWO });
    const { rerender } = render(<AskBarView {...p} />);
    expect(screen.getByRole("button", { name: "Run with OpenAI" }).textContent).toContain("model-b");
    rerender(<AskBarView {...p} setup={{ ...TWO, selected: "anthropic" }} />);
    const chip = screen.getByRole("button", { name: "Run with Anthropic" });
    expect(chip.textContent).toContain("model-a");
    expect(chip.querySelector("svg[data-brand='claude_ai']")).not.toBeNull();
  });
});

// The chips row's two controls carry a hairline and the pill; the questions between them stay bare. Class contract: that
// they read as controls at the same 28px needs a screenshot of the real bar.
describe("AskBarView, the chips row's bordered controls", () => {
  const tokens = (el: Element) => el.className.toString().split(/\s+/).filter(Boolean);
  const SUGGESTIONS = [{ id: "broken", text: "What's broken?" }];
  const THREADS = [{ threadId: "t1", title: "Earlier", startedMs: 0 }];
  const row = () => screen.getByTestId("ask-chips");

  it("gives the History button a 1px hairline, the pill and the same 28px box", () => {
    draw({ suggestions: SUGGESTIONS, allSuggestions: SUGGESTIONS, threads: THREADS });
    const history = within(row()).getByRole("button", { name: "Recent chats" });
    for (const c of ["border", "border-line", "rounded-pill", "size-7"]) expect(tokens(history)).toContain(c);
  });

  it("gives All suggestions a 1px hairline, the pill and the same 28px height", () => {
    draw({ suggestions: SUGGESTIONS, allSuggestions: SUGGESTIONS, threads: THREADS });
    const all = within(row()).getByRole("button", { name: "All suggestions" });
    for (const c of ["border", "border-line", "rounded-pill", "h-7"]) expect(tokens(all)).toContain(c);
    expect(tokens(all)).not.toContain("rounded-control");
  });

  it("leaves the question chips borderless", () => {
    draw({ suggestions: SUGGESTIONS, allSuggestions: SUGGESTIONS, threads: THREADS });
    const chip = within(row()).getByRole("button", { name: "What's broken?" });
    expect(tokens(chip).some((c) => c === "border" || c.startsWith("border-"))).toBe(false);
    for (const c of ["rounded-control", "h-7"]) expect(tokens(chip)).toContain(c);
  });

  it("keeps the header's history button as it was: the border is the chips row's", () => {
    draw({ turns: [answered], threads: THREADS });
    expect(tokens(screen.getByRole("button", { name: "Recent chats" })).some((c) => c === "border" || c.startsWith("border-"))).toBe(false);
  });
});

// Send and Stop are one material, the full gel: the `gel-send` utility (index.css), whose fill and arrow are two
// tokens. 28px, an arrow at 14 and a stop square at 12. happy-dom paints nothing: the gel, its glow and its states are for
// a screenshot.
describe("AskBarView, the send button's material", () => {
  const cls = (el: Element) => el.className.toString().split(/\s+/);

  it("is the gel at 28px, not the flat fill, with the arrow at 14", () => {
    draw({ question: "hello" });
    const send = screen.getByRole("button", { name: "Send" });
    expect(cls(send)).toContain("gel-send");
    expect(cls(send)).toContain("size-7");
    expect(cls(send)).not.toContain("bg-fill");
    expect(send.querySelector("svg")?.getAttribute("width")).toBe("14");
  });

  it("is disabled on an empty field, and enabled with text", () => {
    draw();
    expect((screen.getByRole("button", { name: "Send" }) as HTMLButtonElement).disabled).toBe(true);
    cleanup();
    draw({ question: "hello" });
    expect((screen.getByRole("button", { name: "Send" }) as HTMLButtonElement).disabled).toBe(false);
  });

  it("is the same material while running, with the stop square at 12", () => {
    draw({ turns: [running] });
    const stop = screen.getByRole("button", { name: "Stop" });
    expect(cls(stop)).toContain("gel-send");
    expect(cls(stop)).toContain("size-7");
    expect(cls(stop)).not.toContain("bg-fill");
    expect(stop.querySelector("svg")?.getAttribute("width")).toBe("12");
  });
});

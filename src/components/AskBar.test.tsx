// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import AskBar from "./AskBar";
import type { AgentSetup, Subject } from "../types/agent";
import type { AskContext } from "../utils/askSuggestions";
import * as copy from "../utils/agentCopy";

// A unit-level mock of the Tauri API: logic only, not UI evidence. happy-dom lays nothing out and has no real
// focus ring or pointer, so these pin the wiring (which key does what, what each act asks the backend); how the
// bar looks and feels is for the screenshot.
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

const NONE = [
  { provider: "anthropic", state: "none", model: null },
  { provider: "openai", state: "none", model: null },
  { provider: "gemini", state: "none", model: null },
] as const;
const ONE: AgentSetup = { providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, NONE[1], NONE[2]], selected: "anthropic", auto: false, busy: false };
const NO_KEY: AgentSetup = { providers: [...NONE], selected: null, auto: true, busy: false };
const MACHINE: Subject = { kind: "machine" };
const ENGINE: Subject = { kind: "engine", engine_id: "codex" };
const CONTEXT: AskContext = { screen: "global", selection: { kind: "none" } };
const THREADS = [{ thread_id: "7f0e6d8a-0000-4000-8000-000000000001", title: "Older chat", started_ms: new Date(2026, 10, 29, 20).getTime() }];

const onOpenSettings = vi.fn();
const base = {
  hidden: false,
  navKey: "machine",
  focusRequest: 0,
  context: CONTEXT,
  subject: MACHINE,
  subjectName: "my machine",
  resolveAsset: () => null,
  resolveEngine: () => null,
  pending: null,
  onDecide: () => {},
  isBusy: () => false,
  onOpenSettings,
};
type Props = Parameters<typeof AskBar>[0];

let replies: Record<string, unknown> = {};
function backend(over: Record<string, unknown> = {}) {
  replies = { get_agent_setup: ONE, start_agent_run: "run-1", list_agent_threads: [], ...over };
  invoke.mockImplementation(async (cmd: string) => {
    const r = replies[cmd];
    if (r instanceof Error) throw r.message;
    return typeof r === "function" ? (r as () => unknown)() : (r ?? null);
  });
}
const calls = (cmd: string) => invoke.mock.calls.filter(([c]) => c === cmd);
const flush = () => act(async () => {});
const emit = (raw: unknown) => act(() => channel!.onmessage(raw));
const mount = async (over: Partial<Props> = {}) => {
  const view = render(<AskBar {...base} {...over} />);
  await flush();
  return { ...view, again: async (next: Partial<Props>) => { view.rerender(<AskBar {...base} {...over} {...next} />); await flush(); } };
};
const field = () => screen.getByRole("textbox", { name: "Ask about your setup, or ask Hanger to change it" }) as HTMLTextAreaElement;
const card = () => screen.queryByTestId("ask-card");
const key = (init: KeyboardEventInit, target: Window | Document | Element = window) => fireEvent.keyDown(target, init);
const type = (text: string) => fireEvent.change(field(), { target: { value: text } });
const start = async (q = "What reads this?") => {
  field().focus();
  await flush(); // the first open asks the setup, and Send waits for the answer
  type(q);
  fireEvent.keyDown(field(), { key: "Enter" });
  await flush();
  emit({ kind: "started", run_id: "run-1" });
};
const answered = (text = "Three engines read it.") => {
  emit({ kind: "answered", answer: { blocks: [{ kind: "text", text }] } });
  emit({ kind: "finished", outcome: { kind: "answered" }, turns: 1, tokens: 10 });
};

// happy-dom reports no Mac platform, so the shortcut key is stubbed as Command unless a test says otherwise.
const platform = (name: string) => vi.spyOn(navigator, "platform", "get").mockReturnValue(name);
beforeEach(() => {
  platform("MacIntel");
  invoke.mockReset();
  onOpenSettings.mockReset();
  channel = null;
  backend();
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("AskBar, opening and closing", () => {
  it("rests as the pill, and opens to the suggestions when the field takes focus", async () => {
    await mount();
    expect(card()).toBeNull();
    act(() => field().focus());
    expect(card()).not.toBeNull();
    expect(screen.getByRole("button", { name: "What's broken?" })).toBeTruthy();
  });

  it("opens on a click of the surface, which still opens a bar whose field takes no typing", async () => {
    backend({ get_agent_setup: NO_KEY });
    await mount();
    fireEvent.click(screen.getByTestId("ask-surface"));
    await flush();
    expect(screen.getByRole("status").textContent).toBe(copy.NO_KEY_LINE);
    expect(field().readOnly).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: "Open Settings" }));
    expect(onOpenSettings).toHaveBeenCalledTimes(1);
  });

  it("opens the no-key card from a click on the field itself, which cannot be disabled or WKWebView never sends the click", async () => {
    backend({ get_agent_setup: NO_KEY });
    await mount();
    fireEvent.click(field());
    await flush();
    expect(card()).not.toBeNull();
    expect(screen.getByRole("status").textContent).toBe(copy.NO_KEY_LINE);
    // happy-dom bubbles a click on a disabled control, so the click above would open the card for a `disabled`
    // field too. Only the readOnly and aria-disabled assertions guard the regression; WKWebView, which sends no
    // click to a disabled control, is for the screenshot.
    expect(field().readOnly).toBe(true);
    expect(field().getAttribute("aria-disabled")).toBe("true");
    fireEvent.keyDown(field(), { key: "Enter" });
    await flush();
    expect(calls("start_agent_run")).toHaveLength(0);
  });

  it("toggles on Cmd+J: closed opens and focuses, focused collapses and blurs, unfocused focuses", async () => {
    await mount();
    key({ key: "j", metaKey: true });
    expect(card()).not.toBeNull();
    expect(document.activeElement).toBe(field());
    key({ key: "j", metaKey: true });
    expect(card()).toBeNull();
    expect(document.activeElement).not.toBe(field());
    key({ key: "j", metaKey: true });
    act(() => field().blur());
    expect(card()).not.toBeNull(); // blur alone does not close it
    key({ key: "j", metaKey: true });
    expect(card()).not.toBeNull();
    expect(document.activeElement).toBe(field());
  });

  it("takes Command and not Control on a Mac, where Ctrl+J and Ctrl+N move the caret in a field", async () => {
    await mount();
    key({ key: "j", shiftKey: true, metaKey: true });
    key({ key: "j" });
    key({ key: "j", ctrlKey: true });
    key({ key: "n", ctrlKey: true });
    expect(card()).toBeNull();
    key({ key: "n", metaKey: true });
    expect(card()).not.toBeNull();
  });

  it("takes Control and not Command elsewhere", async () => {
    platform("Win32");
    await mount();
    key({ key: "j", metaKey: true });
    expect(card()).toBeNull();
    key({ key: "j", ctrlKey: true });
    expect(card()).not.toBeNull();
    key({ key: "j", ctrlKey: true });
    expect(card()).toBeNull();
    key({ key: "n", ctrlKey: true });
    expect(card()).not.toBeNull();
  });

  it("collapses on Esc and consumes it", async () => {
    await mount();
    key({ key: "j", metaKey: true });
    const esc = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    act(() => void window.dispatchEvent(esc));
    expect(card()).toBeNull();
    expect(esc.defaultPrevented).toBe(true);
  });

  it("takes Esc before a listener that was added earlier on the window, so App's inspector Esc sees it handled", async () => {
    const seen: boolean[] = [];
    const earlier = (e: KeyboardEvent) => e.key === "Escape" && seen.push(e.defaultPrevented);
    window.addEventListener("keydown", earlier);
    await mount();
    key({ key: "j", metaKey: true });
    key({ key: "Escape" });
    window.removeEventListener("keydown", earlier);
    expect(seen).toEqual([true]);
  });

  it("leaves Esc to a menu that is open: the menu closes and the card stays", async () => {
    await mount();
    key({ key: "j", metaKey: true });
    await flush(); // the first open asks the setup
    fireEvent.click(screen.getByRole("button", { name: "All suggestions" }));
    expect(screen.getByRole("menu")).toBeTruthy();
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(screen.queryByRole("menu")).toBeNull();
    expect(card()).not.toBeNull();
  });

  it("collapses on a press outside the surface, and not on one inside it", async () => {
    await mount();
    key({ key: "j", metaKey: true });
    fireEvent.pointerDown(screen.getByTestId("ask-card"));
    expect(card()).not.toBeNull();
    fireEvent.pointerDown(document.body);
    expect(card()).toBeNull();
  });

  it("does not collapse on a press inside a menu's portal, or on the approval band elsewhere", async () => {
    await mount();
    key({ key: "j", metaKey: true });
    await flush(); // the first open asks the setup
    fireEvent.click(screen.getByRole("button", { name: "All suggestions" }));
    fireEvent.pointerDown(screen.getByRole("menu"));
    expect(card()).not.toBeNull();
    const wrapper = document.createElement("div");
    wrapper.setAttribute("data-radix-popper-content-wrapper", "");
    const inner = document.createElement("span");
    wrapper.appendChild(inner);
    document.body.appendChild(wrapper);
    fireEvent.pointerDown(inner);
    expect(card()).not.toBeNull();
    const band = document.createElement("ul");
    band.setAttribute("data-testid", "proposal-band");
    document.body.appendChild(band);
    fireEvent.pointerDown(band);
    expect(card()).not.toBeNull();
    wrapper.remove();
    band.remove();
  });

  it("does not stop a run when it collapses on a press outside", async () => {
    await mount();
    await start();
    fireEvent.pointerDown(document.body);
    expect(card()).toBeNull();
    expect(calls("cancel_agent_run")).toHaveLength(0);
    answered("Still arriving.");
    key({ key: "j", metaKey: true });
    expect(screen.getByText("Still arriving.")).toBeTruthy();
  });

  it("opens and focuses on a focusRequest tick, and not on mount", async () => {
    const { again } = await mount({ focusRequest: 3 });
    expect(card()).toBeNull();
    await again({ focusRequest: 4 });
    expect(card()).not.toBeNull();
    expect(document.activeElement).toBe(field());
  });
});

describe("AskBar, sending", () => {
  it("sends on Enter with the subject as it is at that moment, then empties the field", async () => {
    const { again } = await mount();
    key({ key: "j", metaKey: true });
    await again({ subject: ENGINE });
    type("What does this engine read?");
    fireEvent.keyDown(field(), { key: "Enter" });
    await flush();
    const args = calls("start_agent_run")[0][1] as { subject: Subject; question: string; threadId: string };
    expect(args.subject).toEqual(ENGINE);
    expect(args.question).toBe("What does this engine read?");
    expect(args.threadId).toMatch(/^[0-9a-f-]{36}$/);
    expect(field().value).toBe("");
  });

  it("sends a chip's text at once, and the thread's next question carries the same thread id", async () => {
    await mount();
    key({ key: "j", metaKey: true });
    await flush(); // the first open asks the setup
    fireEvent.click(screen.getByRole("button", { name: "What's broken?" }));
    await flush();
    emit({ kind: "started", run_id: "run-1" });
    answered();
    type("And the rules?");
    fireEvent.keyDown(field(), { key: "Enter" });
    await flush();
    const [first, second] = calls("start_agent_run").map(([, a]) => a as { question: string; threadId: string });
    expect(first.question).toBe("What's broken?");
    expect(second.threadId).toBe(first.threadId);
  });

  it("inserts a newline on Shift+Enter and sends nothing", async () => {
    await mount();
    key({ key: "j", metaKey: true });
    type("one");
    fireEvent.keyDown(field(), { key: "Enter", shiftKey: true });
    await flush();
    expect(calls("start_agent_run")).toHaveLength(0);
  });

  it("sends on Cmd+Enter", async () => {
    await mount();
    key({ key: "j", metaKey: true });
    await flush(); // the first open asks the setup
    type("one");
    fireEvent.keyDown(field(), { key: "Enter", metaKey: true });
    await flush();
    expect(calls("start_agent_run")).toHaveLength(1);
  });

  it("ignores Enter during IME composition", async () => {
    await mount();
    key({ key: "j", metaKey: true });
    type("かな");
    fireEvent.keyDown(field(), { key: "Enter", isComposing: true });
    fireEvent.keyDown(field(), { key: "Enter", keyCode: 229 });
    await flush();
    expect(calls("start_agent_run")).toHaveLength(0);
    expect(field().value).toBe("かな");
  });

  it("sends nothing on Enter while a run is live", async () => {
    await mount();
    await start();
    type("second");
    fireEvent.keyDown(field(), { key: "Enter" });
    await flush();
    expect(calls("start_agent_run")).toHaveLength(1);
    expect(field().value).toBe("second");
  });

  it("stops the run from the Stop button", async () => {
    await mount();
    await start();
    fireEvent.click(screen.getByRole("button", { name: "Stop" }));
    await flush();
    expect(calls("cancel_agent_run")).toEqual([["cancel_agent_run", { runId: "run-1" }]]);
  });

  it("puts the question back in the field when the run is refused before it starts", async () => {
    backend({ start_agent_run: new Error("not_scanned_yet") });
    await mount();
    key({ key: "j", metaKey: true });
    await flush(); // the first open asks the setup
    type("Will it start?");
    fireEvent.keyDown(field(), { key: "Enter" });
    await flush();
    expect(field().value).toBe("Will it start?");
    expect(screen.getByRole("status").textContent).toBe(copy.NOT_SCANNED_LINE);
  });

  it("asks the last question again from Try again", async () => {
    await mount();
    await start("Why did it fail?");
    emit({ kind: "finished", outcome: { kind: "failed", code: "unreachable" }, turns: 1, tokens: null });
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await flush();
    expect(calls("start_agent_run").map(([, a]) => (a as { question: string }).question)).toEqual(["Why did it fail?", "Why did it fail?"]);
  });
});

describe("AskBar, Try again after a provider's busy reply", () => {
  it("sends the same question on the same thread", async () => {
    await mount();
    await start("Why did it fail?");
    emit({ kind: "finished", outcome: { kind: "failed", code: "provider_error", detail: { http_status: 503, message: "overloaded" } }, turns: 1, tokens: null });
    expect(screen.getByRole("status").textContent).toContain("overloaded");
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await flush();
    const sent = calls("start_agent_run").map(([, a]) => a as { question: string; threadId: string | null });
    expect(sent.map((a) => a.question)).toEqual(["Why did it fail?", "Why did it fail?"]);
    expect(sent[0].threadId).toBeTruthy();
    expect(sent[1].threadId).toBe(sent[0].threadId);
  });
});

describe("AskBar, a new chat and the history", () => {
  it("starts a new chat on Cmd+N: opens the bar, clears the thread, focuses the field", async () => {
    await mount();
    await start();
    answered();
    expect(screen.getByText("Three engines read it.")).toBeTruthy();
    key({ key: "j", metaKey: true }); // collapse
    key({ key: "n", metaKey: true });
    expect(card()).not.toBeNull();
    expect(screen.queryByText("Three engines read it.")).toBeNull();
    expect(document.activeElement).toBe(field());
    // The next question is a new thread.
    type("Fresh?");
    fireEvent.keyDown(field(), { key: "Enter" });
    await flush();
    const [first, second] = calls("start_agent_run").map(([, a]) => (a as { threadId: string }).threadId);
    expect(second).not.toBe(first);
  });

  it("only opens and focuses on Cmd+N while a run is live, and clears nothing", async () => {
    await mount();
    await start();
    fireEvent.pointerDown(document.body);
    expect(card()).toBeNull();
    key({ key: "n", metaKey: true });
    expect(card()).not.toBeNull();
    expect(document.activeElement).toBe(field());
    expect(screen.getByText("What reads this?")).toBeTruthy();
  });

  it("lists the history once a thread exists, and opens a thread that is picked", async () => {
    backend({
      list_agent_threads: THREADS.map((t) => ({ thread_id: t.thread_id, title: t.title, started_ms: t.started_ms })),
      get_agent_thread: [{ run_id: "old-1", question: "An old question", tool_calls: [], answer: { blocks: [{ kind: "text", text: "An old answer" }] }, outcome: { kind: "answered" } }],
    });
    await mount();
    key({ key: "j", metaKey: true });
    await flush();
    fireEvent.click(screen.getByRole("button", { name: "Recent chats" }));
    fireEvent.click(screen.getByRole("menuitem", { name: /Older chat/ }));
    await flush();
    expect(calls("get_agent_thread")).toEqual([["get_agent_thread", { threadId: THREADS[0].thread_id }]]);
    expect(screen.getByText("An old question")).toBeTruthy();
    expect(screen.getByText("An old answer")).toBeTruthy();
  });

  it("says so when a chat will not open, and keeps what was on screen", async () => {
    backend({
      list_agent_threads: [{ thread_id: THREADS[0].thread_id, title: THREADS[0].title, started_ms: THREADS[0].started_ms }],
      get_agent_thread: new Error("bad_thread"),
    });
    await mount();
    await start("Kept?");
    answered();
    fireEvent.click(screen.getByRole("button", { name: "Recent chats" }));
    fireEvent.click(screen.getByRole("menuitem", { name: /Older chat/ }));
    await flush();
    expect(screen.getByRole("status").textContent).toContain(copy.ASK_THREAD_FAILED_LINE);
    expect(screen.getByText("Kept?")).toBeTruthy();
  });

  it("toggles the taller card from Expand", async () => {
    await mount();
    await start();
    answered();
    fireEvent.click(screen.getByRole("button", { name: "Expand" }));
    expect(screen.getByRole("button", { name: "Collapse" })).toBeTruthy();
  });
});

describe("AskBar, full screen", () => {
  const expand = async () => {
    await mount();
    await start();
    answered();
    fireEvent.click(screen.getByRole("button", { name: "Expand" }));
  };

  it("Esc leaves full screen for the card with the thread intact, and a second Esc collapses", async () => {
    await expand();
    expect(screen.getByRole("button", { name: "Collapse" })).toBeTruthy();
    key({ key: "Escape" });
    expect(card()).not.toBeNull();
    expect(screen.getByRole("button", { name: "Expand" })).toBeTruthy();
    expect(screen.getByText("Three engines read it.")).toBeTruthy();
    key({ key: "Escape" });
    expect(card()).toBeNull();
  });

  it("does not collapse on a press outside the surface while full, and tells the shell when it is full", async () => {
    const onFullChange = vi.fn();
    await mount({ onFullChange });
    await start();
    answered();
    fireEvent.click(screen.getByRole("button", { name: "Expand" }));
    expect(onFullChange).toHaveBeenLastCalledWith(true);
    fireEvent.pointerDown(document.body);
    expect(card()).not.toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Collapse" }));
    expect(onFullChange).toHaveBeenLastCalledWith(false);
    fireEvent.pointerDown(document.body);
    expect(card()).toBeNull();
  });

  it("a collapse (Cmd+J from the field) resets the size, so the next open is the card", async () => {
    await expand();
    act(() => field().focus());
    key({ key: "j", metaKey: true });
    expect(card()).toBeNull();
    key({ key: "j", metaKey: true });
    expect(screen.getByRole("button", { name: "Expand" })).toBeTruthy();
  });
});

describe("AskBar, hidden and navigation", () => {
  it("draws nothing and answers no key while hidden, and keeps the thread for when it returns", async () => {
    const { again } = await mount();
    await start();
    answered();
    await again({ hidden: true });
    expect(screen.queryByTestId("ask-bar")).toBeNull();
    key({ key: "j", metaKey: true });
    key({ key: "n", metaKey: true });
    await again({ hidden: false });
    key({ key: "j", metaKey: true });
    expect(screen.getByText("What reads this?")).toBeTruthy();
    expect(screen.getByText("Three engines read it.")).toBeTruthy();
  });

  it("keeps a live run alive through a visit while hidden", async () => {
    const { again } = await mount();
    await start();
    await again({ hidden: true });
    answered("Finished while hidden.");
    await again({ hidden: false });
    key({ key: "j", metaKey: true });
    expect(screen.getByText("Finished while hidden.")).toBeTruthy();
    expect(calls("cancel_agent_run")).toHaveLength(0);
  });

  it("collapses on a navKey change and does not cancel the run", async () => {
    const { again } = await mount();
    await start();
    expect(card()).not.toBeNull();
    await again({ navKey: "review" });
    expect(card()).toBeNull();
    expect(calls("cancel_agent_run")).toHaveLength(0);
    answered("Arrived after the move.");
    key({ key: "j", metaKey: true });
    expect(screen.getByText("Arrived after the move.")).toBeTruthy();
  });

  it("does not collapse for a rerender with the same navKey", async () => {
    const { again } = await mount();
    key({ key: "j", metaKey: true });
    await again({ subjectName: "Codex", subject: ENGINE });
    expect(card()).not.toBeNull();
    expect(within(screen.getByTestId("ask-card")).queryByText("About Codex")).toBeNull(); // no thread yet: no header
  });
});

describe("AskBar, the setup is asked when the card first opens", () => {
  // The bar mounts with the app, and each ask runs a login shell: nobody who never opens it pays for one.
  it("asks nothing at mount, on a change of screen, on a visit to Settings or on a timer before the first open", async () => {
    vi.useFakeTimers();
    const { again } = await mount({ navKey: "profile" });
    await again({ navKey: "review" });
    await again({ navKey: "settings", hidden: true });
    await again({ navKey: "plugins", hidden: false });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(60_000);
    });
    expect(calls("get_agent_setup")).toHaveLength(0);
    vi.useRealTimers();
  });

  it("asks exactly once when the field first takes focus, and not again on a later open while a provider is selected", async () => {
    await mount();
    act(() => field().focus());
    await flush();
    expect(calls("get_agent_setup")).toHaveLength(1);
    key({ key: "Escape" });
    expect(card()).toBeNull();
    act(() => field().focus());
    key({ key: "j", metaKey: true });
    await flush();
    expect(calls("get_agent_setup")).toHaveLength(1);
  });

  it("asks on the first open by Command+J, and by a focus request from the palette", async () => {
    const { unmount } = await mount();
    key({ key: "j", metaKey: true });
    await flush();
    expect(calls("get_agent_setup")).toHaveLength(1);
    unmount();
    invoke.mockClear();
    const second = await mount({ focusRequest: 0 });
    expect(calls("get_agent_setup")).toHaveLength(0);
    await second.again({ focusRequest: 1 });
    expect(calls("get_agent_setup")).toHaveLength(1);
  });

  it("shows the pending line and sends nothing while the first answer has not come", async () => {
    invoke.mockImplementation((cmd: string) => (cmd === "get_agent_setup" ? new Promise(() => {}) : Promise.resolve(cmd === "list_agent_threads" ? [] : null)));
    await mount();
    act(() => field().focus());
    expect(screen.getByRole("status").textContent).toBe(copy.READINESS_PENDING_LINE);
    type("What reads this?");
    fireEvent.keyDown(field(), { key: "Enter" });
    await flush();
    expect((screen.getByRole("button", { name: copy.ASK_SEND_LABEL }) as HTMLButtonElement).disabled).toBe(true);
    expect(calls("start_agent_run")).toHaveLength(0);
  });

  it("asks on a change of screen once opened, when the last answer was no key", async () => {
    backend({ get_agent_setup: NO_KEY });
    const { again } = await mount({ navKey: "profile" });
    fireEvent.click(field());
    await flush();
    expect(calls("get_agent_setup")).toHaveLength(1);
    await again({ navKey: "review" });
    expect(calls("get_agent_setup")).toHaveLength(2);
  });
});

describe("AskBar, the setup after Settings", () => {
  // The first open asks (see the describe above); these start from a bar that has been opened once.
  const opened = async (over: Partial<Props> = {}) => {
    const view = await mount(over);
    fireEvent.click(field());
    await flush();
    expect(calls("get_agent_setup")).toHaveLength(1);
    return view;
  };

  it("asks the setup again when the bar comes back from Settings, and not while hidden", async () => {
    const { again } = await opened({ navKey: "profile" });
    await again({ navKey: "settings", hidden: true });
    expect(calls("get_agent_setup")).toHaveLength(1);
    // A key was saved in Settings; the reply now differs.
    replies.get_agent_setup = ONE;
    await again({ navKey: "profile", hidden: false });
    expect(calls("get_agent_setup")).toHaveLength(2);
  });

  it("shows a key that appeared between Settings and Global", async () => {
    backend({ get_agent_setup: NO_KEY });
    const { again } = await opened({ navKey: "profile" });
    expect(screen.getByRole("status").textContent).toBe(copy.NO_KEY_LINE);
    await again({ navKey: "settings", hidden: true });
    replies.get_agent_setup = ONE;
    await again({ navKey: "profile", hidden: false });
    fireEvent.click(field()); // the card collapsed with the change of screen
    expect(screen.queryByRole("button", { name: "Open Settings" })).toBeNull();
    expect(screen.getByRole("button", { name: "What's broken?" })).toBeTruthy();
  });

  it("asks again when only hidden goes back to false, and not while it stays true", async () => {
    const { again } = await opened({ navKey: "profile" });
    await again({ hidden: true });
    await again({ hidden: true });
    expect(calls("get_agent_setup")).toHaveLength(1);
    await again({ hidden: false });
    expect(calls("get_agent_setup")).toHaveLength(2);
  });

  it("does not ask again on a change of screen while a key is selected", async () => {
    const { again } = await opened({ navKey: "profile" });
    await again({ navKey: "review" });
    await again({ navKey: "plugins" });
    expect(calls("get_agent_setup")).toHaveLength(1);
  });

  it("asks again on a change of screen when the last answer was no key", async () => {
    backend({ get_agent_setup: NO_KEY });
    const { again } = await opened({ navKey: "profile" });
    await again({ navKey: "review" });
    expect(calls("get_agent_setup")).toHaveLength(2);
    await again({ navKey: "review" });
    expect(calls("get_agent_setup")).toHaveLength(2);
  });

  it("asks again on a change of screen when the last answer failed", async () => {
    backend({ get_agent_setup: new Error("boom") });
    const { again } = await opened({ navKey: "profile" });
    await again({ navKey: "review" });
    expect(calls("get_agent_setup")).toHaveLength(2);
  });

  it("shares the first ask on a change of screen while its answer has not come: one login shell, not two", async () => {
    // A change of screen can land while the first open's ask is pending.
    invoke.mockImplementation((cmd: string) => (cmd === "get_agent_setup" ? new Promise(() => {}) : Promise.resolve(null)));
    const { again } = await mount({ navKey: "profile" });
    fireEvent.click(field());
    await flush();
    await again({ navKey: "review" });
    expect(calls("get_agent_setup")).toHaveLength(1);
  });
});

// The model picker's wiring: the lists are asked when the menu opens and kept, and a row of another vendor writes the
// vendor and then the model before the setup is asked again. How the menu looks and where it opens is for the screenshot.
describe("AskBar, the model picker", () => {
  const TWO_KEYS = (selected: "anthropic" | "openai", models: { anthropic: string; openai: string }, auto = false): AgentSetup => ({
    providers: [{ provider: "anthropic", state: "keychain", model: models.anthropic }, { provider: "openai", state: "shell", model: models.openai }, NONE[2]],
    selected,
    auto,
    busy: false,
  });
  const LISTS = {
    anthropic: { models: ["model-a", "model-a2"], selected: "model-a" },
    openai: { models: ["model-b", "model-b2"], selected: "model-b" },
  };
  // The backend keeps what is written: the setup it answers is the stored one.
  type Vendor = "anthropic" | "openai";
  const stored = { selected: "openai" as Vendor, auto: false, anthropic: "model-a", openai: "model-b" };
  // `auto` starts the backend with nothing picked: the first keyed vendor is `selected`, and "auto" puts it back there.
  const wire = (auto = false) => {
    Object.assign(stored, { selected: auto ? "anthropic" : "openai", auto, anthropic: "model-a", openai: "model-b" });
    invoke.mockImplementation(async (cmd: string, args?: unknown) => {
      const a = args as { provider: Vendor; model: string };
      switch (cmd) {
        case "get_agent_setup":
          return TWO_KEYS(stored.selected, stored, stored.auto);
        case "list_agent_threads":
          return [];
        case "list_ai_models":
          return LISTS[a.provider];
        case "set_agent_provider":
          Object.assign(stored, a.provider === ("auto" as string) ? { selected: "anthropic", auto: true } : { selected: a.provider, auto: false });
          return null;
        case "set_ai_model":
          stored[a.provider] = a.model;
          return null;
        default:
          return null;
      }
    });
  };
  const chip = (name: string) => screen.getByRole("button", { name });
  const openMenu = async (name = "Run with OpenAI") => {
    field().focus();
    await flush();
    fireEvent.click(chip(name));
    await flush();
  };

  it("asks no list at launch or when the bar opens, and one per keyed vendor when the menu first opens", async () => {
    wire();
    await mount();
    field().focus();
    await flush();
    expect(calls("list_ai_models")).toHaveLength(0);
    fireEvent.click(chip("Run with OpenAI"));
    await flush();
    expect(calls("list_ai_models").map(([, a]) => (a as { provider: string }).provider).sort()).toEqual(["anthropic", "openai"]);
    expect(screen.getAllByRole("option").map((r) => r.textContent)).toEqual(["AutoUses model-a", "model-a", "model-a2", "model-b", "model-b2"]);
  });

  it("keeps the lists: a second open asks nothing more", async () => {
    wire();
    await mount();
    await openMenu();
    fireEvent.keyDown(screen.getByRole("combobox"), { key: "Escape" });
    await flush();
    fireEvent.click(chip("Run with OpenAI"));
    await flush();
    expect(calls("list_ai_models")).toHaveLength(2);
  });

  it("writes the vendor, then the model, then asks the setup again, and the chip follows", async () => {
    wire();
    await mount();
    await openMenu();
    const before = calls("get_agent_setup").length;
    fireEvent.click(screen.getByRole("option", { name: "model-a2" }));
    await flush();
    const order = invoke.mock.calls.map(([c]) => c).filter((c) => ["set_agent_provider", "set_ai_model", "get_agent_setup"].includes(c));
    expect(order.slice(before)).toEqual(["set_agent_provider", "get_agent_setup", "set_ai_model", "get_agent_setup"]);
    expect(calls("set_agent_provider")).toEqual([["set_agent_provider", { provider: "anthropic" }]]);
    expect(calls("set_ai_model")).toEqual([["set_ai_model", { provider: "anthropic", model: "model-a2" }]]);
    expect(chip("Run with Anthropic").textContent).toContain("model-a2");
  });

  it("writes only the model for another model of the selected vendor, and only the vendor for its stored model", async () => {
    wire();
    await mount();
    await openMenu();
    fireEvent.click(screen.getByRole("option", { name: "model-b2" }));
    await flush();
    expect(calls("set_agent_provider")).toHaveLength(0);
    expect(calls("set_ai_model")).toEqual([["set_ai_model", { provider: "openai", model: "model-b2" }]]);
    fireEvent.click(chip("Run with OpenAI"));
    await flush();
    fireEvent.click(screen.getByRole("option", { name: "model-a" }));
    await flush();
    expect(calls("set_agent_provider")).toEqual([["set_agent_provider", { provider: "anthropic" }]]);
    expect(calls("set_ai_model")).toHaveLength(1);
  });

  it("leaves Auto when a model of the vendor Auto resolved to is picked: the vendor is written even though it did not change", async () => {
    wire(true);
    await mount();
    await openMenu("Run with Auto");
    expect(chip("Run with Auto").textContent).toBe("Auto");
    fireEvent.click(screen.getByRole("option", { name: "model-a2" }));
    await flush();
    expect(calls("set_agent_provider")).toEqual([["set_agent_provider", { provider: "anthropic" }]]);
    expect(calls("set_ai_model")).toEqual([["set_ai_model", { provider: "anthropic", model: "model-a2" }]]);
    const picked = chip("Run with Anthropic");
    expect(picked.textContent).toContain("model-a2");
    expect(picked.querySelector("svg[data-brand='claude_ai']")).not.toBeNull();
  });

  it("leaves Auto for the model it already runs: only the vendor is written, and the chip turns explicit", async () => {
    wire(true);
    await mount();
    await openMenu("Run with Auto");
    fireEvent.click(screen.getByRole("option", { name: "model-a" }));
    await flush();
    expect(calls("set_agent_provider")).toEqual([["set_agent_provider", { provider: "anthropic" }]]);
    expect(calls("set_ai_model")).toHaveLength(0);
    expect(chip("Run with Anthropic").textContent).toContain("model-a");
  });

  it("picking Auto writes \"auto\" once, asks the setup again, and the chip reads Auto; picking it again writes nothing", async () => {
    wire();
    await mount();
    await openMenu();
    const before = calls("get_agent_setup").length;
    fireEvent.click(screen.getByRole("option", { name: /^Auto/ }));
    await flush();
    expect(calls("set_agent_provider")).toEqual([["set_agent_provider", { provider: "auto" }]]);
    expect(calls("set_ai_model")).toHaveLength(0);
    expect(calls("get_agent_setup").length).toBe(before + 1);
    expect(chip("Run with Auto").textContent).toBe("Auto");
    fireEvent.click(chip("Run with Auto"));
    await flush();
    fireEvent.click(screen.getByRole("option", { name: /^Auto/ }));
    await flush();
    expect(calls("set_agent_provider")).toHaveLength(1);
  });

  it("says the pick-failed line when the backend refuses Auto", async () => {
    wire();
    await mount();
    const ok = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (cmd: string, args?: unknown) => {
      if (cmd === "set_agent_provider") throw "settings_unreadable";
      return ok(cmd, args);
    });
    await openMenu();
    fireEvent.click(screen.getByRole("option", { name: /^Auto/ }));
    await flush();
    expect(screen.getByText("Hanger couldn't save that choice.")).toBeTruthy();
  });

  it("says the existing failure line for a vendor whose list will not load, and asks it again on the next open", async () => {
    wire();
    const ok = invoke.getMockImplementation()!;
    let anthropicFails = true;
    invoke.mockImplementation(async (cmd: string, args?: unknown) => {
      if (cmd === "list_ai_models" && (args as { provider: string }).provider === "anthropic" && anthropicFails) throw "unreachable";
      return ok(cmd, args);
    });
    await mount();
    await openMenu();
    const group = screen.getByRole("group", { name: "Anthropic" });
    expect(within(group).getByText("Hanger couldn't load Anthropic's models.")).toBeTruthy();
    expect(within(group).getAllByRole("option").map((r) => r.textContent)).toEqual(["model-a"]);
    fireEvent.keyDown(screen.getByRole("combobox"), { key: "Escape" });
    await flush();
    anthropicFails = false;
    fireEvent.click(chip("Run with OpenAI"));
    await flush();
    expect(within(screen.getByRole("group", { name: "Anthropic" })).getAllByRole("option").map((r) => r.textContent)).toEqual(["model-a", "model-a2"]);
  });

  it("reads a reply that is not a list as a failed one", async () => {
    wire();
    const ok = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (cmd: string, args?: unknown) => (cmd === "list_ai_models" && (args as { provider: string }).provider === "openai" ? { models: "nope" } : ok(cmd, args)));
    await mount();
    await openMenu();
    expect(within(screen.getByRole("group", { name: "OpenAI" })).getByText("Hanger couldn't load OpenAI's models.")).toBeTruthy();
  });

  it("says the pick failed line when the backend refuses a write", async () => {
    wire();
    const ok = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (cmd: string, args?: unknown) => {
      if (cmd === "set_ai_model") throw "invalid_model";
      return ok(cmd, args);
    });
    await mount();
    await openMenu();
    fireEvent.click(screen.getByRole("option", { name: "model-b2" }));
    await flush();
    expect(screen.getByRole("status").textContent).toContain(copy.PICK_FAILED_LINE);
  });
  // The popover is a dialog, not a menu, and the bar's own Esc and press-outside rules know menus by role. It marks itself.
  // That the card stays proves nothing for Esc: closing the popover hands focus back to the field, and a focus opens the card.
  // What proves it is that the bar did not take the Esc (it `preventDefault`s the one it takes), read past its capture listener.
  const watchEsc = () => {
    const seen: boolean[] = [];
    const on = (e: KeyboardEvent) => e.key === "Escape" && seen.push(e.defaultPrevented);
    document.addEventListener("keydown", on, true);
    onTestFinished(() => document.removeEventListener("keydown", on, true));
    return () => seen;
  };
  it("leaves Esc to the picker that is open: it closes and the card stays", async () => {
    wire();
    await mount();
    await openMenu();
    const seen = watchEsc();
    fireEvent.keyDown(screen.getByRole("combobox"), { key: "Escape" });
    await flush();
    expect(seen()).toEqual([false]);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(card()).not.toBeNull();
  });

  it("leaves Esc to the no-key picker too, which has no search field", async () => {
    invoke.mockImplementation(async (cmd: string) => (cmd === "get_agent_setup" ? { providers: [NONE[0], NONE[1], NONE[2]], selected: null, auto: true, busy: false } : cmd === "list_agent_threads" ? [] : null));
    await mount();
    field().focus();
    await flush();
    fireEvent.click(chip("Select model"));
    await flush();
    const seen = watchEsc();
    fireEvent.keyDown(within(screen.getByRole("dialog")).getByRole("button", { name: "Open Settings" }), { key: "Escape" });
    await flush();
    expect(seen()).toEqual([false]);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(card()).not.toBeNull();
  });

  it("does not collapse on a press inside the picker's portal", async () => {
    wire();
    await mount();
    await openMenu();
    fireEvent.pointerDown(screen.getByRole("dialog"));
    expect(card()).not.toBeNull();
    fireEvent.pointerDown(document.body);
    expect(card()).toBeNull();
  });
});

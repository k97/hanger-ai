// @vitest-environment happy-dom
/** Full-screen Ask moves its chat history into the left sidebar. A unit-level mock of the Tauri API: logic, not UI
 *  evidence. happy-dom lays nothing out, so where the rows sit, how they truncate and how the column looks are
 *  screenshot claims; this pins which one of the two lists the sidebar holds and what a click on a row asks for. */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup, within, act } from "@testing-library/react";
import App from "../App";
import * as copy from "../utils/agentCopy";

vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(), error: vi.fn(), info: vi.fn(), debug: vi.fn(), trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(() => Promise.resolve(() => {})),
}));

const OLDER = "7f0e6d8a-0000-4000-8000-000000000001";
const NEWER = "7f0e6d8a-0000-4000-8000-000000000002";
const prefs: Record<string, string> = {};
const KEYED = { providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, { provider: "openai", state: "none", model: null }, { provider: "gemini", state: "none", model: null }], selected: "anthropic", auto: false, busy: false };
const TURN = { run_id: "old-1", question: "An old question", tool_calls: [], answer: { blocks: [{ kind: "text", text: "An old answer" }] }, outcome: { kind: "answered" } };
let threads: unknown[] = [];
let threadReply: unknown = [TURN];
const loaded: string[] = [];
vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage: (raw: unknown) => void = () => {};
  },
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "get_preference") return prefs[args?.key] ?? null;
    if (cmd === "set_preference") {
      if (args?.key) prefs[args.key] = String(args.value);
      return null;
    }
    if (cmd === "get_linked_directories") return ["/Users/demo/Work/repo-a"];
    if (cmd === "get_asset_counts") return { total: 0, byCategory: {}, engines: {} };
    if (cmd === "get_asset_annotations") return [];
    if (cmd === "get_engine_contexts") return [];
    if (cmd === "start_scan") return "mock-scan-id";
    if (cmd === "get_agent_setup") return KEYED;
    if (cmd === "list_agent_threads") return threads;
    if (cmd === "get_agent_thread") {
      loaded.push(args.threadId);
      if (threadReply instanceof Error) throw threadReply.message;
      return threadReply;
    }
    return null;
  }),
}));

const start = (collapsed: boolean) => {
  for (const k of Object.keys(prefs)) delete prefs[k];
  Object.assign(prefs, {
    onboarding_complete: "true", consent_crash: "true", consent_usage: "true", sidebar_collapsed: String(collapsed),
    sidebar_width: "240", selected_sidebar_item: "profile", inspector_open: "false",
  });
};
const flush = () => act(async () => {});
// Cmd+J opens the card; the chips row's history menu loads a chat so that Expand (which an empty card has no header for) exists.
const openFullScreen = async () => {
  render(<App />);
  await waitFor(() => expect(screen.queryByTestId("ask-bar")).not.toBeNull());
  fireEvent.keyDown(window, { key: "j", metaKey: true });
  await flush();
  fireEvent.click(await screen.findByRole("button", { name: copy.ASK_HISTORY_LABEL }));
  fireEvent.click(screen.getByRole("menuitem", { name: /Older chat/ }));
  await screen.findByText("An old question");
  fireEvent.click(screen.getByRole("button", { name: "Expand" }));
  await screen.findByRole("button", { name: "Collapse" });
};

describe("Full-screen Ask holds its history in the sidebar", () => {
  beforeEach(() => {
    cleanup();
    loaded.length = 0;
    threadReply = [TURN];
    threads = [
      { thread_id: NEWER, title: "Newer chat", started_ms: Date.now() },
      { thread_id: OLDER, title: "Older chat", started_ms: new Date(2026, 10, 29, 20).getTime() },
    ];
    vi.spyOn(navigator, "platform", "get").mockReturnValue("MacIntel");
    vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
  });
  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  it("lists one row per thread, newest first, with the current one marked", async () => {
    start(false);
    await openFullScreen();
    const list = await screen.findByTestId("ask-history");
    expect(within(list).getByText(copy.ASK_HISTORY_LABEL)).toBeTruthy();
    const rows = within(list).getAllByRole("button");
    expect(rows.map((r) => r.textContent)).toEqual([expect.stringContaining("Newer chat"), expect.stringContaining("Older chat")]);
    expect(rows[1].getAttribute("aria-current")).toBe("true"); // the chat that is open
    expect(rows[0].getAttribute("aria-current")).toBeNull();
    expect(screen.queryByTestId("sidebar")).toBeNull();
    expect(screen.queryByText("Scope")).toBeNull();
    expect(screen.queryByText("Repositories")).toBeNull();
    expect(screen.queryByRole("button", { name: copy.ASK_HISTORY_LABEL })).toBeNull();
  });

  it("opens a thread when its row is clicked, through the handler the menu uses", async () => {
    start(false);
    await openFullScreen();
    const list = await screen.findByTestId("ask-history");
    loaded.length = 0;
    fireEvent.click(within(list).getByRole("button", { name: /Newer chat/ }));
    await flush();
    expect(loaded).toEqual([NEWER]);
    await waitFor(() => expect(within(screen.getByTestId("ask-history")).getByRole("button", { name: /Newer chat/ }).getAttribute("aria-current")).toBe("true"));
  });

  it("says so, and keeps the chat on screen, when a row will not open", async () => {
    start(false);
    await openFullScreen();
    threadReply = new Error("bad_thread");
    fireEvent.click(within(await screen.findByTestId("ask-history")).getByRole("button", { name: /Newer chat/ }));
    await flush();
    expect(screen.getByText(copy.ASK_THREAD_FAILED_LINE)).toBeTruthy();
    expect(screen.getByText("An old question")).toBeTruthy();
  });

  it("brings Scope and Repositories back when the chat collapses, with the screen as it was", async () => {
    start(false);
    await openFullScreen();
    await screen.findByTestId("ask-history");
    fireEvent.click(screen.getByRole("button", { name: "Collapse" }));
    await waitFor(() => expect(screen.queryByTestId("ask-history")).toBeNull());
    expect(within(screen.getByTestId("sidebar")).getByText("Scope")).toBeTruthy();
    expect(within(screen.getByTestId("sidebar")).getByText("Repositories")).toBeTruthy();
    expect(prefs.selected_sidebar_item).toBe("profile");
    expect(screen.getByRole("button", { name: "Expand" })).toBeTruthy();
  });

  it("shows the empty line when there are no chats to list", async () => {
    start(false);
    threads = [];
    render(<App />);
    await waitFor(() => expect(screen.queryByTestId("ask-bar")).not.toBeNull());
    fireEvent.keyDown(window, { key: "j", metaKey: true });
    await flush();
    // With no chats yet the card has no menu to load one from, so a question starts the thread that Expand needs.
    fireEvent.change(screen.getByRole("textbox", { name: "Ask about your setup, or ask Hanger to change it" }), { target: { value: "What reads this?" } });
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Ask about your setup, or ask Hanger to change it" }), { key: "Enter" });
    await flush();
    fireEvent.click(screen.getByRole("button", { name: "Expand" }));
    const list = await screen.findByTestId("ask-history");
    expect(within(list).getByText(copy.ASK_NO_CHATS_LINE)).toBeTruthy();
    expect(within(list).queryAllByRole("button")).toEqual([]);
  });

  it("keeps the header clock when the sidebar is closed, so the history stays reachable", async () => {
    start(true);
    await openFullScreen();
    expect(screen.queryByTestId("ask-history")).toBeNull();
    expect(screen.queryByTestId("sidebar")).toBeNull();
    expect(screen.getByRole("button", { name: copy.ASK_HISTORY_LABEL })).toBeTruthy();
  });
});

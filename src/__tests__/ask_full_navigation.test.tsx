// @vitest-environment happy-dom
/** Full-screen Ask must not hold the shell hostage: a click on the rail or the sidebar still navigates, and the Ask
 *  surface resolves by where it lands. A unit-level mock of the Tauri API: logic, not UI evidence. happy-dom lays
 *  nothing out, so hit-testing, stacking and `pointer-events` are unassertable here; the rail's reachability by a real
 *  pointer is a screenshot / real-click claim, and the "not blocked" test below is a class and attribute contract only. */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup, within, act } from "@testing-library/react";
import App from "../App";
import { invoke } from "@tauri-apps/api/core";
import * as copy from "../utils/agentCopy";

vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(), error: vi.fn(), info: vi.fn(), debug: vi.fn(), trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(() => Promise.resolve(() => {})),
}));

const prefs: Record<string, string> = {};
const channels = vi.hoisted(() => [] as { onmessage: (raw: unknown) => void }[]);
const KEYED = { providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, { provider: "openai", state: "none", model: null }, { provider: "gemini", state: "none", model: null }], selected: "anthropic", auto: false, busy: false };
vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage: (raw: unknown) => void = () => {};
    constructor() {
      channels.push(this);
    }
  },
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "get_preference") return prefs[args?.key] ?? null;
    if (cmd === "set_preference") {
      if (args?.key) prefs[args.key] = String(args.value);
      return null;
    }
    if (cmd === "get_linked_directories") return [];
    if (cmd === "get_asset_counts") return { total: 0, byCategory: {}, engines: {} };
    if (cmd === "get_asset_annotations") return [];
    if (cmd === "get_engine_contexts") return [];
    if (cmd === "start_scan") return "mock-scan-id";
    if (cmd === "get_agent_setup") return KEYED;
    if (cmd === "list_agent_threads") return [];
    if (cmd === "start_agent_run") return "run-1";
    return null;
  }),
}));

const start = (item = "profile") => {
  for (const k of Object.keys(prefs)) delete prefs[k];
  Object.assign(prefs, {
    onboarding_complete: "true", consent_crash: "true", consent_usage: "true", sidebar_collapsed: "false",
    sidebar_width: "240", selected_sidebar_item: item, inspector_open: "false",
  });
};
const flush = () => act(async () => {});
const field = () => screen.getByRole("textbox", { name: "Ask about your setup, or ask Hanger to change it" }) as HTMLTextAreaElement;
// A sent question is a live turn, and a turn is what gives the card its Expand button. `started` puts it in `running`,
// the only phase an unmount would cancel; the mock never answers, so it stays there.
const openFullScreenWithLiveRun = async (item = "profile") => {
  start(item);
  render(<App />);
  await waitFor(() => expect(screen.queryByTestId("ask-bar")).not.toBeNull());
  fireEvent.keyDown(window, { key: "j", metaKey: true });
  await flush();
  fireEvent.change(field(), { target: { value: "What reads this?" } });
  fireEvent.keyDown(field(), { key: "Enter" });
  await flush();
  await act(async () => channels[channels.length - 1].onmessage({ kind: "started", run_id: "run-1" }));
  fireEvent.change(field(), { target: { value: "A draft in progress" } });
  fireEvent.click(await screen.findByRole("button", { name: "Expand" }));
  await screen.findByRole("button", { name: "Collapse" });
};
const rail = () => within(screen.getByTestId("icon-rail"));
const cancels = () => vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === "cancel_agent_run");
// Neither full screen nor the open card: the small bar (the pill) is what is left.
const expectPill = () => {
  expect(screen.queryByRole("button", { name: "Collapse" })).toBeNull();
  expect(screen.queryByTestId("ask-history")).toBeNull();
  expect(screen.queryByTestId("ask-card")).toBeNull();
};

describe("Navigating while Ask is full screen", () => {
  beforeEach(() => {
    cleanup();
    channels.length = 0;
    vi.mocked(invoke).mockClear();
    vi.spyOn(navigator, "platform", "get").mockReturnValue("MacIntel");
    vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
  });
  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  it("goes to a screen that carries the bar and leaves it collapsed to the small bar", async () => {
    await openFullScreenWithLiveRun();
    fireEvent.click(rail().getByRole("button", { name: "Link map" }));
    await waitFor(() => expect(prefs.selected_sidebar_item).toBe("linkmap"));
    expect(rail().getByRole("button", { name: "Link map" }).getAttribute("aria-current")).toBe("true");
    expect(screen.queryByTestId("ask-bar")).not.toBeNull();
    expectPill();
  });

  it("goes to a screen that draws no bar, and the bar is there again, small, on the way back", async () => {
    for (const label of ["Settings", "Design system"]) {
      cleanup();
      await openFullScreenWithLiveRun();
      fireEvent.click(rail().getByRole("button", { name: label }));
      await waitFor(() => expect(screen.queryByTestId("ask-bar")).toBeNull());
      expect(rail().getByRole("button", { name: label }).getAttribute("aria-current")).toBe("true");
      expect(screen.queryByTestId("ask-history")).toBeNull();
      fireEvent.click(rail().getByRole("button", { name: "My machine" }));
      await waitFor(() => expect(screen.queryByTestId("ask-bar")).not.toBeNull());
      expectPill();
    }
  });

  it("collapses on a click on the screen it is already on, which changes nothing else", async () => {
    await openFullScreenWithLiveRun();
    fireEvent.click(rail().getByRole("button", { name: "My machine" }));
    await waitFor(() => expect(screen.queryByRole("button", { name: "Collapse" })).toBeNull());
    expect(prefs.selected_sidebar_item).toBe("profile");
    expectPill();
    // The sidebar is its own again (Scope and Repositories), not the chat list.
    expect(within(screen.getByTestId("sidebar")).getByText("Scope")).toBeTruthy();
  });

  it("does not cancel the run in flight, and the thread and the draft are still there", async () => {
    await openFullScreenWithLiveRun();
    fireEvent.click(rail().getByRole("button", { name: "Settings" }));
    await waitFor(() => expect(screen.queryByTestId("ask-bar")).toBeNull());
    fireEvent.click(rail().getByRole("button", { name: "Link map" }));
    await waitFor(() => expect(screen.queryByTestId("ask-bar")).not.toBeNull());
    expect(cancels()).toEqual([]);
    expect(field().value).toBe("A draft in progress");
    fireEvent.click(screen.getByTestId("ask-surface"));
    expect(await screen.findByText("What reads this?")).toBeTruthy();
    expect(screen.getByRole("button", { name: copy.ASK_STOP_LABEL })).toBeTruthy();
  });

  it("leaves the rail unblocked while full screen: no inert, no aria-hidden, no pointer-events-none above it, and it is not inside the bar", async () => {
    await openFullScreenWithLiveRun();
    const nav = screen.getByTestId("icon-rail");
    expect(screen.getByTestId("ask-bar").contains(nav)).toBe(false);
    for (let el: Element | null = nav; el; el = el.parentElement) {
      expect(el.hasAttribute("inert")).toBe(false);
      expect(el.getAttribute("aria-hidden")).not.toBe("true");
      expect(el.className).not.toMatch(/pointer-events-none/);
    }
    for (const b of rail().getAllByRole("button")) expect((b as HTMLButtonElement).disabled).toBe(false);
  });
});

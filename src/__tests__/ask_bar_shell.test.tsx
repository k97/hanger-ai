// @vitest-environment happy-dom
/** The Ask bar in the app shell: where it is drawn, where it is not, what the palette does to it, and what a stored
 *  `agent` screen becomes. A unit-level mock of the Tauri API: logic, not UI evidence; where the bar sits and how it
 *  looks are for a screenshot of the running app. */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup, act, within } from "@testing-library/react";
import App from "../App";
import { invoke } from "@tauri-apps/api/core";

vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(), error: vi.fn(), info: vi.fn(), debug: vi.fn(), trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));
const listeners: Record<string, Function> = {};
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn((event: string, cb: any) => {
    listeners[event] = cb;
    return Promise.resolve(() => {});
  }),
}));

const SKILL = "/Users/demo/.claude/skills/pdf-forms";
const prefs: Record<string, string> = {};
const KEYED = { providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, { provider: "openai", state: "none", model: null }, { provider: "gemini", state: "none", model: null }], selected: "anthropic", auto: false, busy: false };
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
    if (cmd === "get_linked_directories") return [];
    if (cmd === "get_asset_counts") return { total: 0, byCategory: {}, engines: {} };
    if (cmd === "get_asset_annotations") return [{ asset_path: SKILL, mechanism: "linked", reach: [], beyond: null }];
    if (cmd === "get_engine_contexts") return [];
    if (cmd === "start_scan") return "mock-scan-id";
    if (cmd === "get_agent_setup") return KEYED;
    if (cmd === "list_agent_threads") return [];
    if (cmd === "start_agent_run") return "run-1";
    if (cmd === "search_assets")
      return { hits: [{ kind: "skill", id: SKILL, path: SKILL, name: "pdf-forms", server: null, place: "global", snippet: "pdf-forms", rank: 0 }], total: 1 };
    return null;
  }),
}));

const start = (item: string, inspector = "false") => {
  for (const k of Object.keys(prefs)) delete prefs[k];
  Object.assign(prefs, {
    onboarding_complete: "true", consent_crash: "true", consent_usage: "true", sidebar_collapsed: "false",
    sidebar_width: "240", selected_sidebar_item: item, inspector_open: inspector,
  });
};
const bar = () => screen.queryByTestId("ask-bar");
const field = () => screen.getByRole("textbox", { name: "Ask about your setup, or ask Hanger to change it" });
const scanned = async () => {
  await waitFor(() => expect(listeners["scan://complete"]).toBeDefined());
  await act(async () => {
    await listeners["scan://complete"]({
      payload: {
        inventory: {
          agents: [], tools: [], rules: [], subagents: [], project_scans: [],
          skills: [{ id: "1", name: "pdf-forms", description: "", version: "1", path: SKILL, scope: { Global: { agent: "claude-code" } } }],
        },
      },
    });
  });
};
const palette = async (query: string) => {
  fireEvent.keyDown(window, { key: "k", metaKey: true });
  fireEvent.change(await screen.findByLabelText("Search assets"), { target: { value: query } });
};

describe("The Ask bar in the shell", () => {
  beforeEach(() => {
    cleanup();
    vi.spyOn(navigator, "platform", "get").mockReturnValue("MacIntel");
    vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
  });
  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  it("is drawn on Global, on a repository and on Needs review", async () => {
    for (const item of ["profile", "/Users/demo/Work/app", "review"]) {
      cleanup();
      start(item);
      render(<App />);
      await waitFor(() => expect(bar()).not.toBeNull());
    }
  });

  it("is absent on Settings and on the Design system, and comes back on the next screen", async () => {
    start("profile");
    render(<App />);
    await waitFor(() => expect(bar()).not.toBeNull());
    fireEvent.click(screen.getByLabelText("Settings"));
    await waitFor(() => expect(bar()).toBeNull());
    fireEvent.click(screen.getByLabelText("Design system"));
    await waitFor(() => expect(screen.getByLabelText("Design system").getAttribute("aria-current")).toBe("true"));
    expect(bar()).toBeNull();
    fireEvent.click(screen.getByLabelText("My machine"));
    await waitFor(() => expect(bar()).not.toBeNull());
  });

  it("the rail's Search button opens the palette and leaves the bar where it was", async () => {
    start("profile");
    render(<App />);
    await waitFor(() => expect(bar()).not.toBeNull());
    fireEvent.click(within(screen.getByTestId("icon-rail")).getByLabelText("Search"));
    expect(await screen.findByRole("dialog", { name: "Search" })).toBeTruthy();
    expect(bar()).not.toBeNull();
    expect(screen.queryByLabelText("Agent")).toBeNull();
  });

  it("keeps a thread through a visit to Settings", async () => {
    start("profile");
    render(<App />);
    await waitFor(() => expect(bar()).not.toBeNull());
    fireEvent.change(field(), { target: { value: "Half typed" } });
    fireEvent.click(screen.getByLabelText("Settings"));
    await waitFor(() => expect(bar()).toBeNull());
    fireEvent.click(screen.getByLabelText("My machine"));
    await waitFor(() => expect((field() as HTMLTextAreaElement).value).toBe("Half typed"));
  });

  it("'Ask about my machine' in the palette focuses the field and goes nowhere", async () => {
    start("profile");
    render(<App />);
    await waitFor(() => expect(bar()).not.toBeNull());
    await palette("ask about my");
    fireEvent.click(await screen.findByText("Ask about my machine"));
    await waitFor(() => expect(document.activeElement).toBe(field()));
    expect(screen.getByTestId("ask-card")).toBeTruthy();
    expect(prefs.selected_sidebar_item).toBe("profile");
    expect(screen.getByLabelText("My machine").getAttribute("aria-current")).toBe("true");
  });

  it("'Ask about {name}' selects the asset and then focuses the field, with no Agent tab", async () => {
    start("profile", "true");
    render(<App />);
    await scanned();
    await palette("pdf");
    fireEvent.click(await screen.findByText("Ask about pdf-forms"));
    await waitFor(() => expect(document.activeElement).toBe(field()));
    // The inspector has no Agent tab: the pick selects the asset and the bar takes the question.
    expect(screen.queryByRole("tab", { name: "Agent" })).toBeNull();
    // The question is about the asset: its directory is the store key, and the chips are the asset's.
    fireEvent.click(await screen.findByRole("button", { name: "Which engines read this skill?" }));
    await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "start_agent_run")).toBe(true));
    const run = vi.mocked(invoke).mock.calls.find(([c]) => c === "start_agent_run")![1] as { subject: unknown };
    expect(run.subject).toEqual({ kind: "asset", asset_id: SKILL });
  });

  it("Esc with the bar open collapses the bar and does not also drop the inspector's subject", async () => {
    start("profile", "true");
    render(<App />);
    await scanned();
    await palette("pdf");
    fireEvent.click((await screen.findAllByText("pdf-forms"))[0]);
    const subject = () => document.querySelector("aside")?.textContent ?? "";
    await waitFor(() => expect(subject()).toContain("pdf-forms"));
    fireEvent.keyDown(window, { key: "j", metaKey: true });
    expect(screen.getByTestId("ask-card")).toBeTruthy();
    // Focus on a chip, not the field: Esc typed into a field is the field's, so only here could the inspector also take it.
    const chip = screen.getByRole("button", { name: "Which engines read this skill?" });
    chip.focus();
    fireEvent.keyDown(chip, { key: "Escape" });
    expect(screen.queryByTestId("ask-card")).toBeNull();
    expect(subject()).toContain("pdf-forms");
    // The next Esc, with the bar closed, is the inspector's own.
    fireEvent.keyDown(document.body, { key: "Escape" });
    await waitFor(() => expect(subject()).not.toContain("pdf-forms"));
  });

  it("falls back to Global for a stored Agent screen, and writes that back", async () => {
    start("agent");
    render(<App />);
    await waitFor(() => expect(screen.getByLabelText("My machine").getAttribute("aria-current")).toBe("true"));
    expect(screen.queryByTestId("agent-panel")).toBeNull();
    expect(screen.queryByLabelText("Agent")).toBeNull();
    await waitFor(() => expect(prefs.selected_sidebar_item).toBe("profile"));
    expect(bar()).not.toBeNull();
  });

  it.each([
    ["a repository path", "/Users/demo/Work/app"],
    ["a Global tab", "global:Skills"],
  ])("keeps a stored item that is %s, and does not write it back", async (_, item) => {
    start(item);
    render(<App />);
    await waitFor(() => expect(bar()).not.toBeNull());
    await act(async () => {
      await new Promise((r) => setTimeout(r, 30));
    });
    expect(prefs.selected_sidebar_item).toBe(item);
    const writes = vi.mocked(invoke).mock.calls.filter(([c, a]) => c === "set_preference" && (a as { key: string }).key === "selected_sidebar_item");
    expect(writes).toHaveLength(0);
  });

  it("falls back to Global for any stored item that names no screen", async () => {
    start("nowhere");
    render(<App />);
    await waitFor(() => expect(screen.getByLabelText("My machine").getAttribute("aria-current")).toBe("true"));
    await waitFor(() => expect(prefs.selected_sidebar_item).toBe("profile"));
  });
});

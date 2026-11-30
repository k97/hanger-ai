// @vitest-environment happy-dom
/** A row's path is the raw spelling the walk found; its annotation is keyed by the stored,
 *  canonicalised one. Two different strings, as the producer emits them when a symlink sits
 *  between: the backend's `resolve_asset_keys` joins them, and the Ask about row, the Agent tab
 *  and the Reach card all read through it. Logic only; the frame is for the retake. */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup, act, within } from "@testing-library/react";
import App from "../App";

vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(), error: vi.fn(), info: vi.fn(), debug: vi.fn(), trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));
const prefs: Record<string, string> = {};
const listeners: Record<string, Function> = {};
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn((event: string, cb: any) => {
    listeners[event] = cb;
    return Promise.resolve(() => {});
  }),
}));

const KINDS = {
  skill: { raw: "/Users/demo/.claude/skills/pdf-forms", stored: "/Users/demo/dotfiles/skills/pdf-forms", cat: "skills", scope: { Global: { agent: "claude-code" } } },
  subagent: { raw: "/Users/demo/.claude/agents/pdf-forms.md", stored: "/Users/demo/dotfiles/agents/pdf-forms.md", cat: "subagents", scope: { Global: { agent: "claude-code" } } },
  rule: { raw: "/Users/demo/.claude/rules/pdf-forms.md", stored: "/Users/demo/dotfiles/rules/pdf-forms.md", cat: "rules", scope: { Global: { agent: "claude-code" } } },
} as const;
let kind: keyof typeof KINDS = "skill";
const RAW = () => KINDS[kind].raw;
const STORED = () => KINDS[kind].stored;
const started: unknown[] = [];
vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage: (raw: unknown) => void = () => {};
  },
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "get_preference") return prefs[args?.key] ?? null;
    if (cmd === "set_preference") return null;
    if (cmd === "get_linked_directories") return [];
    if (cmd === "get_asset_counts") return { total: 0, byCategory: {}, engines: {} };
    if (cmd === "get_asset_annotations")
      return [{ asset_path: STORED(), mechanism: "linked", reach: [{ engine_id: 1, engine_key: "claude_code", engine_name: "Claude Code", reached: true }], beyond: null }];
    if (cmd === "resolve_asset_keys") return Object.fromEntries((args.paths as string[]).filter((p) => p === RAW()).map((p) => [p, STORED()]));
    if (cmd === "get_engine_contexts") return [];
    if (cmd === "start_scan") return "mock-scan-id";
    if (cmd === "start_agent_run") {
      started.push(args.subject);
      return new Promise(() => {});
    }
    if (cmd === "get_agent_setup")
      return { providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, { provider: "openai", state: "none", model: null }, { provider: "gemini", state: "none", model: null }], selected: "anthropic", busy: false };
    if (cmd === "search_assets")
      return { hits: [{ kind, id: RAW(), path: RAW(), name: "pdf-forms", server: null, place: "global", snippet: "pdf-forms", rank: 0 }], total: 1 };
    return null;
  }),
}));

describe.each(Object.keys(KINDS) as (keyof typeof KINDS)[])("a %s reached through a symlink", (k) => {
  beforeEach(() => {
    cleanup();
    kind = k;
    started.length = 0;
    vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
  });
  afterEach(cleanup);

  it("is offered Ask about, shows its Reach card, and asks about the raw path the backend resolves", async () => {
    Object.assign(prefs, { onboarding_complete: "true", consent_crash: "true", consent_usage: "true", sidebar_collapsed: "false", sidebar_width: "240", selected_sidebar_item: "profile", inspector_open: "true" });
    render(<App />);
    await waitFor(() => expect(listeners["scan://complete"]).toBeDefined());
    await act(async () => {
      await listeners["scan://complete"]({
        payload: { inventory: { agents: [], tools: [], rules: [], subagents: [], project_scans: [], skills: [], [KINDS[k].cat]: [{ id: "1", name: "pdf-forms", description: "", version: "1", path: RAW(), scope: KINDS[k].scope, declared_tools: [], content: "# r", sections: [] }] } },
      });
    });
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    fireEvent.change(await screen.findByLabelText("Search assets"), { target: { value: "pdf" } });
    fireEvent.click(await screen.findByText("Ask about pdf-forms"));
    expect(await screen.findByRole("tab", { name: "Agent" })).toBeTruthy();
    fireEvent.click(screen.getByRole("tab", { name: "Details" }));
    await waitFor(() => expect(screen.getByTestId("reach-detail")).toBeTruthy());
    fireEvent.click(screen.getByRole("tab", { name: "Agent" }));
    // The Ask bar has a field of its own; this test drives the inspector's Agent tab, which stays until it is removed.
    const tab = within(await screen.findByTestId("agent-panel"));
    await waitFor(() => expect((tab.getByRole("button", { name: "Ask" }) as HTMLButtonElement).disabled).toBe(false));
    fireEvent.change(tab.getByRole("textbox"), { target: { value: "what is this" } });
    fireEvent.click(tab.getByRole("button", { name: "Ask" }));
    await waitFor(() => expect(started).toHaveLength(1));
    expect(started[0]).toEqual({ kind: "asset", asset_id: RAW() });
    // The join adds no second annotation: the legend still counts the one asset once.
    fireEvent.click(screen.getByLabelText("Show overview ⌘E"));
    const card = screen.getByRole("dialog", { name: "Overview" });
    const legend = within(card).getAllByRole("button").map((b) => b.textContent).filter((t) => /linked|drifted|broken|local/i.test(t ?? "")).join("|");
    expect(legend).toBe("0 linked|0 drifted|0 broken|1 local only");
  });
});

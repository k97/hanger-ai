// @vitest-environment happy-dom
/** P3 Task 15b: the Add server action in Global › MCP servers' list head
 *  opens the inspector column on the Registry search and the add form, under
 *  a cap that reads "Add server". Every engine reads as refused while
 *  `ENTRY_WRITES` is empty (`can_add_servers: false`). */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup, act, within } from "@testing-library/react";
import App from "../App";
import type { EngineContext } from "../types/engineContext";

vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
  debug: vi.fn(),
  trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));

let mockPreferences: Record<string, string> = {};
let eventListeners: Record<string, Function> = {};

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn((event: string, callback: any) => {
    eventListeners[event] = callback;
    return Promise.resolve(() => {
      delete eventListeners[event];
    });
  }),
}));

const context = (engine_id: string, engine_name: string): EngineContext => ({
  engine_id,
  engine_key: engine_id.replace(/-/g, "_"),
  engine_name,
  applies: null,
  switches_by_name: false,
  can_add_servers: false,
  items: [],
  on_count: 0,
  off_count: 0,
  measured_on_count: 0,
  on_tokens_measured: 0,
});
const IDS = ["claude-code", "codex", "gemini", "antigravity"];
const NAMES: Record<string, string> = { "claude-code": "Engine K", codex: "Engine C", gemini: "Engine G", antigravity: "Engine A" };

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "get_preference") return mockPreferences[args?.key] ?? null;
    if (cmd === "set_preference") {
      if (args?.key) mockPreferences[args.key] = String(args.value);
      return null;
    }
    if (cmd === "get_linked_directories") return [];
    if (cmd === "get_asset_counts") return { total: 0, byCategory: {}, engines: {} };
    if (cmd === "get_asset_annotations") return [];
    if (cmd === "get_kept_off_servers") return { servers: [], count: 0, only_kept_count: 0 };
    if (cmd === "get_engine_contexts") return IDS.map((id) => context(id, NAMES[id]));
    if (cmd === "get_engine_context") return context(args.engineId, NAMES[args.engineId] ?? args.engineId);
    if (cmd === "search_assets") return { hits: [], total: 0 };
    if (cmd === "start_scan") return "mock-scan-id";
    return null;
  }),
}));

const TOOL = {
  id: "/Users/demo/.codex/config.toml:alpha",
  name: "alpha",
  command: "npx",
  args: [],
  transport: "stdio",
  config_path: "/Users/demo/.codex/config.toml",
  scope: { Global: { agent: "codex" } },
  owning_agent: "codex",
};

beforeEach(() => {
  cleanup();
  eventListeners = {};
  mockPreferences = {
    onboarding_complete: "true",
    consent_crash: "true",
    consent_usage: "true",
    sidebar_collapsed: "false",
    selected_sidebar_item: "global:Tools",
    inspector_open: "false",
  };
});
afterEach(cleanup);

describe("the Add server action", () => {
  it("opens the inspector on Registry search and the form, under a cap that reads Add server, with every engine refused", async () => {
    render(<App />);
    await waitFor(() => expect(eventListeners["scan://complete"]).toBeDefined());
    await act(async () => {
      await eventListeners["scan://complete"]({
        payload: { inventory: { agents: [], skills: [], tools: [TOOL], rules: [], subagents: [], project_scans: [] } },
      });
    });

    fireEvent.click(await screen.findByRole("button", { name: "Add server" }));

    const pane = await waitFor(() => {
      const el = document.querySelector("aside");
      expect(el).not.toBeNull();
      return el as HTMLElement;
    });
    expect(within(pane).getByTestId("inspector-cap-title").textContent).toBe("Add server");
    expect(within(pane).getByLabelText("Search the MCP Registry")).toBeTruthy();
    for (const id of IDS) {
      const radio = within(pane).getByRole("radio", { name: NAMES[id] }) as HTMLInputElement;
      expect(radio.disabled).toBe(true);
    }
    expect(within(pane).getAllByText(/^Hanger can't add or remove Engine . servers yet\./)).toHaveLength(4);
  });

  it("is on the empty MCP servers state too, so a machine with no servers can add one", async () => {
    render(<App />);
    await waitFor(() => expect(eventListeners["scan://complete"]).toBeDefined());
    await act(async () => {
      await eventListeners["scan://complete"]({
        payload: { inventory: { agents: [], skills: [], tools: [], rules: [], subagents: [], project_scans: [] } },
      });
    });

    fireEvent.click(await screen.findByRole("button", { name: "Add server" }));

    const pane = await waitFor(() => {
      const el = document.querySelector("aside");
      expect(el).not.toBeNull();
      return el as HTMLElement;
    });
    expect(within(pane).getByTestId("inspector-cap-title").textContent).toBe("Add server");
  });
});

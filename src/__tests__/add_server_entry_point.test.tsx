// @vitest-environment happy-dom
/** The "Add to" list is `get_mcp_add_targets`, not the engine contexts.
 *  P3 Task 15b: the Add server action in Global › MCP servers' list head
 *  opens the inspector column on the Registry search and the add form, under
 *  a cap that reads "Add server". The test mocks every engine's
 *  context as refused (`can_add_servers: false`). */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup, act, within } from "@testing-library/react";
import App from "../App";
import type { EngineContext } from "../types/engineContext";
import { readOnlyLine } from "../utils/switchCopy";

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

// Engines whose machine context says a Project row exists for them.
let inProject: string[] = [];
// What `get_engine_contexts` returns: engines with a server. Every test but
// the last has all four; the add targets are always all four.
let contextIds: string[] = [];
let targetsFail = false;
// Engines whose file git tracks in the repository; answered only when the read names a project.
let trackedIn: string[] = [];
const targetReads: unknown[] = [];

const context = (engine_id: string, engine_name: string): EngineContext => ({
  engine_id,
  engine_key: engine_id.replace(/-/g, "_"),
  engine_name,
  applies: null,
  switches_by_name: false,
  can_add_servers: false, can_add_servers_in_project: inProject.includes(engine_id),
  items: [],
  on_count: 0,
  off_count: 0,
  measured_on_count: 0,
  on_tokens_measured: 0,
});
const IDS = ["claude-code", "codex", "gemini", "antigravity"];
const NAMES: Record<string, string> = { "claude-code": "Engine K", codex: "Engine C", gemini: "Engine G", antigravity: "Engine A" };
const target = (id: string) => ({
  engine_id: id,
  engine_name: NAMES[id],
  engine_key: id.replace(/-/g, "_"),
  can_add: false,
  can_add_in_project: inProject.includes(id),
});

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "get_preference") return mockPreferences[args?.key] ?? null;
    if (cmd === "set_preference") {
      if (args?.key) mockPreferences[args.key] = String(args.value);
      return null;
    }
    if (cmd === "get_linked_directories") return ["/Users/demo/repo"];
    if (cmd === "get_asset_counts")
      return mockPreferences.selected_sidebar_item === "/Users/demo/repo"
        ? { total_assets: 1, tool: { total: 1, global: 0, project: 1 }, engines: {} }
        : { total: 0, byCategory: {}, engines: {} };
    if (cmd === "get_asset_annotations") return [];
    if (cmd === "get_kept_off_servers") return { servers: [], count: 0, only_kept_count: 0 };
    if (cmd === "get_engine_contexts") return contextIds.map((id) => context(id, NAMES[id]));
    if (cmd === "get_mcp_add_targets") {
      if (targetsFail) throw "boom";
      targetReads.push(args);
      return IDS.map((id) => ({ ...target(id), repo_file_tracked: Boolean(args?.project) && trackedIn.includes(id) }));
    }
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

const REPO_TOOL = {
  ...TOOL,
  id: "/Users/demo/repo/.mcp.json:alpha",
  config_path: "/Users/demo/repo/.mcp.json",
  scope: { Project: { agent: "Claude Code", root: "/Users/demo/repo" } },
  owning_agent: "Claude Code",
};

beforeEach(() => {
  cleanup();
  inProject = [];
  contextIds = IDS;
  targetsFail = false;
  trackedIn = [];
  targetReads.length = 0;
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
    // On Global there is no Save in: the server goes to the user's own settings.
    expect(within(pane).queryByText("Save in")).toBeNull();
  });

  it("from a repository's view, the same form carries Save in and offers an engine that has a Project row", async () => {
    inProject = ["codex"];
    mockPreferences.selected_sidebar_item = "/Users/demo/repo";
    render(<App />);
    await waitFor(() => expect(eventListeners["scan://complete"]).toBeDefined());
    await act(async () => {
      await eventListeners["scan://complete"]({
        payload: { inventory: { agents: [], skills: [], tools: [REPO_TOOL], rules: [], subagents: [], project_scans: [] } },
      });
    });

    fireEvent.click(await screen.findByRole("button", { name: "Add server" }));

    const pane = await waitFor(() => {
      const el = document.querySelector("aside");
      expect(el).not.toBeNull();
      return el as HTMLElement;
    });
    expect(within(pane).getByTestId("inspector-cap-title").textContent).toBe("Add server");
    expect((within(pane).getByRole("radio", { name: "Your user settings" }) as HTMLInputElement).checked).toBe(true);
    fireEvent.click(within(pane).getByRole("radio", { name: "This repository" }));
    // Codex's Project row exists; the others have none. The repository holds no server of any engine.
    for (const id of IDS) {
      expect((within(pane).getByRole("radio", { name: NAMES[id] }) as HTMLInputElement).disabled).toBe(id !== "codex");
    }
  });

  it("from a repository, asks for that repository's tracked files and disables the tracked engine with the signed line", async () => {
    inProject = ["codex", "gemini"];
    trackedIn = ["codex"];
    mockPreferences.selected_sidebar_item = "/Users/demo/repo";
    render(<App />);
    await waitFor(() => expect(eventListeners["scan://complete"]).toBeDefined());
    await act(async () => {
      await eventListeners["scan://complete"]({
        payload: { inventory: { agents: [], skills: [], tools: [REPO_TOOL], rules: [], subagents: [], project_scans: [] } },
      });
    });

    fireEvent.click(await screen.findByRole("button", { name: "Add server" }));
    const pane = await waitFor(() => {
      const el = document.querySelector("aside");
      expect(el).not.toBeNull();
      return el as HTMLElement;
    });
    fireEvent.click(within(pane).getByRole("radio", { name: "This repository" }));
    await waitFor(() => expect((within(pane).getByRole("radio", { name: NAMES.codex }) as HTMLInputElement).disabled).toBe(true));
    expect(within(pane).getByText(readOnlyLine("repo_file_tracked", { engine: "", server: "" }))).toBeTruthy();
    expect((within(pane).getByRole("radio", { name: NAMES.gemini }) as HTMLInputElement).disabled).toBe(false);
    expect(targetReads).toContainEqual({ project: "/Users/demo/repo" });
  });

  it("a scan that lands while the repository's form is open keeps the answer for that repository", async () => {
    inProject = ["codex", "gemini"];
    trackedIn = ["codex"];
    mockPreferences.selected_sidebar_item = "/Users/demo/repo";
    render(<App />);
    await waitFor(() => expect(eventListeners["scan://complete"]).toBeDefined());
    const scan = () =>
      act(async () => {
        await eventListeners["scan://complete"]({
          payload: { inventory: { agents: [], skills: [], tools: [REPO_TOOL], rules: [], subagents: [], project_scans: [] } },
        });
      });
    await scan();
    fireEvent.click(await screen.findByRole("button", { name: "Add server" }));
    const pane = await waitFor(() => {
      const el = document.querySelector("aside");
      expect(el).not.toBeNull();
      return el as HTMLElement;
    });
    fireEvent.click(within(pane).getByRole("radio", { name: "This repository" }));
    await waitFor(() => expect((within(pane).getByRole("radio", { name: NAMES.codex }) as HTMLInputElement).disabled).toBe(true));
    targetReads.length = 0;
    await scan();
    // The scan's own read named the repository, so the tracked flag was not overwritten with the machine's answer.
    expect(targetReads).toEqual([{ project: "/Users/demo/repo" }]);
    expect((within(pane).getByRole("radio", { name: NAMES.codex }) as HTMLInputElement).disabled).toBe(true);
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

  it("lists the add targets, not the contexts: engines with no server anywhere are still offered", async () => {
    contextIds = [];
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
    for (const id of IDS) {
      await waitFor(() => expect(within(pane).getByRole("radio", { name: NAMES[id] })).toBeTruthy());
    }
  });

  it("says so when the add targets cannot be read, instead of an empty Add to list", async () => {
    targetsFail = true;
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
    await waitFor(() => expect(within(pane).getByText("Hanger couldn't read the engines.")).toBeTruthy());
  });
});

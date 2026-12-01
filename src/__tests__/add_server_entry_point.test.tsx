// @vitest-environment happy-dom
/** The "Add to" list is `get_mcp_add_targets`, not the engine contexts, and what each engine can take is
 *  `check_new_server`'s verdict. The Add server action in Global › MCP servers' list head opens the inspector
 *  column on the paste box and the Registry search, under a cap that reads "Add server" (docs/plans/2026-12-01-
 *  add-server-redesign.md, A3). The test mocks every engine's machine verdict as refused. */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup, act, within } from "@testing-library/react";
import App from "../App";
import type { EngineContext } from "../types/engineContext";
import { addLine, entryLine } from "../utils/switchCopy";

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
// Engines whose file git tracks in the repository: the verdict for a repository says `read_only` for them.
let trackedIn: string[] = [];
// Every engine can take the server at the machine, so an add there is written.
let machineOk = false;
const targetReads: unknown[] = [];
const checkReads: { project?: string; copyFrom?: string; server: { name: string } }[] = [];
const addCalls: { engineId: string; project?: string }[] = [];
// When set, every add_mcp_server waits for it: the test settles the add by hand.
let addGate: Promise<void> | null = null;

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
      return IDS.map((id) => target(id));
    }
    if (cmd === "check_new_server") {
      checkReads.push(args);
      const limit = (id: string) => {
        if (!args.project) return machineOk ? null : "no_entry_write";
        if (!inProject.includes(id)) return "no_entry_write";
        return trackedIn.includes(id) ? "read_only" : null;
      };
      return { fields: [], findings: [], engines: IDS.map((id) => ({ engine_id: id, take: limit(id) ? { kind: "limit", code: limit(id) } : { kind: "ok" } })) };
    }
    if (cmd === "add_mcp_server") {
      addCalls.push({ engineId: args.engineId, project: args.project });
      if (addGate) await addGate;
      return { context: context(args.engineId, NAMES[args.engineId]), receipt_id: `r-${args.engineId}`, undoable: true };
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
  machineOk = false;
  targetReads.length = 0;
  checkReads.length = 0;
  addCalls.length = 0;
  addGate = null;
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

const PASTE = "npx -y @upstash/context7-mcp";

async function openAdd(tools: unknown[] = [TOOL]) {
  render(<App />);
  await waitFor(() => expect(eventListeners["scan://complete"]).toBeDefined());
  await act(async () => {
    await eventListeners["scan://complete"]({
      payload: { inventory: { agents: [], skills: [], tools, rules: [], subagents: [], project_scans: [] } },
    });
  });
  fireEvent.click(await screen.findByRole("button", { name: "Add server" }));
  const pane = await waitFor(() => {
    const el = document.querySelector("aside");
    expect(el).not.toBeNull();
    return el as HTMLElement;
  });
  return pane;
}

function paste(pane: HTMLElement, text = PASTE) {
  const box = within(pane).getByLabelText("Paste a command, URL or JSON");
  fireEvent.paste(box, { clipboardData: { getData: () => text } });
  fireEvent.change(box, { target: { value: text } });
}

describe("the Add server action", () => {
  it("opens the inspector on the paste box and the Registry search, under a cap that reads Add server, with every engine refused", async () => {
    const pane = await openAdd();
    expect(within(pane).getByTestId("inspector-cap-title").textContent).toBe("Add server");
    expect(within(pane).getByRole("button", { name: "Search the MCP Registry" })).toBeTruthy();
    paste(pane);
    for (const id of IDS) {
      const tick = (await within(pane).findByRole("checkbox", { name: NAMES[id] })) as HTMLInputElement;
      await waitFor(() => expect(tick.disabled).toBe(true));
      expect(tick.checked).toBe(false);
    }
    for (const id of IDS) expect(within(pane).getByText(addLine("no_entry_write", { engine: NAMES[id], server: "context7" }))).toBeTruthy();
    // On Global there is no Save in: the server goes to the user's own settings.
    expect(within(pane).queryByText("Save in")).toBeNull();
    expect(checkReads.every((r) => r.project === undefined)).toBe(true);
  });

  it("from a repository's view, the same screen carries Save in on the repository and offers an engine that has a Project row", async () => {
    inProject = ["codex"];
    mockPreferences.selected_sidebar_item = "/Users/demo/repo";
    const pane = await openAdd([REPO_TOOL]);
    paste(pane);
    expect(within(pane).getByText("Save in")).toBeTruthy();
    await waitFor(() => expect((within(pane).getByRole("radio", { name: "This repository" }) as HTMLInputElement).checked).toBe(true));
    // Codex's Project row exists; the others have none.
    await waitFor(() => expect((within(pane).getByRole("checkbox", { name: NAMES.codex }) as HTMLInputElement).checked).toBe(true));
    for (const id of IDS.filter((x) => x !== "codex")) {
      expect((within(pane).getByRole("checkbox", { name: NAMES[id] }) as HTMLInputElement).disabled).toBe(true);
    }
    expect(checkReads[checkReads.length - 1]?.project).toBe("/Users/demo/repo");
    expect(within(pane).getByText("Adds to Engine C.")).toBeTruthy();
  });

  it("from a repository, the verdict says git tracks the file, and the tracked engine is off with the add table's line", async () => {
    inProject = ["codex", "gemini"];
    trackedIn = ["codex"];
    mockPreferences.selected_sidebar_item = "/Users/demo/repo";
    const pane = await openAdd([REPO_TOOL]);
    paste(pane);
    // The rows are off before the verdict too, so the line is what says the verdict landed.
    expect(await within(pane).findByText(addLine("read_only", { engine: NAMES.codex, server: "context7", inRepository: true }))).toBeTruthy();
    expect((within(pane).getByRole("checkbox", { name: NAMES.codex }) as HTMLInputElement).disabled).toBe(true);
    expect((within(pane).getByRole("checkbox", { name: NAMES.gemini }) as HTMLInputElement).disabled).toBe(false);
    expect(targetReads.every((r) => r === undefined || (r as { project?: string }).project === undefined)).toBe(true);
  });

  it("a scan that lands while the screen is open keeps the draft and the repository it was started from", async () => {
    inProject = ["codex", "gemini"];
    mockPreferences.selected_sidebar_item = "/Users/demo/repo";
    const pane = await openAdd([REPO_TOOL]);
    paste(pane);
    await waitFor(() => expect((within(pane).getByRole("checkbox", { name: NAMES.codex }) as HTMLInputElement).checked).toBe(true));
    await act(async () => {
      await eventListeners["scan://complete"]({
        payload: { inventory: { agents: [], skills: [], tools: [REPO_TOOL], rules: [], subagents: [], project_scans: [] } },
      });
    });
    expect((within(pane).getByLabelText("Paste a command, URL or JSON") as HTMLTextAreaElement).value).toBe(PASTE);
    expect((within(pane).getByRole("radio", { name: "This repository" }) as HTMLInputElement).checked).toBe(true);
    expect((within(pane).getByRole("checkbox", { name: NAMES.codex }) as HTMLInputElement).checked).toBe(true);
  });

  it("is on the empty MCP servers state too, so a machine with no servers can add one", async () => {
    const pane = await openAdd([]);
    expect(within(pane).getByTestId("inspector-cap-title").textContent).toBe("Add server");
  });

  it("lists the add targets, not the contexts: engines with no server anywhere are still offered", async () => {
    contextIds = [];
    const pane = await openAdd([]);
    paste(pane);
    for (const id of IDS) await waitFor(() => expect(within(pane).getByRole("checkbox", { name: NAMES[id] })).toBeTruthy());
  });

  it("says so when the add targets cannot be read, instead of an empty Add to list", async () => {
    targetsFail = true;
    const pane = await openAdd([]);
    paste(pane);
    await waitFor(() => expect(within(pane).getByText("Hanger couldn't read the engines.")).toBeTruthy());
  });

  it("writes every ticked engine, closes the pane, and says so in the one notice, from the paste to the pill", async () => {
    machineOk = true;
    const pane = await openAdd();
    paste(pane);
    await waitFor(() => expect(within(pane).getByText(`Adds to ${NAMES["claude-code"]}, ${NAMES.codex}, ${NAMES.gemini} and ${NAMES.antigravity}.`)).toBeTruthy());
    fireEvent.click(within(pane).getByRole("button", { name: "Add" }));
    await waitFor(() => expect(addCalls.map((c) => c.engineId)).toEqual(IDS));
    const line = entryLine("added", { server: "context7", engine: `${NAMES["claude-code"]}, ${NAMES.codex}, ${NAMES.gemini} and ${NAMES.antigravity}` });
    expect(await screen.findByText(line)).toBeTruthy();
    await waitFor(() => expect(screen.queryByTestId("inspector-cap-title")?.textContent).not.toBe("Add server"));
  });

  it("an add that finishes after the pane was opened again announces itself and leaves the new pane alone", async () => {
    machineOk = true;
    let open!: () => void;
    addGate = new Promise<void>((resolve) => (open = resolve));
    const pane = await openAdd();
    paste(pane);
    await waitFor(() => expect(within(pane).getByText(/^Adds to /)).toBeTruthy());
    fireEvent.click(within(pane).getByRole("button", { name: "Add" }));
    await waitFor(() => expect(addCalls.length).toBe(1));
    // The person starts another add while the first is still being written.
    fireEvent.click(await screen.findByRole("button", { name: "Add server" }));
    await waitFor(() => expect((screen.getByLabelText("Paste a command, URL or JSON") as HTMLTextAreaElement).value).toBe(""));
    await act(async () => open());
    const line = entryLine("added", { server: "context7", engine: `${NAMES["claude-code"]}, ${NAMES.codex}, ${NAMES.gemini} and ${NAMES.antigravity}` });
    expect(await screen.findByText(line)).toBeTruthy();
    // The pane the person opened since is still there, empty, with its cap.
    expect(screen.getByTestId("inspector-cap-title").textContent).toBe("Add server");
    expect(screen.getByLabelText("Paste a command, URL or JSON")).toBeTruthy();
  });
});

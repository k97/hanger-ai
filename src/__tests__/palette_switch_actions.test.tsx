// @vitest-environment happy-dom
/** ⌘K's "Switch" actions (Task A8, part 2, of
 *  docs/plans/2026-11-25-context-control-finish.md): App reads every listed
 *  engine's context once per palette open, offers a switch for each server
 *  Hanger can switch whose name holds the query, and runs it through the one
 *  switch state with exactly what the list's own switches send: a row's
 *  engine tile, and the kept view's switch. */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup, act, within } from "@testing-library/react";
import App from "../App";
import { invoke } from "@tauri-apps/api/core";
import type { ContextItem, EngineContext, KeptOff } from "../types/engineContext";
import type { SwitchRequest } from "../hooks/useMcpSwitch";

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

/** Every request the one switch state receives, whoever made it: the real
 *  hook, with its `switchServer` recorded on the way through. */
const switchCalls: SwitchRequest[] = [];
vi.mock("../hooks/useMcpSwitch", async (importOriginal) => {
  const real = await importOriginal<typeof import("../hooks/useMcpSwitch")>();
  return {
    ...real,
    useMcpSwitch: (opts: { onChanged: () => void }) => {
      const s = real.useMcpSwitch(opts);
      return {
        ...s,
        switchServer: (a: SwitchRequest) => {
          switchCalls.push(a);
          return s.switchServer(a);
        },
      };
    },
  };
});

/** Engine K is reachable only through its kept server (P8). */
const KEPT: KeptOff = {
  servers: [
    {
      key: "stash:00000000-0000-4000-8000-000000000001",
      name: "kappa",
      engine_id: "claude-code",
      engine_name: "Engine K",
      transport: "stdio",
      at_ms: 1795566217263,
      also_declared: false,
    },
  ],
  count: 1,
  only_kept_count: 1,
};

/** docs/ipc.md entry 15's example item shape. */
const item = (over: Partial<ContextItem> & Pick<ContextItem, "key" | "name">): ContextItem =>
  ({
    tier: "global",
    config_path: "~/.codex/config.toml",
    state: "on",
    read_only: null,
    estimated_tokens: null,
    tool_count: null,
    ...over,
  }) as ContextItem;

const context = (engine_id: string, engine_name: string, items: ContextItem[]): EngineContext => ({
  engine_id,
  engine_key: engine_id.replace(/-/g, "_"),
  engine_name,
  applies: null,
  switches_by_name: false, can_add_servers: false, can_add_servers_in_project: false,
  items,
  on_count: 0,
  off_count: 0,
  measured_on_count: 0,
  on_tokens_measured: 0,
});

let contexts: Record<string, EngineContext> = {};
const defaultContexts = (): Record<string, EngineContext> => ({
  codex: context("codex", "Engine C", [
    item({ key: "/Users/demo/.codex/config.toml:alpha", name: "alpha" }),
    item({ key: "/Users/demo/.codex/config.toml:beta", name: "beta", state: "off" }),
    item({ key: "/Users/demo/.codex/config.toml:alpine", name: "alpine", read_only: "managed_by_plugin" }),
  ]),
  gemini: context("gemini", "Engine G", [
    item({ key: "/Users/demo/.gemini/settings.json:Alphabet", name: "Alphabet", state: "off", config_path: "~/.gemini/settings.json" }),
  ]),
  "claude-code": context("claude-code", "Engine K", [
    item({ key: KEPT.servers[0].key, name: "kappa", tier: "user", config_path: "", state: "off" }),
  ]),
});

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "get_preference") return mockPreferences[args?.key] ?? null;
    if (cmd === "set_preference") {
      if (args?.key) mockPreferences[args.key] = String(args.value);
      return null;
    }
    if (cmd === "get_linked_directories") return [];
    if (cmd === "get_asset_counts") return { total: 0, byCategory: {}, engines: {} };
    if (cmd === "get_asset_annotations") return ANNOTATIONS;
    if (cmd === "get_kept_off_servers") return KEPT;
    if (cmd === "get_engine_context") return contexts[args.engineId] ?? context(args.engineId, args.engineId, []);
    if (cmd === "get_engine_contexts") return ["codex", "gemini", "claude-code"].map((id) => contexts[id]);
    if (cmd === "search_assets") return { hits: [], total: 0 };
    // Already as asked: nothing changed, so no notice and no rescan.
    if (cmd === "set_mcp_server_enabled")
      return { context: contexts[args.engineId], receipt_id: null, undoable: false };
    if (cmd === "start_scan") return "mock-scan-id";
    return null;
  }),
}));

/** alpha, as the inventory has it, and its reach: Engine C reads it, so its
 *  row on Global › MCP servers carries Engine C's tile. */
const ALPHA_TOOL = {
  id: "/Users/demo/.codex/config.toml:alpha",
  name: "alpha",
  command: "npx",
  args: [],
  transport: "stdio",
  config_path: "/Users/demo/.codex/config.toml",
  scope: { Global: { agent: "codex" } },
  owning_agent: "codex",
};
const ANNOTATIONS = [
  {
    asset_path: ALPHA_TOOL.id,
    mechanism: "none",
    reach: [{ engine_id: 2, engine_key: "codex", engine_name: "Engine C", reached: true, reason: null }],
    beyond: null,
  },
];

const calls = (cmd: string) =>
  vi
    .mocked(invoke)
    .mock.calls.filter((c) => c[0] === cmd)
    .map((c) => c[1] as any);

const completeScan = async (tools: unknown[] = []) => {
  await waitFor(() => expect(eventListeners["scan://complete"]).toBeDefined());
  await act(async () => {
    await eventListeners["scan://complete"]({
      payload: { inventory: { agents: [], skills: [], tools, rules: [], subagents: [], project_scans: [] } },
    });
  });
};

const openPalette = () => fireEvent.keyDown(window, { key: "k", metaKey: true });
const type = async (q: string) =>
  fireEvent.change(await screen.findByLabelText("Search assets"), { target: { value: q } });
const switchGroup = () => document.querySelector('[cmdk-group][aria-label="Switch"]') as HTMLElement | null;
const actionLabels = () =>
  Array.from(switchGroup()?.querySelectorAll("[cmdk-item]") ?? []).map(
    (el) => el.querySelector("[data-action-label]")?.textContent
  );

beforeEach(() => {
  cleanup();
  eventListeners = {};
  switchCalls.length = 0;
  contexts = defaultContexts();
  vi.mocked(invoke).mockClear();
  mockPreferences = {
    onboarding_complete: "true",
    consent_crash: "true",
    consent_usage: "true",
    sidebar_collapsed: "false",
    selected_sidebar_item: "profile",
    inspector_open: "false",
  };
});
afterEach(cleanup);

describe("⌘K's Switch actions", () => {
  it("sends exactly what a row's engine tile sends for the same server", async () => {
    // The Engines pane this compared against is retired
    // (docs/plans/2026-11-25-ia-global-by-engine.md); the row's tile is the
    // list's own switch for the same item (T2).
    mockPreferences.selected_sidebar_item = "global:Tools";
    render(<App />);
    await completeScan([ALPHA_TOOL]);

    const paneSwitch = await screen.findByRole("button", { name: "Switch alpha off for Engine C" });
    fireEvent.click(paneSwitch);
    await waitFor(() => expect(calls("set_mcp_server_enabled")).toHaveLength(1));
    await waitFor(() => expect((paneSwitch as HTMLButtonElement).disabled).toBe(false));

    openPalette();
    await type("alpha");
    const option = await screen.findByRole("option", { name: /^Switch alpha off for Engine C/ });
    fireEvent.click(option);

    await waitFor(() => expect(calls("set_mcp_server_enabled")).toHaveLength(2));
    expect(switchCalls).toHaveLength(2);
    expect(switchCalls[1]).toEqual(switchCalls[0]);
    expect(calls("set_mcp_server_enabled")[1]).toEqual(calls("set_mcp_server_enabled")[0]);
    expect(calls("set_mcp_server_enabled")[0]).toEqual({
      engineId: "codex",
      key: "/Users/demo/.codex/config.toml:alpha",
      enabled: false,
    });
    // Picking an action closes the palette.
    expect(screen.queryByRole("dialog", { name: "Search" })).toBeNull();
  });

  it("does the same for a server Hanger is keeping, which is in no file", async () => {
    // Its switch is the kept view's, in the inspector, opened from its
    // "Switched off" row.
    mockPreferences.selected_sidebar_item = "global:Tools";
    render(<App />);
    await completeScan();

    fireEvent.click((await screen.findByText("Off for Engine K")).closest("[data-testid='list-row']") as HTMLElement);
    const pane = await waitFor(() => {
      const el = document.querySelector("aside");
      expect(el).not.toBeNull();
      return el as HTMLElement;
    });
    const paneSwitch = await within(pane).findByRole("button", { name: "kappa" });
    fireEvent.click(paneSwitch);
    await waitFor(() => expect(calls("set_mcp_server_enabled")).toHaveLength(1));
    await waitFor(() => expect((paneSwitch as HTMLButtonElement).disabled).toBe(false));

    openPalette();
    await type("kappa");
    fireEvent.click(await screen.findByRole("option", { name: /^Switch kappa on for Engine K/ }));

    await waitFor(() => expect(switchCalls).toHaveLength(2));
    expect(switchCalls[1]).toEqual(switchCalls[0]);
  });

  it("offers each switchable server whose name holds the query, in any case, and never a read-only one", async () => {
    render(<App />);
    await completeScan();
    openPalette();
    await type("AL");
    await waitFor(() => expect(switchGroup()).not.toBeNull());
    expect(actionLabels()).toEqual(["Switch alpha off for Engine C", "Switch Alphabet on for Engine G"]);
    // `alpine` matches the query and is managed by a plugin: no action.
    expect(screen.queryByText(/alpine/)).toBeNull();
  });

  it("offers nothing for an empty query", async () => {
    render(<App />);
    await completeScan();
    openPalette();
    await screen.findByLabelText("Search assets");
    await waitFor(() => expect(calls("get_engine_contexts")).toHaveLength(2));
    expect(switchGroup()).toBeNull();
    await type("   ");
    expect(switchGroup()).toBeNull();
    expect(screen.getByText("Type to search names and what's inside.")).toBeTruthy();
  });

  it("offers at most eight", async () => {
    contexts.gemini = context(
      "gemini",
      "Engine G",
      Array.from({ length: 10 }, (_, i) =>
        item({ key: `/Users/demo/.gemini/settings.json:srv${i}`, name: `srv${i}`, config_path: "~/.gemini/settings.json" })
      )
    );
    render(<App />);
    await completeScan();
    openPalette();
    await type("srv");
    await waitFor(() => expect(switchGroup()).not.toBeNull());
    expect(actionLabels()).toEqual(Array.from({ length: 8 }, (_, i) => `Switch srv${i} off for Engine G`));
  });

  it("reads no context when it opens: its actions come from the mount and scan cache reads", async () => {
    render(<App />);
    await completeScan();
    expect(calls("get_engine_contexts")).toHaveLength(2);

    openPalette();
    await type("a");
    await type("al");
    await waitFor(() => expect(switchGroup()).not.toBeNull());

    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Search" })).toBeNull());
    openPalette();
    await type("al");
    await waitFor(() => expect(switchGroup()).not.toBeNull());
    expect(calls("get_engine_contexts")).toHaveLength(2);
    expect(calls("get_engine_context")).toEqual([]);
  });

  it("on a server's exact name, in any case, Enter opens the server and never switches; one ↓ reaches its switch; a partial match keeps Switch last", async () => {
    // search_assets answers with a server hit for this test only.
    const base = vi.mocked(invoke).getMockImplementation()!;
    vi.mocked(invoke).mockImplementation(async (cmd: string, args?: any) =>
      cmd === "search_assets"
        ? {
            hits: [
              {
                kind: "server",
                id: "/Users/demo/.codex/config.toml:alpha",
                path: "/Users/demo/.codex/config.toml",
                name: "alpha",
                server: null,
                place: "global",
                snippet: "alpha",
                rank: -1,
              },
            ],
            total: 1,
          }
        : base(cmd, args)
    );
    try {
      render(<App />);
      await completeScan();
      const groupOrder = () =>
        Array.from(document.querySelectorAll("[cmdk-group]")).map((g) => g.getAttribute("aria-label"));
      const selectedKind = () => document.querySelector("[cmdk-item][data-selected='true']")?.getAttribute("data-kind");
      const input = () => screen.getByLabelText("Search assets");

      // Exact, in any case: the server is drawn first and is the default.
      openPalette();
      await type(" ALPHA ");
      await waitFor(() => expect(groupOrder()).toEqual(["MCP servers", "Switch", "Actions"]));
      await waitFor(() => expect(selectedKind()).toBe("server"));
      fireEvent.keyDown(input(), { key: "Enter" });
      await waitFor(() => expect(screen.queryByRole("dialog", { name: "Search" })).toBeNull());
      expect(switchCalls).toEqual([]);
      expect(calls("set_mcp_server_enabled")).toEqual([]);

      // One ↓ is the first switch.
      openPalette();
      await type(" ALPHA ");
      await waitFor(() => expect(selectedKind()).toBe("server"));
      fireEvent.keyDown(input(), { key: "ArrowDown" });
      await waitFor(() => expect(selectedKind()).toBe("action"));
      fireEvent.keyDown(input(), { key: "Enter" });
      await waitFor(() => expect(switchCalls).toHaveLength(1));
      expect(switchCalls[0]).toMatchObject({ engineId: "codex", key: "/Users/demo/.codex/config.toml:alpha" });
      await waitFor(() => expect(screen.queryByRole("dialog", { name: "Search" })).toBeNull());

      // A partial match: Switch last, the server still the default.
      openPalette();
      await type("alph");
      await waitFor(() => expect(groupOrder()).toEqual(["MCP servers", "Switch", "Actions"]));
      await waitFor(() => expect(selectedKind()).toBe("server"));
    } finally {
      vi.mocked(invoke).mockImplementation(base);
    }
  });

  it("before the first scan, opens with no actions and reads nothing", async () => {
    render(<App />);
    await screen.findByTestId("icon-rail");
    openPalette();
    await type("alpha");
    expect(screen.getByText("Results show up here once the first scan finishes.")).toBeTruthy();
    expect(switchGroup()).toBeNull();
    expect(calls("get_engine_context")).toEqual([]);
  });

  // Recent changes has no rail item; ⌘K is its way in (Gate L1, Option C, of
  // docs/plans/2026-11-28-slice4-recent-profiles-plan.md).
  it("a query that begins a word of Recent changes offers it under Go to, and picking it opens the sheet", async () => {
    render(<App />);
    await completeScan();
    openPalette();
    await type("alph");
    await waitFor(() => expect(switchGroup()).not.toBeNull());
    expect(document.querySelector('[cmdk-group][aria-label="Go to"]')).toBeNull();

    await type("chan");
    fireEvent.click(await screen.findByRole("option", { name: "Recent changes" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Search" })).toBeNull());
    expect(await screen.findByText("Recent changes", { selector: "b" })).toBeTruthy();
    expect(mockPreferences.selected_sidebar_item).toBe("recent");
    expect(switchCalls).toEqual([]);
  });

  it("the whole label, or a prefix of each of its words, still finds Recent changes", async () => {
    render(<App />);
    await completeScan();
    const goTo = () => document.querySelector('[cmdk-group][aria-label="Go to"]');
    openPalette();
    for (const q of ["recent changes", "recent c", "Recent Changes", "rec ch", "changes recent"]) {
      await type(q);
      await waitFor(() => expect(goTo(), q).not.toBeNull());
    }
    for (const q of ["recent x", "recentchanges"]) {
      await type(q);
      await waitFor(() => expect(goTo(), q).toBeNull());
    }
  });

  it("Recent changes is offered before the first scan: it reads Hanger's own receipts, not the scan", async () => {
    render(<App />);
    await screen.findByTestId("icon-rail");
    openPalette();
    await type("recent");
    expect(await screen.findByRole("option", { name: "Recent changes" })).toBeTruthy();
    // The switches still wait for the scan.
    await type("alpha");
    expect(switchGroup()).toBeNull();
  });

  it("a ⌘K switch made while Recent changes is open reads its list again", async () => {
    // A switch that writes: a receipt comes back, so the change is real.
    const base = vi.mocked(invoke).getMockImplementation()!;
    vi.mocked(invoke).mockImplementation(async (cmd: string, args?: any) =>
      cmd === "set_mcp_server_enabled"
        ? { context: contexts[args.engineId], receipt_id: "file:00000000-0000-4000-8000-000000000001", undoable: true }
        : base(cmd, args)
    );
    try {
      render(<App />);
      await completeScan();
      openPalette();
      await type("recent");
      fireEvent.click(await screen.findByRole("option", { name: "Recent changes" }));
      await waitFor(() => expect(calls("get_recent_changes")).toHaveLength(1));

      openPalette();
      await type("alpha");
      fireEvent.click(await screen.findByRole("option", { name: /^Switch alpha off for Engine C/ }));
      await waitFor(() => expect(switchCalls).toHaveLength(1));
      await waitFor(() => expect(calls("get_recent_changes")).toHaveLength(2));
    } finally {
      vi.mocked(invoke).mockImplementation(base);
    }
  });

  // Presets has no rail item either; ⌘K's "Go to" is its way in besides the
  // card's menu (Gate L2 of docs/plans/2026-11-28-slice4-recent-profiles-plan.md).
  it("a query that begins Presets offers it under Go to, and picking it opens the sheet on its list", async () => {
    render(<App />);
    await screen.findByTestId("icon-rail");
    openPalette();
    await type("pres");
    fireEvent.click(await screen.findByRole("option", { name: "Presets" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Search" })).toBeNull());
    expect(await screen.findByText("Presets", { selector: "b" })).toBeTruthy();
    expect(mockPreferences.selected_sidebar_item).toBe("presets");
    // No source list, so no sidebar toggle, and both sheet corners are <main>'s.
    expect(screen.queryByRole("button", { name: /toggle sidebar/i })).toBeNull();
    await waitFor(() => expect(calls("list_profiles")).toHaveLength(1));
    // On its list: the save field is not focused.
    expect(document.activeElement).not.toBe(screen.getByRole("textbox", { name: "Save as preset" }));
    expect(switchCalls).toEqual([]);
  });

  // Recent changes carried no check that it has no source list: the sheet
  // guard's loops collapse the sidebar or look only at the right corner.
  it("Recent changes opens with no source list, so no sidebar toggle", async () => {
    render(<App />);
    await screen.findByTestId("icon-rail");
    openPalette();
    await type("recent");
    fireEvent.click(await screen.findByRole("option", { name: "Recent changes" }));
    expect(await screen.findByText("Recent changes", { selector: "b" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: /toggle sidebar/i })).toBeNull();
  });
});

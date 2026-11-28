// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup, within, waitFor } from "@testing-library/react";
import type { ComponentProps } from "react";
import RepoPane from "./RepoPane";
import type { Inventory, CategoryCounts } from "../App";
import type { EngineContext, SwitchReply } from "../types/engineContext";
import { projectSwitchedLine, readOnlyLine } from "../utils/switchCopy";

/**
 * "Turn off here" on the repository view (Task 9 of
 * docs/plans/2026-11-28-slice2-per-project-plan.md). The card layout round
 * puts it on an MCP server's row, right-aligned beside the link state; the
 * repository's own list has no row for a machine-wide server, so those come
 * in a "Global MCP servers" group under the repository's own (the "P2 addendum" of docs/plans/2026-11-28-naming-round.md).
 */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

afterEach(() => cleanup());

const ROOT = "/home/user/project";
const ALPHA_KEY = `${ROOT}/.mcp.json:alpha`;
const BETA_KEY = "/home/user/.claude.json:beta";

const inventory: Inventory = {
  agents: [],
  skills: [],
  tools: [
    {
      id: ALPHA_KEY,
      name: "alpha",
      command: "npx",
      transport: "stdio",
      config_path: `${ROOT}/.mcp.json`,
      scope: { Project: { agent: "Claude Code", root: ROOT } },
      owning_agent: "Claude Code",
    },
  ],
  rules: [],
  subagents: [],
  project_scans: [],
};

const counts: CategoryCounts = {
  total: 1,
  byCategory: { tool: { total: 1, global: 0, project: 1 } },
};

type Item = EngineContext["items"][number];
// Unmeasured items only, so the override never splits the cost union.
const item = (over: Partial<Omit<Item, "estimated_tokens" | "tool_count">>): Item => ({
  key: BETA_KEY,
  name: "beta",
  tier: "user",
  config_path: "~/.claude.json",
  state: "on",
  read_only: null,
  estimated_tokens: null,
  tool_count: null,
  ...over,
});

const claude = (betaState: "on" | "off"): EngineContext => ({
  engine_id: "claude-code",
  engine_key: "claude_code",
  engine_name: "Claude Code",
  applies: null,
  switches_by_name: false, can_add_servers: false, can_add_servers_in_project: false,
  items: [
    item({ state: betaState }),
    item({ key: ALPHA_KEY, name: "alpha", tier: "project", config_path: `${ROOT}/.mcp.json` }),
  ],
  on_count: betaState === "on" ? 2 : 1,
  off_count: betaState === "on" ? 0 : 1,
  measured_on_count: 0,
  on_tokens_measured: 0,
});

// `needs_trust` as the backend sends it: only for Codex or Gemini CLI, whose
// switch here writes a project file, in a repository their config doesn't
// trust (`mcp::switch::context`). Codex keeps the machine's state, here On.
const codex: EngineContext = {
  engine_id: "codex",
  engine_key: "codex",
  engine_name: "Codex",
  applies: null,
  switches_by_name: false, can_add_servers: false, can_add_servers_in_project: false,
  items: [
    item({
      key: "/home/user/.codex/config.toml:gamma",
      name: "gamma",
      tier: "global",
      config_path: "~/.codex/config.toml",
      read_only: "needs_trust",
    }),
  ],
  on_count: 1,
  off_count: 0,
  measured_on_count: 0,
  on_tokens_measured: 0,
};

beforeEach(() => {
  invoke.mockReset();
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "get_engine_contexts") return [claude("on"), codex];
    if (cmd === "set_mcp_server_enabled") {
      const reply: SwitchReply = { context: claude("off"), receipt_id: "r1", undoable: true };
      return reply;
    }
    throw new Error(`unexpected ${cmd}`);
  });
});

function renderPane(over: Partial<ComponentProps<typeof RepoPane>> = {}) {
  const onSelectAsset = vi.fn();
  render(
    <RepoPane
      repoPath={ROOT}
      inventory={inventory}
      assetCounts={counts}
      loading={false}
      scannedAt={new Date(1)}
      onRefresh={vi.fn()}
      onSelectAsset={onSelectAsset}
      onLinkFromProfile={vi.fn()}
      {...over}
    />
  );
  return { onSelectAsset };
}

const rowsNamed = (name: string) =>
  screen.queryAllByTestId("list-row").filter((r) => within(r).getByTestId("list-row-name").textContent === name);

const globalRow = async (name: string) => {
  await screen.findByRole("heading", { level: 3, name: "Global MCP servers" });
  // The head and its rows share one parent, in the list or under an empty state.
  const group = document.getElementById("group-global-tools")!.parentElement as HTMLElement;
  return within(group).getAllByTestId("list-row").find((r) => within(r).getByTestId("list-row-name").textContent === name)!;
};

describe("Turn off here, on a repository's list", () => {
  it("draws a Global MCP servers group with no figure, and a Claude Code beta row", async () => {
    renderPane();
    const row = await globalRow("beta");
    expect(within(row).getByTestId("list-row-detail").textContent).toBe("Claude Code");
    expect(within(row).getByRole("button", { name: "Turn off here" })).toBeTruthy();
    // Drawn right after the repository's own MCP servers.
    const ids = Array.from(screen.getByRole("list").children).map((c) => c.getAttribute("data-message-id"));
    expect(ids.indexOf("group-global-tools")).toBe(ids.indexOf("group-tools") + 1);
  });

  it("reads the contexts for this repository", async () => {
    renderPane();
    await globalRow("beta");
    expect(invoke).toHaveBeenCalledWith("get_engine_contexts", { project: ROOT });
  });

  it("switches beta off for this repository only", async () => {
    renderPane();
    const row = await globalRow("beta");
    fireEvent.click(within(row).getByRole("button", { name: "Turn off here" }));
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_mcp_server_enabled", {
        engineId: "claude-code",
        key: BETA_KEY,
        enabled: false,
        project: ROOT,
      })
    );
  });

  it("shows Off here and Turn on here from the reply, with the notice and its Undo", async () => {
    renderPane();
    fireEvent.click(within(await globalRow("beta")).getByRole("button", { name: "Turn off here" }));
    await waitFor(() => expect(within(rowsNamed("beta")[0]).getByText("Off here")).toBeTruthy());
    const row = rowsNamed("beta")[0];
    expect(within(row).getByRole("button", { name: "Turn on here" })).toBeTruthy();
    expect(within(row).queryByRole("button", { name: "Turn off here" })).toBeNull();
    const notice = screen.getByTestId("switch-notice");
    expect(notice.textContent).toContain(projectSwitchedLine("off", { engine: "Claude Code", server: "beta" }));
    expect(within(notice).getByRole("button", { name: "Undo" })).toBeTruthy();
  });

  it("gives a needs_trust Codex server its state word and reason line, and no button", async () => {
    renderPane();
    const row = await globalRow("gamma");
    expect(within(row).getByTestId("list-row-detail").textContent).toBe("Codex");
    expect(within(row).queryByRole("button")).toBeNull();
    const state = within(row).getByText("On");
    expect(state.getAttribute("aria-description")).toBe(
      readOnlyLine("needs_trust", { engine: "Codex", server: "gamma" })
    );
  });

  it("gives a repository row the action when a switchable item has its key, without selecting the row", async () => {
    const { onSelectAsset } = renderPane();
    await globalRow("beta");
    const [alpha] = rowsNamed("alpha");
    const button = within(alpha).getByRole("button", { name: "Turn off here" });
    fireEvent.click(button);
    expect(onSelectAsset).not.toHaveBeenCalled();
    await waitFor(() =>
      expect(invoke).toHaveBeenCalledWith("set_mcp_server_enabled", {
        engineId: "claude-code",
        key: ALPHA_KEY,
        enabled: false,
        project: ROOT,
      })
    );
  });

  it("draws no Global group while a link-state filter is on", async () => {
    renderPane({ stateFilter: "local" as ComponentProps<typeof RepoPane>["stateFilter"] });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("get_engine_contexts", { project: ROOT }));
    await new Promise((r) => setTimeout(r, 0));
    expect(screen.queryByRole("heading", { level: 3, name: "Global MCP servers" })).toBeNull();
  });

  // Track W's ruling, 2026-11-28: the repository's own empty state stays, and is still true
  // of its own files; the machine-wide servers draw below it.
  it("draws_the_global_group_in_a_repository_with_nothing_of_its_own", async () => {
    renderPane({ inventory: { ...inventory, tools: [] }, assetCounts: { total: 0, byCategory: {} } });
    expect(screen.getByText("Nothing in project yet")).toBeTruthy();
    const row = await globalRow("beta");
    expect(within(row).getByRole("button", { name: "Turn off here" })).toBeTruthy();
  });

  it("draws_the_global_group_on_the_mcp_tab_when_the_repository_declares_none", async () => {
    const skill = {
      id: "s1",
      name: "a-skill",
      description: "",
      version: "1",
      path: `${ROOT}/.claude/skills/a-skill`,
      scope: { Project: { agent: "Claude Code", root: ROOT } },
    };
    renderPane({
      inventory: { ...inventory, tools: [], skills: [skill] },
      assetCounts: { total: 1, byCategory: { skill: { total: 1, global: 0, project: 1 } } },
      selectedCategory: "Tools",
    });
    expect(screen.getByText("No MCP servers in project")).toBeTruthy();
    const row = await globalRow("beta");
    expect(within(row).getByRole("button", { name: "Turn off here" })).toBeTruthy();
  });

  it("draws no Global group before the contexts arrive", () => {
    invoke.mockImplementation(() => new Promise(() => {}));
    renderPane();
    expect(screen.queryByRole("heading", { level: 3, name: "Global MCP servers" })).toBeNull();
  });
});

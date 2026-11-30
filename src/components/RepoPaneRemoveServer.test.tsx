// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup, within, waitFor } from "@testing-library/react";
import RepoPane from "./RepoPane";
import type { Inventory, CategoryCounts } from "../App";
import type { EngineContext, SwitchReply } from "../types/engineContext";
import { entryLine, removeConfirmLine } from "../utils/switchCopy";

/**
 * Remove on a repository's MCP server row (T38): the machine rows' action,
 * sent with the repository, on a server the repository's own file declares
 * and an engine that has a `Project` row to write it with.
 */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));
afterEach(() => cleanup());

const ROOT = "/home/user/project";
const DELTA = `${ROOT}/.codex/config.toml:delta`;
const ALPHA = `${ROOT}/.mcp.json:alpha`;
const TRACKED = `${ROOT}/.codex/config.toml:tracked`;
const GAMMA = "/home/user/.codex/config.toml:gamma";

const tool = (id: string, name: string, path: string, agent: string) => ({
  id,
  name,
  command: "npx",
  transport: "stdio",
  config_path: path,
  scope: { Project: { agent, root: ROOT } },
  owning_agent: agent,
});
const inventory: Inventory = {
  agents: [],
  skills: [],
  tools: [tool(DELTA, "delta", `${ROOT}/.codex/config.toml`, "Codex"), tool(ALPHA, "alpha", `${ROOT}/.mcp.json`, "Claude Code"), tool(TRACKED, "tracked", `${ROOT}/.codex/config.toml`, "Codex")],
  rules: [],
  subagents: [],
  project_scans: [],
};
const counts: CategoryCounts = { total: 3, byCategory: { tool: { total: 3, global: 0, project: 2 } } };

type Item = EngineContext["items"][number];
const item = (over: Partial<Omit<Item, "estimated_tokens" | "tool_count">>): Item => ({
  key: DELTA,
  name: "delta",
  tier: "project",
  config_path: `${ROOT}/.codex/config.toml`,
  state: "on",
  read_only: null,
  estimated_tokens: null,
  tool_count: null,
  ...over,
});
const engine = (id: string, name: string, canAddInProject: boolean, items: Item[]): EngineContext => ({
  engine_id: id,
  engine_key: id,
  engine_name: name,
  applies: null,
  switches_by_name: false,
  can_add_servers: true,
  can_add_servers_in_project: canAddInProject,
  items,
  on_count: items.length,
  off_count: 0,
  measured_on_count: 0,
  on_tokens_measured: 0,
});

let contexts: EngineContext[] = [];
beforeEach(() => {
  contexts = [
    engine("codex", "Codex", true, [item({}), item({ key: GAMMA, name: "gamma", tier: "global", config_path: "~/.codex/config.toml" })]),
    engine("claude-code", "Claude Code", false, [item({ key: ALPHA, name: "alpha", config_path: `${ROOT}/.mcp.json` })]),
  ];
  invoke.mockReset();
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "get_engine_contexts") return contexts;
    if (cmd === "remove_mcp_server") return { context: engine("codex", "Codex", true, []), receipt_id: "r-rm", undoable: true } satisfies SwitchReply;
    if (cmd === "undo_mcp_switch") return { context: contexts[0], receipt_id: null, undoable: false } satisfies SwitchReply;
    throw new Error(`unexpected ${cmd}`);
  });
});

function renderPane(forceLane?: "wide" | "narrow") {
  render(
    <RepoPane
      repoPath={ROOT}
      forceLane={forceLane}
      inventory={inventory}
      assetCounts={counts}
      loading={false}
      scannedAt={new Date(1)}
      onRefresh={vi.fn()}
      onSelectAsset={vi.fn()}
      onLinkFromProfile={vi.fn()}
    />
  );
}

const row = async (name: string) => {
  await screen.findByRole("heading", { level: 3, name: "Global MCP servers" });
  const found = screen.getAllByTestId("list-row").find((r) => within(r).getByTestId("list-row-name").textContent === name);
  if (!found) throw new Error(`no row ${name}`);
  return found;
};
const removeCalls = () => invoke.mock.calls.filter(([c]) => c === "remove_mcp_server");

describe("Remove on a repository's server row", () => {
  it("asks inline, sends the repository, and the notice's Undo sends it too", async () => {
    renderPane();
    const r = await row("delta");
    fireEvent.click(within(r).getByRole("button", { name: "More actions, Codex, delta" }));
    fireEvent.click(await screen.findByRole("menuitem", { name: "Remove" }));

    expect(screen.getByText(removeConfirmLine({ server: "delta", engine: "Codex" }, true))).toBeTruthy();
    expect(removeCalls()).toEqual([]);

    fireEvent.click(within(screen.getByTestId("remove-confirm")).getByRole("button", { name: "Remove" }));
    await waitFor(() => expect(removeCalls()).toEqual([["remove_mcp_server", { engineId: "codex", key: DELTA, project: ROOT }]]));
    const notice = await screen.findByTestId("switch-notice");
    expect(notice.textContent).toContain(entryLine("removed", { engine: "Codex", server: "delta" }));

    fireEvent.click(within(notice).getByRole("button", { name: "Undo" }));
    await waitFor(() =>
      expect(invoke.mock.calls.filter(([c]) => c === "undo_mcp_switch")).toEqual([
        ["undo_mcp_switch", { engineId: "codex", receiptId: "r-rm", project: ROOT }],
      ])
    );
  });

  // happy-dom lays nothing out and publishes no --main-visible, so this is a
  // class contract: the confirm is capped to the scroll column's visible width
  // less the lane's left offset (18px inset + the lane's padding; happy-dom
  // reads as a wide lane, 48px) and the same inset on the right, so the
  // inspector no longer covers the end of the line. Geometry is a screenshot claim.
  it("caps the confirm to the visible column, so an open inspector does not clip it", async () => {
    renderPane();
    const r = await row("delta");
    fireEvent.click(within(r).getByRole("button", { name: "More actions, Codex, delta" }));
    fireEvent.click(await screen.findByRole("menuitem", { name: "Remove" }));
    expect(screen.getByTestId("remove-confirm").className.split(/\s+/)).toContain("max-w-[calc(var(--main-visible,100%)-84px)]");
  });

  it("caps a narrow lane's confirm to the same edge, 48px in", async () => {
    renderPane("narrow");
    const r = await row("delta");
    fireEvent.click(within(r).getByRole("button", { name: "More actions, Codex, delta" }));
    fireEvent.click(await screen.findByRole("menuitem", { name: "Remove" }));
    expect(screen.getByTestId("remove-confirm").className.split(/\s+/)).toContain("max-w-[calc(var(--main-visible,100%)-48px)]");
  });

  it("moves focus to the confirm's first button once Remove is picked", async () => {
    renderPane();
    const r = await row("delta");
    fireEvent.click(within(r).getByRole("button", { name: "More actions, Codex, delta" }));
    fireEvent.click(await screen.findByRole("menuitem", { name: "Remove" }));
    const first = within(screen.getByTestId("remove-confirm")).getAllByRole("button")[0];
    expect(first.textContent).toBe("Remove");
    // The menu hands focus back to its trigger as it closes, after the confirm renders.
    await waitFor(() => expect(document.activeElement).toBe(first));
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(document.activeElement).toBe(first);
  });

  it("Cancel sends nothing", async () => {
    renderPane();
    const r = await row("delta");
    fireEvent.click(within(r).getByRole("button", { name: "More actions, Codex, delta" }));
    fireEvent.click(await screen.findByRole("menuitem", { name: "Remove" }));
    fireEvent.click(within(screen.getByTestId("remove-confirm")).getByRole("button", { name: "Cancel" }));
    expect(removeCalls()).toEqual([]);
    expect(screen.queryByTestId("remove-confirm")).toBeNull();
  });

  it("is not offered where the engine has no Project row, on a machine-wide server, or on a tracked file", async () => {
    contexts[0].items.push(item({ key: TRACKED, name: "tracked", read_only: "repo_file_tracked" }));
    renderPane();
    // Claude Code's own row, a Global MCP servers row and a tracked-file row each name no menu; each row is there.
    for (const name of ["alpha", "gamma", "tracked"]) {
      expect(within(await row(name)).queryByRole("button", { name: /More actions/ })).toBeNull();
    }
    // Only delta has one.
    expect(screen.getAllByRole("button", { name: /More actions/ })).toHaveLength(1);
  });
});

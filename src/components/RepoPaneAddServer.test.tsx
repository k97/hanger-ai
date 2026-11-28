// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup, waitFor } from "@testing-library/react";
import RepoPane from "./RepoPane";
import type { Inventory, CategoryCounts } from "../App";
import type { EngineContext } from "../types/engineContext";

/** The repository view's Add server action (Task 17b): it hands App the repository and its engine contexts. */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));
afterEach(() => cleanup());

const ROOT = "/home/user/project";
const inventory: Inventory = {
  agents: [],
  skills: [],
  tools: [
    {
      id: `${ROOT}/.mcp.json:alpha`,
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
const counts: CategoryCounts = { total: 1, byCategory: { tool: { total: 1, global: 0, project: 1 } } };
const codex: EngineContext = {
  engine_id: "codex",
  engine_key: "codex",
  engine_name: "Codex",
  applies: null,
  switches_by_name: false,
  can_add_servers: true,
  items: [],
  on_count: 0,
  off_count: 0,
  measured_on_count: 0,
  on_tokens_measured: 0,
};

function renderPane(over: Partial<React.ComponentProps<typeof RepoPane>> = {}) {
  invoke.mockReset();
  invoke.mockImplementation(async (cmd: string) => (cmd === "get_engine_contexts" ? [codex] : null));
  render(
    <RepoPane
      repoPath={ROOT}
      inventory={inventory}
      assetCounts={counts}
      loading={false}
      scannedAt={new Date(1)}
      onRefresh={vi.fn()}
      onSelectAsset={vi.fn()}
      onLinkFromProfile={vi.fn()}
      {...over}
    />
  );
}

describe("Add server on a repository's MCP servers list", () => {
  it("sends the repository and its contexts to the caller", async () => {
    const onAddServer = vi.fn();
    renderPane({ onAddServer });
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("get_engine_contexts", { project: ROOT }));
    // Contexts land after the click's first render; wait until they are the ones handed over.
    await waitFor(() => {
      fireEvent.click(screen.getByRole("button", { name: "Add server" }));
      expect(onAddServer).toHaveBeenLastCalledWith(ROOT, [codex]);
    });
  });

  it("draws no action without a handler", async () => {
    renderPane();
    await screen.findByTestId("section-header-tools");
    expect(screen.queryByRole("button", { name: "Add server" })).toBeNull();
  });
});

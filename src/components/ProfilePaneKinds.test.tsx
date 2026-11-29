// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, cleanup } from "@testing-library/react";
import ProfilePane from "./ProfilePane";
import { Inventory } from "../App";
import type { EngineContext } from "../types/engineContext";
import type { EngineKinds } from "../types/engineKinds";

/** The Global strip's tabs follow the lens (T4 of
 *  docs/plans/2026-11-29-v091-nav-plan.md): no engine, only kinds with assets,
 *  MCP servers included; an engine, its own kinds from `get_engine_kinds`. */

afterEach(cleanup);

const inventory: Inventory = { agents: [], skills: [], tools: [], rules: [], subagents: [], project_scans: [] };
const counts = {
  total: 11,
  byCategory: { skill: { global: 7, project: 0 }, rule: { global: 4, project: 0 }, tool: { global: 0, project: 0 }, subagent: { global: 0, project: 0 } },
} as never;
const ctx: EngineContext = {
  engine_id: "codex",
  engine_key: "codex",
  engine_name: "Codex",
  applies: null,
  switches_by_name: false, can_add_servers: false, can_add_servers_in_project: false,
  items: [],
  on_count: 0,
  off_count: 0,
  measured_on_count: 0,
  on_tokens_measured: 0,
};
const kinds: EngineKinds[] = [
  {
    engine_id: "codex",
    kinds: [
      { category: "skill", label: "Agent Skills", count: 3 },
      { category: "tool", label: null, count: 0 },
      { category: "subagent", label: null, count: 2 },
    ],
    all: 5,
  },
];

function renderPane(over: Partial<Parameters<typeof ProfilePane>[0]> = {}) {
  return render(
    <ProfilePane
      inventory={inventory}
      assetCounts={counts}
      loading={false}
      scannedAt={new Date()}
      onSelectAsset={vi.fn()}
      onLinkAsset={vi.fn()}
      {...over}
    />
  );
}
const tabNames = () => screen.getAllByRole("tab").map((t) => t.textContent);

describe("ProfilePane, tabs by lens", () => {
  it("with no engine picked, hides MCP servers at zero and shows the other kinds that have assets", () => {
    renderPane();
    expect(tabNames()).toEqual(["All11", "Skills7", "Rules4"]);
  });

  it("with an engine picked, shows that engine's kinds, words and figures from the backend", () => {
    renderPane({ engines: [ctx], selectedEngine: "codex", engineContexts: [ctx], engineKinds: kinds });
    expect(tabNames()).toEqual(["All5", "Agent Skills3", "MCP servers0", "Subagents2"]);
  });

  it("with an engine picked and no answer yet, hides nothing it did not hide before", () => {
    renderPane({ engines: [ctx], selectedEngine: "codex", engineContexts: [ctx], engineKinds: null });
    expect(tabNames()).toEqual(["All11", "Skills7", "MCP servers0", "Rules4"]);
  });

  it("with no engine picked, hides kinds the backend reports as null (empty everywhere)", () => {
    const nulls = { total: 7, byCategory: { skill: { global: 7, project: 0 }, rule: null, tool: null, subagent: null } } as never;
    renderPane({ assetCounts: nulls });
    expect(tabNames()).toEqual(["All7", "Skills7"]);
  });

  it("while counts have not arrived, keeps every kind tab", () => {
    renderPane({ assetCounts: null as never, loading: true });
    expect(tabNames().map((n) => n?.replace(/\d+$/, ""))).toEqual(["All", "Skills", "MCP servers", "Rules", "Subagents"]);
  });

  it("keeps a kind the backend reports as null while its tab is the selected one", () => {
    const nulls = { total: 7, byCategory: { skill: { global: 7, project: 0 }, rule: null, tool: null, subagent: null } } as never;
    renderPane({ assetCounts: nulls, selectedCategory: "Rules" });
    expect(tabNames().map((n) => n?.replace(/\d+$/, ""))).toContain("Rules");
  });
});

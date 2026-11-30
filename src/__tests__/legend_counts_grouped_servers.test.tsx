// @vitest-environment happy-dom
/** The overview card said "105 assets" over "107 local only" (frame m30, 2026-12-01). The total is
 *  `count_assets` with the grouping the server list asked for — grouped, a server registered in three
 *  engines is one (`scanner.rs` `count_distinct_tools`) — while the legend's split is one backend
 *  annotation per asset ROW, and a registration is a row. So the legend answered 100 skills + 7
 *  registrations while the total answered 100 + 5 servers. With the list grouped by server the legend
 *  counts a server once, in the state its registrations rank highest (the precedence `classifyAsset` uses:
 *  broken, then drifted, then linked, then local); per registration, every row counts, as the total does.
 *  Skills, rules and subagents are one file, one row, and never move. */
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent, within } from "@testing-library/react";
import ProfilePane from "../components/ProfilePane";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => null) }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn(), openPath: vi.fn(), revealItemInDir: vi.fn() }));

const skill = (name: string) => ({ id: name, name, description: "", version: "1", path: `/u/.claude/skills/${name}`, scope: { Global: { agent: "none" } } });
const reg = (name: string, config: string, agent: string) => ({
  id: `${config}:${name}`, name, command: "node", launch_display: "node x", transport: "stdio",
  config_path: config, scope: { Global: { agent } }, owning_agent: agent, drifted: false,
});
const ann = (asset_path: string, mechanism: string) => ({ asset_path, mechanism, reach: [], beyond: null });

// Two skills, and three servers over five registrations: `shared` is in three configs.
const REGS = [
  reg("shared", "/u/.claude.json", "claude"), reg("shared", "/u/.gemini/settings.json", "gemini"),
  reg("shared", "/u/.codex/config.toml", "codex"), reg("solo", "/u/.claude.json", "claude"),
  reg("github", "/u/.cursor/mcp.json", "cursor"),
];
const inventory: any = { agents: [], rules: [], subagents: [], project_scans: [], skills: [skill("a"), skill("b")], tools: REGS };
const annotations = (sharedMechanisms: string[]): any => [
  ann("/u/.claude/skills/a", "none"), ann("/u/.claude/skills/b", "none"),
  ...REGS.map((r, i) => ann(r.id, i < 3 ? sharedMechanisms[i] : "none")),
];

const base: any = {
  inventory, loading: false, scannedAt: new Date(), onSelectAsset: vi.fn(), onLinkAsset: vi.fn(),
  assetCounts: { total: 5, byCategory: { skill: { total: 2, global: 2, project: 0 }, tool: { total: 3, global: 3, project: 0 } }, engines: {} },
  mcpServers: [], serverSort: "name", engineContexts: [], engines: [], selectedEngine: null,
  onSelectEngine: vi.fn(), onRescan: vi.fn(),
};
const legend = (props: any) => {
  const cap = document.createElement("div");
  document.body.appendChild(cap);
  render(<ProfilePane {...base} {...props} overviewSlots={{ cap, inspector: null }} />);
  fireEvent.click(screen.getByLabelText("Show overview ⌘E"));
  const card = screen.getByRole("dialog", { name: "Overview" });
  return within(card).getAllByRole("button").map((b) => b.textContent).filter((t) => /linked|drifted|broken|local|total/i.test(t ?? "")).join("|");
};
afterEach(cleanup);

describe("the legend over servers registered in several engines", () => {
  it("grouped by server: a server counts once, so the legend adds up to the grouped total (2 skills + 3 servers)", () => {
    expect(legend({ annotations: annotations(["none", "none", "none"]), serverGrouping: "server" }))
      .toBe("0 linked|0 drifted|0 broken|5 local only");
  });

  it("grouped by server: the server takes the state its registrations rank highest", () => {
    expect(legend({ annotations: annotations(["none", "drift", "symlink"]), serverGrouping: "server" }))
      .toBe("0 linked|1 drifted|0 broken|4 local only");
    cleanup();
    expect(legend({ annotations: annotations(["symlink", "none", "broken"]), serverGrouping: "server" }))
      .toBe("0 linked|0 drifted|1 broken|4 local only");
    cleanup();
    expect(legend({ annotations: annotations(["symlink", "none", "none"]), serverGrouping: "server" }))
      .toBe("1 linked|0 drifted|0 broken|4 local only");
  });

  it("per registration: every registration counts, as the per-registration total does (2 skills + 5)", () => {
    expect(legend({ annotations: annotations(["none", "none", "none"]), serverGrouping: "registration" }))
      .toBe("0 linked|0 drifted|0 broken|7 local only");
  });

  it("never touches the other kinds: grouping changes the tool rows and nothing else", () => {
    const plain = (grouping: string) => legend({ annotations: annotations(["none", "none", "none"]), serverGrouping: grouping, selectedCategory: "Skills" });
    expect(plain("server")).toBe("0 linked|0 drifted|0 broken|2 local only");
    cleanup();
    expect(plain("registration")).toBe("0 linked|0 drifted|0 broken|2 local only");
  });
});

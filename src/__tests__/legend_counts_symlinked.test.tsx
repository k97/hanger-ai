// @vitest-environment happy-dom
/** The legend counts are the backend's annotations, nothing else. A row reached through a symlink
 *  has two spellings (raw path, stored key); the join between them must never add a second
 *  annotation, or the legend counts it twice. */
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent, within } from "@testing-library/react";
import ProfilePane from "../components/ProfilePane";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => null) }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn(), openPath: vi.fn(), revealItemInDir: vi.fn() }));

const skill = (name: string, path: string) => ({ id: name, name, description: "", version: "1", path, scope: { Global: { agent: "none" } } });
const inventory: any = {
  agents: [], rules: [], subagents: [], tools: [], project_scans: [],
  skills: [skill("a", "/u/.claude/skills/a"), skill("b", "/u/.claude/skills/b")],
};
const ann = (asset_path: string, mechanism: string) => ({ asset_path, mechanism, reach: [], beyond: null });
// a is reached through a symlink: its stored key is not its path. The backend emits one annotation each.
const annotations: any = [ann("/u/store/skills/a", "symlink"), ann("/u/.claude/skills/b", "none")];
const rowKeys = { "/u/.claude/skills/a": "/u/store/skills/a", "/u/.claude/skills/b": "/u/.claude/skills/b" };

const base: any = {
  inventory, annotations, loading: false, scannedAt: new Date(), onSelectAsset: vi.fn(), onLinkAsset: vi.fn(),
  assetCounts: { total: 2, byCategory: { skill: { total: 2, global: 2, project: 0 } }, engines: {} },
  mcpServers: [], serverGrouping: "server", serverSort: "name", engineContexts: [], engines: [], selectedEngine: null,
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

describe("the legend over a symlink-reached row", () => {
  it.each([[null], ["Skills"]])("counts each asset once, in every view (category %s)", (selectedCategory) => {
    expect(legend({ selectedCategory, rowKeys })).toBe("1 linked|0 drifted|0 broken|1 local only");
  });
});

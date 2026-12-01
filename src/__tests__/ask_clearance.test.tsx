// @vitest-environment happy-dom
/**
 * The floating Ask bar takes no layout space, so every scrolling pane under it ends with the same clearance
 * (`--ask-clearance`, via `ASK_CLEARANCE_CLASS`) and its last row can scroll above the idle pill. happy-dom lays nothing
 * out: this is a class contract (the class is on each scroller's content end, the variable is declared and clears the
 * bar's resting extent), not evidence that a row clears the pill. That is for a screenshot of the running app.
 */
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, cleanup } from "@testing-library/react";
import { readFileSync } from "node:fs";
import ProfilePane from "../components/ProfilePane";
import RepoPane from "../components/RepoPane";
import NeedsReviewPane from "../components/NeedsReviewPane";
import RecentChangesSheet from "../components/RecentChanges";
import PluginsSheet from "../components/PluginsPane";
import PresetsSheet from "../components/ProfileControl";
import LinkMapPane from "../components/LinkMapPane";
import { deriveReviewIssues } from "../utils/reviewIssues";
import { ASK_CLEARANCE_CLASS, ASK_CLEARANCE_REM } from "../utils/askClearance";
import type { Inventory } from "../App";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => undefined) }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openPath: vi.fn(), revealItemInDir: vi.fn() }));

afterEach(cleanup);

const ROOT = "/home/user/project";
const skill = (scope: object) => ({ id: "s1", name: "xlsx", description: "Spreadsheets", version: "1", path: `${ROOT}/.claude/skills/xlsx`, scope });
const globalInv = { agents: [], skills: [skill({ Global: { agent: "claude-code" } })], tools: [], rules: [], subagents: [], project_scans: [] } as unknown as Inventory;
const repoInv = { agents: [], skills: [skill({ Project: { agent: "Claude Code", root: ROOT } })], tools: [], rules: [], subagents: [], project_scans: [] } as unknown as Inventory;
const one = { total: 1, byCategory: { skill: { total: 1, global: 1, project: 0 } } } as never;

const has = (el: Element | null | undefined) => {
  expect(el, "scroll container").toBeTruthy();
  expect(el!.className).toContain(ASK_CLEARANCE_CLASS);
};

describe("the Ask bar's clearance", () => {
  it("is one variable, declared, and larger than the bar's resting extent", () => {
    expect(ASK_CLEARANCE_CLASS).toBe("pb-[var(--ask-clearance)]");
    const css = readFileSync("src/styles/index.css", "utf8");
    const rem = Number(/--ask-clearance:\s*([\d.]+)rem;/.exec(css)?.[1]);
    const bar = readFileSync("src/components/AskBarView.tsx", "utf8");
    // The idle pill: `bottom-10` off the column's foot, `min-h-11` tall, plus its 1px border either side.
    expect(bar).toContain("absolute inset-x-0 bottom-10 z-20");
    expect(bar).toContain("flex min-h-11 items-center");
    expect(rem).toBeGreaterThan(2.5 + 2.75 + 0.125);
    // The link map's fit inset reads the same extent in TS; the two must not drift.
    expect(ASK_CLEARANCE_REM).toBe(rem);
  });

  it("Global's list", () => {
    render(<ProfilePane inventory={globalInv} annotations={[]} assetCounts={one} loading={false} scannedAt={new Date()} onSelectAsset={vi.fn()} onLinkAsset={vi.fn()} />);
    has(screen.getByTestId("list-lane").parentElement);
  });

  it("a repository's list", () => {
    render(<RepoPane repoPath={ROOT} inventory={repoInv} assetCounts={one} loading={false} scannedAt={new Date()} onRefresh={vi.fn()} onSelectAsset={vi.fn()} onLinkFromProfile={vi.fn()} />);
    has(screen.getByTestId("list-lane").parentElement);
  });

  it("Needs review's list", () => {
    const inv = { ...repoInv, skills: [{ ...skill({ Project: { agent: "claude", root: ROOT } }), link_state: "drifted", source_path: "/home/me/.agents/skills/xlsx" }] } as unknown as Inventory;
    const { issues, counts } = deriveReviewIssues(inv);
    render(<NeedsReviewPane issues={issues} counts={counts} kind={null} place={null} selectedId={null} onSelectKind={vi.fn()} onSelectPlace={vi.fn()} onSelectIssue={vi.fn()} />);
    has(screen.getByTestId("review-header-row").parentElement);
  });

  it("Recent changes", () => {
    const { container } = render(<RecentChangesSheet />);
    has(container.firstElementChild);
  });

  it("Plugins", () => {
    const { container } = render(<PluginsSheet onChanged={vi.fn()} onNotice={() => {}} otherNotice={false} />);
    has(container.firstElementChild);
  });

  it("Presets", () => {
    const { container } = render(<PresetsSheet focusSave={false} onLoad={vi.fn()} />);
    has(container.firstElementChild);
  });

  it("the Link map takes no clearance: its canvas runs under the bar", () => {
    const graph = { nodes: [], edges: [], warnings: [], empty_state: null } as never;
    const { container } = render(<LinkMapPane graph={graph} loading={false} showProjects={false} onToggleProjects={vi.fn()} noticesSeen="" onNoticesSeen={vi.fn()} onOpenProject={vi.fn()} onShowEngineAssets={vi.fn()} onReview={vi.fn()} />);
    // A canvas has no last row to scroll clear, so the bar floats over it (2026-12-01).
    expect(screen.queryByTestId("map-legend")).toBeTruthy();
    expect(container.innerHTML).not.toContain(ASK_CLEARANCE_CLASS);
  });
});

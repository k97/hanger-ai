/**
 * Sample data for the Design system page — and only for it.
 *
 * Nothing here is read from the machine. Every figure is a literal chosen to
 * make a component show its shape (a mixed strip, a full reach row, a broken
 * glyph), and the page marks each rendering "sample" so a 142 on that screen
 * is never mistaken for the store. Do not import from anywhere else.
 */
import type { AssetItem } from "../utils/listRowCopy";
import type { AssetUsage, RepoUsage, UsageProgress } from "../types/usage";
import type { EngineReachInfo, TileSwitch } from "../components/EngineReachTiles";
import type { StateCounts } from "../utils/linkStateCounts";
import type { ScanStatus } from "../hooks/useScanStatus";
import type { AssetFindings, ReviewIssue } from "../utils/reviewIssues";
import { originRow, type OriginRowView } from "../utils/assetProvenance";
import type { UnderlineTab } from "../components/UnderlineTabs";
import type { AgentSetup, Answer, Outcome, ThreadSummary } from "../types/agent";
import type { ModelLists } from "../components/ModelPicker";
import type { RunState, Turn } from "../hooks/useAgentRun";
import { askAllSuggestions, askSuggestions, type AskContext } from "../utils/askSuggestions";
import type { SearchHit } from "../components/SearchPalette";
import type { KeptSkill, KeptSkills } from "../types/skillSwitch";
import type { GhSkill } from "../types/vendorCli";
import type { SkillSourceRow } from "../types/skillSources";
import type { Plugins } from "../types/plugins";
import type { DetectedEditor } from "../components/EditorPicker";
import type { SwitchNoticeState } from "../hooks/useMcpSwitch";
import type { InstallFile, InstallFileText, PendingProposals, Preview } from "../types/mcpProposals";
import type { AllEnginesState } from "../utils/switchTargets";
import type { AiKeysApi } from "../utils/aiKeysClient";
import {
  engineBandFigures,
  failureLine,
  MEASURE_ALL_CAPTION,
  NO_TOKEN_FIGURE,
  switchedLine,
} from "../utils/switchCopy";
import type { EngineContext, EngineListEntry, ItemState, ReadOnlyReason } from "../types/engineContext";
import type { EngineCountRow, EngineStripFigures } from "../components/OverviewCard";
import { TAB_LABELS } from "../components/CategoryFilterCards";
import type { NotLoadedRow } from "../components/NotLoadedGroup";
import { missTitle } from "../components/ReachCard";
import type { RecentChanges } from "../types/recentChanges";
import type { ProfilePlan, ProfileSummary } from "../types/profiles";

/** The TOC's layers, in reading order (Karthik's ruling, 2026-08-28, after
 *  the atomic-design read). Material's three words: Foundations are the
 *  tokens the theme returns; Styles are the first things you can see —
 *  fonts and marks; Components are what is built from them. */
export const DESIGN_GROUPS = ["Foundations", "Styles", "Components"] as const;

export type DesignGroup = (typeof DESIGN_GROUPS)[number];

/** The page's sections, in reading order, each under its group. The sidebar
 *  lists these by group; the pane anchors each under `ds-<id>`. The last
 *  section is "Composites" rather than "Components" so the group does not
 *  name one of its own members. */
export const DESIGN_SECTIONS = [
  { id: "colour", label: "Colour", group: "Foundations" },
  { id: "geometry", label: "Geometry", group: "Foundations" },
  { id: "motion", label: "Motion", group: "Foundations" },
  { id: "type", label: "Typography", group: "Styles" },
  { id: "iconography", label: "Iconography", group: "Styles" },
  { id: "controls", label: "Controls", group: "Components" },
  { id: "components", label: "Composites", group: "Components" },
] as const satisfies readonly { id: string; label: string; group: DesignGroup }[];

export type DesignSectionId = (typeof DESIGN_SECTIONS)[number]["id"];

export const SAMPLE_COUNTS: StateCounts = {
  linked: 105,
  drifted: 6,
  broken: 2,
  local: 29,
  total: 142,
};

export const SAMPLE_REVIEW = { broken: 2, drifted: 6, duplicate: 11, parse: 3 };

/** Engine keys the brand sprite knows; the tiles pick their marks by key. */
export const SAMPLE_REACH: EngineReachInfo[] = [
  { engine_id: 1, engine_key: "claude", engine_name: "Claude Code", reached: true, via_root: "~/.claude/skills", via_store: "~/.agents/skills" },
  { engine_id: 2, engine_key: "codex", engine_name: "Codex", reached: true, via_root: "~/.codex/skills", via_store: "~/.agents/skills" },
  { engine_id: 3, engine_key: "gemini", engine_name: "Gemini CLI", reached: false, reason: "root_not_linked" },
  { engine_id: 4, engine_key: "claude_desktop", engine_name: "Claude Desktop", reached: false, reason: "format" },
  { engine_id: 5, engine_key: "vscode", engine_name: "VS Code", reached: false, reason: "root_not_linked" },
];

/** Codex's switch for one server, for the Reach tiles' switch-mode
 *  specimen: the three looks Q3 of
 *  docs/plans/2026-11-25-decisions-round-2.md asks to tell apart — off, another
 *  engine while one is picked, read-only. Codex is SAMPLE_REACH's second
 *  engine, so `leadEngine` "claude" leaves its tile the dimmed one. */
export function sampleTileSwitch(state: ItemState, readOnly: ReadOnlyReason | null = null) {
  const t: TileSwitch = {
    engineName: "Codex",
    serverName: "chrome-devtools",
    file: "~/.codex/config.toml",
    state,
    readOnly,
    busy: false,
    onToggle: () => {},
  };
  return (r: EngineReachInfo): TileSwitch | null => (r.engine_key === "codex" ? t : null);
}

export const SAMPLE_ASSET: AssetItem = {
  id: "sample-1",
  name: "writing-great-skills",
  category: "Skills",
  path: "/sample/skills/writing-great-skills/SKILL.md",
  engine: "claude",
  version: "1.2.0",
  isSymlink: true,
  linkState: "linked",
};

export const SAMPLE_ASSET_DRIFTED: AssetItem = {
  id: "sample-2",
  name: "security-reviewer",
  category: "Subagents",
  path: "/sample/agents/security-reviewer.md",
  engine: "codex",
  drifted: true,
  linkState: "drifted",
};

export const SAMPLE_ASSET_BROKEN: AssetItem = {
  id: "sample-3",
  name: "AGENTS.md",
  category: "Rules",
  path: "/sample/AGENTS.md",
  engine: "gemini",
  parseStatus: "failed",
  parseError: "front matter invalid",
};

export const SAMPLE_SCAN_STATUS: ScanStatus = {
  phase: "scanning",
  activeRootLabel: "metrics-board",
  queued: 2,
};

/** A first read of the session files under way, as the foot line and a Usage section hear it. */
export const SAMPLE_USAGE_PROGRESS: UsageProgress = { first_read_done: false, percent: 38 };

/** Category chip counts — a mixed set so the empty-chip rule (zero hides) shows. */
export const SAMPLE_CATEGORY_COUNTS = {
  allCount: 142,
  skillsCount: 105,
  toolsCount: 23,
  rulesCount: 2,
  subagentsCount: 12,
};

/** One finding against the sample skill, so the inspector cap's chip reads
 *  `1 flagged`. Shaped the way `deriveReviewIssues` builds a fault issue. */
export const SAMPLE_REVIEW_ISSUE: ReviewIssue = {
  id: "Skills:drifted:/sample/skills/writing-great-skills/SKILL.md",
  name: "writing-great-skills",
  category: "Skills",
  kind: "drifted",
  problem: "Copy diverged",
  path: "/sample/skills/writing-great-skills/SKILL.md",
  sourcePath: "/sample/store/skills/writing-great-skills/SKILL.md",
  whereLabel: "Global",
  whereKeys: ["global"],
  crossRepo: false,
};

export const SAMPLE_FINDINGS: AssetFindings = {
  issues: [SAMPLE_REVIEW_ISSUE],
  count: 1,
  severity: "warning",
};

/** Two lines for the standalone chip, so its popover draws a divider. */
export const SAMPLE_FINDING_LINES = ["Copy diverged", "3 copies, no shared source"];

/** Matches `KNOWN_EDITORS` (`src-tauri/src/editors.rs`) in name and bundle
 *  id shape, but is not read from it — a fixture, not a mirror. */
export const SAMPLE_EDITORS: DetectedEditor[] = [
  { name: "Visual Studio Code", bundleId: "com.microsoft.VSCode", path: "/Applications/Visual Studio Code.app" },
  { name: "Cursor", bundleId: "com.todesktop.230313mzl4w4u92", path: "/Applications/Cursor.app" },
  { name: "Zed", bundleId: "dev.zed.Zed", path: "/Applications/Zed.app" },
];

/** The Tabs specimen's three tabs (ui/tabs.tsx). */
export const SAMPLE_SEGMENTS: Array<{ id: string; label: string; count: number }> = [
  { id: "all", label: "All", count: 142 },
  { id: "skills", label: "Skills", count: 105 },
  { id: "tools", label: "MCP servers", count: 23 },
];

export const SAMPLE_TABS: UnderlineTab[] = [
  { id: "document", label: "Document" },
  { id: "tools", label: "Tools", count: 7 },
  { id: "registrations", label: "Registrations" },
];

/** Built by the producer, not typed by hand, so the ruled tooltip strings
 *  live in one place. A sample host, so the link never opens anything real. */
export const SAMPLE_ORIGIN: OriginRowView = originRow(
  { kind: "checked_out", label: "example.com/sample-skills", url: "https://example.com/sample-skills" },
  false,
)!;

export const SAMPLE_ORIGIN_BLOCKED: OriginRowView = originRow(null, true)!;

/** Sample engines, in `get_engine_contexts`' order. */
export const SAMPLE_ENGINES: EngineListEntry[] = [
  { engine_id: "claude-code", engine_name: "Claude Code" },
  { engine_id: "codex", engine_name: "Codex" },
  { engine_id: "gemini", engine_name: "Gemini CLI" },
  { engine_id: "claude-desktop", engine_name: "Claude Desktop" },
];

const SAMPLE_LINE = { counts_kind: true, since_ms: null, nothing_held: false, unread: false };

/** The Usage section's replies: a skill with calls and an uncounted loader, one with none, a server's, and counting
 *  off. The figures are the backend's to give; these are literals. */
export const SAMPLE_USAGE: { noun: "skill" | "server"; usage: AssetUsage; progress?: UsageProgress }[] = [
  {
    noun: "skill",
    usage: {
      state: "counted",
      since_ms: Date.now() - 30 * 86_400_000,
      calls: { total: 42, by_model: 30, typed: 12, sessions: 17, tools_called: null, tool_count: null, last: { ts_ms: Date.now(), repo: "sample-repo" } },
      engines: [
        { ...SAMPLE_LINE, engine_key: "claude_code", name: "Claude Code", calls: 42 },
        { ...SAMPLE_LINE, engine_key: "gemini", name: "Gemini CLI", calls: null, counts_kind: false },
      ],
      preloaded: false,
    },
    progress: { first_read_done: true, percent: 60 },
  },
  {
    noun: "skill",
    usage: {
      state: "counted",
      since_ms: Date.now() - 30 * 86_400_000,
      calls: { total: 0, by_model: 0, typed: 0, sessions: 0, tools_called: null, tool_count: null, last: null },
      engines: [
        { ...SAMPLE_LINE, engine_key: "claude_code", name: "Claude Code", calls: 0 },
        { ...SAMPLE_LINE, engine_key: "gemini", name: "Gemini CLI", calls: null, counts_kind: false },
      ],
      preloaded: true,
    },
  },
  {
    noun: "server",
    usage: {
      state: "counted",
      since_ms: Date.now() - 30 * 86_400_000,
      calls: { total: 112, by_model: 112, typed: 0, sessions: 9, tools_called: 6, tool_count: 18, last: { ts_ms: Date.now() - 86_400_000, repo: null } },
      engines: [
        { ...SAMPLE_LINE, engine_key: "claude_code", name: "Claude Code", calls: 104, since_ms: Date.now() - 5 * 86_400_000 },
        { ...SAMPLE_LINE, engine_key: "codex", name: "Codex", calls: 8, unread: true },
      ],
      preloaded: false,
    },
  },
  { noun: "skill", usage: { state: "off" } },
  { noun: "skill", usage: { state: "not_read_yet" }, progress: SAMPLE_USAGE_PROGRESS },
];

/** One engine's context, part-way measured: six servers on, five of them
 *  measured, one off. The figures are the backend's to give; these are
 *  literals for the strip's engine mode. */
const SAMPLE_ENGINE_CONTEXT: EngineContext = {
  engine_id: "claude-code",
  engine_key: "claude_code",
  engine_name: "Claude Code",
  applies: null,
  switches_by_name: false, can_add_servers: false, can_add_servers_in_project: false,
  items: [],
  on_count: 6,
  off_count: 1,
  measured_on_count: 5,
  on_tokens_measured: 12400,
};

/** The overview card's engines, unsorted as `get_engine_contexts` sends
 *  them: the card ranks. Claude Code is the strip's sample context above;
 *  Claude.ai has servers on and none measured, so it reads "Not measured"
 *  and ranks last with a bare track. */
export const SAMPLE_OVERVIEW_ENGINES: EngineContext[] = [
  { ...SAMPLE_ENGINE_CONTEXT, engine_id: "claude-ai", engine_key: "claude_ai", engine_name: "Claude.ai", on_count: 3, off_count: 0, measured_on_count: 0, on_tokens_measured: 0 },
  { ...SAMPLE_ENGINE_CONTEXT, engine_id: "codex", engine_key: "codex", engine_name: "Codex", on_count: 9, off_count: 0, measured_on_count: 9, on_tokens_measured: 9951 },
  SAMPLE_ENGINE_CONTEXT,
  { ...SAMPLE_ENGINE_CONTEXT, engine_id: "gemini", engine_key: "gemini", engine_name: "Gemini CLI", on_count: 4, off_count: 0, measured_on_count: 4, on_tokens_measured: 7310 },
];

/** The overview card's engine section for that context, built as
 *  ProfilePane builds it: the MCP segment through `switchCopy`, the other
 *  kinds "No token figure" (Phase 1). */
const SAMPLE_MCP_SEGMENT = engineBandFigures(SAMPLE_ENGINE_CONTEXT);
/** A repository card's "By engine" rows: counts the backend would own. */
export const SAMPLE_REPO_ENGINE_COUNTS: EngineCountRow[] = [
  { key: "claude_code", engineKey: "claude_code", engineName: "Claude Code", value: 96 },
  { key: "codex", engineKey: "codex", engineName: "Codex", value: 1 },
];

/** A repository card's "Its assets, called here" (`get_repo_usage`): a figure, one call, no calls, a later engine and
 *  an engine Hanger does not count. */
export const SAMPLE_REPO_CALLED_HERE: RepoUsage = {
  since_ms: Date.UTC(2026, 10, 4),
  later: [{ name: "Codex", since_ms: Date.UTC(2026, 10, 20) }],
  nothing_held: [],
  unread: [],
  rows: [
    { name: "changelog-formatter", calls: 31 },
    { name: "migration-notes", calls: 1 },
    { name: "pr-checklist", calls: 0 },
  ],
  also: { engines: ["Gemini CLI"], names: ["migration-notes"] },
  nested: false,
};

export const SAMPLE_ENGINE_STRIP: EngineStripFigures = {
  segments: [
    {
      key: "Tools",
      label: TAB_LABELS.Tools,
      value: SAMPLE_MCP_SEGMENT.value ?? SAMPLE_MCP_SEGMENT.word,
      measured: SAMPLE_MCP_SEGMENT.value !== null,
      caption: SAMPLE_MCP_SEGMENT.secondary,
      pressed: false,
      onSelect: () => {},
    },
    ...(["Skills", "Rules", "Subagents"] as const).map((kind) => ({
      key: kind,
      label: TAB_LABELS[kind],
      value: NO_TOKEN_FIGURE,
      measured: false,
      pressed: false,
      onSelect: () => {},
    })),
  ],
  measuring: false,
  onMeasure: () => {},
  measureCaption: MEASURE_ALL_CAPTION,
};

/** "Not loaded by Codex": a skill whose root is not linked, an MCP server
 *  in another engine's format. The reasons are ReachCard's (`missTitle`),
 *  from the sample reach's own misses. */
export const SAMPLE_NOT_LOADED: NotLoadedRow[] = [
  { key: "Skills:sample-1", kind: "skill", name: "writing-great-skills", reason: missTitle(SAMPLE_REACH[2]), selected: false, onOpen: () => {} },
  { key: "Tools:sample-2", kind: "server", name: "chrome-devtools", chip: "stdio", reason: missTitle(SAMPLE_REACH[3]), selected: false, onOpen: () => {} },
];

/** The two notices `useMcpSwitch` sets: a switch with its receipt, and a
 *  failure. Lines built by `switchCopy`, as the hook builds them. A done
 *  notice without Undo is left out: the hook sets none (a switch that
 *  changed nothing sets no notice). */
const SAMPLE_SWITCH_NAMES = { engine: "Codex", server: "chrome-devtools", file: "~/.codex/config.toml" };
export const SAMPLE_SWITCH_NOTICES: SwitchNoticeState[] = [
  {
    kind: "done",
    line: switchedLine("off", SAMPLE_SWITCH_NAMES),
    receiptEngineId: "codex",
    receiptId: "file:00000000-0000-4000-8000-000000000001",
    undoable: true,
    pending: false,
  },
  { kind: "failed", line: failureLine("changed_since_read", SAMPLE_SWITCH_NAMES) },
];

/** Waiting proposals as `list_mcp_proposals` sends them: a server's changed
 *  lines, a command, a skill's move, and one Hanger can't make now. */
const SAMPLE_PROPOSAL_BASE = {
  at_ms: 1795566217263,
  expires_at_ms: 1795566817263,
  asked_by: "Claude Code",
  undo: false,
} as const;
export const SAMPLE_PROPOSALS: Preview[] = [
  {
    ...SAMPLE_PROPOSAL_BASE,
    id: "00000000-0000-4000-8000-000000000001",
    name: "chrome-devtools",
    to: "off",
    target: { kind: "server", engine_id: "codex", engine_name: "Codex", config_path: "~/.codex/config.toml" },
    change: { type: "lines", lines: ["+ enabled = false"] },
  },
  {
    ...SAMPLE_PROPOSAL_BASE,
    id: "00000000-0000-4000-8000-000000000002",
    name: "context7",
    to: "off",
    target: { kind: "server", engine_id: "claude-code", engine_name: "Claude Code", config_path: "~/.claude.json" },
    change: { type: "command", argv: ["claude", "mcp", "remove", "context7", "-s", "user"] },
  },
  {
    ...SAMPLE_PROPOSAL_BASE,
    id: "00000000-0000-4000-8000-000000000003",
    asked_by: "Hanger's Agent",
    name: "figma",
    to: "off",
    target: { kind: "skill" },
    change: { type: "move_skill" },
  },
  {
    ...SAMPLE_PROPOSAL_BASE,
    id: "00000000-0000-4000-8000-000000000004",
    undo: true,
    name: "cua",
    to: "on",
    target: { kind: "server", engine_id: "codex", engine_name: "Codex", config_path: "~/.codex/config.toml" },
    change: { type: "unavailable", code: "not_undoable" },
  },
];
/** One install waiting, as `list_mcp_proposals` sends it: a skill with a script and a binary, a preset-key flag and a long
 *  file. Not in `SAMPLE_PROPOSALS`, which the pill and the band's other specimens count. Every figure is a literal. */
const SAMPLE_INSTALL_FILES: InstallFile[] = [
  { path: "SKILL.md", size: 1840, executable: false, kind: "text", runs_code: false },
  { path: "reference/forms.md", size: 6200, executable: false, kind: "text", runs_code: false },
  { path: "scripts/fill_form.py", size: 3400, executable: true, kind: "script", runs_code: true },
  { path: "assets/form-template.png", size: 48210, executable: false, kind: "binary", runs_code: false },
];
export const SAMPLE_INSTALL_PROPOSAL: Preview = {
  ...SAMPLE_PROPOSAL_BASE,
  id: "00000000-0000-4000-8000-0000000000a1",
  asked_by: "Hanger's Agent",
  name: "pdf-forms",
  to: null,
  target: { kind: "skill_install", name: "pdf-forms", repo: "sample-org/agent-skills", commit_short: "c6c7ee0fccac", engines: ["Codex", "Cursor", "Gemini CLI"] },
  change: {
    type: "install_skill",
    files: SAMPLE_INSTALL_FILES,
    file_count: 4,
    total_bytes: 59650,
    runs_code_count: 1,
    binary_count: 1,
    flags: [{ type: "preset_keys", keys: ["github-repo"] }],
    query: "pdf forms",
  },
};
const SAMPLE_INSTALL_TEXT: Record<string, InstallFileText> = {
  "SKILL.md": { lines: ["---", "name: pdf-forms", "description: Fill in PDF forms.", "---", "", "# PDF forms", "Run scripts/fill_form.py with the form's path."], shown_lines: 7, total_lines: 7, truncated: false },
  "reference/forms.md": { lines: ["# Field names", "Each field is named in the form's own text."], shown_lines: 200, total_lines: 340, truncated: true },
  "scripts/fill_form.py": { lines: ["#!/usr/bin/env python3", "import sys", "print(sys.argv[1])"], shown_lines: 3, total_lines: 3, truncated: false },
};
/** The same skill as a person-filed Update: each file marked against the install record, one the new folder no longer has, and the
 *  warning for a folder the person changed. Every mark is a literal; nothing is read. */
export const SAMPLE_UPDATE_PROPOSAL: Preview = {
  ...SAMPLE_INSTALL_PROPOSAL,
  id: "00000000-0000-4000-8000-0000000000a2",
  asked_by: "You",
  change: {
    type: "install_skill",
    files: SAMPLE_INSTALL_FILES,
    file_count: 4,
    total_bytes: 59650,
    runs_code_count: 1,
    binary_count: 1,
    flags: [
      {
        type: "update",
        local_changes: true,
        changes: [
          { path: "SKILL.md", status: "changed" },
          { path: "reference/forms.md", status: "unchanged" },
          { path: "scripts/fill_form.py", status: "changed" },
          { path: "assets/form-template.png", status: "new" },
          { path: "reference/old-fields.md", status: "removed" },
        ],
      },
    ],
    query: "pdf forms",
  },
};
/** A skill Hanger installed, for the HangerSkillUpdate specimen: a plain sample, the backend is never called from the page. */
export const SAMPLE_HANGER_SOURCE: SkillSourceRow = {
  name: "pdf-forms",
  repo: "sample-org/agent-skills",
  commit: "c6c7ee0fccacd621aa968a4aa2a486caafe6e794",
  changed_locally: false,
  path: "/sample/.agents/skills/pdf-forms",
};
/** `read_install_file`'s stand-in on the Design system page: the sample text above, and nothing is read. */
export const sampleReadInstallFile = async (_id: string, path: string): Promise<InstallFileText> => {
  const found = SAMPLE_INSTALL_TEXT[path];
  if (!found) throw "not_found";
  return found;
};

/** The pill with one waiting, and with the backend's count of several. */
export const SAMPLE_PENDING: PendingProposals[] = [
  { proposals: SAMPLE_PROPOSALS.slice(0, 1), count: 1 },
  { proposals: SAMPLE_PROPOSALS, count: 4 },
];

/** The inspector header's switch for every engine, once per state, each on
 *  its own sample server. */
export const SAMPLE_ALL_ENGINES_HEADERS: { server: string; transport: string; state: AllEnginesState }[] = [
  { server: "chrome-devtools", transport: "stdio", state: "on" },
  { server: "cua", transport: "stdio", state: "some" },
  { server: "context7", transport: "mcp.context7.com", state: "off" },
];

/** A store skill's inspector header switch (`HeaderSwitch`), On, Off and
 *  pending, each on its own sample skill: names no store holds, so no
 *  specimen shares a name with a real skill's switch. */
export const SAMPLE_SKILL_HEADERS: { skill: string; on: boolean; pending: boolean }[] = [
  { skill: "sample-skill-on", on: true, pending: false },
  { skill: "sample-skill-off", on: false, pending: false },
  { skill: "sample-skill-busy", on: true, pending: true },
];

/** The Skills "Switched off" group: two kept sample skills, the second the
 *  one the inspector shows. `count` is the reply's, as the backend counts. */
const SAMPLE_KEPT_AT = Date.now() - 4 * 60_000 - 5_000;
export const SAMPLE_KEPT_SKILLS: KeptSkills = {
  skills: [
    { key: "kept-skill:sample-1", name: "sample-kept-skill", at_ms: SAMPLE_KEPT_AT, links_count: 2, interrupted: false, back_in_store: false },
    { key: "kept-skill:sample-2", name: "sample-kept-other", at_ms: SAMPLE_KEPT_AT, links_count: 0, interrupted: false, back_in_store: false },
  ],
  count: 2,
};
export const SAMPLE_KEPT_SKILLS_SELECTED = "kept-skill:sample-2";

/** A kept skill's panel, plain and with both of its warnings: a skill of its
 *  name back in the store, and a switch-off that did not finish. */
export const SAMPLE_KEPT_SKILL_DETAILS: KeptSkill[] = [
  { key: "kept-skill:sample-3", name: "sample-panel-skill", at_ms: SAMPLE_KEPT_AT, links_count: 1, interrupted: false, back_in_store: false },
  { key: "kept-skill:sample-4", name: "sample-panel-warned", at_ms: SAMPLE_KEPT_AT, links_count: 1, interrupted: true, back_in_store: true },
];

// The backend's match markers (private-use U+E000/U+E001), written as escapes
// rather than the literal characters so they read here as what they are.
const MARK_OPEN = "\uE000";
const MARK_CLOSE = "\uE001";

/** One hit per kind, in the backend's rank order (most negative first) —
 *  the panel never re-sorts or re-groups them. Places mix "global" and a
 *  repo root, the way a real answer set would. */
export const SAMPLE_SEARCH_HITS: SearchHit[] = [
  {
    kind: "server",
    id: "/Users/sam/.claude.json:chrome-devtools",
    path: "/Users/sam/.claude.json",
    name: "chrome-devtools",
    server: null,
    place: "/Users/sam/Work/storefront",
    snippet: `Drives a real Chrome for ${MARK_OPEN}screenshots${MARK_CLOSE} and traces.`,
    rank: -5,
  },
  {
    kind: "mcp_tool",
    id: "/Users/sam/.claude.json:chrome-devtools:take_screenshot",
    path: "/Users/sam/.claude.json",
    name: "take_screenshot",
    server: "chrome-devtools",
    place: "/Users/sam/Work/storefront",
    snippet: `Captures a ${MARK_OPEN}screenshot${MARK_CLOSE} of the current page or one element.`,
    rank: -4,
  },
  {
    kind: "skill",
    id: "/Users/sam/.claude/skills/release-notes/SKILL.md",
    path: "/Users/sam/.claude/skills/release-notes/SKILL.md",
    name: "release-notes",
    server: null,
    place: "global",
    snippet: `Pair each entry with a ${MARK_OPEN}screenshot${MARK_CLOSE} of the change.`,
    rank: -3,
  },
  {
    kind: "rule",
    id: "/Users/sam/Work/storefront/CLAUDE.md",
    path: "/Users/sam/Work/storefront/CLAUDE.md",
    name: "CLAUDE.md",
    server: null,
    place: "/Users/sam/Work/storefront",
    snippet: `UI changes ship with a ${MARK_OPEN}screenshot${MARK_CLOSE} from a running build.`,
    rank: -2,
  },
  {
    kind: "subagent",
    id: "/Users/sam/.claude/agents/e2e-runner.md",
    path: "/Users/sam/.claude/agents/e2e-runner.md",
    name: "e2e-runner",
    server: null,
    place: "global",
    snippet: `Runs the suite headless and attaches a ${MARK_OPEN}screenshot${MARK_CLOSE} on failure.`,
    rank: -1,
  },
];

/** Recent changes, one row per shape `recent::list` sends: a file write that
 *  can be restored, a key write under a project (never restorable), a kept
 *  server, a kept skill, a row that can't be undone, a restore and a vendor
 *  CLI write (Claude MCP receipts have no Undo until P3). Sample servers and
 *  paths; the count is a literal, as the backend's would be. */
const SAMPLE_RECENT_AT = Date.now();
export const SAMPLE_RECENT_CHANGES: RecentChanges = {
  changes: [
    { id: "file:sample-1", source: "key", at_ms: SAMPLE_RECENT_AT - 20_000, engine_id: "claude-code", engine_name: "Claude Code", name: "sample-server", direction: "off", via: "switch", path: "~/.claude.json", project: "~/Projects/sample-repo", verb: null, undoable: true, restorable: false },
    { id: "kept:sample-2", source: "kept_server", at_ms: SAMPLE_RECENT_AT - 4 * 60_000, engine_id: "claude-code", engine_name: "Claude Code", name: "sample-kept-server", direction: "off", via: "switch", path: "", project: null, verb: null, undoable: true, restorable: false },
    { id: "file:sample-3", source: "file", at_ms: SAMPLE_RECENT_AT - 12 * 60_000, engine_id: "gemini", engine_name: "Gemini CLI", name: "sample-other", direction: "off", via: "switch", path: "~/.gemini/settings.json", project: null, verb: null, undoable: true, restorable: true },
    { id: "kept:sample-4", source: "kept_skill", at_ms: SAMPLE_RECENT_AT - 2 * 3_600_000, engine_id: null, engine_name: null, name: "sample-kept-skill", direction: "off", via: "switch", path: "", project: null, verb: null, undoable: true, restorable: false },
    { id: "file:sample-5", source: "file", at_ms: SAMPLE_RECENT_AT - 3 * 3_600_000, engine_id: "codex", engine_name: "Codex", name: "sample-third", direction: "off", via: "switch", path: "~/.codex/config.toml", project: null, verb: null, undoable: false, restorable: true },
    { id: "file:sample-6", source: "file", at_ms: SAMPLE_RECENT_AT - 5 * 3_600_000, engine_id: "codex", engine_name: "Codex", name: "sample-third", direction: "unknown", via: "restore", path: "~/.codex/config.toml", project: null, verb: null, undoable: true, restorable: true },
    { id: "cmd:sample-7", source: "vendor_cli", at_ms: SAMPLE_RECENT_AT - 6 * 3_600_000, engine_id: "claude-code", engine_name: "Claude Code", name: "sample-command-server", direction: "unknown", via: "switch", path: "", project: null, verb: null, undoable: false, restorable: false },
  ],
  count: 7,
};

/** Saved presets as `list_profiles` sends them: one of one server, so the
 *  singular shows. Sample names; the figures are literals, as the
 *  backend's would be. */
export const SAMPLE_PRESETS: ProfileSummary[] = [
  { name: "Sample coding", saved_at_ms: SAMPLE_RECENT_AT - 4 * 60_000, server_count: 4 },
  { name: "Sample quiet", saved_at_ms: SAMPLE_RECENT_AT - 2 * 3_600_000, server_count: 1 },
];

/** A preview, the shape `preview_profile` sends for the `Mixed` profile of
 *  src-tauri/tests/profiles_tests.rs: three changes, one already so, a
 *  server not declared and one Hanger can't switch. Sample names. */
export const SAMPLE_PRESET_PLAN: ProfilePlan = {
  changes: [
    { engine_id: "codex", engine_name: "Codex", key: "~/.codex/config.toml:sample-server", name: "sample-server", enabled: false },
    { engine_id: "gemini", engine_name: "Gemini CLI", key: "~/.gemini/settings.json:sample-other", name: "sample-other", enabled: true },
    { engine_id: "antigravity", engine_name: "Antigravity CLI", key: "~/.gemini/config/mcp_config.json:sample-third", name: "sample-third", enabled: false },
  ],
  skipped: [
    { engine_id: "codex", engine_name: "Codex", name: "sample-gone", reason: { kind: "not_declared" } },
    { engine_id: "opencode", engine_name: "OpenCode", name: "sample-fixed", reason: { kind: "read_only", reason: "engine_not_confirmed" } },
  ],
  change_count: 3,
  already_count: 1,
  skipped_count: 2,
};

/** An installed gh skill, for the GhSkillUpdate specimen (and the one it does not draw): a plain sample, gh is never called from the page. */
export const SAMPLE_GH_SKILL: GhSkill = {
  name: "sample-skill",
  path: "/sample/skills/sample-skill",
  source_url: "https://github.com/sample-owner/sample-repo",
  version: "v1.0.0",
  pinned: false,
  switch: { key: "skill:sample-skill", read_only: null },
};

/** Claude Code's plugins as the Plugins pane draws them: one on, one off and
 *  needing setup, a marketplace, and both file rows. Sample names. */
export const SAMPLE_PLUGINS: Plugins = {
  installed: true,
  plugins: [
    { id: "sample-output-style@sample-marketplace", version: "1.0.1", enabled: true, needs_setup: false, hooks_file: "~/.claude/plugins/cache/sample-marketplace/sample-output-style/1.0.1/hooks/hooks.json" },
    { id: "sample-review@sample-marketplace", version: "1.2.0", enabled: false, needs_setup: true, hooks_file: null },
  ],
  count: 2,
  marketplaces: [{ name: "sample-marketplace", source: "sample-owner/sample-marketplace" }],
  marketplace_count: 1,
  cache_dir: "~/.claude/plugins/cache",
};

export const SAMPLE_PLUGINS_NOT_INSTALLED: Plugins = {
  installed: false,
  plugins: [],
  count: 0,
  marketplaces: [],
  marketplace_count: 0,
  cache_dir: null,
};

/** The Ask bar, one specimen per state. The ids in an answer resolve through
 *  `SAMPLE_AGENT_ASSETS` and `sampleAgentEngine`; the unknown ones are unknown on purpose. */
const AGENT_NO_KEYS: AgentSetup["providers"] = [
  { provider: "anthropic", state: "none", model: null },
  { provider: "openai", state: "none", model: null },
  { provider: "gemini", state: "none", model: null },
];
export const AGENT_ONE_KEY: AgentSetup = {
  providers: [{ provider: "anthropic", state: "keychain", model: "sample-model-a" }, AGENT_NO_KEYS[1], AGENT_NO_KEYS[2]],
  selected: "anthropic",
  auto: false,
  busy: false,
};
export const AGENT_TWO_KEYS: AgentSetup = {
  providers: [
    { provider: "anthropic", state: "keychain", model: "sample-model-a" },
    { provider: "openai", state: "shell", model: "sample-model-b" },
    AGENT_NO_KEYS[2],
  ],
  selected: "openai",
  auto: false,
  busy: false,
};
/** Two keys and nothing picked: the chip reads Auto and resolves to the first keyed vendor. */
export const AGENT_AUTO: AgentSetup = { ...AGENT_TWO_KEYS, selected: "anthropic", auto: true };
/** No key saved: the chip reads Select model and its menu holds the way to Settings. */
export const AGENT_NO_KEY: AgentSetup = { providers: AGENT_NO_KEYS, selected: null, auto: true, busy: false };
/** The model menu's lists for the two sample keys: made-up names, and nothing is asked. */
export const SAMPLE_ASK_MODELS: ModelLists = {
  anthropic: { models: ["sample-model-a", "sample-model-a2", "sample-model-a3"], selected: "sample-model-a" },
  openai: { models: ["sample-model-b", "sample-model-b2"], selected: "sample-model-b" },
};

const AGENT_QUESTION = "Which engines read writing-great-skills?";
export const SAMPLE_AGENT_ASSETS: Record<string, { name: string; kind: "skill" | "rule" | "subagent" | "server" }> = {
  "agent-sample-skill": { name: "writing-great-skills", kind: "skill" },
};
export const sampleAgentEngine = (id: string) => (id === "claude-code" ? { name: "Claude Code" } : null);
export const SAMPLE_AGENT_PENDING: PendingProposals = { proposals: [SAMPLE_PROPOSALS[0]], count: 1 };
const finished = (
  outcome: Outcome,
  turns: number | null,
  tokens: number | null,
  answer: Answer | null = null,
  toolCalls: string[] = [],
  filedProposalIds: string[] = [],
): RunState => ({ phase: "finished", outcome, turns, tokens, toolCalls, filedProposalIds, answer });
const turn = (run: RunState, workedMs?: number): Turn => ({ key: "ask-sample-turn", question: AGENT_QUESTION, provider: "anthropic", run, workedMs });

/** One answer that uses every kind of block the bar draws: text, an asset, an engine, and an asset the
 *  backend no longer knows. */
const ANSWER_WITH_REFERENCES: Answer = {
  blocks: [
    { kind: "text", text: "Two engines read it, through the shared skills folder." },
    { kind: "asset", asset_id: "agent-sample-skill" },
    { kind: "engine", engine_id: "claude-code" },
    { kind: "asset", asset_id: "agent-sample-gone" },
  ],
  shortened: false,
};
const ANSWERED = finished({ kind: "answered" }, 3, 18200, ANSWER_WITH_REFERENCES, ["find_assets", "reach"]);

/** A fixed "now" and three starts, so the history menu's Today, Yesterday and a date read the same on every day. */
export const SAMPLE_ASK_NOW = Date.UTC(2026, 10, 30, 12);
const SAMPLE_ASK_THREADS: ThreadSummary[] = [
  { threadId: "00000000-0000-4000-8000-0000000000a1", title: "Which engines read writing-great-skills?", startedMs: SAMPLE_ASK_NOW - 3_600_000 },
  { threadId: "00000000-0000-4000-8000-0000000000a2", title: "Is chrome-devtools switched on?", startedMs: SAMPLE_ASK_NOW - 26 * 3_600_000 },
  { threadId: "00000000-0000-4000-8000-0000000000a3", title: "What does context7 cost?", startedMs: SAMPLE_ASK_NOW - 9 * 86_400_000 },
];
const ASK_CONTEXT: AskContext = { screen: "global", selection: { kind: "asset", asset: "skill", name: "writing-great-skills", annotated: true } };
export const SAMPLE_ASK_SUGGESTIONS = askSuggestions(ASK_CONTEXT);
export const SAMPLE_ASK_ALL_SUGGESTIONS = askAllSuggestions(ASK_CONTEXT);

export interface AskState {
  id: string;
  label: string;
  /** The Tailwind height of the box standing in for the main column; the bar is `absolute` inside it. */
  box: string;
  open: boolean;
  expanded?: boolean;
  setup: AgentSetup | null;
  turns: Turn[];
  threads?: ThreadSummary[];
}

export const SAMPLE_ASK_STATES: AskState[] = [
  { id: "idle", label: "At rest", box: "h-24", open: false, setup: AGENT_ONE_KEY, turns: [] },
  { id: "chips", label: "Focused, before a thread: chips, All suggestions and the history icon", box: "h-72", open: true, setup: AGENT_ONE_KEY, turns: [], threads: SAMPLE_ASK_THREADS },
  { id: "two-providers", label: "Two providers: the picker beside Send", box: "h-72", open: true, setup: AGENT_TWO_KEYS, turns: [] },
  { id: "no-key", label: "No key", box: "h-64", open: true, setup: AGENT_NO_KEY, turns: [] },
  {
    id: "working",
    label: "Just sent: the Working line alone, before the first step",
    box: "h-72",
    open: true,
    setup: AGENT_ONE_KEY,
    turns: [turn({ phase: "running", runId: "r", toolCalls: [], filedProposalIds: [], answer: null })],
  },
  {
    id: "streaming",
    label: "Working: the steps group open with its tool lines, Stop in place of Send",
    box: "h-[34rem]",
    open: true,
    setup: AGENT_ONE_KEY,
    turns: [turn({ phase: "running", runId: "r", toolCalls: ["find_assets", "reach"], filedProposalIds: [], answer: null })],
    threads: SAMPLE_ASK_THREADS,
  },
  {
    id: "typing",
    label: "The answer arriving: a narrated step in the group, which has closed, and the text so far with its caret (the validated answer replaces it in the same place: Expanded, below)",
    box: "h-[34rem]",
    open: true,
    setup: AGENT_ONE_KEY,
    turns: [
      turn({
        phase: "running",
        runId: "r",
        toolCalls: ["find_assets", "reach"],
        filedProposalIds: [],
        answer: null,
        narration: [{ at: 1, text: "Now the engines that read it." }],
        preview: { turn: 3, text: "Two engines read it, through the shared skills folder. Claude Code reads it from", at: 2 },
      }),
    ],
    threads: SAMPLE_ASK_THREADS,
  },
  { id: "expanded", label: "Expanded, with an answer, its closed steps group, references and actions", box: "h-[40rem]", open: true, expanded: true, setup: AGENT_ONE_KEY, turns: [turn(ANSWERED, 12_400)], threads: SAMPLE_ASK_THREADS },
  {
    id: "proposal",
    label: "A change waits for approval",
    box: "h-[48rem]",
    open: true,
    setup: AGENT_ONE_KEY,
    turns: [
      turn(
        finished(
          { kind: "answered" },
          5,
          31500,
          { blocks: [{ kind: "text", text: "I asked to read the engine's servers." }, { kind: "proposal", proposal_id: SAMPLE_PROPOSALS[0].id }], shortened: false },
          ["propose_server_switch"],
          [SAMPLE_PROPOSALS[0].id],
        ),
      ),
    ],
  },
  {
    id: "shortened",
    label: "An answer that ran too long, cut and said so",
    box: "h-[34rem]",
    open: true,
    setup: AGENT_ONE_KEY,
    turns: [turn(finished({ kind: "answered" }, 4, 52000, { blocks: [{ kind: "text", text: "Sample answer, cut where it ran too long." }], shortened: true }, ["find_assets"]))],
  },
  { id: "refused", label: "The provider refused", box: "h-[34rem]", open: true, setup: AGENT_ONE_KEY, turns: [turn(finished({ kind: "failed", code: "refused" }, null, null))] },
  {
    id: "busy",
    label: "The provider was busy, with its own words under the line",
    box: "h-[36rem]",
    open: true,
    setup: AGENT_ONE_KEY,
    turns: [turn(finished({ kind: "failed", code: "provider_error", detail: { http_status: 503, message: "Sample provider message" } }, null, null))],
  },
  { id: "empty-history", label: "Empty history menu: click the clock", box: "h-[34rem]", open: true, setup: AGENT_ONE_KEY, turns: [turn(ANSWERED)], threads: [] },
];

/** Long enough that the Conversation's list overflows its box, so the scroll-to-bottom pill has something below. */
export const SAMPLE_CONVERSATION_LINES = Array.from({ length: 14 }, (_, i) => `Sample line ${i + 1}`);

/**
 * AiKeysSectionView's api: one provider per state, so the page shows a saved key, a shell key and
 * none. Save and Remove resolve and change nothing, so the specimen answers without a store; the
 * model names are made up and no provider is asked.
 */
export const SAMPLE_AI_KEYS_API: AiKeysApi = {
  status: async () => ({ anthropic: "keychain", openai: "shell", gemini: "none" }),
  setKey: async () => {},
  clearKey: async () => {},
  listModels: async (provider) => ({
    models: provider === "openai" ? ["sample-model-a", "sample-model-b"] : ["sample-model-c", "sample-model-d"],
    selected: provider === "openai" ? "sample-model-a" : "sample-model-c",
  }),
  setModel: async () => {},
};

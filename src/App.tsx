import { useState, useEffect, useLayoutEffect, useCallback, useRef, lazy, Suspense } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { save, open } from "@tauri-apps/plugin-dialog";
import { info, warn, error } from "@tauri-apps/plugin-log";
import { screenNameFor } from "./utils/screenName";
import { posthogAppLogger, setPostHogConsent } from "./posthog";

function forwardConsole() {
  if (typeof window === "undefined") return;
  const originalLog = console.log;
  const originalWarn = console.warn;
  const originalError = console.error;

  console.log = (...args) => {
    info(args.map(a => typeof a === "object" ? JSON.stringify(a) : String(a)).join(" "));
    originalLog.apply(console, args);
  };

  console.warn = (...args) => {
    try {
      warn(args.map(a => typeof a === "object" ? JSON.stringify(a) : String(a)).join(" ")).catch(() => {});
    } catch {}
    originalWarn.apply(console, args);
  };

  console.error = (...args) => {
    try {
      error(args.map(a => typeof a === "object" ? JSON.stringify(a) : String(a)).join(" ")).catch(() => {});
    } catch {}
    originalError.apply(console, args);
  };
}

forwardConsole();

import {
  SunIcon,
  MoonIcon,
  ComputerDesktopIcon,
  ExclamationTriangleIcon,
  XMarkIcon,
  GlobeAltIcon,
  ShieldCheckIcon,
  Disc3Icon,
  RotateCcwIcon,
  PanelLeftIcon,
  PanelRightIcon
} from "./components/icons";
import IconRail from "./components/IconRail";
import SearchPalette, { type PaletteAction, type SearchHit } from "./components/SearchPalette";
import RecentChangesSheet from "./components/RecentChanges";
import PresetsSheet from "./components/ProfileControl";
import PluginsSheet from "./components/PluginsPane";
import AgentPanel from "./components/AgentPanel";
import { askAboutAction, askAboutMachineAction } from "./utils/agentPalette";
import Tooltip from "./components/Tooltip";
import Sidebar from "./components/Sidebar";
import ProfilePane, { ConfigProblemRow } from "./components/ProfilePane";
import RepoPane from "./components/RepoPane";
import type { DesignSectionId } from "./data/designSystemFixtures";

// The design-system page ships in dev builds only (Karthik's ruling,
// 2026-08-16) — and "ships" means the code, not just the rail entry. Behind
// a build-time constant these dynamic imports are dead in production, so
// Vite emits no chunk for the page, its sidebar, or its fixtures.
const DesignSystemPane = import.meta.env.DEV
  ? lazy(() => import("./components/DesignSystemPane"))
  : null;
const DesignSystemSidebar = import.meta.env.DEV
  ? lazy(() => import("./components/DesignSystemSidebar"))
  : null;
import NeedsReviewPane from "./components/NeedsReviewPane";
import ReviewSidebar from "./components/ReviewSidebar";
import ReviewInspector from "./components/ReviewInspector";
import LinkMapPane from "./components/LinkMapPane";
import ScanStamp from "./components/ScanStamp";
import type { LinkGraph } from "./utils/linkMapLayout";
import SidebarScanModal from "./components/SidebarScanModal";
import Flyout from "./components/Flyout";
import AddServerPane from "./components/AddServerPane";
import type { AddEngine } from "./components/AddServerForm";
import InspectorCap, { type InspectorCapAsset } from "./components/InspectorCap";
import type { AssetAnnotationView } from "./utils/listRowCopy";
import { SelectionOriginContext, type SelectionOrigin } from "./components/selectionOrigin";
import type { SortField, SortDirection } from "./utils/sortUtils";
import type { ServerGrouping, ServerSort } from "./components/ViewControl";
import { StateFilter } from "./utils/linkStateCounts";
import { registrationKey } from "./utils/mcpRegistration";
import { provenanceOf, type OriginWire } from "./utils/assetProvenance";
import { buildDetailAsset } from "./utils/detailAsset";
import { annotatedKey } from "./utils/agentKeys";
import {
  INSPECTOR_MIN_WIDTH,
  MAIN_MIN_WIDTH,
  resolveInspectorDrag,
  refitInspectorWidth,
} from "./utils/inspectorLayout";
import { unaccountedProcesses, type ProcessMatch } from "./utils/mcpServerView";
import { isTextEntryTarget } from "./utils/textEntry";
import type { McpServerRow } from "./utils/serverRows";
import type { AddTarget, EngineContext, KeptOff } from "./types/engineContext";
import type { SkillBudget } from "./types/skillBudget";
import type { KeptSkills } from "./types/skillSwitch";
import { PRESETS_HEADING, RECENT_CHANGES_HEADING, goToFinds, paletteActionLabel } from "./utils/switchCopy";
import { declaredNamed, proposalPlace, switchRequestFor, switchableNamed } from "./utils/switchTargets";
import { useMcpProposals } from "./hooks/useMcpProposals";
import ProposalPill from "./components/ProposalPill";
import ProposalBand from "./components/ProposalBand";
import { APPROVE, DECLINE, REVIEW } from "./utils/proposalCopy";
import type { Preview } from "./types/mcpProposals";
import { busyKeyOf, useMcpSwitch } from "./hooks/useMcpSwitch";
import { keptSkillFor } from "./utils/keptSkillFor";
import { useGhSkills } from "./hooks/useGhSkills";
import GhSkillFinder, { ghHitKey } from "./components/GhSkillFinder";
import GhSkillPreview from "./components/GhSkillPreview";
import GhSkillUpdate from "./components/GhSkillUpdate";
import type { GhSearchHit } from "./types/vendorCli";
import SwitchNotice from "./components/SwitchNotice";
import { assetOpenTarget } from "./openTarget";
import { openInEditor } from "./openInEditor";
import type { EngineStatusReply } from "./types/engineStatus";
import { UPDATE_CHECKS_DESCRIPTION, UPDATE_CHECKS_LABEL } from "./utils/overviewCopy";
import EditorPicker, { type DetectedEditor } from "./components/EditorPicker";
import EditorSetting from "./components/EditorSetting";
import DisclosureBanner from "./components/DisclosureBanner";
import { captionClass } from "./components/typeRoles";
import { onCapMouseDown, onCapMouseUp } from "./windowDrag";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import {
  deriveReviewIssues,
  issuesForAsset,
  matchesIssueFilter,
  type IssueKind,
  type ReviewIssue,
} from "./utils/reviewIssues";

/** The screens that are a sheet with no source list and no inspector column. */
const SHEET_SCREENS: ReadonlySet<string> = new Set(["linkmap", "recent", "presets", "plugins", "agent"]);

/** Whether a sidebar item is My machine › Global, on any tab. */
const isGlobalItem = (item: string) => item === "profile" || item === "global" || item.startsWith("global:");

// --- Types ---
export interface Scope {
  Global?: { agent: string };
  Project?: { agent: string; root: string };
}

export interface Skill {
  id: string;
  name: string;
  description: string;
  version: string;
  path: string;
  source_origin?: string;
  origin?: OriginWire;
  origin_blocked?: boolean;
  scope?: Scope;
  drifted?: boolean;
  is_symlink?: boolean;
  source_path?: string;
  parse_status?: string;
  parse_error?: string;
  link_state?: "linked" | "drifted" | "foreign" | "broken" | null;
}

export interface Agent {
  id: string;
  name: string;
  global_config_path?: string;
  project_footprints: string[];
}

export interface Tool {
  id: string;
  name: string;
  command: string;
  transport: string;
  config_path: string;
  scope: Scope;
  owning_agent: string;
  drifted?: boolean;
  is_symlink?: boolean;
  source_path?: string;
  parse_status?: string;
  parse_error?: string;
  link_state?: "linked" | "drifted" | "foreign" | "broken" | null;
  /** Launch findings from the scanner; absent when there are none. */
  findings?: { check: "plaintext_secret" | "unpinned_package"; key: string; pattern: string }[];
}

export interface Rule {
  id: string;
  name: string;
  path: string;
  content: string;
  scope?: Scope;
  drifted?: boolean;
  is_symlink?: boolean;
  source_path?: string;
  parse_status?: string;
  parse_error?: string;
  link_state?: "linked" | "drifted" | "foreign" | "broken" | null;
}

export interface ProjectScan {
  path: string;
  layered: boolean;
  rule_chains: Record<string, string[]>;
  parse_warnings: string[];
  /** Directories inside this root that are repositories in their own right.
   *  Includes ones already linked — the consumer subtracts the linked set. */
  nested_repo_candidates?: string[];
}

export interface Subagent {
  id: string;
  name: string;
  description: string;
  path: string;
  declared_tools: string[];
  scope?: Scope;
  source_path?: string;
  parse_status?: string;
  parse_error?: string;
  link_state?: "linked" | "drifted" | "foreign" | "broken" | null;
}

export interface Inventory {
  skills: Skill[];
  agents: Agent[];
  tools: Tool[];
  rules: Rule[];
  subagents: Subagent[];
  project_scans: ProjectScan[];
}

export interface ScanProgress {
  scanId: string;
  dirs: number;
  files: number;
  current: string;
}

export interface CategoryCount {
  total: number;
  global: number;
  project: number;
}

export interface CategoryCounts {
  total: number;
  byCategory: {
    skill?: CategoryCount;
    rule?: CategoryCount;
    subagent?: CategoryCount;
    tool?: CategoryCount;
  };
  engines?: Record<string, number>;
}

type ThemePref = "light" | "dark" | "auto";

// A webview without media query support is treated as light rather than as a
// reason to crash on startup.
const prefersDark = (): boolean =>
  typeof window !== "undefined" && typeof window.matchMedia === "function"
    ? window.matchMedia("(prefers-color-scheme: dark)").matches
    : false;

const THEME_OPTIONS: { value: ThemePref; label: string; Icon: typeof SunIcon }[] = [
  { value: "light", label: "Light", Icon: SunIcon },
  { value: "dark", label: "Dark", Icon: MoonIcon },
  { value: "auto", label: "Auto", Icon: ComputerDesktopIcon },
];

/** The folder holding a file — what "Reveal in Finder" reveals. Moved here
 *  from AssetDetail.tsx, which no longer needs it: the cap owns Reveal now. */
function parentDirOf(path: string): string {
  const cut = path.lastIndexOf("/");
  return cut > 0 ? path.slice(0, cut) : path;
}

export default function App() {
  // Appearance is a three-way choice: pin light, pin dark, or follow the OS.
  // Auto is the default, so a fresh install matches the rest of the desktop.
  const [themePref, setThemePref] = useState<ThemePref>("auto");
  const [systemDark, setSystemDark] = useState<boolean>(prefersDark);
  const darkMode = themePref === "auto" ? systemDark : themePref === "dark";
  const [linkedDirectories, setLinkedDirectories] = useState<string[]>([]);
  const [inventory, setInventory] = useState<Inventory | null>(null);
  const [assetCounts, setAssetCounts] = useState<CategoryCounts | null>(null);
  const [detectedEngines, setDetectedEngines] = useState<{ id: string; name: string }[]>([]);
  // The engines Hanger looks FOR, unfiltered by what is installed. Only the
  // Global empty state uses it, to name them without restating the backend's
  // table in a string literal.
  const [knownEngines, setKnownEngines] = useState<{ id: string; name: string }[]>([]);
  // Appendix A.2's "Checked {n} locations" figure and its disclosure —
  // pure registry data (`get_known_engine_locations`), fetched once
  // alongside `knownEngines` rather than on every scan.
  const [knownEngineLocations, setKnownEngineLocations] = useState<{
    location_count: number;
    locations: string[];
  } | null>(null);
  // Appendix A.1's two counts and its file disclosure — a live filesystem
  // probe (`get_mcp_coverage`), so it refreshes alongside `mcpServers` on
  // every scan rather than once at mount.
  const [mcpCoverage, setMcpCoverage] = useState<{
    checked_file_count: number;
    checked_engine_count: number;
    checked_files: string[];
    /** Appendix A.3/A.4's rows (§6.3 states 5-7) — ProfilePane's Tools
     *  section renders these as content rows next to the server list. */
    problems: ConfigProblemRow[];
  } | null>(null);
  const [repoAssetCountsMap, setRepoAssetCountsMap] = useState<Record<string, CategoryCounts>>({});
  // The MCP server list: one row per server name, grouped and counted in
  // Rust (`get_mcp_servers`). Machine-global only — `discover_machine`, not
  // `discover_repo` — so RepoPane cannot regroup its own rows from this: its
  // Tools section stays per-registration regardless of `serverGrouping`,
  // and (since it never could) no longer takes this value as a prop at all
  // — removed along with its inert View control.
  const [mcpServers, setMcpServers] = useState<McpServerRow[] | null>(null);
  // The View control's own state — grouping and sort for the MCP section,
  // shared between both panes the way sortField/sortDirection already are.
  // "server" and "attention" are the signed-off defaults (2026-08-18).
  const [serverGrouping, setServerGrouping] = useState<ServerGrouping>("server");
  const [serverSort, setServerSort] = useState<ServerSort>("attention");
  const [loading, setLoading] = useState(false);
  const [scanning, setScanning] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Updates are owned entirely by the Rust side (src-tauri/src/updates.rs):
  // silent launch check, "Check for Updates…" menu item, periodic re-check.

  // Sidebar and Panel Navigation State
  const [selectedSidebarItem, setSelectedSidebarItem] = useState<string>("profile");
  // True once the stored selection has been read, so the first page_view
  // names the screen the user actually lands on, not the "profile" default
  // that exists only until then.
  const [sidebarRestored, setSidebarRestored] = useState(false);
  // Which kind of action made the current selection — a plain row click, or
  // a search-palette pick — so ListRow can land the two differently
  // (Karthik's ruling, 2026-08-29). landingNonce ticks on every palette pick,
  // including a re-pick of the same asset, so Flyout's tab-reset effect
  // fires even when selectionOrigin itself does not change value.
  const [selectionOrigin, setSelectionOrigin] = useState<SelectionOrigin>("click");
  const [landingNonce, setLandingNonce] = useState(0);
  // 216px is the prototype's --rail-src. A persisted preference still wins;
  // this is only what a machine that has never been resized starts at.
  const [sidebarWidth, setSidebarWidth] = useState<number>(216);
  const [sidebarCollapsed, setSidebarCollapsed] = useState<boolean>(false);
  // Candidates handed to the promote modal. Already discovered by the scan,
  // so opening it starts no walk.
  const [promoteCandidates, setPromoteCandidates] = useState<string[] | null>(null);

  const toggleSidebar = () => {
    setSidebarCollapsed((prev) => {
      const next = !prev;
      invoke("set_preference", { key: "sidebar_collapsed", value: String(next) }).catch(() => {});
      return next;
    });
  };

  // Theme lives in the settings panel and persists like every other layout choice.
  // "auto" is written out rather than left absent, so choosing it after an
  // explicit Light or Dark still survives a restart.
  const applyTheme = (pref: ThemePref) => {
    setThemePref(pref);
    invoke("set_preference", { key: "theme", value: pref }).catch(() => {});
  };

  // Needs review is its own section: which kind of problem, which place,
  // and which issue the inspector is explaining.
  const [reviewKind, setReviewKind] = useState<IssueKind | null>(null);
  const [reviewPlace, setReviewPlace] = useState<string | null>(null);
  const [selectedIssue, setSelectedIssue] = useState<ReviewIssue | null>(null);

  const [inspectorOpen, setInspectorOpen] = useState<boolean>(false);
  // Global's docked overview card, put away by its window-bar button
  // (`overview_hidden`, Task 2 of docs/plans/2026-11-26-global-list.md).
  // Shown by default; saved like `inspector_open`, beside it.
  const [overviewHidden, setOverviewHidden] = useState<boolean>(false);
  // The floor, and the starting width. INSPECTOR_MIN_WIDTH in
  // utils/inspectorLayout.ts says why it is where it is.
  const [inspectorWidth, setInspectorWidth] = useState<number>(INSPECTOR_MIN_WIDTH);
  // A per-session "zoom", not a saved layout choice — deliberately not
  // persisted to preferences, and always reset when the inspector closes.
  const [inspectorExpanded, setInspectorExpanded] = useState<boolean>(false);
  // The screens the inspector column has a subject on. Named because it is
  // read twice: the <aside> renders behind it, and expanded state is released
  // when it goes false — the column owns the only Collapse control there is.
  const inspectorRenders =
    inspectorOpen &&
    !SHEET_SCREENS.has(selectedSidebarItem) &&
    selectedSidebarItem !== "design" &&
    (selectedSidebarItem === "review" || inventory !== null);
  // Expanded puts <main> at display:none, and the Collapse control lives in
  // the inspector's own cap. Navigating to a screen the column does not
  // render would therefore leave the window blank but for the rail, with no
  // way back. Pre-existing — the Expand button could reach it too — but a
  // drag that snaps past the ceiling now finds it by accident, so the state
  // is released here instead. useLayoutEffect, not useEffect: after paint
  // would show the blank frame this exists to prevent.
  useLayoutEffect(() => {
    if (!inspectorRenders) setInspectorExpanded(false);
  }, [inspectorRenders]);
  // The inspector column itself — the cap's finding chip clamps its popover
  // against this so it never spills past the column's own edge.
  const asideRef = useRef<HTMLElement>(null);
  // The content column, measured for `room` below.
  const mainRef = useRef<HTMLElement>(null);
  // `room` is how wide the inspector may grow while main-content still keeps
  // its floor: the window, less the main column's left edge, less
  // MAIN_MIN_WIDTH. Both terms move — with the window, and with the rail
  // column, which swings 216px when the source list opens or Link map takes
  // it away — so it is measured rather than derived, and the effect below
  // owns it from the first commit. inspectorLayout.ts owns what it means.
  const [room, setRoom] = useState<number>(0);
  // <main> is display:none while the inspector is expanded, so its rect reads
  // all zeros there; the aside starts at exactly the main column's left edge
  // in that state, so it is the measurable one.
  const measureRoom = useCallback(() => {
    const column = inspectorExpanded ? asideRef.current : mainRef.current;
    const left = column?.getBoundingClientRect().left ?? 0;
    return window.innerWidth - left - MAIN_MIN_WIDTH;
  }, [inspectorExpanded]);
  // A ResizeObserver rather than a window `resize` listener: the column's own
  // box is what `room` is a function of, and it moves for reasons the window
  // never hears about — the rail's width transition when the source list is
  // toggled or Link map is entered, and anything ever inserted between the
  // rail and this column. Observing the box catches all of them, including
  // mid-transition, where a state-dep effect would read the pre-transition
  // width. happy-dom's `observe()` is a no-op that never fires, so nothing
  // here is testable in this repo; it is screenshot territory.
  //
  // `useLayoutEffect`, not `useEffect`: `room` starts at 0, and
  // `refitInspectorWidth` floors a room of 0 at INSPECTOR_MIN_WIDTH — so a
  // measure that runs after paint shows a 384px panel for one frame before
  // snapping to the user's remembered width, on every open and again on every
  // expand toggle. Measuring before paint is the whole point of the hook.
  useLayoutEffect(() => {
    const column = inspectorExpanded ? asideRef.current : mainRef.current;
    const remeasure = () => setRoom(measureRoom());
    remeasure();
    if (!column) return;
    const observer = new ResizeObserver(remeasure);
    observer.observe(column);
    return () => observer.disconnect();
  }, [inspectorExpanded, measureRoom]);
  const [searchOpen, setSearchOpen] = useState(false);
  // The design-system page exists in dev builds only (Karthik's ruling,
  // 2026-08-16): the rail entry is not rendered otherwise, and a persisted
  // selection pointing at it falls back to Global on load.
  const designSystemAvailable = import.meta.env.DEV;
  const [designSection, setDesignSection] = useState<DesignSectionId>("colour");
  // Machine-wide state filter driven by the icon rail's Needs review button
  // and the summary strip's legend.
  const [stateFilter, setStateFilter] = useState<StateFilter>(null);
  // When the last completed scan landed — feeds the strip's scan stamp.
  const [lastScanAt, setLastScanAt] = useState<Date | null>(null);

  // Per-asset annotations (mechanism, reach, beyond-the-store) arrive
  // computed from the backend and are rendered verbatim (dispatch item 8).
  const [annotations, setAnnotations] = useState<AssetAnnotationView[] | null>(null);
  // A row's path is the walk's spelling; an annotation is keyed by the stored, canonicalised one, and
  // a symlink between them made every exact match miss. The backend joins them (`resolve_asset_keys`).
  // Only the match sites read the join; `annotations` stays exactly the backend's list, since the
  // legend counts it.
  const [rowKeys, setRowKeys] = useState<Record<string, string>>({});
  const annotationKey = (path: string | undefined) => (path === undefined ? undefined : rowKeys[path] ?? path);
  useEffect(() => {
    if (!inventory) return;
    const paths = [...inventory.skills, ...inventory.rules, ...inventory.subagents].map((x) => x.path);
    if (paths.length === 0) return;
    let live = true;
    (async () => {
      try {
        const keys = await invoke<Record<string, string> | null>("resolve_asset_keys", { paths });
        if (live) setRowKeys(keys ?? {});
      } catch {
        /* no join: the rows read as they did, by exact path */
      }
    })();
    return () => {
      live = false;
    };
  }, [inventory, annotations]);
  const refreshAnnotations = async () => {
    try {
      setAnnotations(await invoke<AssetAnnotationView[]>("get_asset_annotations"));
    } catch {
      setAnnotations(null);
    }
  };

  /* Which MCP servers are running, and which are running with no config
     behind them. Owned here because two surfaces need the same answer — the
     profile's disclosure and the inspector's per-registration state — so
     fetching it in both would read the process table twice.
     `get_mcp_processes` matches against the launches the last completed scan
     recorded and writes nothing; only before any scan has completed does it
     fall back to a scan of its own.

     Deliberately lazy: nothing outside the Tools view uses it, and reading
     the process table at startup for a panel most sessions never open is the
     wrong trade. Fetched once, on the first look at Tools. */
  const [mcpProcesses, setMcpProcesses] = useState<ProcessMatch[] | null>(null);
  /** One request at a time. A panel open refreshes this, and clicking through
   *  sixteen servers must not stack sixteen reads (or, before the first scan
   *  completes, sixteen fallback scans). */
  const mcpProcessesInFlight = useRef(false);
  /** The facet chip's category, which ProfilePane owns and reports back. */
  const [profileCategory, setProfileCategory] = useState<string | null>(null);

  // Link map: the graph arrives computed from the backend and is rendered
  // verbatim; the projects toggle is the only map state the shell owns —
  // selection lives inside the pane, whose detail card is the view's only
  // detail surface (the map has no inspector column).
  const [linkGraph, setLinkGraph] = useState<LinkGraph | null>(null);
  const [linkMapShowProjects, setLinkMapShowProjects] = useState<boolean>(false);
  // Signature of the link map's notice set as last read. Persisted so the
  // unread dot does not return every time the view is revisited.
  const [linkMapNoticesSeen, setLinkMapNoticesSeen] = useState<string | null>(null);
  const [sortField, setSortField] = useState<SortField>("name");
  const [sortDirection, setSortDirection] = useState<SortDirection>("asc");

  useEffect(() => {
    invoke<string>("get_preference", { key: "sort_field" })
      .then((val) => {
        if (val && ["name", "kind", "engine", "state"].includes(val)) {
          setSortField(val as SortField);
        }
      })
      .catch(() => {});

    invoke<string>("get_preference", { key: "sort_direction" })
      .then((val) => {
        if (val && ["asc", "desc"].includes(val)) {
          setSortDirection(val as SortDirection);
        }
      })
      .catch(() => {});

    invoke<string>("get_preference", { key: "mcp_server_grouping" })
      .then((val) => {
        if (val === "server" || val === "registration") {
          setServerGrouping(val);
        }
      })
      .catch(() => {});

    invoke<string>("get_preference", { key: "mcp_server_sort" })
      .then((val) => {
        if (val === "attention" || val === "name") {
          setServerSort(val);
        }
      })
      .catch(() => {});
  }, []);

  const handleSortChange = (field: SortField) => {
    let newDir: SortDirection = "asc";
    if (field === sortField) {
      newDir = sortDirection === "asc" ? "desc" : "asc";
    }
    setSortField(field);
    setSortDirection(newDir);
    invoke("set_preference", { key: "sort_field", value: field }).catch(() => {});
    invoke("set_preference", { key: "sort_direction", value: newDir }).catch(() => {});
  };

  const handleServerGroupingChange = (grouping: ServerGrouping) => {
    setServerGrouping(grouping);
    invoke("set_preference", { key: "mcp_server_grouping", value: grouping }).catch(() => {});
  };

  const handleServerSortChange = (sort: ServerSort) => {
    setServerSort(sort);
    invoke("set_preference", { key: "mcp_server_sort", value: sort }).catch(() => {});
  };

  const toggleInspector = () => {
    setInspectorOpen((prev) => {
      const next = !prev;
      invoke("set_preference", { key: "inspector_open", value: String(next) }).catch(() => {});
      if (!next) {
        setSelectedBubble(null);
        setInspectorExpanded(false);
      }
      return next;
    });
  };

  const toggleInspectorExpanded = () => setInspectorExpanded((prev) => !prev);

  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.altKey && e.key.toLowerCase() === "s") {
        e.preventDefault();
        toggleSidebar();
      }
      if ((e.metaKey || e.ctrlKey) && !e.altKey && !e.shiftKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setSearchOpen(true);
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, []);

  // Settings & maintenance Modal State
  const [showSettingsModal, setShowSettingsModal] = useState(false);
  const [settingsError, setSettingsError] = useState<string | null>(null);
  const [settingsNotice, setSettingsNotice] = useState<string | null>(null);
  // Two-step destructive confirm for settings import: picker first, then an
  // inline confirm state — never a blocking dialog.
  const [pendingImportPath, setPendingImportPath] = useState<string | null>(null);

  // The asset the inspector should arrive on its link screen for. Distinct
  // from selectedAsset, which only says what is being inspected.
  const [linkingAsset, setLinkingAsset] = useState<any | null>(null);

  // "grouped" / "per_registration" are the Rust `Grouping` enum's
  // `#[serde(rename_all = "snake_case")]` names. Only `refreshGlobalCounts`
  // uses this — `fetchRepoCounts` deliberately does not; see the comment
  // there for why passing it at repo scope would be a bug, not a fix.
  const groupingParam = (): "grouped" | "per_registration" =>
    serverGrouping === "server" ? "grouped" : "per_registration";

  // Deliberately NOT grouping-aware. `get_mcp_servers` is machine-global
  // only (`discover_machine`, not `discover_repo` — see the `mcpServers`
  // state comment above), so there is no repo-scoped equivalent to build
  // RepoPane's Tools rows from —
  // they stay per-registration regardless of `serverGrouping`. Passing
  // `grouping` here would make this pane's header show a grouped total over
  // rows that never regroup: a header disagreeing with its own rows, the
  // exact defect this stage exists to close. Repo counts stay
  // PerRegistration on purpose. Do not "fix" this by threading
  // `groupingParam()` through until a repo-scoped `get_mcp_servers`
  // equivalent exists — tracked in docs/roadmap.md, "Repo-scoped MCP
  // grouping", not this task.
  const fetchRepoCounts = async (repoPath: string) => {
    try {
      const counts = await invoke<any>("get_asset_counts", { root: repoPath });
      const countsWithByCategory: CategoryCounts = {
        total: counts.total_assets || 0,
        byCategory: {
          skill: counts.skill,
          rule: counts.rule,
          subagent: counts.subagent,
          tool: counts.tool,
        },
        engines: counts.engines,
      };
      setRepoAssetCountsMap((prev) => ({ ...prev, [repoPath]: countsWithByCategory }));
    } catch {
      // Silent fallback
    }
  };

  useEffect(() => {
    if (selectedSidebarItem.startsWith("/") || selectedSidebarItem.startsWith("~")) {
      fetchRepoCounts(selectedSidebarItem);
    }
  }, [selectedSidebarItem, inventory]);

  const refreshGlobalCounts = async () => {
    try {
      const counts = await invoke<any>("get_asset_counts", { grouping: groupingParam() });
      const countsWithByCategory: CategoryCounts = {
        total: counts.total_assets || 0,
        byCategory: {
          skill: counts.skill,
          rule: counts.rule,
          subagent: counts.subagent,
          tool: counts.tool,
        },
        engines: counts.engines,
      };
      setAssetCounts(countsWithByCategory);
      if (selectedSidebarItem.startsWith("/") || selectedSidebarItem.startsWith("~")) {
        fetchRepoCounts(selectedSidebarItem);
      }
    } catch {
      // Silent fallback on error
    }
  };

  // The MCP server list, machine-global (see the state comment above). Fetched
  // alongside the annotations refresh — both are backend-computed views over
  // the same scan, neither is part of `Inventory` itself.
  const refreshMcpServers = async () => {
    try {
      setMcpServers(await invoke<McpServerRow[]>("get_mcp_servers"));
    } catch {
      setMcpServers(null);
    }
  };

  // Appendix A.1's counts, same re-derive-from-disk pattern as
  // `refreshMcpServers` above (and the same reason: a fresh answer per scan,
  // not a cached one).
  const refreshMcpCoverage = async () => {
    try {
      setMcpCoverage(
        await invoke<{
          checked_file_count: number;
          checked_engine_count: number;
          checked_files: string[];
          problems: ConfigProblemRow[];
        }>("get_mcp_coverage")
      );
    } catch {
      setMcpCoverage(null);
    }
  };

  // Re-fetch counts when the grouping choice changes so the chip agrees with
  // the rows immediately, not just after the next scan. Skips the mount
  // render — `refreshGlobalCounts` already runs once scan://complete fires,
  // and firing it again here before onboarding even resolves would race
  // `initializeApp`'s own first fetch.
  const serverGroupingMounted = useRef(false);
  useEffect(() => {
    if (!serverGroupingMounted.current) {
      serverGroupingMounted.current = true;
      return;
    }
    refreshGlobalCounts();
  }, [serverGrouping]);

  const [linkPreSelectedRepo, setLinkPreSelectedRepo] = useState<string | undefined>(undefined);

  /**
   * Linking happens in the inspector, not over the top of it.
   *
   * A row's Link action and the inspector's "Link to…" button asked the same
   * question through two different surfaces, which meant two implementations
   * of one flow kept in step by hand. Both now open the same panel on the
   * same asset.
   */
  const handleLinkAsset = (asset: any, preSelectedRepo?: string) => {
    // Written unconditionally: a repo staged for an earlier link must not
    // stay ticked for every link after it.
    setLinkPreSelectedRepo(preSelectedRepo);
    setSelectedAsset(asset);
    // A link selection is a click-class selection: this bypasses
    // handleSelectAsset, so without this a row linked right after a
    // search-palette pick would still carry "search" and centre.
    setSelectionOrigin("click");
    setLinkingAsset(asset);
    if (!inspectorOpen) {
      setInspectorOpen(true);
      invoke("set_preference", { key: "inspector_open", value: "true" }).catch(() => {});
    }
  };

  const handleLinkFromProfile = (repoPath: string) => {
    setLinkPreSelectedRepo(repoPath);
    setSelectedSidebarItem("profile");
  };

  // Onboarding & Consent states
  const [onboardingComplete, setOnboardingComplete] = useState<boolean | null>(null);
  const [onboardingStep, setOnboardingStep] = useState<number>(1);
  const [consentCrash, setConsentCrash] = useState<boolean>(false);
  // Usage analytics default to on; crash reporting does not. The onboarding
  // consent step renders this pre-ticked so the choice is still shown and
  // refusable before anything is sent. Backend twin:
  // `usage_consent_from_stored` in src-tauri/src/lib.rs.
  const [consentUsage, setConsentUsage] = useState<boolean>(true);

  // Selected scope for drill-down flyout (agent or project)
  const [selectedBubble, setSelectedBubble] = useState<{
    type: "project" | "agent";
    id: string;
    name: string;
  } | null>(null);

  // One page_view per screen change, once the stored selection has been read.
  // Every route converges on selectedSidebarItem — rail, palette, flyout,
  // "show engine assets" — so this is the single place GA4 learns which
  // screen is showing. The backend maps the name onto page_view and drops
  // anything outside its eight-name allowlist (`track_screen_view`, lib.rs).
  // Nothing fires while onboarding covers the shell: the user is not on that
  // screen yet, and consent is still being asked for.
  useEffect(() => {
    if (!sidebarRestored || onboardingComplete !== true) return;
    invoke("track_screen_view", { screen: screenNameFor(selectedSidebarItem) }).catch(() => {});
  }, [sidebarRestored, onboardingComplete, selectedSidebarItem]);

  // Track the OS appearance for as long as the app runs, not just at startup, so
  // flipping macOS between light and dark repaints Auto without a relaunch.
  useEffect(() => {
    if (typeof window.matchMedia !== "function") return;
    const query = window.matchMedia("(prefers-color-scheme: dark)");
    const onChange = (e: MediaQueryListEvent) => setSystemDark(e.matches);
    query.addEventListener("change", onChange);
    setSystemDark(query.matches);
    return () => query.removeEventListener("change", onChange);
  }, []);



  // Load directories and setup listeners on mount
  useEffect(() => {
    initializeApp();

    // A listener that outlives its component keeps receiving emits addressed
    // to a callback id the page no longer holds — Tauri never clears its JS
    // listener registry on a reload. Cleanup can also beat listen()'s promise,
    // which StrictMode does on every mount in development, so a handle that
    // arrives late unregisters itself rather than leaking.
    let cancelled = false;
    const unlisteners: Array<() => void> = [];

    const track = async (event: string, handler: (e: any) => void) => {
      const unlisten = await listen<any>(event, handler);
      if (cancelled) unlisten();
      else unlisteners.push(unlisten);
    };

    const setupListeners = async () => {
      await track("scan://complete", async (event) => {
        const payload = event.payload;
        setInventory(payload.inventory);
        setScanning(false);
        setLoading(false);
        setLastScanAt(new Date());
        // No counts: they come from the backend (`get_asset_counts`), never the webview.
        posthogAppLogger.info("hanger scan completed", {});

        await refreshGlobalCounts();
        await refreshAnnotations();
        // The two MCP reads re-derive from disk and can be slow on a large
        // machine; the kept servers, the kept skills and then every
        // engine's context run beside them rather than after, in the same
        // order and once per scan, so the overview card's Engines section
        // does not wait on them (a docked card mid-scan had none in Task 3's
        // screenshots of docs/plans/2026-11-26-global-list.md).
        await Promise.all([
          refreshMcpServers(),
          refreshMcpCoverage(),
          (async () => {
            await refreshKeptOff();
            await refreshKeptSkills();
            await refreshEngineContexts();
            await refreshAddTargets();
            await refreshEngineStatus();
          })(),
          refreshSkillBudgets(),
        ]);

        // If onboarding was incomplete, mark it complete now!
        setOnboardingComplete((prev) => {
          if (prev === false) {
            invoke("set_preference", { key: "onboarding_complete", value: "true" });
            return true;
          }
          return prev;
        });
      });

      await track("scan://error", (event) => {
        const payload = event.payload;
        setError(payload.error);
        setScanning(false);
        setLoading(false);
        posthogAppLogger.warn("hanger scan failed", { source: "scan" });
      });
    };

    setupListeners();

    return () => {
      cancelled = true;
      unlisteners.forEach((unlisten) => unlisten());
      unlisteners.length = 0;
    };
  }, []);

  const initializeApp = async () => {
    setLoading(true);
    // Prime the overview's engine list from the cache while the first scan
    // starts. The scan re-reads it on completion; this early read is what lets
    // a docked card list its engines during the scan's initial stages.
    void refreshEngineContexts(true);
    void refreshSkillBudgets();
    void refreshEngineStatus();
    invoke<string | null>("get_preference", { key: "engine_update_checks" })
      .then((v) => setUpdateChecksOn(v !== "off"))
      .catch(() => {});
    try {
      invoke<{ id: string; name: string }[]>("get_detected_engines")
        .then((engines) => setDetectedEngines(Array.isArray(engines) ? engines : []))
        .catch(() => {});
      invoke<{ id: string; name: string }[]>("get_known_engines")
        .then((engines) => setKnownEngines(Array.isArray(engines) ? engines : []))
        .catch(() => {});
      // Pure registry data (Appendix A.2) — fetched once here, same as
      // `get_known_engines` just above, not re-derived per scan.
      invoke<{ location_count: number; locations: string[] }>("get_known_engine_locations")
        .then(setKnownEngineLocations)
        .catch(() => setKnownEngineLocations(null));
      const onboarding = await invoke<string | null>("get_preference", { key: "onboarding_complete" });
      const crash = await invoke<string | null>("get_preference", { key: "consent_crash" });
      const usage = await invoke<string | null>("get_preference", { key: "consent_usage" });

      const crashEnabled = crash === "true";
      // `null` means the preference row has never been written, which is the
      // default-on case. An explicit stored value always wins, so a user who
      // declined stays declined.
      const usageEnabled = usage === null ? true : usage === "true";
      setConsentCrash(crashEnabled);
      setConsentUsage(usageEnabled);
      const onboardingFinished = onboarding === "true";
      setPostHogConsent(onboardingFinished && usageEnabled, onboardingFinished && crashEnabled);
      setOnboardingComplete(onboardingFinished);

      // Load persistent layout state (selection & width)
      const activeItem = await invoke<string | null>("get_preference", { key: "selected_sidebar_item" });
      if (activeItem === "design" && !designSystemAvailable) {
        setSelectedSidebarItem("profile");
      } else if (activeItem === "engines" || activeItem === "global:Engines") {
        // Engines was a rail destination (`engines`), then a tab in Global
        // (`global:Engines`, docs/plans/2026-11-25-ia-engines-into-global.md,
        // T1), and is now the engine lens on Global's own tabs
        // (docs/plans/2026-11-25-ia-global-by-engine.md). Either lands on
        // Global and is written back as `profile`; `selected_engine` is left
        // as it is, so the engine it showed stays picked.
        setSelectedSidebarItem("profile");
        invoke("set_preference", { key: "selected_sidebar_item", value: "profile" }).catch(() => {});
      } else if (activeItem === "discovery") {
        // Discovery was removed (round 50, 2026-11-28); a stored selection
        // lands on Global and is written back as `profile`.
        setSelectedSidebarItem("profile");
        invoke("set_preference", { key: "selected_sidebar_item", value: "profile" }).catch(() => {});
      } else if (activeItem) {
        setSelectedSidebarItem(activeItem);
      }
      setSidebarRestored(true);
      posthogAppLogger.info("hanger renderer initialized", {
        onboarding_state: onboarding === "true" ? "complete" : "incomplete",
      });
      // The engine Global was last seen by; "" is All engines. Checked
      // against the list at render time, not here: the list arrives with the
      // first scan.
      const enginePref = await invoke<string | null>("get_preference", { key: "selected_engine" });
      if (enginePref) setStoredEngine(enginePref);
      const showProjectsPref = await invoke<string | null>("get_preference", { key: "linkmap_show_projects" });
      if (showProjectsPref === "true") {
        setLinkMapShowProjects(true);
      }
      const noticesSeenPref = await invoke<string | null>("get_preference", { key: "linkmap_notices_seen" });
      if (noticesSeenPref) {
        setLinkMapNoticesSeen(noticesSeenPref);
      }
      const widthPref = await invoke<string | null>("get_preference", { key: "sidebar_width" });
      if (widthPref) {
        const w = parseInt(widthPref, 10);
        // Persisted widths from before the 216 floor are clamped up, not honoured.
        if (!isNaN(w)) {
          setSidebarWidth(Math.max(216, Math.min(320, w)));
        }
      }
      const collapsedPref = await invoke<string | null>("get_preference", { key: "sidebar_collapsed" });
      if (collapsedPref === "true") {
        setSidebarCollapsed(true);
      }
      // `theme` supersedes the old boolean `dark_mode` key. A stored dark_mode is
      // only ever written by the old switcher's two buttons, so it records a
      // deliberate choice and outranks the new Auto default.
      const themeStored = await invoke<string | null>("get_preference", { key: "theme" });
      if (themeStored === "light" || themeStored === "dark" || themeStored === "auto") {
        setThemePref(themeStored);
      } else {
        const darkPref = await invoke<string | null>("get_preference", { key: "dark_mode" });
        if (darkPref === "true") {
          setThemePref("dark");
        } else if (darkPref === "false") {
          setThemePref("light");
        }
      }
      const inspectorPref = await invoke<string | null>("get_preference", { key: "inspector_open" });
      if (inspectorPref === "true") {
        setInspectorOpen(true);
      }
      const overviewHiddenPref = await invoke<string | null>("get_preference", { key: "overview_hidden" });
      if (overviewHiddenPref === "true") setOverviewHidden(true);
      const inspectorWidthPref = await invoke<string | null>("get_preference", { key: "inspector_width" });
      if (inspectorWidthPref) {
        const w = parseInt(inspectorWidthPref, 10);
        // The floor is enforced on the way in — persisted widths from before
        // it are clamped up, not honoured. There is no ceiling here any more:
        // a stored width is the user's intent, which may be wider than this
        // window can currently hold, and refitInspectorWidth decides at
        // render time what fits. Clipping it here would lose the intent for
        // good the first time the app opened on a narrow window.
        if (!isNaN(w)) {
          setInspectorWidth(Math.max(INSPECTOR_MIN_WIDTH, w));
        }
      }

      const dirs = await invoke<string[]>("get_linked_directories");
      setLinkedDirectories(dirs);

      // Trigger scan on startup (even if dirs are empty, global agent paths will be scanned)
      if (onboarding === "true") {
        triggerScan();
      } else {
        setInventory(null);
        setLoading(false);
      }
    } catch (err: any) {
      setError(String(err));
      setLoading(false);
    }
  };

  const loadLinkedDirectories = async () => {
    setLoading(true);
    try {
      const dirs = await invoke<string[]>("get_linked_directories");
      setLinkedDirectories(dirs);
      triggerScan();
    } catch (err: any) {
      setError(String(err));
      setLoading(false);
    }
  };

  // The link graph is re-read on entering the view and after every scan —
  // link rows and edge states both move when the scanner runs.
  useEffect(() => {
    if (selectedSidebarItem !== "linkmap") return;
    let cancelled = false;
    invoke<LinkGraph>("link_graph", { focusAssetId: null })
      .then((g) => {
        if (!cancelled) setLinkGraph(g);
      })
      .catch((e) => {
        if (!cancelled) setError(`Could not read the link graph: ${e}`);
      });
    return () => {
      cancelled = true;
    };
  }, [selectedSidebarItem, lastScanAt]);

  const triggerScan = async () => {
    setScanning(true);
    setError(null);
    try {
      await invoke<string>("start_scan");
    } catch (err: any) {
      setError(String(err));
      setScanning(false);
      setLoading(false);
    }
  };

  // The servers Hanger is keeping while they are switched off for an engine
  // that switches by removing them (docs/ipc.md entry 19). No config file
  // declares them, so no other read returns them. Re-read on every scan,
  // after the MCP servers list. The MCP servers list's "Switched off" group
  // reads it.
  const [keptOff, setKeptOff] = useState<KeptOff | null>(null);
  const refreshKeptOff = async () => {
    try {
      setKeptOff(await invoke<KeptOff>("get_kept_off_servers"));
    } catch {
      setKeptOff(null);
    }
  };

  // The skills Hanger is keeping while they are switched off (docs/ipc.md
  // entry 24). Out of the store, no scan finds them. Re-read on every scan,
  // after the kept servers, and at once after every switch. The Skills
  // "Switched off" group reads it.
  const [keptSkills, setKeptSkills] = useState<KeptSkills | null>(null);
  const refreshKeptSkills = async () => {
    try {
      setKeptSkills(await invoke<KeptSkills>("get_kept_skills"));
    } catch {
      setKeptSkills(null);
    }
  };

  // Every engine's context (docs/ipc.md entry 20), the one copy each surface
  // that shows an engine's servers reads: the engine tiles on Global's rows
  // and the picked engine's filter, the MCP server inspector's switches and
  // ⌘K's Switch actions. Prime from the cache on mount, then re-read once per
  // scan, right after the kept servers. The mount result only fills an empty
  // store, so a later scan or switch reply cannot be overwritten by it.
  // A switch's, an Undo's or Measure all's reply replaces that engine's
  // entry at once (`recordContext`). A read that fails keeps what was there.
  const [engineContexts, setEngineContexts] = useState<EngineContext[] | null>(null);
  const refreshEngineContexts = async (onlyIfEmpty = false) => {
    try {
      const reply = await invoke<EngineContext[]>("get_engine_contexts");
      if (Array.isArray(reply)) {
        setEngineContexts((previous) => (onlyIfEmpty && previous !== null ? previous : reply));
      }
    } catch {
      // The contexts stay as they were.
    }
  };
  // Claude Code's skill-listing figure for the overview card's Skills row,
  // read alongside the contexts. A read that fails keeps what was there.
  const [skillBudgets, setSkillBudgets] = useState<SkillBudget[]>([]);
  const refreshSkillBudgets = async () => {
    try {
      const reply = await invoke<SkillBudget[]>("get_skill_budgets");
      if (Array.isArray(reply)) setSkillBudgets(reply);
    } catch {
      // The budgets stay as they were.
    }
  };
  // Every engine CLI's version, sign-in and settings files, read on the same
  // cadence as the contexts (the launch check lands after the mount read, so
  // the scan's end carries it to the card). Only the card's Refresh forces
  // the registry check. A read that fails keeps what was there.
  const [engineStatus, setEngineStatus] = useState<EngineStatusReply | null>(null);
  const [engineStatusRefreshing, setEngineStatusRefreshing] = useState(false);
  // Only the latest call's reply lands, so a slow plain read cannot overwrite
  // a Refresh that began after it.
  const statusRequest = useRef(0);
  const refreshEngineStatus = async (forceCheck = false) => {
    const mine = ++statusRequest.current;
    try {
      const reply = await invoke<EngineStatusReply>("get_engine_status", { forceCheck });
      if (mine === statusRequest.current && reply && Array.isArray(reply.engines)) setEngineStatus(reply);
    } catch {
      // The status stays as it was.
    }
  };
  const forceEngineStatus = async () => {
    setEngineStatusRefreshing(true);
    try {
      await refreshEngineStatus(true);
    } finally {
      setEngineStatusRefreshing(false);
    }
  };
  // `"off"` stops the daily npm request; anything else, including no row, is on.
  const [updateChecksOn, setUpdateChecksOn] = useState(true);
  const chooseUpdateChecks = (on: boolean) => {
    setUpdateChecksOn(on);
    invoke("set_preference", { key: "engine_update_checks", value: on ? "on" : "off" })
      .then(() => refreshEngineStatus())
      .catch(() => {});
  };
  const recordContext = (ctx: EngineContext | null) => {
    if (!ctx) return;
    setEngineContexts((prev) =>
      prev?.some((c) => c.engine_id === ctx.engine_id)
        ? prev.map((c) => (c.engine_id === ctx.engine_id ? ctx : c))
        : [...(prev ?? []), ctx]
    );
  };

  // The inspector column's add form: "Add server" from the MCP servers list
  // head, or "Copy to…" from a registration row (`copyFrom`). It takes the
  // column's place until a row is picked, the screen changes or it is
  // cancelled. The first-cut engines, in the order the form lists them
  // (docs/plans/2026-11-28-card-layout-round.md, P3 addendum).
  const [addPane, setAddPane] = useState<{ copyFrom?: { key: string; name: string }; repository?: { path: string } } | null>(null);
  // The form's "Add to" list is `get_mcp_add_targets`, not the contexts: those
  // exist only for an engine that already declares a server, so a fresh
  // machine could not add its first. Read when the column opens and once per
  // scan, beside the contexts; a read that fails keeps what was there.
  const [addTargets, setAddTargets] = useState<AddTarget[]>([]);
  const [addTargetsFailed, setAddTargetsFailed] = useState(false);
  const refreshAddTargets = async () => {
    try {
      const reply = await invoke<AddTarget[]>("get_mcp_add_targets");
      if (Array.isArray(reply)) setAddTargets(reply);
      setAddTargetsFailed(!Array.isArray(reply));
    } catch {
      // The targets stay as they were.
      setAddTargetsFailed(true);
    }
  };
  const addColumnOpen = addPane !== null;
  useEffect(() => {
    if (addColumnOpen) void refreshAddTargets();
  }, [addColumnOpen]);
  const addEngines: AddEngine[] = addTargets.map((t) => ({
    id: t.engine_id,
    name: t.engine_name,
    engineKey: t.engine_key,
    refused: t.can_add ? undefined : "no_entry_write",
  }));

  // "This repository" offers the same engines, each refused unless a Project
  // row exists (`can_add_in_project`).
  const addEnginesInRepository: AddEngine[] = addTargets.map((t, i) => ({
    ...addEngines[i],
    refused: t.can_add_in_project ? undefined : "no_entry_write",
  }));

  // App's switch state; the repository view runs its own for "Turn off
  // here" (useMcpSwitch's header says why). A switch or an Undo that changed a file rescans,
  // as unlink and deploy do, so the MCP servers list and its counts stay
  // true. A skill switch rescans the same way, and that rescan rebuilds ⌘K's
  // search index from what it finds, so a skill switched off stops turning
  // up in search (docs/plans/2026-11-26-skill-switch.md). It reads the kept
  // servers and the kept skills again at once too: a Claude Code server
  // switched off becomes one, and "Switched off" should not wait for the
  // rescan to say so. Declared after `triggerScan` and before the onboarding
  // returns below, so the hook order never changes when onboarding resolves.
  // A group (the inspector header's switch for every engine) hands each
  // reply's context to `onContext` as it lands, so the rows follow one by
  // one; `onChanged` runs once, after the group.
  // Moves on every change a switch or Recent changes made, so the open Recent
  // changes sheet reads its list again.
  const [changedTick, setChangedTick] = useState(0);
  const onSwitchChanged = () => {
    setChangedTick((n) => n + 1);
    triggerScan();
    void refreshKeptOff();
    void refreshKeptSkills();
  };
  const mcpSwitch = useMcpSwitch({ onChanged: onSwitchChanged, onContext: recordContext });

  // `gh skill`: the store's gh-installed skills, search, preview, install,
  // update and Undo. Every write rescans once through the same `onChanged`
  // a switch uses, and the kept list follows an install's Undo.
  const ghSkills = useGhSkills({
    onChanged: () => {
      triggerScan();
      void refreshKeptSkills();
    },
    scannedAt: lastScanAt,
  });
  // One notice at a time: whichever wrote last replaces the other.
  useEffect(() => {
    if (ghSkills.notice) mcpSwitch.dismiss();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ghSkills.notice]);
  useEffect(() => {
    if (mcpSwitch.notice) ghSkills.dismiss();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [mcpSwitch.notice]);
  // What engines have asked Hanger to change through its MCP server and
  // nobody has decided (P1 Task 6), polled while the window is visible. A
  // decision goes through the one switch state, then asks again at once so
  // the decided proposal leaves the band without waiting for the next poll.
  const { pending: waitingProposals, refresh: refreshProposals } = useMcpProposals();
  const decideProposal = (p: Preview, approve: boolean) => {
    void mcpSwitch.decideProposal(p, approve).then(refreshProposals);
  };
  const proposalBusy = (id: string) => mcpSwitch.busyKeys.has(busyKeyOf("proposals", id));

  // What the Agent panel draws names with and decides through: the inventory
  // and engine list this component already holds and the one proposals poll
  // above. Ids in an answer are the backend's store keys.
  const agentHost = {
    resolveAsset: (id: string) => {
      const tool = inventory?.tools.find((t) => t.id === id);
      if (tool) return { name: tool.name, kind: "server" as const };
      const file: [{ name: string; path: string }[] | undefined, "skill" | "rule" | "subagent"][] = [
        [inventory?.skills, "skill"],
        [inventory?.rules, "rule"],
        [inventory?.subagents, "subagent"],
      ];
      for (const [list, kind] of file) {
        const hit = list?.find((a) => a.path === id);
        if (hit) return { name: hit.name, kind };
      }
      return null;
    },
    resolveEngine: (id: string) => {
      const e = engineContexts?.find((c) => c.engine_id === id);
      return e ? { name: e.engine_name } : null;
    },
    pending: waitingProposals,
    onDecide: decideProposal,
    isBusy: proposalBusy,
  };
  // "Ask about {name}" in ⌘K: the pick's own route to the asset, then the Agent tab.
  const [pendingAgentAsk, setPendingAgentAsk] = useState(false);

  // The engine Global is seen by (docs/plans/2026-11-25-ia-global-by-engine.md).
  // The overview card lists the engines `get_engine_contexts` lists: every engine that
  // declares an MCP server, then one whose servers Hanger is keeping off and
  // that declares none (P8). The selection is the stored
  // `selected_engine` when it is in that list, otherwise All engines (`null`),
  // so a stale preference never filters by an engine the list cannot show.
  // Persisted on every pick, All engines as "" (Q2).
  const [storedEngine, setStoredEngine] = useState<string | null>(null);
  const engineRows = engineContexts;
  const selectedEngine = engineRows?.find((e) => e.engine_id === storedEngine)?.engine_id ?? null;
  const selectedEngineName = engineRows?.find((e) => e.engine_id === selectedEngine)?.engine_name ?? null;
  const selectEngine = (engineId: string | null) => {
    setStoredEngine(engineId);
    invoke("set_preference", { key: "selected_engine", value: engineId ?? "" }).catch(() => {});
  };

  // Until the first read of the contexts lands, no tile switches and ⌘K
  // offers no Switch action.
  const listedContexts = engineContexts ?? [];

  // Where ProfilePane puts the overview card's button (the amendment to
  // docs/plans/2026-11-26-overview-card.md: portals, not a lifted hook).
  // The pane keeps the figures, the card and its state; App owns the place.
  // `capSlot` is an empty span in the content cap, on Global only.
  const [capSlot, setCapSlot] = useState<HTMLElement | null>(null);

  /** The servers a query names that Hanger can switch, at most eight. Each
   *  runs the switch the Engines pane's own button would, with the same
   *  request (`switchRequestFor`), after closing the palette. One whose name
   *  is the query, in any case, is `exact`, and the palette then lists the
   *  group first (D7 of docs/plans/2026-11-25-ia-engines-into-global.md). */
  const paletteActions = (query: string): PaletteAction[] => {
    return switchableNamed(listedContexts, query)
      .map((target) => ({
        id: `${target.ctx.engine_id}\u0000${target.item.key}`,
        label: paletteActionLabel(target.item.state !== "on", {
          engine: target.ctx.engine_name,
          server: target.item.name,
        }),
        detail: target.ctx.engine_name,
        exact: target.item.name.toLowerCase() === query.toLowerCase(),
        onRun: () => {
          setSearchOpen(false);
          void mcpSwitch.switchServer(switchRequestFor(target)).then(recordContext);
        },
      }))
      .slice(0, 8);
  };

  // Recent changes and Presets have rail items (round 50, 2026-11-28).
  // ⌘K reaches both (Gate L1, Option C, and Gate L2 of
  // docs/plans/2026-11-28-slice4-recent-profiles-plan.md), before the first
  // scan too, since both read Hanger's own files. Found when the label
  // begins with the query or each query word begins a label word.
  // The Presets sheet opens on its save field after "Save preset…", and on
  // its list otherwise.
  const [presetsFocusSave, setPresetsFocusSave] = useState(false);
  const openSheet = (item: "recent" | "presets" | "plugins" | "agent") => {
    handleSelectSidebarItem(item);
    invoke("set_preference", { key: "selected_sidebar_item", value: item }).catch(() => {});
  };
  const openPresets = (to: "save" | "load" | "recent") => {
    if (to === "recent") return openSheet("recent");
    setPresetsFocusSave(to === "save");
    openSheet("presets");
  };
  const goToActions = (query: string): PaletteAction[] => {
    const sheets = [
      { item: "recent" as const, label: RECENT_CHANGES_HEADING },
      { item: "presets" as const, label: PRESETS_HEADING },
    ];
    const ask = askAboutMachineAction(query, () => {
      setSearchOpen(false);
      openSheet("agent");
    });
    const goTo = sheets
      .filter((sheet) => goToFinds(query, sheet.label))
      .map((sheet) => ({
        id: `goto:${sheet.item}`,
        label: sheet.label,
        group: "Go to",
        onRun: () => {
          setSearchOpen(false);
          if (sheet.item === "presets") setPresetsFocusSave(false);
          openSheet(sheet.item);
        },
      }));
    return [...goTo, ...ask];
  };

  /* The category ProfilePane is actually showing. It comes from the sidebar
     item when the rail carries one and from the facet chip otherwise — the
     same either/or `lookingAtTools` reconciles — so the review pill's lines
     follow the tab the way its old count did. */
  const profileActiveCategory = selectedSidebarItem.includes(":")
    ? selectedSidebarItem.split(":")[1]
    : profileCategory;

  const [selectedAsset, setSelectedAsset] = useState<any>(null);
  // A kept server in the inspector (T4 of
  // docs/plans/2026-11-25-ia-engines-into-global.md), by its `stash:` key. It
  // has no inventory asset, so it is a selection of its own, never set with
  // `selectedAsset`. Resolved against the latest `keptOff`: once the server
  // is switched back on and the list no longer holds it, nothing is selected.
  const [selectedKeptKey, setSelectedKeptKey] = useState<string | null>(null);
  // A skill found on GitHub, in the inspector: no inventory asset either, so
  // it is a selection of its own, cleared wherever a kept one is.
  const [selectedGhHit, setSelectedGhHit] = useState<GhSearchHit | null>(null);
  const selectedKept = selectedKeptKey
    ? keptOff?.servers.find((s) => s.key === selectedKeptKey) ?? null
    : null;
  // A kept skill is held by the same key, its `kept-skill:` one, so every
  // place that clears a kept server's selection clears a kept skill's too.
  // Once it is switched back on and the list no longer holds it, nothing is
  // selected.
  const selectedKeptSkill = selectedKeptKey
    ? keptSkills?.skills.find((s) => s.key === selectedKeptKey) ?? null
    : null;
  const selectedGhHitKept = selectedGhHit ? keptSkillFor(keptSkills?.skills, selectedGhHit.name) : null;
  // Where Review put the approval band (Gate G3): at the top of the
  // inspector while it still shows the subject Review opened (a kept key, a
  // registration key, or a skill's path), or under the waiting pill when the
  // inventory didn't hold the item. Forgotten once nothing waits.
  const [proposalBandAt, setProposalBandAt] = useState<{ at: "notice" } | { at: "inspector"; subject: string } | null>(null);
  const waitingCount = waitingProposals?.count ?? 0;
  useEffect(() => {
    if (waitingCount === 0) setProposalBandAt(null);
  }, [waitingCount]);
  const inspectorSubject = selectedKeptKey ?? (selectedAsset ? selectedAsset.id ?? selectedAsset.path : null);
  const bandInInspector =
    waitingCount > 0 && proposalBandAt?.at === "inspector" && proposalBandAt.subject === inspectorSubject;
  const bandInNotice = waitingCount > 0 && proposalBandAt?.at === "notice";
  // What AssetDetail actually read, reported back once its body loads — a
  // skill's own path is the folder holding it, so the cap's Open in
  // editor / Copy path / Reveal act on this when it is known, and on the
  // asset's own path otherwise (before the body has loaded, or for a kind
  // AssetDetail never fetches a body for).
  const [inspectorDocumentPath, setInspectorDocumentPath] = useState<string | null>(null);
  // AssetDetail's own body-load effect keys on `asset.path`; this mirrors
  // that so a stale document path from the PREVIOUS asset never shows
  // through while the new one's body is still loading (or never loads —
  // an Agent has no file, and `onDocumentPath` is never called for one).
  useEffect(() => {
    setInspectorDocumentPath(null);
  }, [selectedAsset?.path]);

  // `editor_app` absence is what triggers the first-use picker; no second
  // "have we asked" flag is needed — that is one fewer thing to keep
  // consistent with the preference itself.
  const [chosenEditor, setChosenEditor] = useState<string | null>(null);
  const [detectedEditors, setDetectedEditors] = useState<DetectedEditor[]>([]);
  const [pickerFor, setPickerFor] = useState<{ name: string; path: string } | null>(null);
  const [editorNotice, setEditorNotice] = useState<string | null>(null);
  // Every editor in the backend's table, installed or not. `detect_editors`
  // returns only the installed ones, so this second command is what makes
  // "Choose an app…" able to accept an editor the user installed after
  // launch, without duplicating the backend's table in TypeScript.
  const [knownEditorNames, setKnownEditorNames] = useState<Set<string>>(new Set());

  useEffect(() => {
    invoke<string | null>("get_preference", { key: "editor_app" })
      .then((v) => setChosenEditor(v ?? null))
      .catch(() => {});
  }, []);

  useEffect(() => {
    invoke<string[]>("known_editor_names")
      .then((names) => setKnownEditorNames(new Set(names)))
      .catch(() => {});
  }, []);

  // Settings' own Editor row needs the detected list too, refreshed on open
  // so it reflects an app installed since launch. `?? []` guards a command
  // that resolves rather than rejects with nothing (a test double, or a
  // backend hiccup) from handing EditorSetting a null `editors.length`.
  useEffect(() => {
    if (!showSettingsModal) return;
    invoke<DetectedEditor[]>("detect_editors")
      .then((found) => setDetectedEditors(found ?? []))
      .catch(() => {});
  }, [showSettingsModal]);

  // Shared by the steady-state open (the cap's plain click, every open after
  // the first) and applyEditorChoice's first-use/Option-picker open — a
  // whole-branch review found three duplicated lines of this between them
  // (Tasks 5 and 7), and the steady-state copy had also dropped the
  // `.then` entirely, discarding a genuine `{ok:false}` on the most common
  // path through this code. Clears any stale notice at the start of every
  // attempt: a fresh attempt is "the user acting again", one of the two
  // points a notice stops being true (the other is `onCancel`/dismissal on
  // the toast itself, and success below).
  const attemptOpen = async (target: string, name: string) => {
    setEditorNotice(null);
    const result = await openInEditor(target, name);
    if (!result.ok) {
      setEditorNotice(
        result.reason === "missing"
          ? `Hanger couldn't find ${target}.`
          : `Hanger couldn't open ${target} in ${name}.`
      );
    }
  };

  const applyEditorChoice = (name: string, remember: boolean, target: string) => {
    setPickerFor(null);
    if (remember) {
      setChosenEditor(name);
      invoke("set_preference", { key: "editor_app", value: name }).catch(() => {});
    }
    // Settings has no asset in hand -- choosing there sets the default and
    // opens nothing. Only the picker, which is opened against a specific
    // asset, has a target to launch.
    if (!target) return;
    attemptOpen(target, name);
  };

  const chooseOtherApp = async () => {
    const target = pickerFor?.path ?? "";
    // Mirrors the checkbox default just below (`defaultRemember={!chosenEditor}`
    // on the EditorPicker): when this fires from the picker's editors-empty
    // branch, where no checkbox is even rendered to ask, it still has to obey
    // the same first-use-remembers / Option-route-doesn't split — hard-coding
    // true here silently overrode a deliberately unticked Option route. Settings'
    // own "Choose an app…" (pickerFor null, no target) has no route to follow;
    // it is always setting the default, so it always remembers.
    const remember = pickerFor ? !chosenEditor : true;
    const picked = await open({
      title: "Choose an app",
      directory: false,
      filters: [{ name: "Applications", extensions: ["app"] }],
    });
    if (typeof picked !== "string") return;
    const name = picked.split("/").pop()?.replace(/\.app$/, "") ?? "";
    if (!knownEditorNames.has(name)) {
      setPickerFor(null);
      setEditorNotice(`Hanger can't open assets in ${name} yet.`);
      return;
    }
    applyEditorChoice(name, remember, target);
  };

  /* Ask what is running the first time the user looks at Tools, and never
     before. Failure is silent on purpose: running state enriches the view,
     and a profile that refused to render because the process table could not
     be read would be a worse outcome than one without pids. */
  /* Three ways in, because the category has two owners. The sidebar encodes it
     in selectedSidebarItem; the facet chip keeps it inside ProfilePane and
     reports it through onCategoryChange. Watching only the first two meant
     clicking "MCP servers" fetched nothing and the banner stayed invisible
     until an individual server was opened — seen in the running app, not in
     any test, because a test hands the pane its props directly. */
  const lookingAtTools =
    selectedSidebarItem.endsWith(":Tools") ||
    selectedAsset?.category === "Tools" ||
    profileCategory === "Tools";
  const refreshMcpProcesses = () => {
    if (mcpProcessesInFlight.current) return;
    mcpProcessesInFlight.current = true;
    invoke<ProcessMatch[]>("get_mcp_processes")
      .then(setMcpProcesses)
      /* `null`, not `[]`. An empty array is an assertion — nothing on this
         machine is running — and a failed scan has not earned it. Recording
         one closed the question for the rest of the session: the app believed
         it had an answer, never asked again, and every panel thereafter
         reported a running server as idle. A failure leaves the question
         open. */
      .catch(() => setMcpProcesses(null))
      .finally(() => {
        mcpProcessesInFlight.current = false;
      });
  };

  /* Ask while the question is open. `mcpProcesses !== null` is a real answer,
     including an empty one, and re-asking for it would pay for a read of the
     process table to learn what is already known. */
  const needMcpProcesses = lookingAtTools && mcpProcesses === null;
  useEffect(() => {
    if (needMcpProcesses) refreshMcpProcesses();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [needMcpProcesses]);

  /* And take a fresh reading whenever a server's panel is opened, however
     recent the last one was. The snapshot used to be fetched once for the life
     of the process, so a server a host started at 4pm read as stopped all
     afternoon — and opening its panel was the exact moment Hanger would decide
     starting a second copy was safe. `cached_probe` now confirms against the
     live process table before spawning, so this is no longer the only thing
     standing between a stale reading and a killed session, but the panel still
     states what is running and should not be stating this morning's answer. */
  const openMcpAssetKey =
    selectedAsset?.category === "Tools" ? (selectedAsset.id ?? selectedAsset.path ?? "") : null;
  useEffect(() => {
    if (openMcpAssetKey === null) return;
    refreshMcpProcesses();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [openMcpAssetKey]);

  // Maps individual asset row clicks to detail Flyout opening
  const handleSelectAsset = (
    asset: { id?: string; name: string; category: "Skills" | "Agents" | "Tools" | "Rules" | "Subagents"; path: string },
    // The screen the selection belongs to. A pick from the search palette
    // switches screens in the same tick, so the state read here would still
    // be the old one; the palette passes the target explicitly.
    screen: string = selectedSidebarItem,
    // "click" for a row tap, "search" for a palette pick — read by ListRow
    // (via SelectionOriginContext) to decide how the picked row lands.
    origin: SelectionOrigin = "click"
  ) => {
    setSelectionOrigin(origin);
    setSelectedKeptKey(null);
    setSelectedGhHit(null);
    // Tapping a row means "inspect this" — open the panel straight away
    // rather than requiring the toolbar toggle first.
    if (!inspectorOpen) {
      setInspectorOpen(true);
      invoke("set_preference", { key: "inspector_open", value: "true" }).catch(() => {});
    }
    let fullAsset: any = null;
    if (asset.category === "Skills") {
      fullAsset = inventory?.skills.find((s) => s.path === asset.path);
    } else if (asset.category === "Tools") {
      // Resolve the exact registration. Matching on config_path returned the
      // FIRST server in the file, so nine of the ten in ~/.claude.json opened
      // the wrong server's detail.
      fullAsset = asset.id
        ? inventory?.tools.find((t) => registrationKey(t) === asset.id)
        : inventory?.tools.find((t) => t.config_path === asset.path);
    } else if (asset.category === "Rules") {
      fullAsset = inventory?.rules.find((r) => r.path === asset.path);
    } else if (asset.category === "Subagents") {
      fullAsset = inventory?.subagents.find((sa) => sa.path === asset.path);
    }

    if (fullAsset) {
      setSelectedAsset(buildDetailAsset(asset, fullAsset));
    } else {
      setSelectedAsset(asset);
    }

    if (screen.startsWith("/")) {
      setSelectedBubble({
        type: "project",
        id: screen,
        name: screen.split("/").pop() || screen,
      });
    } else if (screen === "profile") {
      const agentId = fullAsset?.scope?.Global?.agent || fullAsset?.scope?.Project?.agent || (fullAsset as any)?.owning_agent;
      
      if (asset.category === "Agents") {
        const agent = inventory?.agents.find((a) => a.global_config_path === asset.path || a.name === asset.name);
        const actualAgentId = agent?.id || asset.path;
        const actualAgentName = agent?.name || asset.name;
        setSelectedBubble({
          type: "agent",
          id: actualAgentId,
          name: actualAgentName,
        });
      } else if (agentId) {
        const agentName = inventory?.agents.find((a) => a.id === agentId)?.name || agentId;
        setSelectedBubble({
          type: "agent",
          id: agentId,
          name: agentName,
        });
      }
    }
  };

  const handleSelectSidebarItem = (item: string) => {
    if (item !== selectedSidebarItem) {
      setSelectedAsset(null);
      setSelectedBubble(null);
      setSelectedKeptKey(null);
      setSelectedGhHit(null);
    }
    setSelectedSidebarItem(item);
  };

  /** Global seen by one engine: from an engine name in the MCP server
   *  inspector and in a kept server's. Within Global it keeps the tab and the
   *  inspector's subject, as a tab change does (Karthik, 2026-08-27); from
   *  anywhere else it is a change of screen, to Global. */
  const openEngine = (engineId: string) => {
    selectEngine(engineId);
    if (!isGlobalItem(selectedSidebarItem)) {
      handleSelectSidebarItem("profile");
      invoke("set_preference", { key: "selected_sidebar_item", value: "profile" }).catch(() => {});
    }
  };

  /** A kept server in the inspector, from a "Switched off" row: a selection
   *  like a row's, on the same screen, opening the inspector as a row tap
   *  does. */
  const selectKept = (key: string) => {
    setSelectedAsset(null);
    setSelectedBubble(null);
    setSelectedGhHit(null);
    setSelectedKeptKey(key);
    if (!inspectorOpen) {
      setInspectorOpen(true);
      invoke("set_preference", { key: "inspector_open", value: "true" }).catch(() => {});
    }
  };

  /** Opens the inspector on the add form (a copy when `copyFrom` is given). */
  const openAddPane = (copyFrom?: { key: string; name: string }) => {
    setAddPane({ copyFrom });
    revealInspector();
  };

  /** From a repository's view: the same form, with "Save in". */
  const openAddPaneIn = (path: string) => {
    setAddPane({ repository: { path } });
    revealInspector();
  };

  const revealInspector = () => {
    if (!inspectorOpen) {
      setInspectorOpen(true);
      invoke("set_preference", { key: "inspector_open", value: "true" }).catch(() => {});
    }
  };

  /** A result of Find on GitHub in the inspector: a selection like a kept
   *  skill's, opening the inspector as a row tap does. */
  const selectGhHit = (hit: GhSearchHit) => {
    setSelectedAsset(null);
    setSelectedBubble(null);
    setSelectedKeptKey(null);
    setSelectedGhHit(hit);
    revealInspector();
  };

  // A row picked, or another screen, ends the form: the column goes back to a subject.
  useEffect(() => {
    setAddPane(null);
  }, [selectedAsset, selectedKeptKey, selectedBubble, selectedSidebarItem]);

  /** The docked overview card's button: hide or show it, saved. */
  const toggleOverviewHidden = () => {
    const next = !overviewHidden;
    setOverviewHidden(next);
    invoke("set_preference", { key: "overview_hidden", value: String(next) }).catch(() => {});
  };

  /* Esc on Global or a repository clears what the inspector is showing
     (round 14 q4 ruled Global only; Q4 of
     docs/plans/2026-11-27-repo-view-parity.md, Answers 4, added
     repositories). Whatever else uses Esc marks it handled with
     preventDefault, and this skips those: a menu, a popover, the search
     palette, a tip, the overview popover. They run first however the
     listeners were added. The primitives take Esc in the capture phase on
     window, the overview popover (Base UI's) in the bubble phase on
     document, and this one in the bubble phase on window, the last stop a
     key event makes. */
  const inspectorHasSubject =
    selectedAsset !== null || selectedBubble !== null || selectedKeptKey !== null || selectedGhHit !== null;
  useEffect(() => {
    const onRepo = selectedSidebarItem.startsWith("/") || selectedSidebarItem.startsWith("~");
    if (!(isGlobalItem(selectedSidebarItem) || onRepo) || !inspectorOpen || !inspectorHasSubject) return;
    const onKeyDown = (e: KeyboardEvent) => {
      // Esc typed into a field is the field's (search, rename), not a
      // request to drop the subject.
      if (e.key !== "Escape" || e.defaultPrevented || isTextEntryTarget(e.target)) return;
      setSelectedAsset(null);
      setSelectedBubble(null);
      setSelectedKeptKey(null);
      setSelectedGhHit(null);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [selectedSidebarItem, inspectorOpen, inspectorHasSubject]);

  /** "Show it" on a kept server some config file still declares: the
   *  declared server's own inspector, opened as its MCP row opens it. Found
   *  in the inventory by name (`declaredNamed`); none found, no link. */
  const declaredOfKept =
    selectedKept?.also_declared && inventory ? declaredNamed(inventory.tools, selectedKept.name) : null;
  const showDeclared = declaredOfKept
    ? () =>
        handleSelectAsset({
          id: registrationKey(declaredOfKept),
          name: declaredOfKept.name,
          category: "Tools",
          path: declaredOfKept.config_path,
        })
    : undefined;

  /** A palette hit: go where it lives, then open it, exactly as a row
   *  click would. A tool hit opens its server; the detail lists the tools. */
  /** A run about an asset needs the backend's annotation for it (agent/run.rs `scope_for`), so
   *  the Agent tab and the palette's "Ask about" are offered only where one exists. */
  const hasAnnotation = (assetId: string) => annotations?.some((a) => a.asset_path === annotationKey(assetId)) ?? false;

  const openSearchHit = (hit: SearchHit) => {
    setSearchOpen(false);
    const target = landAsPick(hit.place);
    if (hit.kind === "server" || hit.kind === "mcp_tool") {
      handleSelectAsset({ id: hit.id, name: hit.server ?? hit.name, category: "Tools", path: hit.path }, target, "search");
      return;
    }
    const category = hit.kind === "skill" ? "Skills" : hit.kind === "rule" ? "Rules" : "Subagents";
    handleSelectAsset({ name: hit.name, category, path: hit.path }, target, "search");
  };

  /** Where a palette pick lands, and Review too: the screen a hit's place
   *  names ("global" is Global), from any screen. Returns that screen. */
  const landAsPick = (place: string): string => {
    const target = place === "global" ? "profile" : place;
    if (target !== selectedSidebarItem) {
      handleSelectSidebarItem(target);
      invoke("set_preference", { key: "selected_sidebar_item", value: target }).catch(() => {});
    }
    // A palette pick always lands on the asset's primary tab, even when the
    // inspector already remembers a "details" tab from an earlier asset on
    // this same screen — the nonce ticks ahead of the selection so Flyout's
    // reset effect fires whether or not the picked asset itself changes.
    setLandingNonce((n) => n + 1);
    return target;
  };

  /** Review on the waiting pill and in ⌘K (Gate G3): the oldest proposal's
   *  item in its own inspector, by the palette's route (`landAsPick`, origin
   *  "search"), with the band at the top. A kept item is on Global. The band
   *  goes under the pill instead when the inventory doesn't hold the item. */
  const reviewProposals = () => {
    const oldest = waitingProposals?.proposals[0];
    if (!oldest) return;
    const place = proposalPlace(oldest, {
      contexts: listedContexts,
      tools: inventory?.tools ?? [],
      skills: inventory?.skills ?? [],
      keptSkills: keptSkills?.skills ?? [],
    });
    if (!place) {
      setProposalBandAt({ at: "notice" });
      return;
    }
    if (place.kind === "kept") {
      landAsPick("global");
      setSelectionOrigin("search");
      selectKept(place.key);
      setProposalBandAt({ at: "inspector", subject: place.key });
      return;
    }
    const target = landAsPick(place.place);
    if (place.kind === "tool") {
      handleSelectAsset({ id: place.key, name: place.name, category: "Tools", path: place.path }, target, "search");
      setProposalBandAt({ at: "inspector", subject: place.key });
    } else {
      handleSelectAsset({ name: place.name, category: "Skills", path: place.path }, target, "search");
      setProposalBandAt({ at: "inspector", subject: place.path });
    }
  };

  /** Home, by ruling (Karthik, 2026-08-15): the hanger mark, the rail's
   *  machine button and the crumb's "My machine" all land on
   *  My machine › Global, from any inner screen or repository. */
  const goToGlobal = () => {
    handleSelectSidebarItem("profile");
    invoke("set_preference", { key: "selected_sidebar_item", value: "profile" }).catch(() => {});
  };

  // The one place the resolved appearance reaches the DOM, whether it came from
  // an explicit pick or from the OS by way of Auto.
  useEffect(() => {
    document.documentElement.classList.toggle("dark", darkMode);
    // index.html's 1px window edge line reads this attribute once the app has
    // resolved its theme; before mount it falls back to the system guess.
    document.documentElement.dataset.appearance = darkMode ? "dark" : "light";
    // The window's vibrancy material reads the NSWindow appearance, not the CSS
    // class, so the same pick has to reach both. Absent Tauri internals (tests,
    // a plain browser) there is no window to theme.
    if ("__TAURI_INTERNALS__" in window) {
      getCurrentWindow()
        .setTheme(darkMode ? "dark" : "light")
        .catch(() => {});
    }
  }, [darkMode]);

  if (onboardingComplete === null) {
    return (
      <div className="min-h-screen bg-page flex items-center justify-center font-sans">
        <Disc3Icon size={32} active className="text-ink-2" />
      </div>
    );
  }

  if (onboardingComplete === false) {
    return (
      <div className="min-h-screen bg-page flex items-center justify-center font-sans p-4 relative overflow-hidden transition-colors duration-press">
        {/* Step 1: Welcome Screen */}
        {onboardingStep === 1 && (
          <div className="w-full max-w-md bg-plane border border-line rounded-plane p-8 flex flex-col gap-6 text-center animate-drop">
            <div className="flex flex-col items-center gap-2">
              <div className="w-14 h-14 rounded-pill bg-fill flex items-center justify-center text-on-fill mx-auto select-none">
                <ShieldCheckIcon size={24} />
              </div>
              <h2 className="text-display font-medium tracking-[-0.5px] text-ink-1 text-balance">Welcome to Hanger</h2>
              <p className="text-small text-ink-2 leading-[1.65]">
                Local-first developer asset manager. Scans, links, and manages agent capabilities across your machine.
              </p>
            </div>
            <button
              onClick={() => setOnboardingStep(2)}
              className="px-6 h-[30px] rounded-pill bg-fill text-on-fill text-small font-medium transition-transform duration-press ease-spring active:scale-[0.96] cursor-pointer text-center w-fit mx-auto mt-2"
            >
              Get started
            </button>
          </div>
        )}

        {/* Step 2: Privacy & Telemetry Consent */}
        {onboardingStep === 2 && (
          <div className="w-full max-w-md bg-plane border border-line rounded-plane p-8 flex flex-col gap-5 animate-drop">
            <div className="flex flex-col gap-1.5 border-b border-line pb-3.5">
              <h2 className="text-lg-app font-medium tracking-[-0.3px] text-ink-1">Privacy & telemetry consent</h2>
              <p className="text-small text-ink-2 leading-[1.65]">
                Hanger is local-first. Scanned AI asset code, parameters, and prompt files stay exclusively on your local machine.
              </p>
            </div>

            <div className="flex flex-col gap-3">
              <label className="flex items-center justify-between text-small text-ink-2 select-none cursor-pointer bg-page border border-line p-3 rounded-inner hover:border-line-2 transition-colors duration-hover">
                <div className="flex flex-col">
                  <span className="font-medium text-ink-1">Enable crash reporting</span>
                  <span className="text-micro text-ink-3">Send anonymised error traces.</span>
                </div>
                <input
                  type="checkbox"
                  checked={consentCrash}
                  onChange={(e) => setConsentCrash(e.target.checked)}
                  className="w-4 h-4 accent-[var(--fill)] cursor-pointer"
                />
              </label>

              <label className="flex items-center justify-between text-small text-ink-2 select-none cursor-pointer bg-page border border-line p-3 rounded-inner hover:border-line-2 transition-colors duration-hover">
                <div className="flex flex-col">
                  <span className="font-medium text-ink-1">Enable usage analytics</span>
                  <span className="text-micro text-ink-3">Share anonymised feature usage events.</span>
                </div>
                <input
                  type="checkbox"
                  checked={consentUsage}
                  onChange={(e) => setConsentUsage(e.target.checked)}
                  className="w-4 h-4 accent-[var(--fill)] cursor-pointer"
                />
              </label>
            </div>

            <button
              onClick={async () => {
                await invoke("set_preference", { key: "consent_crash", value: consentCrash ? "true" : "false" });
                await invoke("set_preference", { key: "consent_usage", value: consentUsage ? "true" : "false" });
                await invoke("set_preference", { key: "onboarding_complete", value: "true" });
                setPostHogConsent(consentUsage, consentCrash);
                setOnboardingComplete(true);
                setSelectedSidebarItem("profile");
                await invoke("set_preference", { key: "selected_sidebar_item", value: "profile" });
                triggerScan();
              }}
              className="w-full h-[30px] rounded-pill bg-fill text-on-fill text-small font-medium transition-transform duration-press ease-spring active:scale-[0.96] cursor-pointer text-center mt-2"
            >
              Continue
            </button>
          </div>
        )}
      </div>
    );
  }

  // Toolbar control voice: quiet 27px pills, tonal tint when pressed.
  // shrink-0 on every variant: the sidebar cap deliberately overflows its
  // 56px rail when collapsed (below), and without it the flex squeeze that
  // overflow depends on falls through to the icon and shrinks the glyph
  // itself rather than just letting the button overflow.
  const tbBtnClass =
    "relative h-[27px] w-[27px] rounded-pill inline-flex items-center justify-center shrink-0 text-ink-2 hover:bg-plane-2 hover:text-ink-1 transition-colors duration-hover ease-spring cursor-pointer";
  // On the plane the toggle is a plain glyph — the plane already reads as a
  // chrome zone, so hover tints with --tint-plane and pressed adds nothing.
  const tbBtnPlaneClass =
    "relative h-[27px] min-w-[27px] px-2 rounded-pill inline-flex items-center justify-center shrink-0 text-ink-2 hover:bg-tint-plane hover:text-ink-1 transition-colors duration-hover ease-spring cursor-pointer";

  // Window dragging: each cap row takes onCapMouseDown/onCapMouseUp
  // (windowDrag.ts), so a press anywhere in the strip — empty space, the
  // crumb, the inspector cap's title — moves the window, through
  // start_window_drag, which drags with the press cached natively as it
  // arrived (window_drag.rs). Buttons, links, form fields, tabindex and the
  // eight interactive ARIA roles drag.js lists still refuse; anything else that
  // must not drag — the finding popover is role="dialog" — opts out with
  // data-tauri-drag-region="false". Tauri's own `data-tauri-drag-region`
  // drag is not used: on macOS it asked for the drag too late, and most drags
  // did nothing (Karthik, 2026-11-28: "patchy"; cap_window_drag.test.tsx).

  // The inspector column resizes as one surface regardless of which body it
  // is showing. There is no ceiling: the drag resists at main-content's own
  // floor and snaps past it into the expanded state, and back out again.
  // inspectorLayout.ts owns every rule; this only wires the pointer to it.
  const handleInspectorResizeStart = (e: React.MouseEvent) => {
    e.preventDefault();
    // The room a drag has is fixed for its duration — the window is not being
    // resized while the mouse is down — so it is measured once, here, rather
    // than read from state that the drag itself is about to invalidate.
    // The pointer leaves this 6px strip almost at once, so the fact that a
    // drag is running has to live somewhere the whole document can see: the
    // cursor must stay `col-resize` and text must stop selecting until the
    // mouse comes up. Same mechanism the source list already uses
    // (the source list did the same until its width transition went, 2026-08-29).
    document.body.setAttribute("data-resizing-inspector", "");
    const dragRoom = measureRoom();
    // The width the pointer is asking for is its distance from the window's
    // right edge: the aside is the last flow child of a `w-screen` row, so
    // the panel's right edge IS the window's. `inspectorWidth` is now an
    // intent that may exceed what is rendered, and while expanded it is not
    // the rendered width at all, so a delta from it would start the drag
    // from the wrong place.
    const askedFor = (ev: MouseEvent) => window.innerWidth - ev.clientX;
    // A click on the handle that never moved is not a resize, and must not
    // be treated as one: `inspectorWidth` is an intent that may be wider
    // than what currently fits, so recomputing from the pointer would
    // overwrite it with the resist width and persist that — the remembered
    // width would never come back when the window widened again.
    let moved = false;
    const onMove = (ev: MouseEvent) => {
      moved = true;
      const fit = resolveInspectorDrag(askedFor(ev), dragRoom);
      setInspectorWidth(fit.width);
      setInspectorExpanded(fit.expanded);
    };
    const onUp = (ev: MouseEvent) => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      // Before the early return, not after: a press that never moved still
      // ends a drag, and leaving the mark set would strand the whole document
      // in resize-cursor mode with selection disabled.
      document.body.removeAttribute("data-resizing-inspector");
      if (!moved) return;
      const fit = resolveInspectorDrag(askedFor(ev), dragRoom);
      setInspectorWidth(fit.width);
      setInspectorExpanded(fit.expanded);
      // The width only. The expanded state is a per-session zoom and stays
      // unpersisted, exactly as the cap's Expand button leaves it.
      invoke("set_preference", { key: "inspector_width", value: String(fit.width) }).catch(() => {});
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  // One derivation feeds the rail badge, the review filter list and the pane,
  // so the three can never disagree about what needs a decision.
  const review = deriveReviewIssues(inventory, engineStatus?.engines);
  /* The repository RepoPane is showing, bound once: it keys both the pane's
     own root and the issues filtered to it (`placeKey`, reviewIssues.ts). */
  const repoPaneRoot = selectedSidebarItem.split(":")[0];
  const reviewShown = review.issues.filter((issue) =>
    matchesIssueFilter(issue, reviewKind, reviewPlace)
  );

  /* The selected asset's own findings, for the cap's chip. A server's `path`
   * is its config file, and a typical `~/.claude.json` declares ten servers
   * — matching a Tool by path the way every other category matches (there
   * the path IS the asset) would hand it every neighbour's findings.
   * Karthik's ruling, 2026-08-24: a Tool matches by registration identity
   * and by its own name (for a duplicate-registration issue), never by the
   * file it shares with other servers.
   */
  const assetFindings = selectedAsset
    ? issuesForAsset(
        review,
        selectedAsset.category === "Tools"
          ? { registrationKeys: selectedAsset.id ? [selectedAsset.id] : [], serverName: selectedAsset.name }
          : { path: selectedAsset.path }
      )
    : null;

  /* The cap's own identity slice of `selectedAsset` — `null` when nothing is
   * selected, or when the selection is an Agent: `IssueCategory` (and so
   * the cap) has no representation for one, since an Agent is a folder
   * layout the scan inferred, not a harness asset with a link state or
   * findings.
   */
  /* A kept server is an MCP server on Global with no file: the cap names its
   * kind and place and offers nothing to open, copy, reveal or link. */
  /* A kept skill is a skill on Global with no folder in the store: the same,
   * with its own kind. */
  // The listed gh skill whose folder is the selected store skill's, which is
  // what earns the inspector an Update (or the line for why not).
  const ghSkillOfSelected = selectedAsset
    ? ghSkills.skills.find((s) => s.path === selectedAsset.path) ?? null
    : null;
  const capAsset: InspectorCapAsset | null =
    selectedAsset && selectedAsset.category !== "Agents"
      ? { category: selectedAsset.category }
      : selectedKept
      ? { category: "Tools" }
      : selectedKeptSkill || selectedGhHit
      ? { category: "Skills" }
      : null;
  const capPlace = selectedAsset
    ? provenanceOf(selectedAsset, inventory).place
    : selectedKept || selectedKeptSkill
    ? "Global"
    : selectedGhHit
    ? "GitHub"
    : "";

  // The document AssetDetail actually read, once known — a skill's own path
  // is the folder holding it. Falls back to the asset's own path before the
  // body has loaded, and for a Tool, whose detail view is McpServerDetail,
  // not AssetDetail, and never reports a document path back up.
  const inspectorShownPath = inspectorDocumentPath ?? selectedAsset?.path ?? "";

  // Moved, not copied: the same category exclusion Flyout.tsx's own link
  // button already applies (neither an Agent nor a Subagent has anywhere to
  // be linked) — mirrored here because the control itself moved to the cap.
  const onLinkForCap =
    selectedAsset && selectedAsset.category !== "Agents" && selectedAsset.category !== "Subagents"
      ? () => handleLinkAsset(selectedAsset)
      : undefined;
  // The asset's own path, not the document the inspector happens to be
  // showing: for a skill those differ (folder vs SKILL.md), and for a tool
  // the stored path is a registration key, not a path at all.
  const openTargetForCap = selectedAsset ? assetOpenTarget(selectedAsset) : "";
  // The one route to an editor: the chosen one, or the picker on first use.
  // Both the cap's Open and the MCP panel's Open config come through here —
  // that panel used to call `openPath` with no app, so a config file went to
  // whatever owns `.json` while its own asset went to the chosen editor
  // (Karthik, 2026-08-30). `label` is only what the picker says it is opening.
  const openInChosenEditor = async (target: string, label: string) => {
    if (chosenEditor) {
      await attemptOpen(target, chosenEditor);
      return;
    }
    const found = await invoke<DetectedEditor[]>("detect_editors").catch(() => []);
    setDetectedEditors(found ?? []);
    setPickerFor({ name: label, path: target });
  };
  const onOpenInEditorForCap = selectedAsset
    ? () => openInChosenEditor(openTargetForCap, selectedAsset.name)
    : undefined;
  const onCopyPathForCap = selectedAsset
    ? () => {
        navigator.clipboard?.writeText(inspectorShownPath).catch(() => {});
      }
    : undefined;
  const onRevealForCap = selectedAsset
    ? () => {
        revealItemInDir(parentDirOf(inspectorShownPath)).catch(() => {});
      }
    : undefined;
  /* The route to Needs review, from the inspector cap's chip and from either
     pane's review pill. Nullable because a pill can open on findings that are
     not issues at all — a scan warning has no row to select. */
  const routeToReview = (issue: ReviewIssue | null) => {
    handleSelectSidebarItem("review");
    invoke("set_preference", { key: "selected_sidebar_item", value: "review" }).catch(() => {});
    // Decision 7: the route clears any standing kind/place filter, not just
    // selects the issue — otherwise a filter left over from a previous visit
    // can filter the routed-to issue straight back out of the list.
    setReviewKind(null);
    setReviewPlace(null);
    if (issue) setSelectedIssue(issue);
  };

  // Crumb never shows a filesystem path — folder names only. Global, on any
  // tab, names the engine it is seen by, and no tab id.
  const crumbSegments: string[] =
    selectedSidebarItem === "review"
      ? ["My machine", "Needs review"]
      : isGlobalItem(selectedSidebarItem)
      ? selectedEngineName
        ? ["My machine", "Global", selectedEngineName]
        : ["My machine", "Global"]
      : selectedSidebarItem === "linkmap"
      ? ["My machine", "Link map"]
      : selectedSidebarItem === "recent"
      ? ["My machine", "Recent changes"]
      : selectedSidebarItem === "presets"
      ? ["My machine", "Presets"]
      : selectedSidebarItem === "plugins"
      ? ["My machine", "Plugins"]
      : selectedSidebarItem === "agent"
      ? ["My machine", "Agent"]
      : selectedSidebarItem === "design"
      ? ["Design system"]
      : selectedSidebarItem.includes(":")
      ? [
          "My machine",
          selectedSidebarItem.split(":")[0].split("/").pop() || selectedSidebarItem.split(":")[0],
          selectedSidebarItem.split(":")[1],
        ]
      : ["My machine", selectedSidebarItem.split("/").pop() || selectedSidebarItem];


  /* Which column comes first after the icon rail. The source list already
     draws the sheet's top-left corner and left edge when it is open
     (SourceListShell); when it is not — collapsed, or the link map, which
     has none — <main> leads and draws them, and when <main> is `hidden`
     behind an expanded inspector, the inspector does. One column, never
     two, and never none. */
  /* The screens with no source list: the link map, Recent changes and
     Presets (Gates L1, Option C, and L2 of
     docs/plans/2026-11-28-slice4-recent-profiles-plan.md). */
  const noSourceList = SHEET_SCREENS.has(selectedSidebarItem);
  const mainLeads = noSourceList || sidebarCollapsed;
  const asideLeads = inspectorExpanded && sidebarCollapsed;
  /* Which column ends the window — the lead, mirrored: the inspector
     whenever it renders (beside <main> or expanded over it), otherwise
     <main>. Never the source list; a content column always follows it. */
  const mainTrails = !inspectorRenders;
  /* The sheet: a column's --page ground, starting under the 36px cap (every
     cap's h-9) rather than behind it, with the --line border along its top.
     The column itself paints --sidebar, once; the sheet sits above that
     tint and below the column's content (-z-10 inside the column's own
     `isolate`), so the cap keeps the sidebar's material and nothing paints
     it twice — a full-width band under the columns did, and the double
     tint read as a seam at the rail (2026-08-28). The leading column adds
     the left edge and the 16px corner — the same treatment SourceListShell
     gives the source list — and the trailing column adds the right edge
     and its corner the same way (Karthik, 2026-08-29: "follow the same
     aspect of how we did it before"). That right edge sits on the window's
     last pixel column, where index.html's #win-border already paints the
     1px window line, so along the straight run the two coincide.

     `seam`: the sheet starts one pixel in instead of at the column's edge,
     so that pixel column shows the column's own --sidebar — the band's
     material continuing down from the cap, which is what divides <main>
     from the inspector beside it. It is the same value as the band in
     either theme by construction, and nothing distinct crosses the band:
     a `border-l border-line` on the column ran the full height, through
     the band, in a different colour (Karthik, 2026-08-29: match the
     menubar, and no line apparent on it). Only the inspector beside <main>
     asks for it; a leading or expanded column starts at its own edge. */
  const sheetClass = (leads: boolean, trails: boolean, seam = false) =>
    `absolute ${seam ? "left-px" : "left-0"} right-0 top-9 bottom-0 -z-10 bg-page border-t border-line ${leads ? "border-l rounded-tl-plane" : ""} ${trails ? "border-r rounded-tr-plane" : ""}`;

  return (
    // Provides the origin of the current selection — a row click vs. a
    // search-palette pick — down to ListRow, which lands the two
    // differently (Karthik's ruling, 2026-08-29). Wraps the whole shell:
    // Provider adds no DOM node of its own, so this touches no layout class.
    <SelectionOriginContext.Provider value={selectionOrigin}>
    <div className="h-screen w-screen text-ink-1 flex font-sans transition-colors duration-press overflow-hidden">
      {/* ══ Left column: rail + source list share one plane and carry their
          own 40px cap, so the column edge runs uninterrupted top to bottom.
          The native traffic lights overlay the first ~66px of the cap
          (trafficLightPosition in tauri.conf.json); the cap leads with a
          spacer rather than drawing lights of its own. The cap's contents
          keep their position when the source list collapses, overflowing the
          56px rail on purpose — the toggle must stay reachable to reopen. */}
      <div
        data-rail-column
        /* No width transition. It animated the collapse over 240ms while the
           sheet's corner changed owner at t=0, so the corner popped off the
           rail, travelled with <main>'s edge and popped back — and every frame
           re-laid out the content column (~230ms of renderer CPU per toggle,
           measured 2026-08-29). Instant: one state change, one layout, the
           corner never leaves the rail. Karthik's ruling, 2026-08-29. */
        className="shrink-0 h-full bg-sidebar flex flex-col min-h-0"
        style={{
          width:
            56 +
            (!noSourceList && !sidebarCollapsed
              ? sidebarWidth
              : 0),
        }}
      >
        {/* z-40: collapsed, the toggle overflows over the content column's
            cap (z-30); without winning the stack, clicks on it would start a
            window drag instead of reopening the sidebar. The cap stretches to
            the column so the whole 40px band drags; its contents overflow the
            56px rail when collapsed. */}
        <div onMouseDown={onCapMouseDown} onMouseUp={onCapMouseUp} className="relative z-40 h-9 shrink-0 flex items-center select-none">
          <div className="w-[76px] shrink-0" aria-hidden="true" />
          {!noSourceList && (
            <Tooltip label="Toggle sidebar  ⌘⌥S" placement="bottom">
              <button onClick={toggleSidebar} aria-label="Toggle sidebar" className={tbBtnPlaneClass}>
                <PanelLeftIcon size={16} aria-hidden="true" />
              </button>
            </Tooltip>
          )}
          {/* The breadcrumb lives here, in the band, after the toggle — not in
              <main>'s header — so it has one position whether the source
              list is open or closed (Karthik, 2026-08-28: "the menubar is a
              separate entity"; crumb_in_band.test.tsx). Two gaps, both
              measured on a live window rather than derived (native traffic
              lights are not in the DOM):

              Every view but the link map: nothing between the toggle and the
              crumb — the toggle's 32px box ends at 108 and the crumb's ink
              starts at 109.5 (measured at 2x: x=219), ~9.5pt after the
              icon's ink, within 2pt of the clearance the icon gets after
              the lights.

              Link map: the toggle is gated out, so the crumb clears the
              lights itself. 8px after the 76px spacer puts its ink at 84 —
              ~11.5pt past the green dot, exactly where `pl-[28px]` from
              <main>'s edge landed it before the move.

              Not rendered while the inspector is expanded: <main> is hidden
              and the inspector's cap carries the selected asset's identity
              at this same spot (`leadingColumn`, InspectorCap). */}
          {!inspectorExpanded && (
            <div
              className={`flex items-center gap-[7px] font-flex text-small text-ink-3 whitespace-nowrap shrink-0 ${
                noSourceList ? "pl-2" : ""
              }`}
            >
              {crumbSegments.map((segment, idx) =>
                idx === crumbSegments.length - 1 ? (
                  <b key={segment} className="font-medium text-ink-1">
                    {segment}
                  </b>
                ) : (
                  <span key={segment} className="flex items-center gap-[7px]">
                    {segment === "My machine" ? (
                      /* relative: lifts the button above the cap's drag
                         overlay; the rest of the crumb stays draggable. */
                      <button
                        onClick={goToGlobal}
                        className="relative cursor-pointer hover:text-ink-1 transition-colors duration-hover ease-spring"
                      >
                        {segment}
                      </button>
                    ) : segment === "Global" && idx === 1 && isGlobalItem(selectedSidebarItem) ? (
                      /* Global seen by an engine: "Global" goes back to All
                         engines, on the same tab. */
                      <button
                        onClick={() => selectEngine(null)}
                        className="relative cursor-pointer hover:text-ink-1 transition-colors duration-hover ease-spring"
                      >
                        {segment}
                      </button>
                    ) : (
                      <span>{segment}</span>
                    )}
                    <span>›</span>
                  </span>
                )
              )}
            </div>
          )}
        </div>
        <div className="flex-1 flex min-h-0">
        <IconRail
          active={
            selectedSidebarItem === "review"
              ? "review"
              : selectedSidebarItem === "linkmap"
              ? "linkmap"
              : selectedSidebarItem === "recent"
              ? "recent"
              : selectedSidebarItem === "presets"
              ? "presets"
              : selectedSidebarItem === "plugins"
              ? "plugins"
              : selectedSidebarItem === "agent"
              ? "agent"
              : selectedSidebarItem === "design"
              ? "design"
              : "machine"
          }
          needsReviewCount={review.counts.total}
          onSelectMachine={goToGlobal}
          onSelectLinkMap={() => {
            handleSelectSidebarItem("linkmap");
            invoke("set_preference", { key: "selected_sidebar_item", value: "linkmap" }).catch(() => {});
          }}
          onSelectReview={() => {
            handleSelectSidebarItem("review");
            invoke("set_preference", { key: "selected_sidebar_item", value: "review" }).catch(() => {});
          }}
          onSelectRecent={() => openSheet("recent")}
          onSelectPresets={() => {
            setPresetsFocusSave(false);
            openSheet("presets");
          }}
          onSelectPlugins={() => openSheet("plugins")}
          onSelectAgent={() => openSheet("agent")}
          onOpenSearch={() => setSearchOpen(true)}
          onSelectDesign={
            designSystemAvailable
              ? () => {
                  handleSelectSidebarItem("design");
                  invoke("set_preference", { key: "selected_sidebar_item", value: "design" }).catch(() => {});
                }
              : undefined
          }
          onOpenSettings={() => setShowSettingsModal(true)}
        />

        {noSourceList ? null : selectedSidebarItem === "design" ? (
          DesignSystemSidebar && (
            <Suspense fallback={null}>
              <DesignSystemSidebar
                width={sidebarWidth}
                setWidth={setSidebarWidth}
                collapsed={sidebarCollapsed}
                setCollapsed={setSidebarCollapsed}
                section={designSection}
                onSelectSection={setDesignSection}
              />
            </Suspense>
          )
        ) : selectedSidebarItem === "review" ? (
          <ReviewSidebar
            width={sidebarWidth}
            setWidth={setSidebarWidth}
            collapsed={sidebarCollapsed}
            setCollapsed={setSidebarCollapsed}
            counts={review.counts}
            places={review.places}
            kind={reviewKind}
            place={reviewPlace}
            onSelectKind={(kind) => {
              setReviewKind(kind);
              setSelectedIssue(null);
            }}
            onSelectPlace={(place) => {
              setReviewPlace(place);
              setSelectedIssue(null);
            }}
          />
        ) : (
        <Sidebar
          width={sidebarWidth}
          setWidth={setSidebarWidth}
          collapsed={sidebarCollapsed}
          setCollapsed={setSidebarCollapsed}
          selectedItem={selectedSidebarItem}
          setSelectedItem={handleSelectSidebarItem}
          inventory={inventory}
          assetCounts={assetCounts}
          detectedEngines={detectedEngines}
          linkedRepos={linkedDirectories}
          loadLinkedRepos={loadLinkedDirectories}
          onRefreshGlobalCounts={refreshGlobalCounts}
          setError={setError}
          onOpenSearch={() => setSearchOpen(true)}
        />
        )}
        </div>
      </div>

      <main ref={mainRef} className={`${inspectorExpanded ? "hidden" : "flex-1 flex flex-col min-w-0 h-full relative overflow-hidden bg-sidebar isolate"}`}>
        <div data-testid="content-sheet" aria-hidden="true" className={sheetClass(mainLeads, mainTrails)} />
        {/* Content cap: the trailing controls only — the breadcrumb sits in
            the sidebar cap since 2026-08-28, so it does not move with this
            column. A <header> on purpose — it is the content column's banner,
            and the toolbar guards assert against that landmark. */}
        <header onMouseDown={onCapMouseDown} onMouseUp={onCapMouseUp} className="relative h-9 shrink-0 flex items-center gap-2.5 select-none z-30 font-flex">
          <div className="ml-auto flex items-center gap-1 pr-3">
            {/* The overview button lands here, portalled by ProfilePane on
                Global and by RepoPane on a repository. `contents` keeps the
                slot out of the row's layout. */}
            {(selectedSidebarItem === "profile" ||
              selectedSidebarItem.startsWith("global") ||
              selectedSidebarItem.startsWith("/") ||
              selectedSidebarItem.startsWith("~")) && (
              <span ref={setCapSlot} data-testid="overview-cap-slot" className="contents" />
            )}
            {/* The map view has no inspector column — its detail card lives
                on the canvas — so its toolbar slot holds Rescan instead. */}
            {selectedSidebarItem === "linkmap" ? (
              <>
                {/* How old the graph is, beside the control that refreshes
                    it — the same stamp the strip carries on the panes. */}
                <ScanStamp scannedAt={lastScanAt} className="font-flex text-micro text-ink-3 mr-1.5 select-none" />
                <Tooltip label="Rescan" placement="bottom">
                  <button
                    onClick={triggerScan}
                    disabled={loading || scanning}
                    aria-label="Rescan"
                    className={tbBtnClass}
                  >
                    <RotateCcwIcon
                      size={16}
                      active={loading || scanning}
                      aria-hidden="true"
                    />
                  </button>
                </Tooltip>
              </>
            ) : selectedSidebarItem !== "design" && !SHEET_SCREENS.has(selectedSidebarItem) && !inspectorOpen && (
              // Open, this same control moves into the inspector column's own
              // cap — one toggle, always at the window's trailing edge,
              // rather than a second button appearing beside it.
              <Tooltip label="Toggle inspector" placement="bottom">
                <button
                  onClick={toggleInspector}
                  aria-label="Toggle inspector"
                  className={tbBtnClass}
                >
                  <PanelRightIcon size={16} aria-hidden="true" />
                </button>
              </Tooltip>
            )}
          </div>
        </header>

          {error && (
            <div className="absolute top-4 left-4 right-4 z-40 p-3.5 rounded-inner border border-line bg-plane text-state-danger flex items-center justify-between text-small animate-drop">
              <div className="flex items-center gap-2 min-w-0">
                <ExclamationTriangleIcon size={16} className="shrink-0" />
                <span className="break-all">{error}</span>
              </div>
              <button
                onClick={() => setError(null)}
                className="w-[27px] h-[27px] rounded-pill grid place-items-center text-ink-3 hover:bg-plane-2 hover:text-ink-1 transition-colors duration-hover cursor-pointer shrink-0"
              >
                <XMarkIcon size={14} />
              </button>
            </div>
          )}

          {/* main-content stops shrinking at MAIN_MIN_WIDTH and scrolls
              sideways instead. Only the panes go inside it: the header above
              stays pinned and keeps the window drag region, and the error
              banner keeps its absolute positioning against <main>. The inner
              column carries the floor as an inline width so the constant in
              inspectorLayout.ts stays the only copy of it. */}
          <div className="flex-1 min-h-0 overflow-x-auto">
            <div className="h-full flex flex-col min-h-0" style={{ minWidth: MAIN_MIN_WIDTH }}>
          {/* Render Active Main Pane */}
          {(selectedSidebarItem === "profile" || selectedSidebarItem.startsWith("global")) && (
            <ProfilePane
              inventory={inventory}
              annotations={annotations}
              rowKeys={rowKeys}
              assetCounts={assetCounts}
              selectedCategory={
                selectedSidebarItem.includes(":")
                  ? (selectedSidebarItem.split(":")[1] as any)
                  : null
              }
              selectedAsset={selectedAsset}
              loading={loading || scanning}
              stateFilter={stateFilter}
              onStateFilterChange={setStateFilter}
              scannedAt={lastScanAt}
              detectedEngines={detectedEngines}
              knownEngines={knownEngines}
              mcpCoverage={mcpCoverage}
              knownEngineLocations={knownEngineLocations}
              onRescan={triggerScan}
              sortField={sortField}
              sortDirection={sortDirection}
              onSortChange={handleSortChange}
              onSelectAsset={handleSelectAsset}
              onLinkAsset={handleLinkAsset}
              onCategoryChange={(c) => {
                setProfileCategory(c);
                // A route that names a tab (`global:<tab>`) would hold the
                // pane on that tab against the click, so a chosen tab hands
                // the choice back to the pane. Not handleSelectSidebarItem:
                // a tab change keeps the inspector's subject.
                if (selectedSidebarItem.startsWith("global:")) {
                  setSelectedSidebarItem("profile");
                  invoke("set_preference", { key: "selected_sidebar_item", value: "profile" }).catch(() => {});
                }
              }}
              issues={review.issues.filter(
                (i) => i.whereKeys.includes("global") && (profileActiveCategory === null || i.category === profileActiveCategory)
              )}
              onReview={routeToReview}
              unaccountedProcesses={unaccountedProcesses(mcpProcesses ?? undefined)}
              mcpServers={mcpServers}
              serverGrouping={serverGrouping}
              serverSort={serverSort}
              onServerGroupingChange={handleServerGroupingChange}
              onServerSortChange={handleServerSortChange}
              keptOff={keptOff}
              onOpenKeptOff={selectKept}
              selectedKeptKey={selectedKept?.key ?? null}
              keptSkills={keptSkills}
              onOpenKeptSkill={selectKept}
              selectedKeptSkillKey={selectedKeptSkill?.key ?? null}
              ghFinder={
                <GhSkillFinder
                  status={ghSkills.status}
                  failure={ghSkills.failure}
                  search={ghSkills.search}
                  selectedKey={selectedGhHit ? ghHitKey(selectedGhHit) : null}
                  onPreview={selectGhHit}
                />
              }
              engineContexts={listedContexts}
              skillBudgets={skillBudgets}
              switcher={mcpSwitch}
              onEngineContext={recordContext}
              onAddServer={() => openAddPane()}
              engineStatus={engineStatus}
              onRefreshEngineStatus={forceEngineStatus}
              engineStatusRefreshing={engineStatusRefreshing}
              onOpenSettingsFile={(path) => void openInChosenEditor(path, path)}
              engines={engineRows}
              selectedEngine={selectedEngine}
              onSelectEngine={selectEngine}
              overviewSlots={{ cap: capSlot }}
              inspectorOpen={inspectorOpen}
              overviewHidden={overviewHidden}
              onToggleOverviewHidden={toggleOverviewHidden}
              onOpenPresets={openPresets}
            />
          )}

          {selectedSidebarItem === "design" && DesignSystemPane && (
            <Suspense fallback={null}>
              <DesignSystemPane section={designSection} />
            </Suspense>
          )}

          {selectedSidebarItem === "linkmap" && (
            <LinkMapPane
              graph={linkGraph}
              loading={loading || scanning}
              showProjects={linkMapShowProjects}
              onToggleProjects={() => {
                setLinkMapShowProjects((v) => {
                  invoke("set_preference", {
                    key: "linkmap_show_projects",
                    value: String(!v),
                  }).catch(() => {});
                  return !v;
                });
              }}
              noticesSeen={linkMapNoticesSeen}
              onNoticesSeen={(signature) => {
                setLinkMapNoticesSeen(signature);
                invoke("set_preference", {
                  key: "linkmap_notices_seen",
                  value: signature,
                }).catch(() => {});
              }}
              onOpenProject={(path) => {
                handleSelectSidebarItem(path);
                invoke("set_preference", { key: "selected_sidebar_item", value: path }).catch(() => {});
              }}
              onShowEngineAssets={(name) => {
                // The engine's scope id, by display name — the precedent at
                // handleSelectAsset's Agents branch. Set AFTER the view
                // switch, which clears the bubble.
                const agent = inventory?.agents.find((a) => a.name === name);
                handleSelectSidebarItem("profile");
                invoke("set_preference", { key: "selected_sidebar_item", value: "profile" }).catch(() => {});
                setSelectedBubble({ type: "agent", id: agent?.id ?? name, name });
                if (!inspectorOpen) {
                  setInspectorOpen(true);
                  invoke("set_preference", { key: "inspector_open", value: "true" }).catch(() => {});
                }
              }}
              onReview={() => {
                handleSelectSidebarItem("review");
                invoke("set_preference", { key: "selected_sidebar_item", value: "review" }).catch(() => {});
              }}
            />
          )}

          {selectedSidebarItem === "recent" && <RecentChangesSheet onChanged={onSwitchChanged} refreshKey={changedTick} />}

          {selectedSidebarItem === "presets" && (
            <PresetsSheet focusSave={presetsFocusSave} onLoad={mcpSwitch.loadProfile} />
          )}

          {selectedSidebarItem === "plugins" && (
            <PluginsSheet
              onChanged={triggerScan}
              otherNotice={ghSkills.notice !== null || mcpSwitch.notice !== null}
              onNotice={() => {
                mcpSwitch.dismiss();
                ghSkills.dismiss();
              }}
            />
          )}

          {selectedSidebarItem === "agent" && (
            <div className="flex-1 min-h-0 overflow-y-auto">
              <div className="px-12 pt-5 pb-4 max-w-[640px]">
                <AgentPanel subject={{ kind: "machine" }} subjectName="My machine" {...agentHost} />
              </div>
            </div>
          )}

          {selectedSidebarItem === "review" && (
            <NeedsReviewPane
              issues={review.issues}
              counts={review.counts}
              kind={reviewKind}
              place={reviewPlace}
              selectedId={selectedIssue?.id ?? null}
              onRescan={triggerScan}
              scanning={loading || scanning}
              scannedAt={lastScanAt}
              onSelectKind={(kind) => {
                setReviewKind(kind);
                setSelectedIssue(null);
              }}
              onSelectPlace={(place) => {
                setReviewPlace(place);
                setSelectedIssue(null);
              }}
              onSelectIssue={(issue) => {
                setSelectedIssue(issue);
                if (!inspectorOpen) {
                  setInspectorOpen(true);
                  invoke("set_preference", { key: "inspector_open", value: "true" }).catch(() => {});
                }
              }}
            />
          )}

          {(selectedSidebarItem.startsWith("/") || selectedSidebarItem.startsWith("~")) && (
            <RepoPane
              /* Keyed by the root, not the sidebar item: a new repository
                 remounts the pane, so its tab and the card's popover reset
                 together; a tab change within one repository does not. */
              key={repoPaneRoot}
              repoPath={repoPaneRoot}
              onAddServer={openAddPaneIn}
              selectedCategory={
                selectedSidebarItem.includes(":")
                  ? (selectedSidebarItem.split(":")[1] as any)
                  : null
              }
              selectedAsset={selectedAsset}
              inventory={inventory}
              assetCounts={repoAssetCountsMap[selectedSidebarItem.split(":")[0]] || null}
              loading={loading || scanning}
              stateFilter={stateFilter}
              onStateFilterChange={setStateFilter}
              scannedAt={lastScanAt}
              sortField={sortField}
              sortDirection={sortDirection}
              onSortChange={handleSortChange}
              onRefresh={triggerScan}
              onSelectAsset={handleSelectAsset}
              onLinkFromProfile={handleLinkFromProfile}
              linkedRepos={linkedDirectories}
              onPromoteCandidates={(candidates) => setPromoteCandidates(candidates)}
              overviewSlots={{ cap: capSlot }}
              inspectorOpen={inspectorOpen}
              overviewHidden={overviewHidden}
              onToggleOverviewHidden={toggleOverviewHidden}
              issues={review.issues.filter((i) => i.whereKeys.includes(repoPaneRoot))}
              onReview={routeToReview}
            />
          )}
            </div>
          </div>

          {/* Scan for Repositories Checklist Modal Overlay */}
          {promoteCandidates && (
            <SidebarScanModal
              isOpen={!!promoteCandidates}
              candidates={promoteCandidates}
              depthCapped={
                inventory?.project_scans
                  .find((p) => p.path === selectedSidebarItem.split(":")[0])
                  ?.parse_warnings.some((w) => w.includes("Scan depth capped")) ?? false
              }
              onClose={() => setPromoteCandidates(null)}
              onLinked={async () => {
                await loadLinkedDirectories();
                // Select newly linked directory if a new one was added
                const dirs = await invoke<string[]>("get_linked_directories");
                if (dirs.length > 0) {
                  const newest = dirs[dirs.length - 1];
                  setSelectedSidebarItem(newest);
                  await invoke("set_preference", { key: "selected_sidebar_item", value: newest });
                }
              }}
            />
          )}
        </main>

      {/* ══ Inspector column: one surface with its own cap regardless of
          which body it is showing. The resize handle spans the whole column
          so every variant sizes the same way. ══ */}
      {inspectorRenders && (
        <aside
          ref={asideRef}
          style={
            inspectorExpanded ? undefined : { width: refitInspectorWidth(inspectorWidth, room) }
          }
          /* No border of its own: the divider beside <main> is the sheet's
             seam (`sheetClass`), and expanded the column's left edge is the
             source list's or the rail's, where nothing divides. */
          className={`shrink-0 h-full min-h-0 bg-sidebar isolate flex flex-col relative ${inspectorExpanded ? "flex-1" : ""}`}
        >
          <div
            data-testid="inspector-sheet"
            aria-hidden="true"
            className={sheetClass(asideLeads, /* the inspector always ends the window */ true, /* seam */ !inspectorExpanded)}
          />
          {/* Rendered in both states on purpose: expanded, the panel already
              starts at the main column's left edge, so the handle sits where
              it always did and is the way back out of the expanded state.
              It starts under the band (top-9), as the source list's does, so
              its hover and press paint never cross the cap. */}
          <div
            data-testid="inspector-resize-handle"
            onMouseDown={handleInspectorResizeStart}
            className="absolute top-9 bottom-0 left-0 w-1.5 cursor-col-resize hover:bg-line-2 active:bg-ink-3 z-10 transition-colors duration-hover"
          />
          {/* The window drag region for this column, and its height keeps
              the panel aligned with the toolbar beside it — kept exactly as
              it was. What used to sit in it (only the two panel-level
              controls) now carries the selected asset's identity too: a
              kind glyph, an eyebrow, a finding chip, then
              Link to… and the overflow menu, ahead of the same Expand/Hide
              pair. A press anywhere in the row moves the window except on
              those controls (windowDrag.ts). */}
          <div onMouseDown={onCapMouseDown} onMouseUp={onCapMouseUp} className="relative h-9 shrink-0">
            <InspectorCap
              asset={addPane ? null : capAsset}
              title={addPane ? "Add server" : undefined}
              place={capPlace}
              findings={assetFindings ?? { issues: [], count: 0, severity: "warning" }}
              inspectorExpanded={inspectorExpanded}
              /* Expanded, <main> is `hidden` and this column occupies
                 exactly the space <main> had — so with the source list
                 collapsed, the cap inherits the problem <main>'s header
                 solves above, and the same measured 51px answers it. */
              leadingColumn={inspectorExpanded && sidebarCollapsed}
              clampTo={asideRef}
              onLink={onLinkForCap}
              onOpenInEditor={onOpenInEditorForCap}
              chosenEditor={chosenEditor}
              onPickEditor={
                selectedAsset
                  ? async () => {
                      const found = await invoke<DetectedEditor[]>("detect_editors").catch(() => []);
                      setDetectedEditors(found ?? []);
                      setPickerFor({ name: selectedAsset.name, path: openTargetForCap });
                    }
                  : undefined
              }
              onCopyPath={onCopyPathForCap}
              onReveal={onRevealForCap}
              onReview={routeToReview}
              onToggleExpanded={toggleInspectorExpanded}
              onToggleInspector={toggleInspector}
            />
          </div>
          <div className="flex-1 min-h-0 flex flex-col">
            {bandInInspector && waitingProposals && (
              <div className="shrink-0 max-h-[50%] overflow-y-auto scroll-thin mx-[12px] mt-3.5">
                <ProposalBand
                  proposals={waitingProposals.proposals}
                  onDecide={decideProposal}
                  isBusy={proposalBusy}
                  approveLabel={APPROVE}
                  declineLabel={DECLINE}
                />
              </div>
            )}
            {addPane ? (
              <div className="flex-1 min-h-0 overflow-y-auto scroll-thin">
                <AddServerPane
                  engines={addEngines}
                  enginesUnreadable={addTargetsFailed}
                  repository={addPane.repository && { path: addPane.repository.path, engines: addEnginesInRepository }}
                  copyFrom={addPane.copyFrom}
                  onAdded={(reply, engine, server, project) => {
                    mcpSwitch.announceEntry({
                      kind: addPane.copyFrom ? "copied" : "added",
                      engineId: engine.id,
                      engineName: engine.name,
                      serverName: server.name,
                      reply,
                      project,
                    });
                    // A repository's context is not the machine's: the rescan rereads it.
                    if (project === undefined) recordContext(reply.context);
                    setAddPane(null);
                  }}
                  onCancel={() => setAddPane(null)}
                />
              </div>
            ) : selectedSidebarItem === "review" ? (
              <ReviewInspector
                issue={selectedIssue}
                position={selectedIssue ? reviewShown.indexOf(selectedIssue) + 1 : 0}
                outOf={reviewShown.length}
                onSkip={() => {
                  const next = reviewShown[reviewShown.indexOf(selectedIssue as ReviewIssue) + 1];
                  setSelectedIssue(next ?? null);
                }}
              />
            ) : (
              <Flyout
                selectedBubble={selectedBubble}
                selectedAsset={selectedAsset}
                /* The Reach column caps its marks at three to stay inside a
                   100px cell, so the panel is the only place the rest are
                   answerable. A miss resolves to null and the section is
                   omitted — a tool's `path` is its config file, not an asset
                   path, so it will not match and should not. */
                annotation={
                  annotations?.find((a) => a.asset_path === annotationKey(selectedAsset?.path)) ?? null
                }
                mcpProcesses={mcpProcesses}
                initialDeployingAsset={linkingAsset}
                linkPreSelectedRepo={linkPreSelectedRepo}
                onExitLinkFlow={() => {
                  setLinkingAsset(null);
                  setLinkPreSelectedRepo(undefined);
                }}
                inventory={inventory as Inventory}
                linkedProjects={linkedDirectories}
                onRefresh={triggerScan}
                onAssetDocumentPath={setInspectorDocumentPath}
                /* The picker asks by name, and the name here is the config
                   file's own — "Open mcp.json in", not the server's name for
                   a file that is not the server. */
                onOpenConfig={(path) =>
                  openInChosenEditor(path, path.split("/").pop() || path)
                }
                /* The inspector's tab is remembered between assets and
                   forgotten between screens; this is the screen. */
                screen={selectedSidebarItem}
                landingNonce={landingNonce}
                agentHost={agentHost}
                agentAnnotated={hasAnnotation}
                agentAsk={pendingAgentAsk}
                onAgentAskHandled={() => setPendingAgentAsk(false)}
                /* The MCP server panel's switches go through the one switch
                   state, and read App's one copy of the contexts. */
                switcher={mcpSwitch}
                engineContexts={engineContexts ?? undefined}
                /* An engine's name in "Registered in" shows Global seen by
                   it, for any engine the overview card lists, on the tab already
                   open. */
                linkedEngines={engineRows?.map((e) => e.engine_id)}
                onOpenEngine={openEngine}
                keptServer={selectedKept}
                keptSkill={selectedKeptSkill}
                ghHit={selectedGhHit}
                ghBody={
                  selectedGhHit && (
                    <GhSkillPreview
                      hit={selectedGhHit}
                      preview={ghSkills.preview}
                      installing={ghSkills.busy}
                      installed={ghSkills.installedNames.has(selectedGhHit.name)}
                      kept={
                        selectedGhHitKept
                          ? {
                              busy: mcpSwitch.busyKeys.has(busyKeyOf("skills", selectedGhHitKept.key)),
                              onSwitchOn: () =>
                                void mcpSwitch.switchSkill({
                                  key: selectedGhHitKept.key,
                                  skillName: selectedGhHitKept.name,
                                  enabled: true,
                                }),
                            }
                          : undefined
                      }
                      onInstall={() => void ghSkills.install(selectedGhHit.repo, selectedGhHit.name)}
                    />
                  )
                }
                skillUpdate={
                  selectedAsset?.category === "Skills" && ghSkillOfSelected ? (
                    <GhSkillUpdate
                      skill={ghSkillOfSelected}
                      pending={ghSkills.busy}
                      onUpdate={() => void ghSkills.update(ghSkillOfSelected.name)}
                    />
                  ) : null
                }
                /* A store skill switched off from its header: its kept
                   panel takes the skill's place in the inspector. */
                onSkillKept={selectKept}
                onEngineContext={recordContext}
                onCopyServer={openAddPane}
                onShowDeclared={showDeclared}
              />
            )}
          </div>
        </aside>
      )}

      <SearchPalette
        open={searchOpen}
        scannedAt={lastScanAt}
        onClose={() => setSearchOpen(false)}
        onPick={openSearchHit}
        actionsFor={paletteActions}
        scanFreeActionsFor={goToActions}
        hitActionFor={(hit) =>
          annotatedKey(hasAnnotation, hit.id)
            ? askAboutAction(hit, (h) => {
                openSearchHit(h);
                setPendingAgentAsk(true);
              })
            : null
        }
        reviewWaiting={{
          count: waitingCount,
          onRun: () => {
            setSearchOpen(false);
            reviewProposals();
          },
        }}
      />

      {pickerFor && (
        <EditorPicker
          assetName={pickerFor.name}
          editors={detectedEditors}
          onPick={(name, remember) => applyEditorChoice(name, remember, pickerFor.path)}
          onChooseOther={chooseOtherApp}
          onCancel={() => setPickerFor(null)}
          /* First use (no editor chosen yet): ticked, remembering is the
             expected outcome. The Option route (an editor already chosen,
             opened for a one-off elsewhere): unticked, so ticking it is an
             explicit choice to change the default rather than the assumed
             one. Karthik's ruling, 2026-08-29. */
          defaultRemember={!chosenEditor}
        />
      )}

      {/* A launch failure can originate from the cap on any screen, with
          Settings closed -- the common case, since the plain click is the
          steady-state open. The plan had this banner rendered only inside
          the Settings modal's own conditional, so a failure there was never
          seen at all outside Settings. A fixed toast, z above the modal's
          z-[100], is reachable from wherever the app is and stays visible if
          Settings is opened afterward too. */}
      {editorNotice && (
        <div className="fixed inset-x-0 bottom-4 z-[110] flex justify-center px-4 pointer-events-none font-sans">
          <div className="w-full max-w-md flex items-start gap-2 pointer-events-auto animate-rise">
            <div className="flex-1 min-w-0">
              <DisclosureBanner variant="info" summary={editorNotice}>
                <span className={captionClass}>
                  Choose a different editor in Settings, or reveal it in Finder instead.
                </span>
              </DisclosureBanner>
            </div>
            <button
              type="button"
              aria-label="Dismiss"
              onClick={() => setEditorNotice(null)}
              className="w-[27px] h-[27px] shrink-0 rounded-pill grid place-items-center text-ink-3 hover:text-ink-1 hover:bg-plane-2 transition-colors duration-hover ease-spring cursor-pointer"
            >
              <XMarkIcon size={14} />
            </button>
          </div>
        </div>
      )}

      {/* Settings Modal Overlay */}
      {showSettingsModal && (
        <div className="fixed inset-0 z-[100] flex items-center justify-center bg-scrim p-4 animate-fade-in font-sans">
          <div className="w-full max-w-md bg-page border border-line rounded-plane p-[18px] flex flex-col gap-4 animate-drop">
            <div className="flex justify-between items-center border-b border-line pb-3">
              <h3 className="text-base-app font-medium text-ink-1 flex items-center gap-2">
                <GlobeAltIcon size={16} className="text-ink-2" />
                Hanger Settings & Maintenance
              </h3>
              <button
                onClick={() => {
                  setShowSettingsModal(false);
                  setSettingsError(null);
                  setSettingsNotice(null);
                  setPendingImportPath(null);
                }}
                className="w-[27px] h-[27px] rounded-pill grid place-items-center text-ink-3 hover:text-ink-1 hover:bg-plane-2 transition-colors duration-hover ease-spring cursor-pointer"
              >
                <XMarkIcon size={14} />
              </button>
            </div>

            <p className="text-small text-ink-3 leading-[1.65]">
              Export Hanger's local configurations, classifications, target-memory links, and drift checksums to a portable JSON backup file, or restore them atomically.
            </p>

            {settingsError && (
              <div className="p-2.5 rounded-inner bg-plane text-state-danger border border-line text-small leading-normal font-mono break-all animate-fade-in">
                {settingsError}
              </div>
            )}

            {settingsNotice && (
              <div className="p-2.5 rounded-inner bg-plane text-state-success border border-line text-small leading-normal animate-fade-in">
                {settingsNotice}
              </div>
            )}

            <div className="flex flex-col gap-3 mt-2">
              <button
                onClick={async () => {
                  setSettingsError(null);
                  setSettingsNotice(null);
                  try {
                    const exportPath = await save({
                      title: "Export Hanger Settings",
                      filters: [{ name: "JSON Backup", extensions: ["json"] }]
                    });
                    if (exportPath) {
                      await invoke("export_preferences", { targetPath: exportPath });
                      setSettingsNotice(`Settings exported to ${exportPath}`);
                    }
                  } catch (err: any) {
                    setSettingsError(`Export failed: ${err}`);
                  }
                }}
                className="w-full h-[30px] px-4 rounded-pill bg-fill text-on-fill font-medium text-small text-center cursor-pointer transition-transform duration-press ease-spring active:scale-[0.96]"
              >
                Export Settings to JSON...
              </button>

              {pendingImportPath && (
                <div
                  data-testid="import-confirm"
                  className="p-2.5 rounded-inner bg-plane border border-line text-small leading-normal flex flex-col gap-2 animate-fade-in"
                >
                  <span className="text-state-danger">
                    Importing {pendingImportPath.split("/").pop()} overwrites classifications, target mappings, and checksums. The import is local and atomic.
                  </span>
                  <div className="flex items-center gap-2">
                    <button
                      onClick={async () => {
                        setSettingsError(null);
                        try {
                          await invoke("import_preferences", { sourcePath: pendingImportPath });
                          setPendingImportPath(null);
                          setSettingsNotice("Settings imported — rescanning.");
                          triggerScan();
                        } catch (err: any) {
                          setPendingImportPath(null);
                          setSettingsError(`Import failed: ${err}`);
                        }
                      }}
                      className="h-[27px] px-3 rounded-pill bg-fill text-on-fill font-medium text-small cursor-pointer transition-transform duration-press ease-spring active:scale-[0.96]"
                    >
                      Confirm Import
                    </button>
                    <button
                      onClick={() => setPendingImportPath(null)}
                      className="h-[27px] px-3 rounded-pill border border-line-2 text-ink-2 hover:text-ink-1 hover:bg-plane-2 font-medium text-small cursor-pointer transition-colors duration-hover ease-spring"
                    >
                      Cancel
                    </button>
                  </div>
                </div>
              )}

              <button
                onClick={async () => {
                  setSettingsError(null);
                  setSettingsNotice(null);
                  try {
                    const importPath = await open({
                      title: "Import Hanger Settings",
                      multiple: false,
                      filters: [{ name: "JSON Backup", extensions: ["json"] }]
                    });
                    if (importPath && typeof importPath === "string") {
                      setPendingImportPath(importPath);
                    }
                  } catch (err: any) {
                    setSettingsError(`Import failed: ${err}`);
                  }
                }}
                className="w-full h-[30px] px-4 rounded-pill border border-line-2 hover:bg-plane-2 text-ink-2 hover:text-ink-1 font-medium text-small text-center cursor-pointer transition-colors duration-hover ease-spring"
              >
                Import Settings from JSON...
              </button>

              <div className="border-t border-line pt-4 mt-2 flex flex-col gap-3">
                <span className="text-micro font-medium uppercase tracking-[.06em] text-ink-3 font-flex">
                  Appearance
                </span>
                <div className="flex gap-1.5 w-full" role="group" aria-label="Theme colour">
                  {THEME_OPTIONS.map(({ value, label, Icon }) => (
                    <button
                      key={value}
                      // Reflects the preference, not the painted result, so Auto
                      // reads as chosen even while it is resolving to dark.
                      aria-pressed={themePref === value}
                      onClick={() => applyTheme(value)}
                      className={
                        themePref === value
                          ? "flex-1 h-[30px] rounded-pill border border-transparent bg-tint text-tint-ink font-medium text-small font-flex cursor-pointer transition-colors duration-nav ease-spring inline-flex items-center justify-center gap-1.5"
                          : "flex-1 h-[30px] rounded-pill border border-line-2 text-ink-2 text-small font-flex cursor-pointer transition-colors duration-nav ease-spring hover:bg-plane-2 inline-flex items-center justify-center gap-1.5"
                      }
                    >
                      <Icon size={13} />
                      {label}
                    </button>
                  ))}
                </div>
              </div>

              <EditorSetting
                editors={detectedEditors}
                chosen={chosenEditor}
                onChoose={(name) => {
                  setChosenEditor(name);
                  invoke("set_preference", { key: "editor_app", value: name }).catch(() => {});
                }}
                onChooseOther={chooseOtherApp}
              />

              <div className="border-t border-line pt-4 mt-2 flex flex-col gap-3">
                <span className="text-micro font-medium tracking-[.06em] text-ink-3 font-flex">{UPDATE_CHECKS_LABEL}</span>
                <div className="flex gap-1.5" role="group" aria-label={UPDATE_CHECKS_LABEL}>
                  {([true, false] as const).map((on) => (
                    <button
                      key={String(on)}
                      type="button"
                      aria-pressed={updateChecksOn === on}
                      onClick={() => chooseUpdateChecks(on)}
                      className={
                        updateChecksOn === on
                          ? "h-[30px] px-3 rounded-pill border border-transparent bg-tint text-tint-ink font-medium text-small font-flex cursor-pointer transition-colors duration-nav ease-spring inline-flex items-center justify-center gap-1.5"
                          : "h-[30px] px-3 rounded-pill border border-line-2 text-ink-2 text-small font-flex cursor-pointer transition-colors duration-nav ease-spring hover:bg-plane-2 inline-flex items-center justify-center gap-1.5"
                      }
                    >
                      {on ? "On" : "Off"}
                    </button>
                  ))}
                </div>
                <p className={captionClass}>{UPDATE_CHECKS_DESCRIPTION}</p>
              </div>

              <div className="border-t border-line pt-4 mt-2 flex flex-col gap-3">
                <span className="text-micro font-medium uppercase tracking-[.06em] text-ink-3 font-flex">
                  Telemetry & Analytics Consent
                </span>
                <div className="flex flex-col gap-2.5">
                  <label className="flex items-center justify-between text-small text-ink-2 select-none cursor-pointer">
                    <span>Enable Crash Reporting</span>
                    <input
                      type="checkbox"
                      checked={consentCrash}
                      onChange={async (e) => {
                        const val = e.target.checked;
                        setConsentCrash(val);
                        setPostHogConsent(consentUsage, val);
                        await invoke("set_preference", { key: "consent_crash", value: val ? "true" : "false" });
                      }}
                      className="w-4 h-4 accent-[var(--fill)] cursor-pointer"
                    />
                  </label>
                  <label className="flex items-center justify-between text-small text-ink-2 select-none cursor-pointer">
                    <span>Enable Usage Analytics</span>
                    <input
                      type="checkbox"
                      checked={consentUsage}
                      onChange={async (e) => {
                        const val = e.target.checked;
                        setConsentUsage(val);
                        setPostHogConsent(val, consentCrash);
                        await invoke("set_preference", { key: "consent_usage", value: val ? "true" : "false" });
                      }}
                      className="w-4 h-4 accent-[var(--fill)] cursor-pointer"
                    />
                  </label>
                </div>
              </div>
            </div>
          </div>
        </div>
      )}
      {/* The switch notice belongs to the window, not to a pane: a direct
          child of the root, never inside <main>, which is `hidden` while the
          inspector is expanded. It positions itself (fixed, bottom centre). */}
      <SwitchNotice
        notice={ghSkills.notice ?? mcpSwitch.notice}
        onUndo={() => {
          const g = ghSkills.notice;
          if (!g) void mcpSwitch.undo().then(recordContext);
          else if (g.kind === "done" && g.receiptId) void ghSkills.undo(g.receiptId);
        }}
        onDismiss={ghSkills.notice ? ghSkills.dismiss : mcpSwitch.dismiss}
        waiting={
          <>
            {/* The band lists what the pill counts; stacked over it the pill sat across the pane's own text. */}
            {!bandInNotice && <ProposalPill pending={waitingProposals} onReview={reviewProposals} reviewLabel={REVIEW} />}
            {bandInNotice && waitingProposals && (
              <div className="pointer-events-auto w-full max-w-xl max-h-[50vh] overflow-y-auto scroll-thin p-2 bg-page border border-line rounded-plane shadow-overlay">
                <ProposalBand
                  proposals={waitingProposals.proposals}
                  onDecide={decideProposal}
                  isBusy={proposalBusy}
                  approveLabel={APPROVE}
                  declineLabel={DECLINE}
                />
              </div>
            )}
          </>
        }
      />
    </div>
    </SelectionOriginContext.Provider>
  );
}

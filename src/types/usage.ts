// Replies of the usage commands (`usage::store`, `usage::permissions`).
export interface UsageState {
  counting: boolean;
}

export type PermissionState =
  | "reading"
  | "turned_off"
  | "blocked_by_macos"
  | "blocked"
  | "not_readable"
  | "allowed"
  | "not_checked_yet"
  | "nothing_to_read";

export interface PermissionRow {
  id: "sessions" | "engines" | "repositories";
  state: PermissionState | null;
  paths: string[];
  reveal: string | null;
}

/** `usage::worker::UsageProgress`: what `get_usage_progress` answers and the `usage-progress` event carries (docs/ipc.md
 *  entry 81). `percent` is null between sweeps and in a sweep's first second. */
export interface UsageProgress {
  first_read_done: boolean;
  percent: number | null;
}

/** `usage::show::UsageTarget`: what `get_asset_usage` is asked about (docs/ipc.md entry 78). */
export type UsageTarget = { kind: "asset"; path: string } | { kind: "server"; name: string };

/** `usage::show::AssetUsage`, field for field. */
export type AssetUsage =
  | { state: "off" }
  | { state: "not_read_yet" }
  | { state: "no_calls_held"; engines: string[] }
  | {
      state: "counted";
      since_ms: number | null;
      calls: CallFigures | null;
      engines: EngineLine[];
      preloaded: boolean;
    };

export interface CallFigures {
  total: number;
  by_model: number;
  typed: number;
  sessions: number;
  tools_called: number | null;
  tool_count: number | null;
  last: { ts_ms: number; repo: string | null } | null;
}

export interface EngineLine {
  engine_key: string;
  name: string;
  calls: number | null;
  counts_kind: boolean;
  since_ms: number | null;
  nothing_held: boolean;
  unread: boolean;
}

/** `usage::show::UnusedAssets` (docs/ipc.md entry 79). */
export type UnusedAssets =
  | { state: "off" }
  | { state: "pending" }
  | { state: "blocked" }
  | { state: "short_history"; held_since_ms: number | null }
  | {
      state: "ready";
      since_ms: number;
      paths: string[];
      server_names: string[];
      registrations: string[];
      figures: UnusedFigures;
      tabs: UnusedTabs;
    };

export interface UnusedFigures {
  total: number;
  skills: number;
  servers: number;
  registrations: number;
  subagents: number;
}

/** The line under the chip, tab by tab, keyed as `UnusedFigures` is; both MCP views read `servers`. */
export interface UnusedTabs {
  total: UnusedTab;
  skills: UnusedTab;
  servers: UnusedTab;
  subagents: UnusedTab;
}

export interface UnusedTab {
  engines: string[];
  not_shown: NotShown;
  /** The listed rows' loaders Hanger does not count for their kind, and those rows' names; `null` when none. */
  also: { engines: string[]; names: string[] } | null;
}

export interface NotShown {
  uncounted: number;
  waiting: number;
  newer: number;
}

/** `usage::show::RepoUsage`: a repository card's "Its assets, called here" (docs/ipc.md entry 80). */
export interface RepoUsage {
  since_ms: number;
  /** Engines whose held calls start after `since_ms`, with their own start. */
  later: { name: string; since_ms: number }[];
  /** Engines read and counted now that hold no call yet. */
  nothing_held: string[];
  /** Engines among the rows' counted loaders and callers that Hanger does not read now. */
  unread: string[];
  /** At most four, most calls first. */
  rows: { name: string; calls: number }[];
  /** Engines that load some of the rows and that Hanger does not count for their kind, and those rows' names. */
  also: { engines: string[]; names: string[] } | null;
  /** Another linked repository sits inside this one. */
  nested: boolean;
}

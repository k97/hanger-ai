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
      counted_engines: string[];
      paths: string[];
      server_names: string[];
      registrations: string[];
      figures: UnusedFigures;
      not_shown: NotShown;
    };

export interface UnusedFigures {
  total: number;
  skills: number;
  servers: number;
  registrations: number;
  subagents: number;
}

export interface NotShown {
  uncounted: number;
  waiting: number;
  newer: number;
}

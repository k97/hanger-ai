import type { EngineContext, ReadOnlyReason } from "./engineContext";

/**
 * Mirrors `profiles::ProfileSummary`, `ProfilePlan` and `ProfileLoad`
 * (src-tauri/src/profiles.rs; docs/ipc.md entries 31 to 36), by hand and
 * narrowed: ids carry their prefixes, and a skip's reason is the tagged
 * union serde writes. Every figure is the backend's.
 */

export interface ProfileSummary {
  name: string;
  saved_at_ms: number;
  server_count: number;
}

/** `ProfileError::code()`: what `save_profile`, `delete_profile`,
 *  `preview_profile`, `load_profile` and `undo_profile_load` reject with. */
export type ProfileError = "name_refused" | "already_there" | "not_found" | "unreadable" | "write_failed";

export interface PlannedSwitch {
  engine_id: string;
  engine_name: string;
  /** A `ContextItem.key`. */
  key: string;
  name: string;
  enabled: boolean;
}

export interface Skipped {
  engine_id: string;
  engine_name: string;
  name: string;
  reason: { kind: "not_declared" } | { kind: "read_only"; reason: ReadOnlyReason };
}

export interface ProfilePlan {
  changes: PlannedSwitch[];
  skipped: Skipped[];
  change_count: number;
  already_count: number;
  skipped_count: number;
}

export interface Landed {
  engine_id: string;
  engine_name: string;
  name: string;
  receipt_id: `file:${string}` | `kept:${string}` | `restored:${string}`;
}

export interface LoadFailure {
  engine_id: string;
  engine_name: string;
  name: string;
  /** A `SwitchFailure` code. */
  code: string;
}

export type LoadId = `profile-load:${string}`;

export interface ProfileLoad {
  /** null when nothing landed, or when the record could not be written. */
  load_id: LoadId | null;
  landed: Landed[];
  failed: LoadFailure | null;
  not_attempted_count: number;
  skipped: Skipped[];
  contexts: EngineContext[];
  landed_count: number;
  skipped_count: number;
}

/**
 * Mirrors `recent::RecentChange`, `RecentChanges` and `RecentReply`
 * (src-tauri/src/recent.rs; docs/ipc.md entries 29 to 31), by hand and
 * narrowed: the id's prefix follows the source, because it decides which
 * command takes it (`file:` goes to `undo_recent_change` and
 * `restore_backup`, a kept server's `kept:` to `undo_mcp_switch`, a kept
 * skill's `kept:` to `undo_skill_switch`; a vendor CLI write's `cmd:` goes to
 * no command yet, its Undo waits on `undo_vendor_change`).
 */

interface ChangeFields {
  at_ms: number;
  engine_id: string | null;
  /** The registry's display name. */
  engine_name: string | null;
  /** The server's or skill's name. */
  name: string | null;
  /** A restore is "unknown". */
  direction: "on" | "off" | "unknown";
  via: "switch" | "undo" | "restore";
  /** The sanitised config file; "" for a kept entry. */
  path: string;
  /** A key write under `projects`: the sanitised project path. */
  project: string | null;
  /** A vendor row's verb ("disable", "install"); null for every other row. */
  verb: string | null;
  undoable: boolean;
  /** An install whose Undo set its folder aside: Redo puts it back. Sent only when true. */
  redoable?: true;
  restorable: boolean;
}

export type RecentChange =
  | (ChangeFields & { source: "file" | "key"; id: `file:${string}` })
  | (ChangeFields & { source: "kept_server" | "kept_skill"; id: `kept:${string}` })
  | (ChangeFields & { source: "vendor_cli"; id: `cmd:${string}` });

export interface RecentChanges {
  /** Newest first. */
  changes: RecentChange[];
  /** Counted in Rust. */
  count: number;
}

export interface RecentReply {
  /** The new entry, which undoes the Undo or the restore. */
  receipt_id: `file:${string}`;
  changes: RecentChanges;
}

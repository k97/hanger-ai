import type { SkillSwitchInfo } from "./skillSwitch";

/**
 * The replies of the `gh skill` commands (docs/ipc.md entries 38-43), as
 * `src-tauri/src/vendor_cli/{mod,gh_skill}.rs` serialises them, narrowed to
 * what the producer emits: `get_gh_skills` only ever answers `ready` or
 * `not_signed_in` or one of the two gh-missing states, and every failure
 * arrives as a bare code string, never as text.
 */

export type GhStatus = "ready" | "not_installed" | "no_skill_command" | "not_signed_in";

/** `VendorFailure::code()`: what a rejected command carries. */
export type VendorFailureCode =
  | "not_installed"
  | "refused_value"
  | "not_run"
  | "cli_refused"
  | "unparseable"
  | "already_there"
  | "not_undoable"
  | "not_user_scope"
  | "marketplace_in_use"
  | "ambiguous_name"
  | "not_recorded";

export interface GhSkill {
  name: string;
  /** The skill's folder, which is how an inspector subject finds its row. */
  path: string;
  source_url: string | null;
  version: string | null;
  pinned: boolean;
  switch: SkillSwitchInfo | null;
}

export interface GhSkills {
  status: GhStatus;
  skills: GhSkill[];
  count: number;
}

export interface GhSearchHit {
  name: string;
  repo: string;
  description: string;
  stars: number;
}

export interface GhSearch {
  hits: GhSearchHit[];
  count: number;
}

export interface GhInstalled {
  name: string;
  path: string;
  /** Set when Hanger cannot switch the skill, so the install has no Undo. */
  read_only: SkillSwitchInfo["read_only"];
  receipt_id: string | null;
}

export interface GhUpdated {
  name: string;
  changed: boolean;
  previous_version: string | null;
  receipt_id: string | null;
  /** The receipt has a reverse to run; `false` for a source gh can't reinstall from. */
  undoable: boolean;
}

/** What an install's Undo found, as `undo_vendor_change` replies (`docs/ipc.md` entry 43). */
export interface InstallUndoFound {
  already_gone: boolean;
  changed_since_install: boolean;
  links_removed: number;
  /** Where the folder went, a path under Hanger's data folder; null when nothing moved. */
  backup: string | null;
}

/** What `redo_vendor_change` answers (`docs/ipc.md` entry 72): the skill is back; links the switch could not put back are counted. */
export interface InstallRedone {
  links_restored: number;
  links_not_restored: number;
}

/** The codes `redo_vendor_change` rejects with: `UndoError::code()`. */
export type InstallRedoFailureCode =
  | "not_undoable"
  | "already_there"
  | "changed_since_read"
  | "changed_since_kept"
  | "other_volume"
  | "write_failed"
  | "not_recorded";

export interface UndoReply {
  receipt_id: string | null;
  /** Only an install's Undo: what it found (`docs/ipc.md` entry 43). */
  install?: InstallUndoFound;
}

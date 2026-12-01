/**
 * What the approval commands hand back: `list_mcp_proposals`,
 * `decide_mcp_proposal` and `undo_mcp_proposal` (docs/ipc.md entries 25-27).
 *
 * A hand-written mirror of `mcp_server::approve` (`Preview`, `PreviewTarget`,
 * `Change`, `PendingProposals`) and `mcp_server::proposals` (`Proposal`,
 * `Ask`, `Status`) in the Rust core. Every Rust enum is a union on its serde
 * tag, so no optional field stands in for a variant.
 */

import type { ItemState } from "./engineContext";

/** Unexpired waiting proposals the folder may hold (`proposals.rs`
 *  `MAX_WAITING`): the band lists at most this many. */
export const MAX_WAITING = 5;

/** Where the change lands. `config_path` is sanitised, the home as `~`. */
export type PreviewTarget =
  | { kind: "server"; engine_id: string; engine_name: string; config_path: string }
  | { kind: "skill" }
  /** A preset load. `profile` is its name; both counts are the backend's. */
  | { kind: "profile"; profile: string; change_count: number; skipped_count: number }
  /** A read Hanger's agent asks for (`approve.rs` `PreviewTarget::Read`).
   *  `engine_id` is set for `engine_context` only; `name` is the engine's or the asset's. */
  | { kind: "read"; tool: "engine_context"; engine_id: string }
  | { kind: "read"; tool: "reach"; engine_id: null }
  /** One skill folder going into the global store (`approve.rs` `PreviewTarget::SkillInstall`). `repo` is `owner/name`,
   *  `commit_short` the first 12 characters of the commit Hanger resolved, `engines` the display names of the engines
   *  that read that folder in place. */
  | { kind: "skill_install"; name: string; repo: string; commit_short: string; engines: string[] };

/** One file of an install, as its card lists it (`skill_source::view::InstallFile`): computed by Hanger from the
 *  staged bytes and the tree's mode. A script is a shebang, an executable bit or a script extension. */
export interface InstallFile {
  path: string;
  size: number;
  executable: boolean;
  kind: "text" | "script" | "binary";
  runs_code: boolean;
}

/** How one file of an Update stands against the install record it replaces (`approve.rs` `ChangeStatus`). */
export type FileChangeStatus = "new" | "changed" | "removed" | "unchanged";

/** One file of an Update, by path, with its mark. A `removed` file is the record's and not in the new folder. */
export interface FileChange {
  path: string;
  status: FileChangeStatus;
}

/** What an install's card says besides its files (`approve.rs` `InstallFlag`). */
export type InstallFlag =
  | { type: "preset_keys"; keys: string[] }
  | { type: "name_differs"; name: string }
  | { type: "name_taken"; name: string }
  | { type: "nested_skills"; count: number }
  /** This replaces the person's copy of a skill Hanger installed (an Update). `changes` marks every file of both folders against
   *  the install record, and `local_changes` is true when the folder in the store is no longer what that record installed. */
  | { type: "update"; changes: FileChange[]; local_changes: boolean };

/** `read_install_file`'s answer (docs/ipc.md entry 71): the backend's own counts. `truncated` is true when there is
 *  more than `lines` shows: lines past the 200th, or a line that was cut. */
export interface InstallFileText {
  lines: string[];
  shown_lines: number;
  total_lines: number;
  truncated: boolean;
}

/** What approving would do, as Hanger states it. */
export type Change =
  /** The changed lines, each `- ` or `+ ` and the line. */
  | { type: "lines"; lines: string[] }
  /** A changed line held more than the flag, so none is shown. */
  | { type: "withheld" }
  /** The command Hanger would run, in full. */
  | { type: "command"; argv: string[] }
  | { type: "move_skill" }
  /** Already as asked. */
  | { type: "nothing" }
  /** Hanger can't make the change now; `code` is the switch's. */
  | { type: "unavailable"; code: string }
  /** An install, built from the staged folder: every count is the backend's. The files' text is not here. */
  | {
      type: "install_skill";
      files: InstallFile[];
      file_count: number;
      total_bytes: number;
      runs_code_count: number;
      binary_count: number;
      flags: InstallFlag[];
      query: string | null;
    };

/** One waiting proposal. */
export interface Preview {
  /** A lowercase hyphenated UUID: what `decide_mcp_proposal` takes. */
  id: string;
  at_ms: number;
  expires_at_ms: number;
  /** The engine's display name, from a fixed table, or `Hanger's Agent` for agent mode; `null` for any other client. */
  asked_by: string | null;
  /** It takes back an earlier, approved proposal. */
  undo: boolean;
  /** Through `public_name`; `""` where the key no longer names anything. */
  name: string;
  /** `null` for a change that is not on or off (no P1 verb). For an Undo,
   *  the state it leaves the item in. */
  to: ItemState | null;
  target: PreviewTarget;
  change: Change;
  /** Present only for an add or remove (a copy is an add): the verb of the
   *  ask, and on an Undo's card the verb of the ask it takes back. */
  entry?: "add" | "remove";
}

/** Every waiting proposal, oldest first, with the figure the backend counted. */
export interface PendingProposals {
  proposals: Preview[];
  count: number;
}

/** What was asked. For display only: a server's `key` has the home as `~`. */
export type Ask =
  | { verb: "server"; engine_id: string; key: string; enabled: boolean }
  | { verb: "skill"; key: string; enabled: boolean }
  | { verb: "undo"; of: string }
  | { verb: "apply_profile"; profile: string; everything_else_off: boolean }
  | { verb: "add"; engine_id: string; from_key: string }
  | { verb: "remove"; engine_id: string; key: string }
  | { verb: "add_from_registry"; engine_id: string; registry_name: string; version: string }
  /** An install of one skill folder. `files` is always empty here: the card has them. */
  | {
      verb: "install_skill";
      repo: string;
      repo_id: number;
      commit: string;
      folder: string;
      tree_sha: string;
      staging: string;
      name: string;
      files: [];
      found_by: string | null;
      update_of: string | null;
    };

/**
 * A proposal's state. `stopped_at` is a preset load's: the code of the switch
 * it stopped at, sent only when one failed after others landed.
 */
export type Status =
  | { state: "waiting" }
  /** `receipt_id` null: it was already as asked, and nothing changed. */
  | { state: "applied"; receipt_id: string | null; stopped_at?: string }
  | { state: "undone"; receipt_id: string | null }
  | { state: "declined" }
  | { state: "expired" }
  | { state: "failed"; code: string };

/** `decide_mcp_proposal`'s and `undo_mcp_proposal`'s answer. */
export interface Proposal {
  id: string;
  at_ms: number;
  /** An engine id, or `hanger-agent` for agent mode; never the client's own text. */
  asked_by: string | null;
  ask: Ask;
  status: Status;
}

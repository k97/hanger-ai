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
  | { kind: "skill" };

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
  | { type: "unavailable"; code: string };

/** One waiting proposal. */
export interface Preview {
  /** A lowercase hyphenated UUID: what `decide_mcp_proposal` takes. */
  id: string;
  at_ms: number;
  expires_at_ms: number;
  /** The engine's display name, from a fixed table; `null` for any other client. */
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
  | { verb: "undo"; of: string };

/**
 * A proposal's state. The Rust `Applied` also carries `stopped_at`, which
 * these commands never set and so never send; it is left out.
 */
export type Status =
  | { state: "waiting" }
  /** `receipt_id` null: it was already as asked, and nothing changed. */
  | { state: "applied"; receipt_id: string | null }
  | { state: "undone"; receipt_id: string | null }
  | { state: "declined" }
  | { state: "expired" }
  | { state: "failed"; code: string };

/** `decide_mcp_proposal`'s and `undo_mcp_proposal`'s answer. */
export interface Proposal {
  id: string;
  at_ms: number;
  /** An engine id, never the client's own text. */
  asked_by: string | null;
  ask: Ask;
  status: Status;
}

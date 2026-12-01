/**
 * What the add commands take and the Registry commands hand back:
 * `add_mcp_server`, `check_new_server`, `search_mcp_registry`, `get_mcp_registry_entry` and
 * `get_mcp_server_entry` (docs/ipc.md §49 to §51, §53 and §69; §52, `check_mcp_server_entry`, is retired).
 *
 * A hand-written mirror of `mcp::switch::entry`, `mcp::official_registry` and
 * `mcp::findings`, narrowed to what they emit: a refusal is one of the
 * backend's six codes, never an arbitrary string.
 */

import type { RegistryRefusalCode, SwitchFailure, SwitchReply } from "./engineContext";

export type UrlTransport = "streamable-http" | "sse";

export type Launch =
  | { kind: "command"; command: string; args: string[] }
  | { kind: "url"; url: string; transport: UrlTransport };

/** `key` is what the server sees; `var` is the user's shell variable. Never a value. */
export interface EnvRef {
  key: string;
  var: string;
}

/** `bearer` is allowed only on `Authorization`. */
export interface HeaderRef {
  name: string;
  var: string;
  scheme: "bearer" | "raw";
}

export interface NewServer {
  name: string;
  launch: Launch;
  env: EnvRef[];
  headers: HeaderRef[];
}

/** `get_mcp_server_entry`'s answer: the form's fill, and the names (never the values) of the literals a copy carries. */
export interface EntryFill {
  server: NewServer;
  literal_keys: string[];
}

export interface RegistryResult {
  registry_name: string;
  version: string;
  description: string | null;
  repository_url: string | null;
  /** An ISO 8601 stamp, as the Registry gives it. */
  published_at: string | null;
  /** "npm", "pypi", "remote", or the chosen package's own registry type. */
  kind: string;
  /** Why Hanger can't add this version; `null` when it can. */
  refused: RegistryRefusalCode | null;
}

export interface RegistrySearch {
  results: RegistryResult[];
  next_cursor: string | null;
}

/** What a filled-in form would raise in Needs review. Names a pattern and a key, never the value. */
export interface ConfigFinding {
  check: "plaintext_secret" | "unpinned_package";
  /** The env or header name, the flag, `"userinfo"`, or an unpinned runner. */
  key: string;
  /** The detector's slug. */
  pattern: string;
}

/** One field of the entry the judge refuses: a fixed spelling and an index, never text that was sent. */
export interface FieldProblem {
  /** `name`, `launch`, `env`, `headers`, `env.<i>.key`, `env.<i>.var`, `header.<i>.name` or `header.<i>.var`. */
  field: string;
  code: SwitchFailure;
}

/** What one engine does with the entry at the scope, as the writer would answer it before running anything. */
export type Take = { kind: "ok" } | { kind: "limit"; code: SwitchFailure };

/** A warning on a row the engine can take (`mcp::switch::ops::NOTE_CODES`); a refusal is a `Take`, never this. */
export type VerdictNote = "variable_substituted";

export interface EngineVerdict {
  engine_id: string;
  take: Take;
  /** Always sent, `null` on a limited row; optional here only so a fixture that predates it still reads as "no note". */
  note?: VerdictNote | null;
}

/**
 * `check_new_server`'s answer (docs/ipc.md §69). Codes, field names and engine ids, and a finding's key is
 * the kind of place it was (`arg`, `launch`, `userinfo`, `url-username` or a runner), never text that was sent.
 */
export interface NewServerCheck {
  fields: FieldProblem[];
  findings: ConfigFinding[];
  engines: EngineVerdict[];
}

/** An engine the Add server screen may write to (`get_mcp_add_targets`); what it can take at the scope comes from the verdict. */
export interface AddEngine {
  id: string;
  name: string;
  engineKey: string | null;
}

/**
 * What one engine answered when an add reached it: written (with the reply, which carries the receipt its Undo
 * takes) or refused (with the backend's code). An engine the person did not tick has no outcome.
 */
export type AddOutcome =
  | { status: "added"; engineId: string; engineName: string; reply: SwitchReply }
  | { status: "refused"; engineId: string; engineName: string; code: string };

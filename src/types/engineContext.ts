/**
 * What the switch commands hand back: `get_engine_context`,
 * `get_engine_contexts` (a list of contexts), `set_mcp_server_enabled`,
 * `undo_mcp_switch` and `measure_engine_context`; and
 * `get_kept_off_servers`'s report.
 *
 * A hand-written mirror of `mcp::switch::context` and `mcp::switch::ops` in
 * the Rust core, narrowed to what those modules emit. Where the Rust type
 * could express a state the code never produces, the type here leaves it
 * out, so a fixture cannot be built in a shape the backend never sends.
 *
 * Used by `App.tsx`, `ProfilePane`, `OverviewCard`, `Flyout`,
 * `McpServerDetail`, `EngineReachTiles`, `useMcpSwitch` and the helpers in
 * `utils/` (`switchCopy`, `switchTargets`, `overviewCopy`).
 */

export type ItemState = "on" | "off";

/** Why a server shows its state and no switch. */
export type ReadOnlyReason =
  | "engine_not_confirmed"
  | "per_project_comes_next"
  | "switches_by_name_everywhere"
  | "managed_by_plugin"
  | "managed_by_policy"
  | "runs_on_vendor_servers"
  | "file_unparseable"
  // A project context's (set_mcp_server_enabled with a `project`):
  | "no_per_project_switch"
  | "off_everywhere"
  | "not_opened_here_yet"
  | "needs_trust"
  | "repo_file_tracked";

/**
 * `"local"` arrives only in a project context: that repository's Claude Code
 * local-scope servers, which are read-only. A machine-wide context has none.
 */
export type ItemTier = "global" | "user" | "project" | "local";

/**
 * The probe cache's answer for one server. Both figures are there or neither
 * is: the backend takes them from one cached result.
 *
 * A server that was asked and did not answer is measured, at zero. Only a
 * server nobody has asked is unmeasured.
 */
export type ItemCost =
  | { estimated_tokens: number; tool_count: number }
  | { estimated_tokens: null; tool_count: null };

/** One server, as one engine has it. */
export type ContextItem = {
  /**
   * What `set_mcp_server_enabled` takes. Opaque: `stash:<id>` for a server
   * Hanger is keeping while it is off, otherwise the registration's key.
   */
  key: string;
  name: string;
  tier: ItemTier;
  /** Sanitised by the backend. Empty for a kept server, which is in no file. */
  config_path: string;
  state: ItemState;
  /** `null`: Hanger can switch it. */
  read_only: ReadOnlyReason | null;
} & ItemCost;

/**
 * One engine's servers and the budget they add up to. Every figure is
 * counted by the backend.
 */
export interface EngineContext {
  engine_id: string;
  /**
   * The key the asset annotations use for this engine
   * (`EngineReachInfo.engine_key`): `"claude_code"` where `engine_id` is
   * `"claude-code"`. Compare it exactly. `null` for an id that is no host's.
   */
  engine_key: string | null;
  engine_name: string;
  /**
   * When a switch takes effect: `next_turn` or `next_session`, as the
   * `list_changed` spike observed per engine (the engine matrix, "When a change
   * applies"). `null` where unmeasured, and in every project context.
   */
  applies: string | null;
  /**
   * The engine is switched by server name alone, so one switch covers every
   * server it declares under that name.
   */
  switches_by_name: boolean;
  /**
   * Hanger can add, copy and remove this engine's servers: an
   * `ENTRY_WRITES` row exists for it. Read it; compare no engine id.
   */
  can_add_servers: boolean;
  /** Whether a Project row lets Hanger add to this engine's own file in a repository: engine-level, whatever the repository holds. */
  can_add_servers_in_project: boolean;
  items: ContextItem[];
  /** Items that are on. `on_count + off_count` is the number of items. */
  on_count: number;
  off_count: number;
  /** Items that are on and measured. */
  measured_on_count: number;
  /**
   * The estimates of the on, measured items, with a launch the engine
   * declares twice counted once.
   */
  on_tokens_measured: number;
  /**
   * The headline's figure where the engine has a skills estimate to add:
   * `on_tokens_measured` plus that estimate, summed by the backend. Absent for
   * every engine but Claude Code, in a project context, and when the estimate
   * is unknown. `at_most`: the skills part is an upper bound.
   */
  with_skills?: { tokens: number; at_most: boolean };
}

/**
 * One of Global's engines, as the overview card lists them: an engine's id
 * and the backend's name for it. Every `EngineContext` is one; the list is
 * `get_engine_contexts`'.
 */
export type EngineListEntry = Pick<EngineContext, "engine_id" | "engine_name">;

/**
 * The reply to a switch or an Undo. A switch that found the server already
 * as asked changed nothing, and has no receipt.
 */
export type SwitchReply = { context: EngineContext } & (
  | { receipt_id: string; undoable: true }
  | { receipt_id: null; undoable: false }
);

/**
 * A server Hanger is keeping while it is switched off for Claude Code, from
 * `get_kept_off_servers`. Declared in no file, so it is no row of the MCP
 * servers list and in none of its counts.
 */
export interface KeptOffServer {
  /** What `set_mcp_server_enabled` takes to switch it back on. */
  key: `stash:${string}`;
  name: string;
  engine_id: string;
  engine_name: string;
  /** Sanitised by the backend: `"stdio"`, `"unknown"`, or a bare address. */
  transport: string;
  at_ms: number;
  /**
   * Whether some config file still declares a server of this name, so the
   * MCP servers list already has a row for it.
   */
  also_declared: boolean;
}

/** Every kept server, newest first, with figures counted by the backend. */
export interface KeptOff {
  servers: KeptOffServer[];
  /** The number of servers. */
  count: number;
  /** How many have `also_declared: false`. */
  only_kept_count: number;
}

/**
 * What `set_mcp_server_enabled` and `undo_mcp_switch` reject with: one of
 * these strings and nothing else.
 */
export type SwitchFailure =
  | "not_found"
  | "wrong_engine"
  | "read_only"
  | "unparseable"
  | "changed_since_read"
  | "write_failed"
  | "not_verified"
  | "would_not_come_back"
  | "cli_not_found"
  | "cli_failed"
  | "already_there"
  | "not_undoable"
  | "name_refused"
  | "no_entry_write"
  | "refs_unconfirmed"
  | "env_rename_unsupported"
  | "url_unconfirmed"
  | "url_transport_unsupported"
  | "secret_in_entry"
  | "source_has_values"
  | "launch_mismatch"
  | "url_has_credentials"
  | "url_has_query"
  | "needs_trust"
  | "input_reference"
  | "var_refused"
  | "bearer_not_authorization"
  | "key_refused"
  | "input_too_large";

/** What `search_mcp_registry` and `get_mcp_registry_entry` reject with. */
export type RegistryRefusalCode =
  | "not_active"
  | "not_exact_version"
  | "unsupported_package_type"
  | "not_stdio"
  | "needs_runtime_argument"
  | "nothing_to_run";
export type RegistryErrorCode = "registry_unreachable" | "registry_bad_status" | "registry_unparseable";

/** One engine the add form offers (`get_mcp_add_targets`): every first-cut engine Hanger detects, with or without a server. */
export interface AddTarget {
  engine_id: string;
  engine_name: string;
  engine_key: string;
  /** An `ENTRY_WRITES` row writes this engine's entries at the machine. */
  can_add: boolean;
  /** A `Project` row lets an add go into a repository's own file. */
  can_add_in_project: boolean;
  /** Asked only with a repository: git tracks this engine's file there, or Hanger can't confirm it is safe to write. */
  repo_file_tracked: boolean;
}

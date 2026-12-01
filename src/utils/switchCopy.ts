/**
 * Every string the MCP server switch and the skill switch show, keyed by the
 * backend's codes. The skill switch's lines are at the end of the file.
 *
 * The lines are the naming brief's
 * (`docs/plans/2026-11-24-context-control-naming-brief.md`), verbatim, plus
 * the fallback and the ⌘K label from the "New strings" table of
 * `docs/plans/2026-11-25-context-control-finish.md`. `{engine}`, `{server}`
 * and `{file}` come from the backend; no engine name is written here. One
 * vendor is: `VENDOR_SERVERS_LINE` names Anthropic, because only claude-ai's
 * servers are ever `runs_on_vendor_servers` (`mcp/switch/context.rs`).
 *
 * The failure and reason lines are exhaustive `Record`s over the backend's
 * unions in `../types/engineContext`, so a code added there fails `tsc` until
 * it has a line here.
 */

import type { SwitchFailure, ReadOnlyReason, ItemState, EngineContext, RegistryRefusalCode, RegistryErrorCode } from "../types/engineContext";
import type { SkillReadOnly, SkillSwitchFailure } from "../types/skillSwitch";
import type { RecentChange } from "../types/recentChanges";
import type { VerdictNote } from "../types/newServer";
import type { AllEnginesState } from "./switchTargets";
import type { ProfileError, ProfileLoad, Skipped } from "../types/profiles";
import { countNoun, joinNames } from "./prose";
import { pluginFailureLine, splitPluginId } from "./pluginCopy";

/** `inRepository`: the add is to a repository's own file, so a line that differs by scope takes the repository form. */
type Names = { engine: string; server: string; file?: string; inRepository?: boolean };

/**
 * The path, or the engine's config when none is known: "Codex's config", not
 * "the file" (Q5 of docs/plans/2026-11-25-decisions-round-2.md, approved
 * 2026-11-25). A kept server is in no file, so its `config_path` is empty;
 * the line keeps its wording and names whose config it is. An engine name
 * leads with its own capital, so one form serves mid-sentence and at the
 * start.
 */
function file(n: Names): string {
  return n.file ? n.file : `${n.engine}'s config`;
}

const STATE_LABELS: Record<ItemState, string> = {
  on: "On",
  off: "Off",
};

export function stateLabel(s: ItemState): string {
  return STATE_LABELS[s];
}

const READ_ONLY_LINES: Record<ReadOnlyReason, (n: Names) => string> = {
  engine_not_confirmed: (n) =>
    `Hanger can't switch ${n.engine} servers yet. Nothing has confirmed how ${n.engine} turns one off.`,
  per_project_comes_next: (n) => `Hanger can't switch servers declared in ${file(n)} yet.`,
  switches_by_name_everywhere: (n) =>
    `Declared in a project. ${n.engine}'s switch covers every project, so Hanger leaves this one alone.`,
  managed_by_plugin: () =>
    "Declared by a plugin. A change here would be undone when the plugin updates.",
  managed_by_policy: () => "Set by a managed configuration. Hanger doesn't change managed files.",
  runs_on_vendor_servers: () =>
    "Runs on the vendor's servers. There's nothing on this machine to switch.",
  file_unparseable: (n) => `Hanger can't read ${file(n)}, so it can't switch this server.`,
  // Per-project reasons: docs/plans/2026-11-28-naming-round.md, "P2".
  no_per_project_switch: (n) =>
    `Hanger has no confirmed way to switch ${n.engine}'s servers off for one repository.`,
  off_everywhere: (n) => `${n.server} is off for ${n.engine} everywhere, so there's nothing to turn off here.`,
  not_opened_here_yet: (n) =>
    `${n.engine} hasn't been opened in this repository yet. Open ${n.engine} here once, then try again.`,
  needs_trust: (n) =>
    `${n.engine} doesn't trust this repository yet, so Hanger can't switch its servers here. Trust the folder in ${n.engine} first.`,
  repo_file_tracked: () =>
    "Hanger won't change this repository's settings file. Git tracks it, or Hanger couldn't confirm the file is safe to change.",
};

/** Why a server shows its state and no switch. */
export function readOnlyLine(r: ReadOnlyReason, n: Names): string {
  return READ_ONLY_LINES[r](n);
}

const FAILURE_LINES: Record<SwitchFailure, (n: Names) => string> = {
  changed_since_read: (n) =>
    `${file(n)} changed while Hanger was working. Nothing was written. Try again.`,
  would_not_come_back: (n) =>
    `${n.engine} wouldn't give this server back unchanged, so Hanger left it on. Its own command drops settings it doesn't recognise.`,
  cli_not_found: (n) => `Hanger couldn't find the ${n.engine} command on this machine.`,
  cli_failed: (n) => `${n.engine}'s command didn't make the change. Nothing was lost.`,
  not_verified: (n) =>
    `Hanger couldn't confirm the change, so it kept its copy. Check ${n.engine}'s own list.`,
  already_there: (n) =>
    `${n.server} is already declared for ${n.engine}. Hanger changed nothing and kept its copy.`,
  not_undoable: () => "This can't be undone now. The file has changed since.",
  unparseable: (n) => `Hanger can't read ${file(n)}. Fix it in an editor and try again.`,
  write_failed: () => "Hanger couldn't write the change. The list shows where things stand now.",
  read_only: () => "Hanger can't switch this server.",
  not_found: () => "Hanger can't find that server any more.",
  wrong_engine: (n) => `Hanger can't find that server for ${n.engine}.`,
  name_refused: (n) => `Hanger won't pass this server's name to ${n.engine}'s command.`,
  // Add, remove and copy: docs/plans/2026-11-28-naming-round.md, "P3".
  no_entry_write: (n) =>
    `Hanger can't add or remove ${n.engine} servers yet. It hasn't confirmed how ${n.engine} stores them.`,
  refs_unconfirmed: (n) =>
    `Hanger hasn't confirmed how ${n.engine} reads a shell variable in a server's settings. Add this server in ${n.engine} by hand.`,
  env_rename_unsupported: (n) =>
    `${n.engine} passes a variable under its own name only. Use the same name for both, or add this server in ${n.engine} by hand.`,
  url_unconfirmed: (n) =>
    `Hanger hasn't confirmed how ${n.engine} stores a URL server. Add it in ${n.engine} by hand.`,
  url_transport_unsupported: (n) =>
    `Hanger won't add an SSE server to ${n.engine}. It writes URL servers there over streamable HTTP only.`,
  secret_in_entry: () =>
    "These settings include what looks like a secret. Hanger won't write it. Move the secret into a shell variable and refer to that.",
  source_has_values: (n) =>
    `${n.server} holds values Hanger won't carry over. Add it in ${n.engine} by hand.`,
  launch_mismatch: () =>
    "These settings don't fit this kind of server, or Hanger can't read all of them. Environment variables go on a command server, headers on a URL server. Nothing was written.",
  url_has_credentials: () =>
    "This URL has a username or password in it. Hanger won't write it. Use a header that reads a shell variable instead.",
  url_has_query: () =>
    "This URL ends in a query string or a fragment, which can carry a secret. Hanger won't write it. Take it off the URL, or pass it in a header that reads a shell variable.",
  // A repository add or remove the engine would not read: the same line a switch gets.
  needs_trust: (n) => READ_ONLY_LINES.needs_trust(n),
  input_reference: () =>
    "This server asks for a value when VS Code starts it, and none of the engines Hanger writes to can. Hanger won't copy it. Put the value in a shell variable and refer to that instead.",
  var_refused: () => "A variable name uses letters, digits and underscores, and doesn't start with a digit.",
  bearer_not_authorization: () => "Bearer applies only to the Authorization header.",
  key_refused: () => "A variable or header name in these settings isn't one Hanger will write. Nothing was written.",
  input_too_large: () => "Something in these settings is too long. Nothing was written.",
};

/**
 * What a row that can take the server says beside its tick, for a code that is no refusal
 * (`mcp::switch::ops::NOTE_CODES`, which `addLines.test.ts` holds this table to). Like `ADD_LINES`, it names the
 * engine it is given and quotes nothing the person sent.
 */
export const NOTE_LINES: Record<VerdictNote, (n: Names) => string> = {
  variable_substituted: (n) => `${n.engine} replaces a variable in the command or an argument with its value when it starts the server.`,
};

/**
 * The codes an add or its Undo can refuse with: `SwitchFailure` less the two no add returns
 * (`mcp::switch::ops::ADD_CODES`, which `addLines.test.ts` holds this table to).
 */
export type AddCode = Exclude<SwitchFailure, "wrong_engine" | "source_has_values">;

/**
 * The add screen's own table: one string for each code an add or its Undo can refuse with, read by the row
 * before Add and by the result row alike, through `addLine`. It does not read `FAILURE_LINES`, which is
 * worded for switching ("can't switch", "left it on", "kept its copy"). Each line is true of the code that
 * emits it (docs/plans/2026-12-01-add-server-redesign.md, 4.3), names the engine it is given and no other,
 * and says what Hanger read or confirmed, never what an engine does. No line carries text the person sent.
 */
export const ADD_LINES: Record<AddCode, (n: Names) => string> = {
  // `entry::check` and `plan_add`: the entry or the engine's row, before anything is read.
  name_refused: () =>
    "A name uses lowercase letters, digits, hyphens and underscores, up to 64 characters, and starts with a letter or digit. It can't be constructor or prototype.",
  key_refused: () =>
    "A variable name uses letters, digits and underscores. A header name uses letters, digits and hyphens. This one doesn't.",
  var_refused: () => "A variable name uses letters, digits and underscores, and doesn't start with a digit.",
  secret_in_entry: () =>
    "These settings include what looks like a secret. Hanger won't write it. Move the secret into a shell variable and refer to that.",
  bearer_not_authorization: () => "Bearer applies only to the Authorization header.",
  launch_mismatch: () =>
    "This isn't a command, or an http or https address, in a shape Hanger writes. Variables go on a command server and headers on a URL server. Nothing was written.",
  input_too_large: () => "This is too long for Hanger to write.",
  input_reference: () =>
    "This refers to a value only VS Code asks for, so Hanger won't write it. Put the value in a shell variable and refer to that instead.",
  url_has_credentials: () =>
    "This URL has a username or password in it. Hanger won't write it. Use a header that reads a shell variable instead.",
  url_has_query: () =>
    "This URL has a query, a fragment or an @ that Hanger would cut, and any of them can hold a secret. Hanger won't write it. Take it off the URL, or pass it in a header that reads a shell variable.",
  no_entry_write: (n) =>
    n.inRepository
      ? `Hanger doesn't write ${n.engine} servers to a repository.`
      : `Hanger can't add or remove ${n.engine} servers yet. It hasn't confirmed how ${n.engine} stores them.`,
  env_rename_unsupported: (n) =>
    `${n.engine} passes a variable under its own name only. Use the same name for both, or add this server in ${n.engine} by hand.`,
  refs_unconfirmed: (n) =>
    `Hanger hasn't confirmed how ${n.engine} reads a shell variable in a server's settings. Add this server in ${n.engine} by hand.`,
  url_unconfirmed: (n) =>
    n.inRepository
      ? `Hanger hasn't confirmed that ${n.engine} reads a URL server from a repository's file.`
      : `Hanger hasn't confirmed how ${n.engine} stores a URL server. Add it in ${n.engine} by hand.`,
  url_transport_unsupported: (n) =>
    `Hanger won't add an SSE server to ${n.engine}. It writes URL servers there over streamable HTTP only.`,
  // `plan_add_io`: what Hanger reads before it writes.
  needs_trust: (n) =>
    `Hanger doesn't see ${n.engine} trusting this repository, so it won't add a server here. Trust the folder in ${n.engine}, then try again.`,
  read_only: () =>
    "Hanger won't change this repository's settings file. Git tracks it, or Hanger couldn't confirm the file is safe to change.",
  cli_not_found: (n) => `Hanger couldn't find the ${n.engine} command on this machine.`,
  already_there: (n) =>
    n.inRepository
      ? `${n.server} is already declared for ${n.engine} in this repository. Hanger changed nothing.`
      : `${n.server} is already declared for ${n.engine}. Hanger changed nothing.`,
  unparseable: (n) =>
    n.inRepository
      ? `Hanger couldn't read ${n.engine}'s settings file in this repository, or couldn't make sense of it. Check the file's permissions and contents, then try again.`
      : `Hanger couldn't read ${n.engine}'s config, or couldn't make sense of it. Check the file's permissions and contents, then try again.`,
  // Not an engine's answer: the repository is not linked, or the server being copied is gone.
  not_found: () => "Hanger can't find that repository or server any more.",
  // The write itself, found only by writing.
  would_not_come_back: (n) =>
    `${n.engine}'s own command wouldn't save this server exactly as given, so Hanger didn't add it.`,
  cli_failed: (n) => `${n.engine}'s command didn't add the server. Its config shows no new entry.`,
  not_verified: (n) =>
    `Hanger couldn't confirm what ${n.engine} saved. The server may or may not be added. Check ${n.engine}'s own list.`,
  changed_since_read: (n) => `${n.engine}'s config changed while Hanger was working. Nothing was written. Try again.`,
  write_failed: (n) => `Hanger couldn't write the change to ${n.engine}'s config.`,
  // Pressing Undo on a row.
  not_undoable: (n) =>
    `Hanger can't take this back now. ${n.engine}'s config has changed since Hanger added the server, Hanger's copy of the old one is gone, or Hanger no longer has the record. Remove the server from the MCP servers list.`,
};

/** The line for an add refusal, from the one table: the row before Add and the result row both ask here. */
export function addLine(code: AddCode, n: Names): string {
  return ADD_LINES[code](n);
}

/** Added to a refused group Undo when engines before it were already taken back, so the notice does not read as if nothing happened. */
export function entryPartlyUndoneLine(server: string, engines: string[]): string {
  return `Hanger had already removed ${server} from ${joinNames(engines)}.`;
}

/**
 * The line for an add or its Undo that was refused: the add table's own where the code is one an add can answer
 * with, the switch table's otherwise (a code only a switch has, or one the webview does not know).
 */
export function addRefusalLine(code: string, n: Names): string {
  return Object.prototype.hasOwnProperty.call(ADD_LINES, code) ? addLine(code as AddCode, n) : failureLine(code, n);
}

/**
 * Whether a rejection is one of the backend's failure codes. An own-key check,
 * so `"toString"` is not a code.
 */
export function isSwitchFailure(x: unknown): x is SwitchFailure {
  return typeof x === "string" && Object.prototype.hasOwnProperty.call(FAILURE_LINES, x);
}

/**
 * The line for a switch or Undo that did not happen. A code the webview does
 * not know gets a line that quotes nothing, not the code.
 */
export function failureLine(code: string, n: Names): string {
  return isSwitchFailure(code)
    ? FAILURE_LINES[code](n)
    : "Hanger couldn't make that change. Nothing was changed.";
}

/**
 * The line for an add or copy that did not happen. `already_there` has its
 * own: the switch line's "kept its copy" is false for an add.
 */
export function addFailureLine(code: string, n: Names): string {
  return code === "already_there"
    ? `${n.server} is already declared for ${n.engine}. Hanger changed nothing.`
    : failureLine(code, n);
}

/**
 * The notice after an add, a copy or a remove, and after its Undo
 * (docs/plans/2026-11-28-naming-round.md, "P3"). An Undo of an add or a copy
 * removes the server; an Undo of a remove puts it back.
 */
export function entryLine(kind: "added" | "copied" | "removed" | "undo_added" | "undo_removed", n: Names): string {
  switch (kind) {
    case "added":
      return `${n.server} is added to ${n.engine}.`;
    case "copied":
      return `${n.server} is copied to ${n.engine}.`;
    case "removed":
    case "undo_added":
      return `${n.server} is removed from ${n.engine}.`;
    case "undo_removed":
      return `${n.server} is back in ${n.engine}.`;
  }
}

/** `inRepository`: the repository's own file is the target, not the machine's. */
export function removeConfirmLine(n: Names, inRepository = false): string {
  const where = inRepository ? " in this repository" : "";
  return `Remove ${n.server} from ${n.engine}${where}? Hanger keeps a copy first, so Undo can put it back.`;
}

export function copyPreviewLine(n: Names): string {
  return `Copies ${n.server}'s command, arguments and URL to ${n.engine}.`;
}

/** Shown only when the source holds non-secret literals; `keys` are names, never values. */
export function copyValuesLine(keys: string[]): string {
  return `Also carries the values of ${joinNames(keys)}. Hanger copies them from file to file and doesn't show them.`;
}

const REGISTRY_REFUSAL_LINES: Record<RegistryRefusalCode, string> = {
  not_active: "The Registry marks this version as deprecated or deleted.",
  not_exact_version:
    "This listing names a version range or a tag, not an exact version. Hanger won't add whatever that resolves to.",
  unsupported_package_type: "Hanger adds npm and PyPI packages and remote URLs. This is another package type.",
  not_stdio: "This package doesn't run as a local command, so Hanger can't add it.",
  needs_runtime_argument: "This package needs an argument that Hanger's form can't fill in yet.",
  nothing_to_run: "This listing has no package or URL to run.",
};

const REGISTRY_ERROR_LINES: Record<RegistryErrorCode, string> = {
  registry_unreachable: "Hanger couldn't reach the MCP Registry. Check your connection and try again.",
  registry_bad_status: "The MCP Registry answered with an error. Try again later.",
  registry_unparseable: "Hanger couldn't read the MCP Registry's answer.",
};

/** Why a Registry listing has no Add button. */
export function registryRefusalLine(code: string): string {
  if (Object.prototype.hasOwnProperty.call(REGISTRY_REFUSAL_LINES, code)) {
    return REGISTRY_REFUSAL_LINES[code as RegistryRefusalCode];
  }
  return Object.prototype.hasOwnProperty.call(REGISTRY_ERROR_LINES, code)
    ? registryErrorLine(code)
    : failureLine(code, { engine: "", server: "" });
}

/** A Registry search or fetch that got no answer. A code the webview does not
 *  know gets the generic line that quotes nothing. */
export function registryErrorLine(code: string): string {
  return Object.prototype.hasOwnProperty.call(REGISTRY_ERROR_LINES, code)
    ? REGISTRY_ERROR_LINES[code as RegistryErrorCode]
    : failureLine(code, { engine: "", server: "" });
}

const SWITCHED_LINES: Record<"off" | "on" | "undo_on" | "undo_off", (n: Names) => string> = {
  off: (n) => `${n.server} is off for ${n.engine}.`,
  on: (n) => `${n.server} is on for ${n.engine}.`,
  undo_on: (n) => `${n.server} is back on for ${n.engine}.`,
  undo_off: (n) => `${n.server} is off for ${n.engine} again.`,
};

/** The notice after a switch or an Undo. */
export function switchedLine(kind: "off" | "on" | "undo_on" | "undo_off", n: Names): string {
  return SWITCHED_LINES[kind](n);
}

// The repository view's row action (docs/plans/2026-11-28-naming-round.md, "P2").
export const TURN_OFF_HERE = "Turn off here";
export const TURN_ON_HERE = "Turn on here";
export const OFF_HERE = "Off here";

export function turnOffHereTooltip(n: Names): string {
  return `Switches ${n.server} off for ${n.engine} in this repository only. Other repositories aren't affected.`;
}

export function turnOnHereTooltip(n: Names): string {
  // Claims no authorship: the override may be the user's or the engine's own,
  // and the backend doesn't record whose (naming round, P2, Task 9's review).
  return `Switches ${n.server} back on for ${n.engine} in this repository.`;
}

const PROJECT_SWITCHED_LINES: Record<"off" | "on" | "undo_on" | "undo_off", (n: Names) => string> = {
  off: (n) => `${n.server} is off for ${n.engine} in this repository.`,
  on: (n) => `${n.server} is on for ${n.engine} in this repository.`,
  undo_on: (n) => `${n.server} is back on for ${n.engine} in this repository.`,
  undo_off: (n) => `${n.server} is off for ${n.engine} in this repository again.`,
};

/** The notice after a per-project switch or its Undo. */
export function projectSwitchedLine(kind: "off" | "on" | "undo_on" | "undo_off", n: Names): string {
  return PROJECT_SWITCHED_LINES[kind](n);
}

/**
 * The switch in a server's inspector header that covers every engine.
 * "On", "Off" and "On in some" were approved in
 * docs/plans/2026-11-25-decisions-round-5.md; the switch's name, the notice
 * and the still-on line in -round-6.md, both 2026-11-25. "On in some" is a
 * word, not "2 of 3": the app does not count.
 */
export const ON_IN_SOME = "On in some";

export function allEnginesStateLabel(s: AllEnginesState): string {
  return s === "some" ? ON_IN_SOME : stateLabel(s);
}

/** The header switch's accessible name and tooltip. When the server is off
 *  everywhere a click turns it back on, so the name says on (Karthik,
 *  2026-11-26, slice 1 report Q1). */
export function allEnginesSwitchLabel(server: string, state: AllEnginesState): string {
  return state === "off" ? `Switch ${server} on in every engine` : `Switch ${server} off in every engine`;
}

/**
 * The notice after a header click or its Undo: today's single-engine lines
 * with every engine switched in place of one, joined with commas and "and".
 */
export function groupSwitchedLine(kind: "off" | "back_on" | "off_again", server: string, engines: string[]): string {
  const list = joinNames(engines);
  if (kind === "off") return `${server} is off for ${list}.`;
  if (kind === "back_on") return `${server} is back on for ${list}.`;
  // Undoing a group that switched back on: the same line as switching off,
  // with no "again" (Karthik, 2026-11-26, slice 1 report Q2).
  return `${server} is off for ${list}.`;
}

/** Added after a header switch-off for engines that still carry the server
 *  on and that Hanger can't switch. */
export function stillOnLine(engines: string[]): string {
  return `Still on for ${joinNames(engines)}. Hanger can't switch those yet.`;
}

const MECHANISM_LINES: Record<"claude_kept" | "gemini_by_name", (n: Names) => string> = {
  claude_kept: (n) =>
    `Removed from ${n.engine}. Hanger keeps its configuration and puts it back when you switch it on.`,
  gemini_by_name: (n) =>
    `${n.engine} switches by name, so this covers every server named ${n.server}.`,
};

/** The line beside a server that explains how its engine switches it. */
export function mechanismLine(kind: "claude_kept" | "gemini_by_name", n: Names): string {
  return MECHANISM_LINES[kind](n);
}

/** When a kept server was switched off: `ago` is `timeAgo`'s words for its
 *  `at_ms` ("4 min ago"). Approved 2026-11-25
 *  (docs/plans/2026-11-25-decisions-round-2.md). */
export function switchedOffLine(ago: string): string {
  return `Switched off ${ago}`;
}

/** A kept server whose name some config file still declares
 *  (`also_declared`), and the link after it that opens that server. Approved
 *  2026-11-25 (docs/plans/2026-11-25-decisions-round-2.md). */
export function alsoDeclaredLine(n: Names): string {
  return `A config file still declares a server named ${n.server}.`;
}
export const SHOW_DECLARED = "Show it";

/** A ⌘K action, named by the state it leads to. */
export function paletteActionLabel(turnOn: boolean, n: Names): string {
  return `Switch ${n.server} ${turnOn ? "on" : "off"} for ${n.engine}`;
}

/** A token estimate as every figure prints it: "≈ 12,400". */
export function tokenFigure(tokens: number): string {
  return `≈ ${tokens.toLocaleString("en-US")}`;
}

/**
 * `measured_on_count`, `on_count` and `off_count`, as the backend counted
 * them; the off figure only when some are off.
 */
export function budgetCaption(measured: number, on: number, off: number): string {
  const base = `${measured} of ${on} servers measured`;
  return off > 0 ? `${base} · ${off} off` : base;
}

/** One server's `estimated_tokens`; `null` is a server nobody has measured. */
export function costLabel(tokens: number | null): string {
  return tokens === null ? NOT_MEASURED : `${tokenFigure(tokens)} tokens`;
}

const NOT_MEASURED = "Not measured";

/** Under Measure all, and its tooltip where there is no room for the line. */
export const MEASURE_ALL_CAPTION =
  "Starts each server that's on and has no recent answer, and reads its tool list.";

/**
 * `on_tokens_measured`, or `null` when it is no figure at all: no context
 * yet, or servers on and none of them measured. A sum over nothing measured
 * is 0, and "≈ 0" would claim a cost Hanger never read. With nothing on, the
 * 0 is true: nothing on is nothing loaded.
 */
export function measuredBudget(ctx: EngineContext | null): number | null {
  if (ctx === null) return null;
  if (ctx.measured_on_count === 0 && ctx.on_count > 0) return null;
  return ctx.on_tokens_measured;
}

/**
 * The figure the card's headline and its engine rows print: `measuredBudget`
 * with the skills estimate added where the backend sent one
 * (`with_skills`, summed in Rust). `null` where there is no MCP figure, so a
 * skills estimate never turns "Not measured" into a number. The MCP servers
 * row keeps `measuredBudget`.
 */
export function headlineBudget(ctx: EngineContext | null): number | null {
  const mcp = measuredBudget(ctx);
  return mcp === null ? null : (ctx?.with_skills?.tokens ?? mcp);
}

export const HEADLINE_WITH_SKILLS_TITLE = "Includes an estimate of what your skills add to each session.";
export const HEADLINE_WITH_SKILLS_AT_MOST_TITLE = `${HEADLINE_WITH_SKILLS_TITLE} Hanger does not know your model, so that part is an upper bound.`;

/** The tooltip on a headline that includes the skills estimate; `null` for the MCP servers alone. */
export function headlineNote(ctx: EngineContext | null): string | null {
  if (headlineBudget(ctx) === null || !ctx?.with_skills) return null;
  return ctx.with_skills.at_most ? HEADLINE_WITH_SKILLS_AT_MOST_TITLE : HEADLINE_WITH_SKILLS_TITLE;
}

/**
 * Global's strip with an engine picked (docs/plans/2026-11-25-ia-global-by-engine.md):
 * the headline, "≈ {n} tokens every session · {engine}", from `headlineBudget`:
 * the engine's MCP figure, plus Claude Code's skills estimate where the
 * backend sent one. "Not measured · {engine}" with no MCP figure. The MCP
 * segment below it reads `measuredBudget`, MCP alone.
 */
export function engineStripHeadline(ctx: EngineContext | null, engineName: string): {
  figure: string | null;
  subtitle: string;
} {
  const tokens = headlineBudget(ctx);
  return tokens === null
    ? { figure: null, subtitle: `${NOT_MEASURED} · ${engineName}` }
    : { figure: tokenFigure(tokens), subtitle: `tokens every session · ${engineName}` };
}

/** A strip segment for a kind Phase 1 does not measure. */
export const NOT_MEASURED_FIGURE = NOT_MEASURED;

/** A kind row with no token figure for the engine at all: Hanger counts the
 *  assets, and only Claude Code's skills have a token estimate. Not "Not
 *  measured", which beside a count of 562 reads as a failed count (T50).
 *  15 characters, for the card's 88px value cell. */
export const NO_TOKEN_FIGURE = "No token figure";

/**
 * Whether every MCP server of an engine runs on the vendor's own servers —
 * Claude.ai's, the only engine whose items the backend marks
 * `runs_on_vendor_servers` (`mcp/switch/context.rs`). Then nothing on this
 * machine can be measured: a yes or a no over the items, never a count.
 */
export function runsOnVendorServersOnly(ctx: EngineContext | null): boolean {
  return ctx !== null && ctx.items.length > 0 && ctx.items.every((i) => i.read_only === "runs_on_vendor_servers");
}

/** The MCP segment's caption for such an engine, in place of "0 of N servers
 *  measured", which implies a measure that cannot happen. Approved
 *  2026-11-25 (docs/plans/2026-11-25-decisions-round-2.md). */
export const VENDOR_SERVERS_LINE = "Runs on Anthropic's servers. Hanger can't measure it from this machine.";

/**
 * The MCP segment of Global's strip with an engine picked: the figure
 * (`measuredBudget`) and `budgetCaption` for its context. No figure is "Not
 * measured", never a zero; the caption stays when there is a context to
 * count, or says why there is none to make (`runsOnVendorServersOnly`). It
 * was the "By engine" band's row until the engine lens replaced the band.
 */
export function engineBandFigures(ctx: EngineContext | null): {
  value: string | null;
  word: string;
  secondary?: string;
} {
  if (ctx === null) return { value: null, word: NOT_MEASURED };
  const secondary = runsOnVendorServersOnly(ctx)
    ? VENDOR_SERVERS_LINE
    : budgetCaption(ctx.measured_on_count, ctx.on_count, ctx.off_count);
  const tokens = measuredBudget(ctx);
  if (tokens === null) return { value: null, word: NOT_MEASURED, secondary };
  return { value: tokenFigure(tokens), word: "tokens", secondary };
}

// ---------------------------------------------------------------------------
// The skill switch (docs/plans/2026-11-26-skill-switch.md, "Proposed
// strings", approved by Karthik as written on 2026-11-26). `{skill}` is the
// folder's name as the backend sends it; every figure is the backend's. The
// failure and read-only lines are exhaustive `Record`s over the unions in
// `../types/skillSwitch`, so a code added there fails `tsc` until it has a
// line here.
// ---------------------------------------------------------------------------

const OTHER_VOLUME_LINE =
  "The global store is on another disk from Hanger's keep, so Hanger can't move this skill without copying it.";

const SKILL_READ_ONLY_LINES: Record<SkillReadOnly, string> = {
  inside_another_folder:
    "This skill is inside another folder in the global store. Hanger only switches the ones at the top.",
  other_volume: OTHER_VOLUME_LINE,
  has_tracked_copies:
    "Hanger copied this skill into a project and tracks that copy. Switching it off would lose track of it.",
};

/** Why a skill in the global store shows no switch. */
export function skillReadOnlyLine(r: SkillReadOnly): string {
  return SKILL_READ_ONLY_LINES[r];
}

const SKILL_FAILURE_LINES: Record<SkillSwitchFailure, (skill: string) => string> = {
  not_found: (s) => `Hanger can't find ${s} in the global store any more.`,
  changed_since_read: (s) => `A link to ${s} changed while Hanger was working. Nothing was moved. Try again.`,
  already_there: (s) =>
    `There's a skill named ${s} in the global store again. Hanger changed nothing and kept its copy.`,
  link_place_taken: (s) =>
    `Something else is where a link to ${s} used to be. Hanger changed nothing and kept its copy.`,
  changed_since_kept: (s) => `${s} changed while Hanger kept it, so Hanger left it in its keep.`,
  other_volume: () => OTHER_VOLUME_LINE,
  write_failed: (s) => `Hanger couldn't move ${s}. The list shows where things stand now.`,
  not_verified: (s) => `Hanger couldn't confirm ${s} came back unchanged, so it kept its record.`,
  not_undoable: () => "This can't be undone now. The skill has moved since.",
  read_only: () => "Hanger can't switch this skill.",
  name_refused: () => "Hanger won't move a skill with this name.",
};

/** Whether a rejection is one of the skill switch's codes. An own-key check,
 *  so `"toString"` is not a code. */
export function isSkillSwitchFailure(x: unknown): x is SkillSwitchFailure {
  return typeof x === "string" && Object.prototype.hasOwnProperty.call(SKILL_FAILURE_LINES, x);
}

/** Signed, naming round › P4 addendum (track R): an Undo of a vendor CLI write.
 *  `undo_vendor_change` sends `VendorFailure` codes, and the SwitchFailure lines
 *  that share a name with these would be wrong here, so a vendor row never
 *  reaches them. */
const VENDOR_FAILURE_LINES: Record<string, string> = {
  already_there: "A skill with that name is back in the global store, so Hanger left it alone.",
  not_undoable: "Hanger can't take this one back now. Nothing was changed.",
  refused_value: "Hanger couldn't read what this change would take back. Nothing was changed.",
  unparseable: "Hanger couldn't read the tool's reply, so it can't tell whether anything changed.",
};

/** `claude` is a Claude Code receipt's Undo: a code outside R's four gets the
 *  Plugins pane's ruled line (P5 addendum 5), so a timed-out Undo never says
 *  nothing changed. */
export function vendorFailureLine(code: string, claude = false): string {
  if (Object.prototype.hasOwnProperty.call(VENDOR_FAILURE_LINES, code)) return VENDOR_FAILURE_LINES[code];
  return claude ? pluginFailureLine(code) : failureLine("", { engine: "", server: "" });
}

/** The line for a skill switch or Undo that did not happen. A code the
 *  webview does not know gets the MCP switch's line that quotes nothing. */
export function skillFailureLine(code: string, skill: string): string {
  return isSkillSwitchFailure(code)
    ? SKILL_FAILURE_LINES[code](skill)
    : "Hanger couldn't make that change. Nothing was changed.";
}

/**
 * The notice after a skill switch or its Undo. Off (a switch-off, or the
 * Undo of a switch-on, with no "again") adds the links Hanger removed when
 * there were any; back on says nothing of them, because they are back.
 */
export function skillSwitchedLine(kind: "off" | "back_on", skill: string, linksCount: number): string {
  if (kind === "back_on") return `${skill} is back on for every engine.`;
  const off = `${skill} is off for every engine.`;
  if (linksCount <= 0) return off;
  // One link reads "1 link to the skill … put it back" (Karthik, 2026-11-26,
  // round 11 Q2); more keep the approved plural.
  if (linksCount === 1) return `${off} Hanger removed 1 link to the skill and will put it back.`;
  return `${off} Hanger removed ${linksCount} links to it and will put them back.`;
}

/** Added when some links weren't put back (`links_not_restored`, Q3). */
export function linksNotRestoredLine(places: string[]): string {
  return `Some links weren't put back because their folders are gone: ${joinNames(places)}.`;
}

/** The skill header switch's accessible name and tooltip: what a click
 *  does, as the MCP header's is. */
export function skillSwitchLabel(skill: string, on: boolean): string {
  return `Switch ${skill} ${on ? "off" : "on"} for every engine`;
}

/** The state word beside the skill header switch. */
export function skillStateLabel(on: boolean): string {
  return stateLabel(on ? "on" : "off");
}

/** The Skills "Switched off" group's head: the backend's `count`, with no
 *  figure when an engine is picked, as the MCP group does. */
export function keptSkillsHead(count: number, withFigure: boolean): string {
  return withFigure ? `Switched off · ${count}` : "Switched off";
}

/** A kept skill's row's second line, and the panel's row. */
export const KEPT_SKILL_OFF_LINE = "Off for every engine";

/** The kept skill panel's line on what happened to it. */
export const KEPT_SKILL_MECHANISM =
  "Moved out of the global store. Hanger keeps it and puts it back, with its links, when you switch it on.";

/** A kept skill whose name is in the global store again (`back_in_store`). */
export function backInStoreLine(skill: string): string {
  return `There's a skill named ${skill} in the global store again.`;
}

/** A kept skill whose switch-off did not finish (`interrupted`). */
export const INTERRUPTED_LINE = "Hanger stopped partway through switching this off. Switch it on to put it back.";

// ---------------------------------------------------------------------------
// Recent changes (docs/plans/2026-11-28-naming-round.md, "P4, Recent changes
// and profiles", ruled at Gate N on 2026-11-28). Rows reuse the switch's own
// lines. A row is not a sentence, so its switch line drops the full stop:
// the project, when there is one, follows it.
// ---------------------------------------------------------------------------

export const RECENT_CHANGES_HEADING = "Recent changes";

/** Only once the list has arrived. */
export const NO_RECENT_CHANGES = "No changes on record.";

/** Under the list, once it has arrived. It names one engine on purpose:
 *  Claude Code's switch-on is the only write that leaves no receipt (its
 *  kept server goes back through the engine's own command). */
export const RECENT_COVERAGE_LINE =
  "Deploys aren't listed here. They keep their own backups. Switching a Claude Code server back on leaves no entry either.";

/** The one generic Undo tooltip: `RecentChange` carries no reason. */
export const CANNOT_UNDO_NOW = "This can't be undone now.";

export const NO_COPY_TO_RESTORE = "Hanger has no unchanged copy to put back, or the file already holds it.";

/** A key write's Restore tooltip. Only Claude Code's ~/.claude.json is
 *  written by key, so the engine is named from the row. */
export function keyRestoreLine(engine: string): string {
  return `${engine} rewrites this file itself, so Hanger undoes this change by key and doesn't restore old copies.`;
}

export function restoreWarningLine(path: string): string {
  return `Restoring puts back the copy Hanger kept before this change. Later edits to ${path} are overwritten. You can undo the restore until the file changes again.`;
}

/** A refused restore. `not_undoable` here is a missing copy as often as a
 *  moved file, so it gets a line of its own. */
export function restoreFailureLine(code: string, n: Names): string {
  return code === "not_undoable" ? "Hanger can't restore that copy now." : failureLine(code, n);
}

/** Signed, naming round › P4 addendum (track R) for the tail and the fallback,
 *  P5 addendum 4 (track K) for the lines by verb. */
const VENDOR_VERBS: Record<string, string> = {
  install: "Installed",
  uninstall: "Uninstalled",
  enable: "Turned on",
  disable: "Turned off",
  update: "Updated",
};
const vendorLine = (c: RecentChange) => {
  const tail = `with ${c.engine_name ? `${c.engine_name}'s` : "a vendor's"} own command`;
  const name = c.name ?? "something";
  const plain = Object.prototype.hasOwnProperty.call(VENDOR_VERBS, c.verb ?? "") ? VENDOR_VERBS[c.verb ?? ""] : undefined;
  if (plain) return `${plain} ${splitPluginId(name).name} ${tail}`;
  if (c.verb === "marketplace-add") return `Added the ${name} marketplace ${tail}`;
  if (c.verb === "marketplace-remove") return `Removed the ${name} marketplace ${tail}`;
  return `Changed ${name} ${tail}`;
};

/** The row's line, without its project. */
export function recentChangeLine(c: RecentChange): string {
  const n = { engine: c.engine_name ?? "", server: c.name ?? "" };
  if (c.source === "kept_server") return `${switchedLine("off", n)} Hanger keeps its configuration.`;
  if (c.source === "vendor_cli") return vendorLine(c);
  if (c.source === "kept_skill") return `${skillSwitchedLine("off", n.server, 0)} Hanger keeps the skill.`;
  if (c.via === "restore") return `Restored an earlier copy of ${c.path}`;
  // An Undo of a restore: `undo` outermost, a name parsed from the inner
  // write, and no direction (P4 addendum, 2026-11-28).
  if (c.via === "undo" && c.direction === "unknown" && c.name !== null) return `Took back the restore of ${c.path}`;
  if (c.name === null || c.engine_name === null || c.direction === "unknown") return `Changed ${c.path}`;
  const kind = c.via === "undo" ? (c.direction === "on" ? "undo_on" : "undo_off") : c.direction;
  return switchedLine(kind, n).replace(/\.$/, "");
}

// ---------------------------------------------------------------------------
// Presets (docs/plans/2026-11-28-naming-round.md, "P4, Recent changes and
// profiles" › Profiles, its failure lines and Answers, and the P4 addendum's
// last two bullets). The noun is Preset; code names stay `profile`. Every
// figure is the backend's, and every count noun takes its singular through
// `countNoun`.
// ---------------------------------------------------------------------------

export const PRESETS_HEADING = "Presets";
/** The Settings screen's name: the rail tooltip, the crumb and ⌘K's Go to entry. */
export const SETTINGS_HEADING = "Settings";

/** ⌘K's "Go to" rule: the query is a prefix of the heading, or every
 *  whitespace-separated part of it begins one of the heading's words. */
export const goToFinds = (query: string, heading: string): boolean => {
  const q = query.toLowerCase();
  const label = heading.toLowerCase();
  const words = label.split(" ");
  return q !== "" && (label.startsWith(q) || q.split(/\s+/).every((part) => words.some((word) => word.startsWith(part))));
};
export const SAVE_PRESET = "Save preset…";
export const LOAD_PRESET = "Load preset…";
export const SAVE_AS_PRESET = "Save as preset";
export const PRESET_NAME = "Preset name";
export const PRESET_SAVE_HINT =
  "Saves which servers are on or off for every engine Hanger can switch. Servers declared in a project, skills, rules and subagents aren't saved.";
export const PRESET_DELETE_TIP = "Deletes the preset's file. No server changes.";
export const PRESET_EXISTS = "A preset with that name already exists.";
export const EVERYTHING_ELSE_OFF = "Turn everything else off";
export const EVERYTHING_ELSE_OFF_HINT = "Servers this preset doesn't name that are on now get switched off.";
export const NOTHING_TO_CHANGE = "Nothing to change.";
export const SAVE_BUTTON = "Save";
export const LOAD_BUTTON = "Load";
/** The explainer under the Presets heading. The steps take their control
 *  labels from the constants the controls draw, so a rename moves both. */
export const PRESET_EXPLAINER =
  "A preset saves which MCP servers are on and off. Load one to put your servers back that way in one step, for example to move between a lean setup and a full one. Loading never adds a server. It only switches ones that already exist.";
export const PRESET_STEPS_HEAD = "How to use it";
export const PRESET_STEPS = [
  "Set your MCP servers on or off the way you want them.",
  `Name the setup under "${SAVE_AS_PRESET}" and press ${SAVE_BUTTON}.`,
  `Press ${LOAD_BUTTON} beside a saved preset to preview what it would change. Turn on "${EVERYTHING_ELSE_OFF}" there to switch off the servers it doesn't name too.`,
  `Press ${LOAD_BUTTON} in the preview to apply it. Undo in the notice that follows takes back what changed.`,
];
export const NO_PRESETS = "No presets yet. Save which servers are on and off now to make one.";
export const LOAD_NOT_RECORDED =
  "Hanger made these changes but couldn't record the load, so there's no single Undo. Undo each one from Recent changes.";

const servers = (n: number) => countNoun(n, "server", "servers");

export function presetSavedLine(name: string, serverCount: number): string {
  return `Saved ${name}: ${servers(serverCount)}.`;
}

export function presetRowLine(name: string, serverCount: number, ago: string): string {
  return `${name} · ${servers(serverCount)} · saved ${ago}`;
}

export function presetPreviewHead(name: string): string {
  return `Load ${name}`;
}

export const presetChangesHead = (n: number) => `${n} will change`;
export const presetAlreadyHead = (n: number) => `${n} already set that way`;
export const presetSkippedHead = (n: number) => `${n} Hanger will leave alone`;

export function plannedLine(name: string, engine: string, enabled: boolean): string {
  return `${name} ${enabled ? "on" : "off"} for ${engine}`;
}

export function skippedLine(s: Skipped): string {
  return s.reason.kind === "not_declared"
    ? `${s.engine_name} doesn't declare ${s.name}.`
    : readOnlyLine(s.reason.reason, { engine: s.engine_name, server: s.name });
}

const PROFILE_ERROR_LINES: Record<ProfileError, string> = {
  name_refused: "Use up to 64 letters, numbers, spaces, dots, dashes or underscores, starting with a letter or number.",
  already_there: PRESET_EXISTS,
  not_found: "Hanger can't find that preset any more.",
  unreadable: "Hanger can't read that preset's file.",
  write_failed: "Hanger couldn't write that preset's file. Nothing was changed.",
};

/** A refused save, delete, preview or load. An unknown code gets the
 *  switch's fallback, which quotes nothing. */
export function profileErrorLine(code: string): string {
  return Object.prototype.hasOwnProperty.call(PROFILE_ERROR_LINES, code)
    ? PROFILE_ERROR_LINES[code as ProfileError]
    : failureLine(code, { engine: "", server: "" });
}

/** A refused `undo_profile_load`: its only code is a load id not found. */
export function loadUndoErrorLine(code: string): string {
  return code === "not_found" ? "Hanger can't find that load any more." : profileErrorLine(code);
}

/**
 * The notice after a load (`undone` false) or its Undo (`undone` true), from
 * the reply alone: `landed_count` and `not_attempted_count` are the
 * backend's. `failed` when nothing landed and a switch failed: no Undo.
 */
export function profileLoadNotice(
  preset: string,
  reply: ProfileLoad,
  undone: boolean
): { failed: boolean; line: string } {
  const f = reply.failed;
  const stop = f ? `Hanger stopped at ${f.name} for ${f.engine_name}. ${failureLine(f.code, { engine: f.engine_name, server: f.name })}` : "";
  if (reply.landed_count === 0) {
    return f
      ? { failed: true, line: `Nothing was changed. ${stop}` }
      : { failed: false, line: undone ? "Nothing was left to take back." : `${preset} already matches. Nothing was changed.` };
  }
  const parts: string[] = [];
  if (!f) parts.push(undone ? `${preset} is undone.` : `${preset} is loaded.`);
  else if (undone) parts.push(`${preset} is partly undone. ${stop}`);
  else {
    parts.push(`${preset} loaded in part. ${stop}`);
    const n = reply.not_attempted_count;
    if (n > 0) parts.push(`${countNoun(n, "later change", "later changes")} ${n === 1 ? "wasn't" : "weren't"} made.`);
    if (reply.load_id !== null) parts.push("Undo takes back the ones that were.");
  }
  if (reply.load_id === null) parts.push(LOAD_NOT_RECORDED);
  return { failed: false, line: parts.join(" ") };
}

/**
 * The backend rejects with a failure code and nothing else; anything that is
 * not a string gets the fallback line rather than its text.
 */
export function codeOf(err: unknown): string {
  return typeof err === "string" ? err : "";
}

/**
 * When a switch reaches an engine, as the backend's `applies` codes
 * (`EngineContext.applies`). Only the codes observed on a real engine have a
 * line; `after_reload` has none, so it is not here. Lines:
 * docs/plans/2026-11-28-naming-round.md, "P6 (track S6): the applies lines".
 */
export type AppliesCode = "next_turn" | "next_session";

/** The visible line fits the card's one line; the title carries the full sentence. */
const APPLIES_LINES: Record<AppliesCode, { line: string; title: (engine: string) => string }> = {
  next_session: {
    line: "Switches take effect next session.",
    title: (engine) => `A switch reaches ${engine} in its next session. Sessions already open aren't changed.`,
  },
  next_turn: {
    line: "Switches take effect next turn.",
    title: (engine) => `A switch reaches ${engine} on its next turn.`,
  },
};

/** An own-key check, so `"toString"` is not a code; null for no code or one with no line. */
function appliesEntry(code: string | null) {
  return code !== null && Object.prototype.hasOwnProperty.call(APPLIES_LINES, code)
    ? APPLIES_LINES[code as AppliesCode]
    : null;
}

/** The applies line the card shows, or null for no code or one with no line. */
export function appliesLine(code: string | null): string | null {
  return appliesEntry(code)?.line ?? null;
}

/** The full sentence for the line's tooltip, naming the engine, or null as `appliesLine`. */
export function appliesTitle(code: string | null, engine: string): string | null {
  return appliesEntry(code)?.title(engine) ?? null;
}

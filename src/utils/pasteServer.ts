/**
 * Reads pasted text into a `NewServer` for the Add server screen
 * (docs/plans/2026-12-01-add-server-redesign.md, section 3).
 *
 * Stub: every paste is refused and no name is suggested, until the commit that reads them. The types
 * are the contract the tests and the screen are written against.
 */

import type { NewServer } from "../types/newServer";
import { tokenize } from "./shellTokens";

/** What the text was. */
export type PasteShape = "command" | "url" | "json" | "cli" | "link";

/** Where the name came from. `none` leaves Name required and Add off. */
export type NameFrom = "pasted" | "argument" | "package" | "host" | "path" | "none";

/**
 * What the reading left out. `name` is a variable, header or field NAME, never a value.
 * `inline_env` is `NAME=value` before a command; `default_value` is the default of `${NAME:-default}`.
 */
export type DroppedKind = "env_value" | "header_value" | "inline_env" | "default_value" | "field";
export interface Dropped {
  kind: DroppedKind;
  name: string;
}

/** In the order the card draws them: at most one is shown. `scope_ignored` is a CLI line's `--scope`. */
export type PasteWarningCode =
  | "shell_wrapper"
  | "sse_inferred"
  | "name_rewritten"
  | "smart_dash"
  | "curly_quotes"
  | "split_command"
  | "scope_ignored";
export interface PasteWarning {
  code: PasteWarningCode;
}

export interface PasteReading {
  shape: PasteShape;
  /** References only: a literal env or header value is never in it. */
  server: NewServer;
  nameFrom: NameFrom;
  dropped: Dropped[];
  warnings: PasteWarning[];
}

/** The pastes Hanger will not read. The line for each is written with the screen. */
export const PASTE_REFUSAL_CODES = [
  "empty",
  "too_large",
  "not_recognised",
  "json_unreadable",
  "json_no_server",
  "several_servers",
  "both_launches",
  "format_toml",
  "format_yaml",
  "shell_syntax",
  "unterminated_quote",
  "url_unreadable",
  "url_scheme",
  "link_unreadable",
  "installer_command",
  "editor_variable",
  "input_reference",
] as const;
export type PasteRefusalCode = (typeof PASTE_REFUSAL_CODES)[number];

export type PasteResult = { ok: true; reading: PasteReading } | { ok: false; refusal: { code: PasteRefusalCode } };

/** The most a paste may be, in UTF-8 bytes. The text box refuses more before it keeps it. */
export const PASTE_LIMIT_BYTES = 64 * 1024;

/** Stub: refuses everything. */
export function parsePaste(text: string): PasteResult {
  void text;
  void tokenize;
  return { ok: false, refusal: { code: "not_recognised" } };
}

/**
 * A name the add path accepts, made from `raw`, or `null` when nothing is left: the same steps as the
 * Rust `normalise_name`, and both read `src-tauri/tests/fixtures/name_vectors.json`. Stub.
 */
export function suggestName(_raw: string): string | null {
  return null;
}

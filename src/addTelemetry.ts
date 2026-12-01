import posthog, { isPostHogConfigured } from "./posthog";
import { ADD_LINES } from "./utils/switchCopy";

/**
 * The one door the `mcp_server_added` event goes through (docs/telemetry.md, 2b). It builds the properties from
 * the named fields below, so a server's name, its command, a URL, an engine's path or any text the person sent
 * has no way to ride out in one: nothing else is copied across, a scope or source outside its list goes as
 * "unknown", a refusal code outside the add table's codes goes as "other", and a figure that is not a whole
 * number from 0 to 99 stops the event. Consent is not checked here; `before_send` in `posthog.ts` already
 * passes the event only with usage consent.
 */

const SOURCES = ["form", "copy", "command", "url", "json", "cli", "link", "registry"] as const;
const SCOPES = ["global", "repository"] as const;

/** Where the server came from. `form` is today's fields form; the others are the paste screen's. */
export type AddSource = (typeof SOURCES)[number];

export interface AddedEvent {
  /** The engines the person ticked, and how many of them were written or refused. */
  engines_ticked: number;
  engines_added: number;
  engines_refused: number;
  scope: (typeof SCOPES)[number];
  source: AddSource;
  /** The code for the first engine refused, when one was: one of the add table's, or `other`. */
  first_refusal?: string;
}

export const ADDED_KEYS = ["engines_ticked", "engines_added", "engines_refused", "scope", "source", "first_refusal"] as const;

// The codes an add or its Undo can refuse with, the keys of the add screen's own table. A closed set: a word that
// looks like a code but is not one (a server called `my_server`) is not sent.
const isAddCode = (v: unknown) => typeof v === "string" && Object.prototype.hasOwnProperty.call(ADD_LINES, v);

const oneOf = (list: readonly string[], v: unknown) => (typeof v === "string" && list.includes(v) ? v : "unknown");
const small = (n: unknown) => Number.isInteger(n) && (n as number) >= 0 && (n as number) <= 99;

export function captureAdded(e: AddedEvent): void {
  // A figure that is not a small whole number is not sent as a different one: the event is not sent.
  if (!isPostHogConfigured || ![e.engines_ticked, e.engines_added, e.engines_refused].every(small)) return;
  posthog.capture("mcp_server_added", {
    engines_ticked: e.engines_ticked,
    engines_added: e.engines_added,
    engines_refused: e.engines_refused,
    scope: oneOf(SCOPES, e.scope),
    source: oneOf(SOURCES, e.source),
    ...(e.first_refusal !== undefined && { first_refusal: isAddCode(e.first_refusal) ? e.first_refusal : "other" }),
  });
}

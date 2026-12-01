import posthog, { isPostHogConfigured } from "./posthog";

/**
 * The one door the `mcp_server_added` event goes through (docs/telemetry.md, 2b). It builds the properties from
 * the named fields below, so a server's name, its command, a URL, an engine's path or any text the person sent
 * has no way to ride out in one: nothing else is copied across. Consent is not checked here; `before_send` in
 * `posthog.ts` already passes the event only with usage consent.
 */

/** Where the server came from. `form` is today's fields form; the others are the paste screen's. */
export type AddSource = "form" | "copy" | "command" | "url" | "json" | "cli" | "link" | "registry";

export interface AddedEvent {
  /** The engines the person ticked, and how many of them were written or refused. */
  engines_ticked: number;
  engines_added: number;
  engines_refused: number;
  scope: "global" | "repository";
  source: AddSource;
  /** The backend's code for the first engine refused, when one was. */
  first_refusal?: string;
}

export const ADDED_KEYS = ["engines_ticked", "engines_added", "engines_refused", "scope", "source", "first_refusal"] as const;

// Lower-case snake_case only: a sentence, a name or a path does not fit.
const CODE = /^[a-z][a-z0-9_]{0,39}$/;

export function captureAdded(e: AddedEvent): void {
  if (!isPostHogConfigured) return;
  posthog.capture("mcp_server_added", {
    engines_ticked: e.engines_ticked,
    engines_added: e.engines_added,
    engines_refused: e.engines_refused,
    scope: e.scope,
    source: e.source,
    ...(e.first_refusal !== undefined && { first_refusal: CODE.test(e.first_refusal) ? e.first_refusal : "unknown" }),
  });
}

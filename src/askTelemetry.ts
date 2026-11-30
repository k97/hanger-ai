import posthog, { isPostHogConfigured } from "./posthog";
import { AI_PROVIDERS, type AiProvider } from "./utils/aiKeysClient";

/**
 * The one door the Ask bar, the Agent and the AI keys section send PostHog events through
 * (docs/telemetry.md, 2b). Each event lists the keys it may carry and each key checks its own value, so a
 * question, an answer, a message from a provider, a thread id, a name, a path or a key cannot ride out in a
 * property by mistake: a key an event does not list is dropped, and so is a value outside its key's fixed shape.
 * Consent is not checked here; `before_send` in `posthog.ts` already passes these events only with usage consent.
 */

export interface AskEvents {
  ask_opened: { surface: "pill" | "shortcut" | "palette"; screen: string };
  ask_sent: { provider?: AiProvider; source: "typed" | "suggestion" | "retry"; earlier_turns: number; full_screen: boolean };
  ask_finished: {
    provider?: AiProvider;
    /** The model stored for the provider, a public id from its own list. */
    model?: string;
    outcome: "answered" | "tokens_reached" | "turns_reached" | "cancelled" | "timed_out" | "failed";
    /** The backend's fixed failure code. */
    failure?: string;
    http_status?: number;
    turns?: number;
    tokens?: number;
    shortened?: boolean;
  };
  ask_stopped: Record<string, never>;
  ask_new_chat: Record<string, never>;
  ask_expanded: { full_screen: boolean };
  ask_history_opened: Record<string, never>;
  /** The answer's text reached the clipboard; nothing about it is sent. */
  ask_answer_copied: Record<string, never>;
  ai_key_saved: { provider: AiProvider };
  ai_key_removed: { provider: AiProvider };
  ai_provider_picked: { provider: AiProvider };
  ai_model_picked: { provider: AiProvider; model: string };
}

const oneOf = (...values: readonly string[]) => (v: unknown) => typeof v === "string" && values.includes(v);
const matches = (re: RegExp) => (v: unknown) => typeof v === "string" && re.test(v);
const whole = (max: number) => (v: unknown) => typeof v === "number" && Number.isInteger(v) && v >= 0 && v <= max;

// The ten screen names GA4 sees too (`utils/screenName.ts`, `telemetry::SCREENS`).
const SCREENS = ["my_machine", "needs_review", "link_map", "recent", "presets", "plugins", "settings", "engines", "design_system", "repo"];

const CHECKS: Record<string, (v: unknown) => boolean> = {
  surface: oneOf("pill", "shortcut", "palette"),
  screen: oneOf(...SCREENS),
  provider: oneOf(...AI_PROVIDERS),
  source: oneOf("typed", "suggestion", "retry"),
  outcome: oneOf("answered", "tokens_reached", "turns_reached", "cancelled", "timed_out", "failed"),
  // Lower-case snake_case only: a sentence, a name or a path does not fit.
  failure: matches(/^[a-z][a-z0-9_]{0,39}$/),
  // A public model id such as `claude-haiku-4-5` or `gemini-2.5-flash`; a fine-tune's `ft:org:name` has colons and fails.
  model: matches(/^[A-Za-z0-9._-]{1,64}$/),
  http_status: (v) => whole(599)(v) && (v as number) >= 100,
  earlier_turns: whole(10_000),
  turns: whole(10_000),
  tokens: whole(100_000_000),
  full_screen: (v) => typeof v === "boolean",
  shortened: (v) => typeof v === "boolean",
};

const KEYS: Record<keyof AskEvents, readonly string[]> = {
  ask_opened: ["surface", "screen"],
  ask_sent: ["provider", "source", "earlier_turns", "full_screen"],
  ask_finished: ["provider", "model", "outcome", "failure", "http_status", "turns", "tokens", "shortened"],
  ask_stopped: [],
  ask_new_chat: [],
  ask_expanded: ["full_screen"],
  ask_history_opened: [],
  ask_answer_copied: [],
  ai_key_saved: ["provider"],
  ai_key_removed: ["provider"],
  ai_provider_picked: ["provider"],
  ai_model_picked: ["provider", "model"],
};

export function captureAsk<E extends keyof AskEvents>(event: E, props: AskEvents[E]): void {
  if (!isPostHogConfigured) return;
  const given = props as Record<string, unknown>;
  const sent: Record<string, string | number | boolean> = {};
  for (const key of KEYS[event]) {
    const value = given[key];
    if (CHECKS[key](value)) sent[key] = value as string | number | boolean;
  }
  posthog.capture(event, sent);
}

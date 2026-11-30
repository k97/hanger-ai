/**
 * Every user-facing string of Settings' AI keys section. The signed copy is
 * "0.9.2 Agent providers and AI keys: strings" > "Settings, the AI keys
 * section" in docs/plans/2026-11-28-naming-round.md (main checkout, added
 * 2026-11-30); each line got a /humanizer pass there. Nothing here is invented:
 * a line the table lacks is a concern to report, not a string to add.
 */
import type { AiProvider, KeyState } from "./aiKeysClient";

export const PROVIDER_NAMES: Record<AiProvider, string> = {
  anthropic: "Anthropic",
  openai: "OpenAI",
  gemini: "Gemini",
};

export const AI_KEYS_LEAD =
  "The Agent uses these keys. Hanger keeps them in your Keychain, never shows one again, and sends each only to its own provider.";

/** Per A10 (signed), widened by A11 (decided under the standing order, not yet signed), naming round, 2026-11-30. The second sentence of the lead. "Recent" is
 *  the cap on what a chat replays: its last six turns, 12,000 characters (agent/thread.rs REPLAY_TURNS, REPLAY_CHARS). */
export const AI_KEYS_SENDS =
  "The Agent sends your question, what it reads from Hanger to answer it, and the chat's recent earlier questions and answers to the provider you pick.";

export const KEY_STATE_LINES: Record<KeyState, string> = {
  keychain: "Saved in your Keychain.",
  shell: "Found in your shell profile. A key saved here takes priority.",
  none: "No key saved.",
};

export const keyFieldLabel = (provider: AiProvider) => `${PROVIDER_NAMES[provider]} API key`;
export const KEY_FIELD_PLACEHOLDER = "Paste a key";

export const SAVE_LABEL = "Save";
export const REMOVE_LABEL = "Remove";
export const SAVING_LABEL = "Saving…";
export const SAVED_LINE = "Saved.";
export const REMOVED_LINE = "Removed.";

export const MODEL_LABEL = "Model";
export const modelLine = (provider: AiProvider) => `The Agent runs this model from ${PROVIDER_NAMES[provider]}.`;
export const MODELS_LOADING = "Loading models…";
export const modelsFailedLine = (provider: AiProvider) => `Hanger couldn't load ${PROVIDER_NAMES[provider]}'s models.`;
export const modelsEmptyLine = (provider: AiProvider) => `${PROVIDER_NAMES[provider]} listed no models Hanger can use.`;
export const MODEL_SAVE_FAILED = "Hanger couldn't save that model.";

export const STATUS_UNREADABLE = "Hanger couldn't check your keys.";
export const REMOVE_FAILED = "Hanger couldn't remove that key.";

/** `set_ai_key`'s fixed `Err` codes (docs/ipc.md entry 60) to their lines; anything else, including a rejection that is not a code, is the general line. */
export function saveFailedLine(error: unknown): string {
  switch (error) {
    case "empty_key":
      return "Paste a key first.";
    case "key_too_long":
      return "That's too long to be a key.";
    case "keychain_unavailable":
      return "Hanger couldn't reach the Keychain.";
    default:
      return "Hanger couldn't save that key.";
  }
}

import { invoke } from "@tauri-apps/api/core";

/** docs/ipc.md entries 60 to 64. The webview sends a key once, from a write-only field; no command sends one back. */
export type AiProvider = "anthropic" | "openai" | "gemini";
export const AI_PROVIDERS: readonly AiProvider[] = ["anthropic", "openai", "gemini"];

/** Where a provider's key comes from, never the key. */
export type KeyState = "keychain" | "shell" | "none";
export type KeyStatus = Record<AiProvider, KeyState>;

export interface ModelChoices {
  models: string[];
  selected: string | null;
}

/** The five commands the section calls. The default is IPC; a specimen passes stubs.
 *  `setKey`, `clearKey` and `setModel` reject with a fixed code string; `status` and
 *  `listModels` reject, or resolve `null`, for a reply that is not the shape the backend builds. */
export interface AiKeysApi {
  status: () => Promise<KeyStatus | null>;
  setKey: (provider: AiProvider, key: string) => Promise<void>;
  clearKey: (provider: AiProvider) => Promise<void>;
  listModels: (provider: AiProvider) => Promise<ModelChoices | null>;
  setModel: (provider: AiProvider, model: string) => Promise<void>;
}

export const isState = (v: unknown): v is KeyState => v === "keychain" || v === "shell" || v === "none";

/** `get_ai_key_status` is one row per provider; a reply missing one, or carrying a state this build does not know, is `null`. */
export function parseKeyStatus(raw: unknown): KeyStatus | null {
  if (!Array.isArray(raw)) return null;
  const out: Partial<KeyStatus> = {};
  for (const row of raw) {
    const { provider, state } = (row ?? {}) as { provider?: unknown; state?: unknown };
    if (AI_PROVIDERS.includes(provider as AiProvider) && isState(state)) out[provider as AiProvider] = state;
  }
  return AI_PROVIDERS.every((p) => out[p] !== undefined) ? (out as KeyStatus) : null;
}

export function parseModelChoices(raw: unknown): ModelChoices | null {
  const { models, selected } = (raw ?? {}) as { models?: unknown; selected?: unknown };
  if (!Array.isArray(models) || !models.every((m) => typeof m === "string")) return null;
  if (selected !== null && typeof selected !== "string") return null;
  return { models, selected };
}

export const liveAiKeysApi: AiKeysApi = {
  status: async () => parseKeyStatus(await invoke<unknown>("get_ai_key_status")),
  setKey: async (provider, key) => {
    await invoke<null>("set_ai_key", { provider, key });
  },
  clearKey: async (provider) => {
    await invoke<null>("clear_ai_key", { provider });
  },
  listModels: async (provider) => parseModelChoices(await invoke<unknown>("list_ai_models", { provider })),
  setModel: async (provider, model) => {
    await invoke<null>("set_ai_model", { provider, model });
  },
};

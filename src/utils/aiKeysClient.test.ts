import { describe, it, expect, vi, beforeEach } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { liveAiKeysApi, parseKeyStatus, parseModelChoices } from "./aiKeysClient";
import { saveFailedLine } from "./aiKeysCopy";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

beforeEach(() => {
  vi.mocked(invoke).mockReset();
});

const row = (provider: string, state: string) => ({ provider, state });
const ALL = [row("anthropic", "keychain"), row("openai", "shell"), row("gemini", "none")];

describe("parseKeyStatus", () => {
  it("reads one state per provider, whatever order they arrive in", () => {
    expect(parseKeyStatus([...ALL].reverse())).toEqual({ anthropic: "keychain", openai: "shell", gemini: "none" });
  });

  it.each([
    ["not an array", null],
    ["a provider missing", ALL.slice(0, 2)],
    ["a state this build does not know", [row("anthropic", "vault"), row("openai", "none"), row("gemini", "none")]],
    ["an unknown provider in place of one", [row("anthropic", "none"), row("openai", "none"), row("mistral", "none")]],
    ["a null row", [null, ...ALL.slice(1)]],
  ])("is null for %s", (_, raw) => {
    expect(parseKeyStatus(raw)).toBeNull();
  });
});

describe("parseModelChoices", () => {
  it("reads models and a selected id, or null for none", () => {
    expect(parseModelChoices({ models: ["a", "b"], selected: "a" })).toEqual({ models: ["a", "b"], selected: "a" });
    expect(parseModelChoices({ models: [], selected: null })).toEqual({ models: [], selected: null });
  });

  it.each([
    ["no object", undefined],
    ["models that are not an array", { models: "a", selected: null }],
    ["a model that is not a string", { models: ["a", 2], selected: null }],
    ["a selected that is neither a string nor null", { models: ["a"], selected: 1 }],
    ["a missing selected", { models: ["a"] }],
  ])("is null for %s", (_, raw) => {
    expect(parseModelChoices(raw)).toBeNull();
  });
});

describe("liveAiKeysApi", () => {
  it("sends the commands the backend registers, with the provider ids it matches", async () => {
    vi.mocked(invoke).mockResolvedValue(null);
    await liveAiKeysApi.setKey("openai", "the-key");
    await liveAiKeysApi.clearKey("gemini");
    await liveAiKeysApi.setModel("anthropic", "claude-haiku-4-5");
    await liveAiKeysApi.listModels("openai");
    expect(vi.mocked(invoke).mock.calls).toEqual([
      ["set_ai_key", { provider: "openai", key: "the-key" }],
      ["clear_ai_key", { provider: "gemini" }],
      ["set_ai_model", { provider: "anthropic", model: "claude-haiku-4-5" }],
      ["list_ai_models", { provider: "openai" }],
    ]);
  });

  it("parses the status reply at the boundary", async () => {
    vi.mocked(invoke).mockResolvedValue(ALL);
    expect(await liveAiKeysApi.status()).toEqual({ anthropic: "keychain", openai: "shell", gemini: "none" });
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("get_ai_key_status");
    vi.mocked(invoke).mockResolvedValue("surprise");
    expect(await liveAiKeysApi.status()).toBeNull();
  });

  it("lets a code rejection through untouched, for the section to map", async () => {
    vi.mocked(invoke).mockRejectedValue("keychain_unavailable");
    await expect(liveAiKeysApi.setKey("openai", "k")).rejects.toBe("keychain_unavailable");
  });

  it("resolves with no value for set, clear and model, whatever the backend sends", async () => {
    vi.mocked(invoke).mockResolvedValue("anything");
    expect(await liveAiKeysApi.setKey("openai", "k")).toBeUndefined();
    expect(await liveAiKeysApi.clearKey("openai")).toBeUndefined();
    expect(await liveAiKeysApi.setModel("openai", "m")).toBeUndefined();
  });
});

describe("saveFailedLine", () => {
  it("maps the three codes docs/ipc.md entry 60 can show a person, and everything else to the general line", () => {
    expect(saveFailedLine("empty_key")).toBe("Paste a key first.");
    expect(saveFailedLine("key_too_long")).toBe("That's too long to be a key.");
    expect(saveFailedLine("keychain_unavailable")).toBe("Hanger couldn't reach the Keychain.");
    expect(saveFailedLine("unknown_provider")).toBe("Hanger couldn't save that key.");
    expect(saveFailedLine(new Error("x"))).toBe("Hanger couldn't save that key.");
    expect(saveFailedLine(undefined)).toBe("Hanger couldn't save that key.");
  });
});

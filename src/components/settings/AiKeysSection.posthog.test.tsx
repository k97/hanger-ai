// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import AiKeysSection from "./AiKeysSection";

// The AI keys section's events. The key goes in over IPC and nothing about it may come out: only the provider
// (and, for a model pick, the model's public id) is sent.
const ph = vi.hoisted(() => ({ configured: true, capture: vi.fn() }));
vi.mock("../../posthog", () => ({
  default: { capture: ph.capture },
  get isPostHogConfigured() {
    return ph.configured;
  },
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

// Not key-shaped on purpose: a `sk-` look-alike would trip gitleaks.
const SENTINEL_KEY = "SENTINEL_NOT_A_KEY_4f9c2d1e";
const MODELS = { models: ["claude-haiku-4-5", "claude-sonnet-4-5"], selected: "claude-haiku-4-5" };
const events = (name: string) => ph.capture.mock.calls.filter(([n]) => n === name).map(([, props]) => props);
let refuse: Record<string, boolean>;

beforeEach(() => {
  ph.capture.mockReset();
  ph.configured = true;
  refuse = {};
  const states: Record<string, string> = { anthropic: "keychain", openai: "none", gemini: "none" };
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation(async (cmd: string, args?: any) => {
    if (refuse[cmd]) throw "keychain_unavailable";
    if (cmd === "get_ai_key_status") return Object.entries(states).map(([provider, state]) => ({ provider, state }));
    if (cmd === "set_ai_key") {
      states[args.provider] = "keychain";
      return null;
    }
    if (cmd === "clear_ai_key") {
      states[args.provider] = "none";
      return null;
    }
    if (cmd === "list_ai_models") return MODELS;
    return null;
  });
});
afterEach(cleanup);

const group = async (name: string) => within(await screen.findByRole("group", { name }));

describe("the AI keys events", () => {
  it("sends ai_key_saved with the provider alone, never the key or anything about its length", async () => {
    render(<AiKeysSection />);
    const g = await group("OpenAI");
    fireEvent.change(g.getByLabelText("OpenAI API key"), { target: { value: SENTINEL_KEY } });
    fireEvent.click(g.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(events("ai_key_saved")).toHaveLength(1));
    expect(events("ai_key_saved")).toEqual([{ provider: "openai" }]);
    const wire = JSON.stringify(ph.capture.mock.calls);
    expect(wire).not.toContain(SENTINEL_KEY);
    expect(wire).not.toContain("SENTINEL");
    expect(wire).not.toContain(String(SENTINEL_KEY.length));
  });

  it("sends nothing for a key the Keychain refused to keep", async () => {
    refuse.set_ai_key = true;
    render(<AiKeysSection />);
    const g = await group("OpenAI");
    fireEvent.change(g.getByLabelText("OpenAI API key"), { target: { value: SENTINEL_KEY } });
    fireEvent.click(g.getByRole("button", { name: "Save" }));
    await screen.findByText(/couldn't|could not|didn't|not save/i);
    expect(ph.capture).not.toHaveBeenCalled();
  });

  it("sends ai_key_removed with the provider alone, and nothing when the removal fails", async () => {
    render(<AiKeysSection />);
    const g = await group("Anthropic");
    refuse.clear_ai_key = true;
    fireEvent.click(await g.findByRole("button", { name: "Remove" }));
    await screen.findByText(/couldn't/i);
    expect(events("ai_key_removed")).toEqual([]);
    refuse.clear_ai_key = false;
    fireEvent.click(g.getByRole("button", { name: "Remove" }));
    await waitFor(() => expect(events("ai_key_removed")).toHaveLength(1));
    expect(events("ai_key_removed")).toEqual([{ provider: "anthropic" }]);
  });

  it("sends ai_model_picked with the provider and the model's id once the pick is saved, and nothing when it is refused", async () => {
    render(<AiKeysSection />);
    const g = await group("Anthropic");
    const select = (await g.findByRole("combobox")) as HTMLSelectElement;
    refuse.set_ai_model = true;
    fireEvent.change(select, { target: { value: "claude-sonnet-4-5" } });
    await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "set_ai_model")).toBe(true));
    await new Promise((r) => setTimeout(r, 0));
    expect(events("ai_model_picked")).toEqual([]);
    refuse.set_ai_model = false;
    fireEvent.change(select, { target: { value: "claude-sonnet-4-5" } });
    await waitFor(() => expect(events("ai_model_picked")).toHaveLength(1));
    expect(events("ai_model_picked")).toEqual([{ provider: "anthropic", model: "claude-sonnet-4-5" }]);
  });

  it("sends nothing when PostHog is not configured", async () => {
    ph.configured = false;
    render(<AiKeysSection />);
    const g = await group("OpenAI");
    fireEvent.change(g.getByLabelText("OpenAI API key"), { target: { value: SENTINEL_KEY } });
    fireEvent.click(g.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "set_ai_key")).toBe(true));
    await screen.findByText("Saved.");
    expect(ph.capture).not.toHaveBeenCalled();
  });
});

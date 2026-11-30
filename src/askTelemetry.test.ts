import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const capture = vi.fn();
vi.mock("posthog-js", () => ({
  default: {
    init: vi.fn(),
    opt_in_capturing: vi.fn(),
    opt_out_capturing: vi.fn(),
    capture,
    logger: { info: vi.fn(), warn: vi.fn() },
  },
}));

async function load(configured = true) {
  vi.resetModules();
  vi.stubEnv("VITE_POSTHOG_KEY", configured ? "phc_test" : "");
  vi.stubEnv("VITE_POSTHOG_HOST", configured ? "https://example.invalid" : "");
  return import("./askTelemetry");
}

// Every key the helper knows, each with a value that passes its own check. An event must send exactly its own
// keys out of this pile and no other, so a key added to an event without a decision shows up here.
const EVERYTHING = {
  surface: "pill",
  screen: "my_machine",
  provider: "anthropic",
  source: "typed",
  earlier_turns: 2,
  full_screen: false,
  model: "claude-haiku-4-5",
  outcome: "failed",
  failure: "provider_error",
  http_status: 429,
  turns: 3,
  tokens: 1200,
  shortened: true,
};

// The brief's table, spelled out so a changed constant in the module cannot pass itself.
const EXPECTED_KEYS: Record<string, string[]> = {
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

describe("captureAsk", () => {
  beforeEach(() => capture.mockClear());
  afterEach(() => vi.unstubAllEnvs());

  it("sends each event with exactly its own keys and none of the other keys it was handed", async () => {
    const { captureAsk } = await load();
    for (const [event, keys] of Object.entries(EXPECTED_KEYS)) {
      capture.mockClear();
      (captureAsk as (e: string, p: unknown) => void)(event, EVERYTHING);
      expect(capture).toHaveBeenCalledTimes(1);
      expect(capture.mock.calls[0][0]).toBe(event);
      expect(Object.keys(capture.mock.calls[0][1]).sort()).toEqual([...keys].sort());
    }
  });

  it("drops a key the event does not list, even when the value looks harmless", async () => {
    const { captureAsk } = await load();
    (captureAsk as (e: string, p: unknown) => void)("ask_sent", {
      provider: "openai",
      source: "typed",
      earlier_turns: 0,
      full_screen: true,
      question: "SENTINEL-QUESTION",
      question_length: 17,
      thread_id: "7f0e6d8a-0000-4000-8000-000000000001",
      title: "SENTINEL-TITLE",
    });
    expect(capture).toHaveBeenCalledWith("ask_sent", { provider: "openai", source: "typed", earlier_turns: 0, full_screen: true });
  });

  it("drops a value outside its key's fixed shape, so text cannot ride in a property that should hold a code", async () => {
    const { captureAsk } = await load();
    (captureAsk as (e: string, p: unknown) => void)("ask_finished", {
      provider: "SENTINEL-PROVIDER",
      model: "ft:acme:SENTINEL MODEL",
      outcome: "SENTINEL-OUTCOME",
      failure: "SENTINEL-QUESTION",
      http_status: 99999,
      turns: -1,
      tokens: 1.5,
      shortened: "yes",
    });
    expect(capture).toHaveBeenCalledWith("ask_finished", {});
    (captureAsk as (e: string, p: unknown) => void)("ask_opened", { surface: "SENTINEL", screen: "/Users/someone/repo" });
    expect(capture).toHaveBeenLastCalledWith("ask_opened", {});
  });

  it("sends the copy event with no properties, so the answer's text cannot ride along", async () => {
    const { captureAsk } = await load();
    (captureAsk as (e: string, p: unknown) => void)("ask_answer_copied", { text: "SENTINEL-ANSWER", length: 15, thread_id: "t" });
    expect(capture).toHaveBeenCalledWith("ask_answer_copied", {});
  });

  it("leaves out a property that is absent or undefined instead of sending it empty", async () => {
    const { captureAsk } = await load();
    captureAsk("ask_finished", { provider: "gemini", model: undefined, outcome: "answered", turns: 1, tokens: undefined, shortened: false });
    expect(capture).toHaveBeenCalledWith("ask_finished", { provider: "gemini", outcome: "answered", turns: 1, shortened: false });
  });

  it("sends nothing when PostHog is not configured", async () => {
    const { captureAsk } = await load(false);
    captureAsk("ask_stopped", {});
    expect(capture).not.toHaveBeenCalled();
  });
});

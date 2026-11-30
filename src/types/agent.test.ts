import { describe, it, expect } from "vitest";
import { parseAgentEvent, parseAgentSetup, parseReadiness, startErrorCode } from "./agent";

describe("parseAgentEvent", () => {
  it("reads each documented kind", () => {
    expect(parseAgentEvent({ kind: "started", run_id: "r1" })).toEqual({ kind: "started", run_id: "r1" });
    expect(parseAgentEvent({ kind: "tool_called", tool: "list_engines" })).toEqual({ kind: "tool_called", tool: "list_engines" });
    expect(parseAgentEvent({ kind: "proposal_filed", proposal_id: "p1" })).toEqual({ kind: "proposal_filed", proposal_id: "p1" });
    const answer = { blocks: [{ kind: "text", text: "hi" }, { kind: "asset", asset_id: "a" }, { kind: "engine", engine_id: "e" }, { kind: "proposal", proposal_id: "p" }] };
    expect(parseAgentEvent({ kind: "answered", answer })).toEqual({ kind: "answered", answer });
    expect(parseAgentEvent({ kind: "finished", outcome: { kind: "failed", code: "unexpected_tool" }, turns: 3, tokens: 1200 })).toEqual({
      kind: "finished",
      outcome: { kind: "failed", code: "unexpected_tool" },
      turns: 3,
      tokens: 1200,
    });
    expect(parseAgentEvent({ kind: "finished", outcome: { kind: "cancelled" }, turns: null, tokens: null })).toMatchObject({
      outcome: { kind: "cancelled" },
      turns: null,
    });
  });
  it("drops an unknown kind, a missing field and a wrong type", () => {
    expect(parseAgentEvent({ kind: "thinking", text: "x" })).toBeNull();
    expect(parseAgentEvent({ kind: "started" })).toBeNull();
    expect(parseAgentEvent({ kind: "tool_called", tool: 4 })).toBeNull();
    expect(parseAgentEvent({ kind: "finished", outcome: { kind: "failed" }, turns: null, tokens: null })).toBeNull();
    expect(parseAgentEvent({ kind: "finished", outcome: { kind: "exploded" }, turns: null, tokens: null })).toBeNull();
    expect(parseAgentEvent({ kind: "finished", outcome: { kind: "answered" }, turns: "3", tokens: null })).toBeNull();
    expect(parseAgentEvent(null)).toBeNull();
    expect(parseAgentEvent("started")).toBeNull();
  });
  it("drops an answer with an unknown block rather than showing part of it", () => {
    expect(parseAgentEvent({ kind: "answered", answer: { blocks: [{ kind: "html", html: "<b>" }] } })).toBeNull();
    expect(parseAgentEvent({ kind: "answered", answer: { blocks: [{ kind: "text" }] } })).toBeNull();
  });
});

describe("parseReadiness", () => {
  const ready = { engine_id: "claude-code", installed: true, version: { kind: "known", version: "2.1.340", ok: true }, key: "shell", subscription: "no", busy: false };
  it("keeps the documented shape", () => {
    expect(parseReadiness(ready)).toEqual(ready);
    const none = { engine_id: null, installed: false, version: null, key: "none", subscription: null, busy: true };
    expect(parseReadiness(none)).toEqual(none);
  });
  it("keeps the two things a check could not tell", () => {
    const unknownVersion = { ...ready, version: { kind: "unknown" } };
    expect(parseReadiness(unknownVersion)).toEqual(unknownVersion);
    for (const subscription of ["yes", "no", "unknown"]) expect(parseReadiness({ ...ready, subscription })).toEqual({ ...ready, subscription });
  });
  it("refuses a version or sign-in state the backend never sends", () => {
    expect(parseReadiness({ ...ready, version: null })).toBeNull();
    expect(parseReadiness({ ...ready, version: "2.1.340" })).toBeNull();
    expect(parseReadiness({ ...ready, version: { kind: "known", version: "2.1.340" } })).toBeNull();
    expect(parseReadiness({ ...ready, version: { kind: "known", version: "2.1.340", ok: "yes" } })).toBeNull();
    expect(parseReadiness({ ...ready, version: { kind: "maybe" } })).toBeNull();
    expect(parseReadiness({ ...ready, subscription: null })).toBeNull();
    expect(parseReadiness({ ...ready, subscription: true })).toBeNull();
    // Not installed means nothing was asked.
    expect(parseReadiness({ engine_id: "claude-code", installed: false, version: { kind: "unknown" }, key: "none", subscription: null, busy: false })).toBeNull();
    expect(parseReadiness({ engine_id: "claude-code", installed: false, version: null, key: "none", subscription: "unknown", busy: false })).toBeNull();
  });
  it("knows the two start codes the backend added", () => {
    expect(startErrorCode("settings_unreadable")).toBe("settings_unreadable");
    expect(startErrorCode("version_unknown")).toBe("version_unknown");
  });
  it("refuses a shape the backend never sends", () => {
    expect(parseReadiness({ ...ready, key: "file" })).toBeNull();
    expect(parseReadiness({ ...ready, busy: "no" })).toBeNull();
    expect(parseReadiness({ ...ready, engine_id: null })).toBeNull();
    expect(parseReadiness({ ...ready, installed: false })).toBeNull();
    expect(parseReadiness(undefined)).toBeNull();
  });
});

describe("startErrorCode", () => {
  it("passes the documented codes and folds anything else", () => {
    expect(startErrorCode("no_key")).toBe("no_key");
    expect(startErrorCode("question_too_long")).toBe("question_too_long");
    // The codes `prepare` returns once a provider, not `claude`, runs the question (docs/ipc.md entry 57).
    for (const code of ["no_model", "authentication_failed", "rate_limited", "provider_error", "unreachable"]) {
      expect(startErrorCode(code)).toBe(code);
    }
    expect(startErrorCode("disk on fire")).toBe("unknown");
    expect(startErrorCode(new Error("x"))).toBe("unknown");
  });
});

describe("parseAgentSetup", () => {
  const row = (provider: string, state: string, model: string | null = null) => ({ provider, state, model });
  const setup = {
    providers: [row("anthropic", "keychain", "claude-sonnet-4-5"), row("openai", "shell"), row("gemini", "none")],
    selected: "anthropic",
    busy: false,
  };
  it("keeps the shape get_agent_setup builds (docs/ipc.md entry 66), with no key in it", () => {
    expect(parseAgentSetup(setup)).toEqual(setup);
    expect(parseAgentSetup({ ...setup, selected: null, busy: true })).toMatchObject({ selected: null, busy: true });
  });
  it("refuses a provider list that is short, out of order or has a state the backend never sends", () => {
    expect(parseAgentSetup({ ...setup, providers: setup.providers.slice(0, 2) })).toBeNull();
    expect(parseAgentSetup({ ...setup, providers: [setup.providers[1], setup.providers[0], setup.providers[2]] })).toBeNull();
    expect(parseAgentSetup({ ...setup, providers: [row("anthropic", "file"), row("openai", "none"), row("gemini", "none")] })).toBeNull();
    expect(parseAgentSetup({ ...setup, providers: [row("anthropic", "keychain", 7 as never), row("openai", "none"), row("gemini", "none")] })).toBeNull();
  });
  it("refuses a pick the backend could not have made: a provider with no key, or one that does not exist", () => {
    expect(parseAgentSetup({ ...setup, selected: "gemini" })).toBeNull();
    expect(parseAgentSetup({ ...setup, selected: "mistral" })).toBeNull();
    expect(parseAgentSetup({ ...setup, busy: "no" })).toBeNull();
    expect(parseAgentSetup(null)).toBeNull();
  });
});

import { describe, it, expect } from "vitest";
import { parseAgentEvent, parseReadiness, startErrorCode } from "./agent";

describe("parseAgentEvent", () => {
  it("reads each documented kind", () => {
    expect(parseAgentEvent({ kind: "started", run_id: "r1" })).toEqual({ kind: "started", run_id: "r1" });
    expect(parseAgentEvent({ kind: "tool_called", tool: "list_engines" })).toEqual({ kind: "tool_called", tool: "list_engines" });
    expect(parseAgentEvent({ kind: "proposal_filed", proposal_id: "p1" })).toEqual({ kind: "proposal_filed", proposal_id: "p1" });
    const answer = { blocks: [{ kind: "text", text: "hi" }, { kind: "asset", asset_id: "a" }, { kind: "engine", engine_id: "e" }, { kind: "proposal", proposal_id: "p" }] };
    expect(parseAgentEvent({ kind: "answered", answer })).toEqual({ kind: "answered", answer });
    expect(parseAgentEvent({ kind: "finished", outcome: { kind: "failed", code: "unexpected_tool" }, turns: 3, cost_usd_estimate: 0.5 })).toEqual({
      kind: "finished",
      outcome: { kind: "failed", code: "unexpected_tool" },
      turns: 3,
      cost_usd_estimate: 0.5,
    });
    expect(parseAgentEvent({ kind: "finished", outcome: { kind: "cancelled" }, turns: null, cost_usd_estimate: null })).toMatchObject({
      outcome: { kind: "cancelled" },
      turns: null,
    });
  });
  it("drops an unknown kind, a missing field and a wrong type", () => {
    expect(parseAgentEvent({ kind: "thinking", text: "x" })).toBeNull();
    expect(parseAgentEvent({ kind: "started" })).toBeNull();
    expect(parseAgentEvent({ kind: "tool_called", tool: 4 })).toBeNull();
    expect(parseAgentEvent({ kind: "finished", outcome: { kind: "failed" }, turns: null, cost_usd_estimate: null })).toBeNull();
    expect(parseAgentEvent({ kind: "finished", outcome: { kind: "exploded" }, turns: null, cost_usd_estimate: null })).toBeNull();
    expect(parseAgentEvent({ kind: "finished", outcome: { kind: "answered" }, turns: "3", cost_usd_estimate: null })).toBeNull();
    expect(parseAgentEvent(null)).toBeNull();
    expect(parseAgentEvent("started")).toBeNull();
  });
  it("drops an answer with an unknown block rather than showing part of it", () => {
    expect(parseAgentEvent({ kind: "answered", answer: { blocks: [{ kind: "html", html: "<b>" }] } })).toBeNull();
    expect(parseAgentEvent({ kind: "answered", answer: { blocks: [{ kind: "text" }] } })).toBeNull();
  });
});

describe("parseReadiness", () => {
  const ready = { engine_id: "claude-code", installed: true, version: "2.1.340", version_ok: true, key: "shell", signed_in_with_subscription: false, busy: false };
  it("keeps the documented shape", () => {
    expect(parseReadiness(ready)).toEqual(ready);
    const none = { engine_id: null, installed: false, version: null, version_ok: false, key: "none", signed_in_with_subscription: false, busy: true };
    expect(parseReadiness(none)).toEqual(none);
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
    expect(startErrorCode("disk on fire")).toBe("unknown");
    expect(startErrorCode(new Error("x"))).toBe("unknown");
  });
});

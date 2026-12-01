import { describe, expect, it } from "vitest";
import { parseAgentEvent } from "./agent";

// `tool_called` gained an optional `detail` (plan 2026-12-01 S1.4): the words a search went out with.
describe("parseAgentEvent: tool_called's detail", () => {
  it("keeps a detail that is text, and leaves the key out when there is none", () => {
    expect(parseAgentEvent({ kind: "tool_called", tool: "search_skills", detail: "terraform" })).toEqual({ kind: "tool_called", tool: "search_skills", detail: "terraform" });
    const bare = parseAgentEvent({ kind: "tool_called", tool: "list_engines" });
    expect(bare).toEqual({ kind: "tool_called", tool: "list_engines" });
    expect(Object.keys(bare ?? {})).toEqual(["kind", "tool"]);
  });

  it("drops a detail that is not text or is longer than the backend ever sends, and still reports the call", () => {
    for (const detail of [4, null, { q: "x" }, ["x"], "x".repeat(201)]) {
      const got = parseAgentEvent({ kind: "tool_called", tool: "search_skills", detail });
      expect(got).toEqual({ kind: "tool_called", tool: "search_skills" });
      expect(Object.keys(got ?? {})).toEqual(["kind", "tool"]);
    }
  });

  it("still drops a tool_called with no tool", () => {
    expect(parseAgentEvent({ kind: "tool_called", detail: "x" })).toBeNull();
  });
});

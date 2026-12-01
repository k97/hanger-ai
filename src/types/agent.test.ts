import { describe, it, expect } from "vitest";
import { parseAgentEvent, parseAgentSetup, parseThreadList, parseThreadTurns, startErrorCode } from "./agent";

describe("parseAgentEvent", () => {
  it("reads each documented kind", () => {
    expect(parseAgentEvent({ kind: "started", run_id: "r1" })).toEqual({ kind: "started", run_id: "r1" });
    expect(parseAgentEvent({ kind: "tool_called", tool: "list_engines" })).toEqual({ kind: "tool_called", tool: "list_engines" });
    expect(parseAgentEvent({ kind: "proposal_filed", proposal_id: "p1" })).toEqual({ kind: "proposal_filed", proposal_id: "p1" });
    const answer = { blocks: [{ kind: "text", text: "hi" }, { kind: "asset", asset_id: "a" }, { kind: "engine", engine_id: "e" }, { kind: "proposal", proposal_id: "p" }] };
    expect(parseAgentEvent({ kind: "answered", answer })).toEqual({ kind: "answered", answer: { ...answer, shortened: false } });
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
  it("keeps what the provider said on a failure, and leaves it out when it said nothing", () => {
    const detail = { http_status: 404, status: "NOT_FOUND", message: "This model is gone." };
    expect(parseAgentEvent({ kind: "finished", outcome: { kind: "failed", code: "provider_error", detail }, turns: 1, tokens: null })).toEqual({
      kind: "finished",
      outcome: { kind: "failed", code: "provider_error", detail },
      turns: 1,
      tokens: null,
    });
    const bare = parseAgentEvent({ kind: "finished", outcome: { kind: "failed", code: "provider_error", detail: { http_status: 503 } }, turns: 1, tokens: null });
    expect(bare).toMatchObject({ outcome: { detail: { http_status: 503 } } });
    expect(bare).not.toMatchObject({ outcome: { detail: { status: expect.anything() } } });
    // A detail that is not the shape is dropped; the failure and its code still arrive.
    const odd = parseAgentEvent({ kind: "finished", outcome: { kind: "failed", code: "unreachable", detail: { http_status: "x" } }, turns: 1, tokens: null });
    expect(odd).toEqual({ kind: "finished", outcome: { kind: "failed", code: "unreachable" }, turns: 1, tokens: null });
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

describe("an answer's shortened flag", () => {
  const text = [{ kind: "text", text: "hi" }];
  const parse = (answer: unknown) => parseAgentEvent({ kind: "answered", answer });
  it("is false when the key is absent, as Rust serialises it only when true", () => {
    expect(parse({ blocks: text })).toMatchObject({ answer: { shortened: false } });
  });
  it("keeps true, and accepts an explicit false", () => {
    expect(parse({ blocks: text, shortened: true })).toMatchObject({ answer: { shortened: true } });
    expect(parse({ blocks: text, shortened: false })).toMatchObject({ answer: { shortened: false } });
  });
  it("drops the answer when the flag is present and not a boolean", () => {
    for (const bad of [null, "true", 1, 0, {}]) expect(parse({ blocks: text, shortened: bad })).toBeNull();
  });
});

describe("startErrorCode bad_thread", () => {
  it("is a documented code (docs/ipc.md entry 57)", () => {
    expect(startErrorCode("bad_thread")).toBe("bad_thread");
  });
});

describe("parseThreadList", () => {
  const row = { thread_id: "7f0e6d8a-0000-4000-8000-000000000001", title: "What reads figma?", started_ms: 1_795_000_000_000 };
  it("maps the snake_case rows of entry 67 and keeps their order", () => {
    const other = { ...row, thread_id: "7f0e6d8a-0000-4000-8000-000000000002", title: "Older", started_ms: 5 };
    expect(parseThreadList([row, other])).toEqual([
      { threadId: row.thread_id, title: row.title, startedMs: row.started_ms },
      { threadId: other.thread_id, title: "Older", startedMs: 5 },
    ]);
  });
  it("is empty for anything that is not an array, and drops a row the backend never sends", () => {
    for (const bad of [null, undefined, {}, "x", 3]) expect(parseThreadList(bad)).toEqual([]);
    const bad = [
      { ...row, title: 4 },
      { ...row, thread_id: undefined },
      { ...row, started_ms: "1" },
      { ...row, started_ms: Number.NaN },
      null,
    ];
    expect(parseThreadList([...bad, row])).toEqual([{ threadId: row.thread_id, title: row.title, startedMs: row.started_ms }]);
  });
});

describe("parseThreadTurns", () => {
  const turn = {
    run_id: "r1",
    question: "what reaches figma?",
    tool_calls: ["list_engines", "reach"],
    answer: { blocks: [{ kind: "text", text: "Two." }], shortened: true },
    outcome: { kind: "answered" },
  };
  it("maps a turn of entry 68, with its answer parsed like an event's", () => {
    expect(parseThreadTurns([turn])).toEqual([
      { runId: "r1", question: turn.question, toolCalls: ["list_engines", "reach"], answer: { blocks: [{ kind: "text", text: "Two." }], shortened: true }, outcome: { kind: "answered" } },
    ]);
    expect(parseThreadTurns([{ ...turn, answer: null, outcome: { kind: "failed", code: "unreachable" } }])).toEqual([
      { runId: "r1", question: turn.question, toolCalls: ["list_engines", "reach"], answer: null, outcome: { kind: "failed", code: "unreachable" } },
    ]);
    expect(parseThreadTurns([])).toEqual([]);
  });
  it("reads ended_ms as the turn's end time: a whole number is kept, null and absent mean the run has none, anything else spoils the thread", () => {
    expect(parseThreadTurns([{ ...turn, ended_ms: 1_800_000_000_000 }])?.[0].endedMs).toBe(1_800_000_000_000);
    expect(parseThreadTurns([{ ...turn, ended_ms: null }])?.[0]).not.toHaveProperty("endedMs");
    expect(parseThreadTurns([turn])?.[0]).not.toHaveProperty("endedMs");
    for (const bad of ["1800000000000", 1.5, -1, Number.NaN, {}]) expect(parseThreadTurns([{ ...turn, ended_ms: bad }])).toBeNull();
  });
  it("is null for a reply the backend never builds, and one bad turn spoils the whole thread", () => {
    for (const bad of [null, {}, "x", [null]]) expect(parseThreadTurns(bad)).toBeNull();
    for (const over of [
      { run_id: 1 },
      { question: undefined },
      { tool_calls: "reach" },
      { tool_calls: ["a", 2] },
      { answer: { blocks: [{ kind: "html" }] } },
      { answer: undefined },
      { outcome: { kind: "exploded" } },
    ]) {
      expect(parseThreadTurns([turn, { ...turn, ...over }])).toBeNull();
    }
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
    expect(startErrorCode("settings_unreadable")).toBe("settings_unreadable");
    // The codes it gave while it ran `claude` are gone from the document and from the list (entry 57).
    for (const retired of ["no_engine", "not_installed", "needs_update", "version_unknown"]) expect(startErrorCode(retired)).toBe("unknown");
    expect(startErrorCode("disk on fire")).toBe("unknown");
    expect(startErrorCode(new Error("x"))).toBe("unknown");
  });
});

describe("parseAgentSetup", () => {
  const row = (provider: string, state: string, model: string | null = null) => ({ provider, state, model });
  const setup = {
    providers: [row("anthropic", "keychain", "claude-sonnet-4-5"), row("openai", "shell"), row("gemini", "none")],
    selected: "anthropic",
    auto: false,
    busy: false,
  };
  it("keeps whether the provider was picked: auto is a boolean the backend always sends", () => {
    expect(parseAgentSetup({ ...setup, auto: true })).toMatchObject({ auto: true });
    expect(parseAgentSetup(setup)).toMatchObject({ auto: false });
    const { auto: _auto, ...without } = setup;
    expect(parseAgentSetup(without)).toBeNull();
    expect(parseAgentSetup({ ...setup, auto: "yes" })).toBeNull();
  });
  it("keeps the shape get_agent_setup builds (docs/ipc.md entry 66), with no key in it", () => {
    expect(parseAgentSetup(setup)).toEqual(setup);
    expect(parseAgentSetup({ ...setup, selected: null, auto: true, busy: true })).toMatchObject({ selected: null, auto: true, busy: true });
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

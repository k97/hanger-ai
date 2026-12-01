import { describe, it, expect } from "vitest";
import fs from "fs";
import path from "path";
import { parseAgentEvent, parseThreadTurns } from "../types/agent";
import { answered, finished, started, textDelta, toolCalled, toolFinished, turnEnded, turnStarted } from "./fixtures/agentStreamEvents";

// The wire shapes of `AgentEvent` are pinned in Rust by `src-tauri/tests/ipc_boundary_tests.rs`: one literal event per
// kind and the exact key set serde writes for each. This reads that file and builds each frame from ITS literals,
// so nothing here is retyped from memory: a frame the Rust test would not produce cannot pass, and a field the
// Rust side adds, renames or makes optional turns this red. It then holds the webview's own fixtures
// (`fixtures/agentStreamEvents.ts`) and `parseAgentEvent` to those frames.

const RUST = fs.readFileSync(path.resolve(__dirname, "../../src-tauri/tests/ipc_boundary_tests.rs"), "utf-8");
const THREAD_RS = fs.readFileSync(path.resolve(__dirname, "../../src-tauri/src/agent/thread.rs"), "utf-8");

const snake = (s: string) => s.replace(/([a-z0-9])([A-Z])/g, "$1_$2").toLowerCase();

/** The `let events = [ ... ];` literals of the Rust test, in order, and the `shapes[n]` key sets it asserts. */
function rustEvents(): { kind: string; body: string }[] {
  const block = RUST.match(/let events = \[\n([\s\S]*?)\n    \];/);
  if (!block) throw new Error("ipc_boundary_tests.rs has no `let events = [` block any more");
  return [...block[1].matchAll(/AgentEvent::(\w+)(?: \{ (.*) \})?,$/gm)].map((m) => ({ kind: snake(m[1]), body: m[2] ?? "" }));
}

function rustShapes(): string[][] {
  return [...RUST.matchAll(/assert_eq!\(shapes\[(\d+)\], \[(.*)\]\);/g)].reduce<string[][]>((out, m) => {
    out[Number(m[1])] = [...m[2].matchAll(/"([^"]+)"/g)].map((k) => k[1]);
    return out;
  }, []);
}

/** `Some(1)`, `None`, `7`, `true`, `"t".into()` as the JSON each serialises to. */
function literal(src: string): unknown {
  const v = src.trim();
  if (v === "None") return null;
  if (v === "true" || v === "false") return v === "true";
  const some = v.match(/^Some\((.*)\)$/);
  if (some) return literal(some[1]);
  const str = v.match(/^"(.*)"\.into\(\)$/);
  if (str) return str[1];
  if (/^\d+$/.test(v)) return Number(v);
  throw new Error(`a Rust literal this test cannot read: ${v}`);
}

/** The frame serde writes for one `AgentEvent::X { field: literal, ... }` of the Rust test. */
function frameOf(kind: string, body: string): Record<string, unknown> {
  const frame: Record<string, unknown> = { kind };
  const outcome = body.match(/outcome: Outcome::Failed \{ code: ("[^"]*"\.into\(\)), detail: None \}/);
  const answer = body.match(/answer: [\w:]*Answer \{ blocks: vec!\[\], shortened: false \}/);
  let rest = body;
  if (outcome) {
    // `detail` is skipped when `None`; `Outcome` is tagged by `kind`.
    frame.outcome = { kind: "failed", code: literal(outcome[1]) };
    rest = rest.replace(outcome[0], "");
  }
  if (answer) {
    // `shortened` is skipped when false.
    frame.answer = { blocks: [] };
    rest = rest.replace(answer[0], "");
  }
  if (kind === "tool_called") {
    // A search's `detail` is skipped when `None`, as `outcome`'s is: Rust writes the key only for a search that went out.
    rest = rest.replace(/,?\s*detail: None/, "");
  }
  for (const part of rest.split(/,\s*(?=\w+:)/).map((p) => p.trim()).filter(Boolean)) {
    const [name, ...value] = part.split(":");
    frame[name.trim()] = literal(value.join(":"));
  }
  return frame;
}

const events = rustEvents();
const shapes = rustShapes();

describe("the AgentEvent frames the Rust boundary test pins", () => {
  it("reads the Rust test: nine literal events, a key set for each, in the same order", () => {
    expect(events.map((e) => e.kind)).toEqual(["started", "tool_called", "proposal_filed", "finished", "answered", "turn_started", "text_delta", "tool_finished", "turn_ended"]);
    expect(shapes.length).toBe(events.length);
    expect(shapes.every((s) => Array.isArray(s) && s.length >= 2)).toBe(true);
  });

  it("builds from each Rust literal exactly the keys Rust pins, which ties this reader to that test", () => {
    events.forEach((e, i) => expect(Object.keys(frameOf(e.kind, e.body)).sort(), e.kind).toEqual(shapes[i]));
  });

  it("parses every frame the Rust test produces, into the event of its kind", () => {
    for (const e of events) {
      const parsed = parseAgentEvent(frameOf(e.kind, e.body));
      expect(parsed, e.kind).not.toBeNull();
      expect(parsed?.kind).toBe(e.kind);
    }
  });

  it("reads a finished event's two figures as the Rust frame carries them: ttft_ms null and present, worked_ms a number", () => {
    const rust = events.find((e) => e.kind === "finished");
    const frame = frameOf("finished", rust!.body);
    expect(frame).toMatchObject({ ttft_ms: null, worked_ms: 7, turns: 1, tokens: 1200 });
    expect(Object.keys(frame)).toContain("ttft_ms");
    expect(parseAgentEvent(frame)).toEqual({ kind: "finished", outcome: { kind: "failed", code: "api_error" }, turns: 1, tokens: 1200, ttft_ms: null, worked_ms: 7 });
  });

  it("has fixtures that build the same frames the Rust literals do", () => {
    const frame = (kind: string) => frameOf(kind, events.find((e) => e.kind === kind)!.body);
    expect(started("r")).toEqual(frame("started"));
    expect(toolCalled("reach")).toEqual(frame("tool_called"));
    expect(finished({ kind: "failed", code: "api_error" }, 1, 1200, null, 7)).toEqual(frame("finished"));
    expect(answered([])).toEqual(frame("answered"));
    expect(turnStarted(1)).toEqual(frame("turn_started"));
    expect(textDelta(1, "t")).toEqual(frame("text_delta"));
    expect(toolFinished("reach", true, 3)).toEqual(frame("tool_finished"));
    expect(turnEnded(1, 0)).toEqual(frame("turn_ended"));
  });

  it("keeps the fixtures from sending a streaming kind with a key the Rust side never writes", () => {
    for (const frame of [turnStarted(2), textDelta(2, "x"), toolFinished("t", false, 0), turnEnded(2, 3), finished({ kind: "answered" }, 2, null, 120, 900)] as Record<string, unknown>[]) {
      const pinned = shapes[events.findIndex((e) => e.kind === frame.kind)];
      expect(Object.keys(frame).sort(), String(frame.kind)).toEqual(pinned);
    }
  });
});

describe("the ThreadTurn frame the Rust struct writes", () => {
  it("has the fields thread.rs declares, and the webview reads a turn built from exactly them, worked_ms and ended_ms null included", () => {
    const decl = THREAD_RS.match(/pub struct ThreadTurn \{([\s\S]*?)\n\}/);
    const fields = [...decl![1].matchAll(/pub (\w+):/g)].map((m) => m[1]);
    expect(fields).toEqual(["run_id", "question", "tool_calls", "answer", "outcome", "worked_ms", "ended_ms"]);
    const row: Record<string, unknown> = { run_id: "r", question: "q", tool_calls: ["reach"], answer: null, outcome: { kind: "cancelled" }, worked_ms: null, ended_ms: null };
    expect(Object.keys(row)).toEqual(fields);
    expect(parseThreadTurns([row])).toEqual([{ runId: "r", question: "q", toolCalls: ["reach"], answer: null, outcome: { kind: "cancelled" } }]);
    expect(parseThreadTurns([{ ...row, worked_ms: 12_345 }])?.[0].workedMs).toBe(12_345);
    expect(parseThreadTurns([{ ...row, ended_ms: 1_800_000_000_000 }])?.[0].endedMs).toBe(1_800_000_000_000);
  });
});

// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, act } from "@testing-library/react";
import { useMcpSwitch, type EntryGroup } from "./useMcpSwitch";
import { addFailureLine, addLine, entryLine } from "../utils/switchCopy";
import type { EngineContext, SwitchReply } from "../types/engineContext";

/**
 * The notice after an add or a copy, and the one Undo behind it (docs/plans/2026-12-01-add-server-redesign.md,
 * section 8, A2). The first describe is what the Add server form saw from `announceEntry`, kept as a group of one;
 * the second is a group of several engines.
 */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

const ph = vi.hoisted(() => ({ capture: vi.fn() }));
vi.mock("../posthog", () => ({ default: { capture: ph.capture }, isPostHogConfigured: true }));

const context = (engine_id: string, engine_name: string): EngineContext => ({
  engine_id,
  engine_key: engine_id.replace(/-/g, "_"),
  engine_name,
  applies: null,
  switches_by_name: false, can_add_servers: false, can_add_servers_in_project: false,
  items: [],
  on_count: 0,
  off_count: 0,
  measured_on_count: 0,
  on_tokens_measured: 0,
});

const CODEX = context("codex", "Codex");
const reply = (receipt: string): SwitchReply => ({ context: CODEX, receipt_id: receipt, undoable: true });

/** What the Add server form announces: one engine it wrote, as a group of one. */
const ADDED = (over: { kind?: "added" | "copied"; project?: string; reply?: SwitchReply } = {}): EntryGroup => ({
  kind: over.kind ?? "added",
  source: over.kind === "copied" ? "copy" : "form",
  serverName: "alpha",
  project: over.project,
  outcomes: [{ status: "added", engineId: "codex", engineName: "Codex", reply: over.reply ?? reply("codex#1") }],
});

function setup() {
  const onChanged = vi.fn();
  const onContext = vi.fn();
  const hook = renderHook(() => useMcpSwitch({ onChanged, onContext }));
  return { onChanged, onContext, result: hook.result };
}

const calls = (cmd: string) => invoke.mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

describe("an add of one engine, as the Add server form announces it", () => {
  beforeEach(() => {
    invoke.mockReset();
  });

  it("says the server is added, keeps the receipt and its engine, and asks for one rescan", () => {
    const { result, onChanged } = setup();
    act(() => result.current.announceEntries(ADDED()));
    expect(result.current.notice).toEqual({
      kind: "done",
      line: "alpha is added to Codex.",
      receiptEngineId: "codex",
      receiptId: "codex#1",
      undoable: true,
      pending: false,
    });
    expect(onChanged).toHaveBeenCalledTimes(1);
  });

  it("says a copy was copied", () => {
    const { result } = setup();
    act(() => result.current.announceEntries(ADDED({ kind: "copied" })));
    expect(result.current.notice).toMatchObject({ kind: "done", line: entryLine("copied", { engine: "Codex", server: "alpha" }) });
  });

  it("Undo sends the receipt's engine and id and no project, returns the machine's context, and cannot be undone again", async () => {
    invoke.mockResolvedValue(reply("codex#2"));
    const { result, onChanged } = setup();
    act(() => result.current.announceEntries(ADDED()));
    let back: EngineContext | null = null;
    await act(async () => {
      back = await result.current.undo();
    });
    expect(calls("undo_mcp_switch")).toEqual([{ engineId: "codex", receiptId: "codex#1" }]);
    expect(back).toBe(CODEX);
    expect(result.current.notice).toEqual({
      kind: "done",
      line: "alpha is removed from Codex.",
      receiptEngineId: "codex",
      receiptId: null,
      undoable: false,
      pending: false,
    });
    expect(onChanged).toHaveBeenCalledTimes(2);
    await act(async () => {
      await result.current.undo();
    });
    expect(calls("undo_mcp_switch")).toHaveLength(1);
  });

  it("a repository add's Undo sends the repository, and returns no context to replace the machine's", async () => {
    invoke.mockResolvedValue(reply("codex#2"));
    const { result } = setup();
    act(() => result.current.announceEntries(ADDED({ project: "/work/repo" })));
    let back: EngineContext | null = CODEX;
    await act(async () => {
      back = await result.current.undo();
    });
    expect(calls("undo_mcp_switch")).toEqual([{ engineId: "codex", receiptId: "codex#1", project: "/work/repo" }]);
    expect(back).toBeNull();
  });

  it("an Undo the backend refuses shows the add's own line, keeps no Undo and asks for no rescan", async () => {
    invoke.mockRejectedValueOnce("not_undoable");
    const { result, onChanged } = setup();
    act(() => result.current.announceEntries(ADDED()));
    await act(async () => {
      await result.current.undo();
    });
    expect(result.current.notice).toEqual({ kind: "failed", line: addFailureLine("not_undoable", { engine: "Codex", server: "alpha" }) });
    expect(onChanged).toHaveBeenCalledTimes(1);
    await act(async () => {
      await result.current.undo();
    });
    expect(calls("undo_mcp_switch")).toHaveLength(1);
  });

  it("a reply that cannot be undone offers no Undo to press", async () => {
    const { result } = setup();
    act(() => result.current.announceEntries(ADDED({ reply: { context: CODEX, receipt_id: null, undoable: false } })));
    expect(result.current.notice).toMatchObject({ kind: "done", receiptId: null, undoable: false });
    await act(async () => {
      await result.current.undo();
    });
    expect(calls("undo_mcp_switch")).toEqual([]);
  });
});

const CLAUDE = context("claude-code", "Claude Code");
const GEMINI = context("gemini", "Gemini");
const BY_ID: Record<string, EngineContext> = { codex: CODEX, "claude-code": CLAUDE, gemini: GEMINI };

/** Two or three engines written in one add, in the order they were written. */
const GROUP = (engines: string[], project?: string): EntryGroup => ({
  kind: "added",
  source: "form",
  serverName: "alpha",
  project,
  outcomes: engines.map((id, i) => ({
    status: "added" as const,
    engineId: id,
    engineName: BY_ID[id].engine_name,
    reply: { context: BY_ID[id], receipt_id: `${id}#${i + 1}`, undoable: true as const },
  })),
});

/** Every Undo answers with the engine's context and a receipt of its own, unless `refuse` names that engine. */
function undoBackend(refuse: Record<string, string> = {}) {
  invoke.mockImplementation((cmd: string, args: { engineId: string }) => {
    const code = refuse[args.engineId];
    if (cmd === "undo_mcp_switch" && code) return Promise.reject(code);
    return Promise.resolve({ context: BY_ID[args.engineId], receipt_id: `undo-of-${args.engineId}`, undoable: true });
  });
}

describe("an add of several engines, announced as one group", () => {
  beforeEach(() => {
    invoke.mockReset();
  });

  it("names every engine written in one line, and offers one Undo", () => {
    const { result } = setup();
    act(() => result.current.announceEntries(GROUP(["codex", "claude-code"], "/work/repo")));
    expect(result.current.notice).toMatchObject({
      kind: "done",
      line: entryLine("added", { engine: "Codex and Claude Code", server: "alpha" }),
      undoable: true,
      pending: false,
    });
  });

  it("a group of two repository receipts sends the repository on every Undo, last made first", async () => {
    undoBackend();
    const { result } = setup();
    act(() => result.current.announceEntries(GROUP(["codex", "claude-code"], "/work/repo")));
    await act(async () => {
      await result.current.undo();
    });
    expect(calls("undo_mcp_switch")).toEqual([
      { engineId: "claude-code", receiptId: "claude-code#2", project: "/work/repo" },
      { engineId: "codex", receiptId: "codex#1", project: "/work/repo" },
    ]);
    expect(result.current.notice).toMatchObject({
      kind: "done",
      line: entryLine("undo_added", { engine: "Codex and Claude Code", server: "alpha" }),
    });
  });

  it("a machine group's Undo sends no project and hands each engine's context on as it lands", async () => {
    undoBackend();
    const { result, onContext } = setup();
    act(() => result.current.announceEntries(GROUP(["codex", "claude-code"])));
    await act(async () => {
      await result.current.undo();
    });
    expect(calls("undo_mcp_switch").every((a) => !("project" in (a as object)))).toBe(true);
    expect(onContext.mock.calls.map(([c]) => c.engine_id)).toEqual(["claude-code", "codex"]);
  });

  it("a repository group's Undo hands no context on, so a repository's rows never replace the machine's", async () => {
    undoBackend();
    const { result, onContext } = setup();
    act(() => result.current.announceEntries(GROUP(["codex", "claude-code"], "/work/repo")));
    await act(async () => {
      await result.current.undo();
    });
    expect(onContext).not.toHaveBeenCalled();
  });

  it("two receipts cause one rescan, and the Undo of both causes one more", async () => {
    undoBackend();
    const { result, onChanged } = setup();
    act(() => result.current.announceEntries(GROUP(["codex", "claude-code"], "/work/repo")));
    expect(onChanged).toHaveBeenCalledTimes(1);
    await act(async () => {
      await result.current.undo();
    });
    expect(onChanged).toHaveBeenCalledTimes(2);
  });

  it("a not_undoable on the second Undo stops the group and names the engine that stayed", async () => {
    undoBackend({ "claude-code": "not_undoable" });
    const { result, onChanged } = setup();
    act(() => result.current.announceEntries(GROUP(["codex", "claude-code", "gemini"], "/work/repo")));
    await act(async () => {
      await result.current.undo();
    });
    // Gemini went first and was taken back; Claude Code refused; Codex was never asked.
    expect(calls("undo_mcp_switch").map((a) => (a as { engineId: string }).engineId)).toEqual(["gemini", "claude-code"]);
    expect(result.current.notice).toEqual({
      kind: "failed",
      line: `${addLine("not_undoable", { engine: "Claude Code", server: "alpha", inRepository: true })} Hanger had already removed alpha from Gemini.`,
    });
    expect((result.current.notice as { line: string }).line).toContain("Claude Code");
    // What was taken back changed the lists, so one rescan; nothing is offered again.
    expect(onChanged).toHaveBeenCalledTimes(2);
    await act(async () => {
      await result.current.undo();
    });
    expect(calls("undo_mcp_switch")).toHaveLength(2);
  });

  it("a partial Undo names every engine already removed, in the order they were taken back", async () => {
    undoBackend({ codex: "not_undoable" });
    const { result } = setup();
    act(() => result.current.announceEntries(GROUP(["codex", "claude-code", "gemini"], "/work/repo")));
    await act(async () => {
      await result.current.undo();
    });
    expect((result.current.notice as { line: string }).line).toBe(
      `${addLine("not_undoable", { engine: "Codex", server: "alpha", inRepository: true })} Hanger had already removed alpha from Gemini and Claude Code.`
    );
  });

  it("an Undo that fails on its first engine says nothing was removed, so no earlier engine is named", async () => {
    undoBackend({ gemini: "not_undoable" });
    const { result } = setup();
    act(() => result.current.announceEntries(GROUP(["codex", "claude-code", "gemini"], "/work/repo")));
    await act(async () => {
      await result.current.undo();
    });
    expect(result.current.notice).toEqual({
      kind: "failed",
      line: addLine("not_undoable", { engine: "Gemini", server: "alpha", inRepository: true }),
    });
  });

  it("an Undo that fails on its first engine changes nothing and asks for no rescan", async () => {
    undoBackend({ "claude-code": "not_undoable" });
    const { result, onChanged } = setup();
    act(() => result.current.announceEntries(GROUP(["codex", "claude-code"], "/work/repo")));
    await act(async () => {
      await result.current.undo();
    });
    expect(calls("undo_mcp_switch")).toHaveLength(1);
    expect(onChanged).toHaveBeenCalledTimes(1);
  });

  it("an Undo's own receipts are not offered again", async () => {
    undoBackend();
    const { result } = setup();
    act(() => result.current.announceEntries(GROUP(["codex", "claude-code"], "/work/repo")));
    await act(async () => {
      await result.current.undo();
    });
    // Each undone engine answered with a receipt of its own (`undo-of-…`); none reaches the notice.
    expect(result.current.notice).toMatchObject({ kind: "done", receiptId: null, undoable: false, pending: false });
    await act(async () => {
      await result.current.undo();
    });
    expect(calls("undo_mcp_switch")).toHaveLength(2);
  });

  it("only the engines it wrote are named and undone; a refused one has no receipt", async () => {
    undoBackend();
    const { result, onChanged } = setup();
    const group = GROUP(["codex", "claude-code"], "/work/repo");
    act(() =>
      result.current.announceEntries({
        ...group,
        outcomes: [group.outcomes[0], { status: "refused", engineId: "claude-code", engineName: "Claude Code", code: "needs_trust" }],
      })
    );
    expect(result.current.notice).toMatchObject({ line: entryLine("added", { engine: "Codex", server: "alpha" }) });
    expect(onChanged).toHaveBeenCalledTimes(1);
    await act(async () => {
      await result.current.undo();
    });
    expect(calls("undo_mcp_switch")).toEqual([{ engineId: "codex", receiptId: "codex#1", project: "/work/repo" }]);
  });

  it("a group nothing was written for sets no notice and asks for no rescan", () => {
    const { result, onChanged } = setup();
    act(() =>
      result.current.announceEntries({
        kind: "added",
        source: "form",
        serverName: "alpha",
        outcomes: [{ status: "refused", engineId: "codex", engineName: "Codex", code: "already_there" }],
      })
    );
    expect(result.current.notice).toBeNull();
    expect(onChanged).not.toHaveBeenCalled();
  });

  it("a later switch replaces the group, so Undo takes back the switch and never a stale add", async () => {
    undoBackend();
    invoke.mockImplementationOnce(() => Promise.resolve({ context: CODEX, receipt_id: "switch#1", undoable: true }));
    const { result } = setup();
    act(() => result.current.announceEntries(GROUP(["codex", "claude-code"], "/work/repo")));
    await act(async () => {
      await result.current.switchServer({ engineId: "codex", engineName: "Codex", key: "k", serverName: "alpha", enabled: false });
    });
    await act(async () => {
      await result.current.undo();
    });
    expect(calls("undo_mcp_switch")).toEqual([{ engineId: "codex", receiptId: "switch#1" }]);
  });
});

/** The `mcp_server_added` event, as the hook hands it to PostHog. */
describe("the mcp_server_added event", () => {
  beforeEach(() => {
    invoke.mockReset();
    ph.capture.mockReset();
  });

  const sent = () => ph.capture.mock.calls.filter(([e]) => e === "mcp_server_added").map(([, p]) => p);

  it("an add of one engine sends the pinned keys and no first_refusal", () => {
    const { result } = setup();
    act(() => result.current.announceEntries(ADDED()));
    expect(sent()).toEqual([{ engines_ticked: 1, engines_added: 1, engines_refused: 0, scope: "global", source: "form" }]);
    expect(Object.keys(sent()[0] as object).sort()).toEqual(["engines_added", "engines_refused", "engines_ticked", "scope", "source"]);
  });

  it("a repository add with one engine refused sends the figures, the scope, the source and the first code", () => {
    const { result } = setup();
    const group = GROUP(["codex", "claude-code", "gemini"], "/work/repo");
    act(() =>
      result.current.announceEntries({
        ...group,
        source: "json",
        outcomes: [
          group.outcomes[0],
          { status: "refused", engineId: "claude-code", engineName: "Claude Code", code: "needs_trust" },
          { status: "refused", engineId: "gemini", engineName: "Gemini", code: "already_there" },
        ],
      })
    );
    expect(sent()).toEqual([
      { engines_ticked: 3, engines_added: 1, engines_refused: 2, scope: "repository", source: "json", first_refusal: "needs_trust" },
    ]);
  });

  it("carries no server name, repository, engine name or text from the backend", () => {
    const { result } = setup();
    const group = GROUP(["codex", "claude-code"], "/Users/canary/secret-repo");
    act(() =>
      result.current.announceEntries({
        ...group,
        serverName: "CANARY-server",
        outcomes: [
          group.outcomes[0],
          { status: "refused", engineId: "claude-code", engineName: "Claude Code", code: "Couldn't write /Users/canary/.claude.json" },
        ],
      })
    );
    const text = JSON.stringify(sent());
    expect(text).not.toMatch(/canary|CANARY|alpha|Codex|Claude|\/work|codex/);
    expect(sent()[0]).toMatchObject({ first_refusal: "other" });
  });

  it("an add that wrote no engine sends nothing", () => {
    const { result } = setup();
    act(() =>
      result.current.announceEntries({
        kind: "added",
        source: "form",
        serverName: "alpha",
        outcomes: [{ status: "refused", engineId: "codex", engineName: "Codex", code: "already_there" }],
      })
    );
    expect(sent()).toEqual([]);
  });

  it("an Undo sends no event of its own", async () => {
    undoBackend();
    const { result } = setup();
    act(() => result.current.announceEntries(GROUP(["codex", "claude-code"], "/work/repo")));
    await act(async () => {
      await result.current.undo();
    });
    expect(sent()).toHaveLength(1);
  });
});

// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, act } from "@testing-library/react";
import { useMcpSwitch } from "./useMcpSwitch";
import { addFailureLine, entryLine } from "../utils/switchCopy";
import type { EngineContext, SwitchReply } from "../types/engineContext";

/**
 * The notice after an add or a copy, and the one Undo behind it. Today's `announceEntry` is the Add server
 * form's only way in; these pin what the form sees now, so that replacing it with a group (docs/plans/
 * 2026-12-01-add-server-redesign.md, section 8, A2) can be shown to leave the old screen as it was.
 */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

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

const ADDED = { kind: "added" as const, engineId: "codex", engineName: "Codex", serverName: "alpha", reply: reply("codex#1") };

function setup() {
  const onChanged = vi.fn();
  const onContext = vi.fn();
  const hook = renderHook(() => useMcpSwitch({ onChanged, onContext }));
  return { onChanged, onContext, result: hook.result };
}

const calls = (cmd: string) => invoke.mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

describe("an add, as the form announces it today", () => {
  beforeEach(() => invoke.mockReset());

  it("says the server is added, keeps the receipt and its engine, and asks for one rescan", () => {
    const { result, onChanged } = setup();
    act(() => result.current.announceEntry(ADDED));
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
    act(() => result.current.announceEntry({ ...ADDED, kind: "copied" }));
    expect(result.current.notice).toMatchObject({ kind: "done", line: entryLine("copied", { engine: "Codex", server: "alpha" }) });
  });

  it("Undo sends the receipt's engine and id and no project, returns the machine's context, and cannot be undone again", async () => {
    invoke.mockResolvedValue(reply("codex#2"));
    const { result, onChanged } = setup();
    act(() => result.current.announceEntry(ADDED));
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
    act(() => result.current.announceEntry({ ...ADDED, project: "/work/repo" }));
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
    act(() => result.current.announceEntry(ADDED));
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
    act(() => result.current.announceEntry({ ...ADDED, reply: { context: CODEX, receipt_id: null, undoable: false } }));
    expect(result.current.notice).toMatchObject({ kind: "done", receiptId: null, undoable: false });
    await act(async () => {
      await result.current.undo();
    });
    expect(calls("undo_mcp_switch")).toEqual([]);
  });
});

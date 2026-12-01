// @vitest-environment happy-dom
import { describe, it, expect, vi } from "vitest";
import { renderHook, act } from "@testing-library/react";
import { useAddServer, type AddApi } from "./useAddServer";
import type { SwitchReply } from "../types/engineContext";
import type { NewServer } from "../types/newServer";

/**
 * Undo, one engine at a time (docs/plans/2026-12-01-add-server-redesign.md, section 5): `undo_mcp_switch` with the
 * receipt the add left, the repository when the add went into one, and no Redo; a refusal leaves the engine added
 * and says why only when Undo was pressed.
 */

const SERVER: NewServer = { name: "alpha", launch: { kind: "command", command: "npx", args: ["-y", "alpha"] }, env: [], headers: [] };
const ENGINES = [
  { id: "claude-code", name: "Claude Code" },
  { id: "codex", name: "Codex" },
];
// The wire type ties a missing receipt to `undoable: false`; the tests also need the two apart.
const reply = (receipt: string | null, undoable = true) => ({ context: {} as SwitchReply["context"], receipt_id: receipt, undoable }) as SwitchReply;

function deferred<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((res) => (resolve = res));
  return { promise, resolve };
}

function setup(over: Partial<AddApi> = {}) {
  const add = vi.fn(async (id: string) => reply(`r-${id}`));
  const undo = (over.undo as ReturnType<typeof vi.fn> | undefined) ?? vi.fn().mockResolvedValue(reply("undo-receipt"));
  const api = { add, ...over, undo } as AddApi;
  return { ...renderHook(() => useAddServer(api)), undo, add };
}

describe("useAddServer, Undo", () => {
  it("asks the engine's receipt back, with the repository, and marks the engine removed", async () => {
    const { result, undo } = setup();
    await act(() => result.current.add({ engines: ENGINES, server: SERVER, project: "/repo" }));
    let changed: unknown;
    await act(async () => void (changed = await result.current.undo("codex")));
    expect(changed).toBe(true);
    expect(undo).toHaveBeenCalledTimes(1);
    expect(undo).toHaveBeenCalledWith("codex", "r-codex", "/repo");
    expect([...result.current.removed]).toEqual(["codex"]);
    // The other engine is still added and still undoable; the outcomes are untouched.
    expect(result.current.outcomes.map((o) => o.status)).toEqual(["added", "added"]);
  });

  it("offers no Redo: a removed engine cannot be undone again, and nothing re-adds it", async () => {
    const { result, undo, add } = setup();
    await act(() => result.current.add({ engines: ENGINES.slice(0, 1), server: SERVER }));
    await act(() => result.current.undo("claude-code"));
    await act(async () => void (await result.current.undo("claude-code")));
    expect(undo).toHaveBeenCalledTimes(1);
    expect(add).toHaveBeenCalledTimes(1);
  });

  it("a refused Undo leaves the engine added, keeps its code, and does not stop the other engine's", async () => {
    const undo = vi.fn().mockRejectedValueOnce("not_undoable").mockResolvedValueOnce(reply("u"));
    const { result } = setup({ undo });
    await act(() => result.current.add({ engines: ENGINES, server: SERVER }));
    let first: unknown;
    await act(async () => void (first = await result.current.undo("claude-code")));
    expect(first).toBe(false);
    expect(result.current.undoRefused).toEqual({ "claude-code": "not_undoable" });
    expect(result.current.removed.has("claude-code")).toBe(false);
    await act(() => result.current.undo("codex"));
    expect([...result.current.removed]).toEqual(["codex"]);
  });

  it("sends nothing for an engine that was refused, has no receipt, or is unknown", async () => {
    const add = vi.fn().mockRejectedValueOnce("write_failed").mockResolvedValueOnce(reply(null, false));
    const { result, undo } = setup({ add });
    await act(() => result.current.add({ engines: ENGINES, server: SERVER }));
    for (const id of ["claude-code", "codex", "gemini-cli"]) await act(() => result.current.undo(id));
    expect(undo).not.toHaveBeenCalled();
  });

  it("a second press while one Undo is in flight sends nothing, and the engine shows as undoing", async () => {
    const gate = deferred<SwitchReply>();
    const { result, undo } = setup({ undo: vi.fn().mockReturnValue(gate.promise) });
    await act(() => result.current.add({ engines: ENGINES.slice(0, 1), server: SERVER }));
    let first!: Promise<unknown>;
    await act(async () => {
      first = result.current.undo("claude-code");
      await result.current.undo("claude-code");
    });
    expect(undo).toHaveBeenCalledTimes(1);
    expect(result.current.undoing.has("claude-code")).toBe(true);
    await act(async () => gate.resolve(reply("u")));
    await first;
    expect(result.current.undoing.has("claude-code")).toBe(false);
    expect(result.current.removed.has("claude-code")).toBe(true);
  });

  it("a new add and reset forget what was removed and refused", async () => {
    const { result } = setup({ undo: vi.fn().mockRejectedValue("not_undoable") });
    await act(() => result.current.add({ engines: ENGINES, server: SERVER }));
    await act(() => result.current.undo("codex"));
    expect(result.current.undoRefused.codex).toBe("not_undoable");
    await act(() => result.current.add({ engines: ENGINES, server: SERVER }));
    expect(result.current.undoRefused).toEqual({});
    act(() => result.current.reset());
    expect(result.current.removed.size).toBe(0);
  });

  it("the live call sends undo_mcp_switch with the repository only when there is one", async () => {
    const invoke = vi.fn().mockResolvedValue(reply("u"));
    vi.resetModules();
    vi.doMock("@tauri-apps/api/core", () => ({ invoke }));
    const { useAddServer: live } = await import("./useAddServer");
    const { result } = renderHook(() => live());
    await act(() => result.current.add({ engines: ENGINES.slice(0, 1), server: SERVER }));
    await act(() => result.current.undo("claude-code"));
    expect(invoke).toHaveBeenLastCalledWith("undo_mcp_switch", { engineId: "claude-code", receiptId: expect.any(String) });
    vi.doUnmock("@tauri-apps/api/core");
  });
});

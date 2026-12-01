// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, act } from "@testing-library/react";
import { useAddServer, type AddApi } from "./useAddServer";
import type { SwitchReply } from "../types/engineContext";
import type { NewServer } from "../types/newServer";

/**
 * The hook behind the Add server screen's Add button (docs/plans/2026-12-01-add-server-redesign.md, section 5):
 * one `add_mcp_server` call per ticked engine, in order, one at a time; a refusal never stops the rest and never
 * rolls anything back; Try again re-sends only an engine that was refused; a second press while a write is in
 * flight sends nothing.
 */

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

const SERVER: NewServer = { name: "alpha", launch: { kind: "command", command: "npx", args: ["-y", "alpha"] }, env: [], headers: [] };
const ENGINES = [
  { id: "claude-code", name: "Claude Code" },
  { id: "codex", name: "Codex" },
  { id: "gemini-cli", name: "Gemini CLI" },
];
const reply = (receipt: string): SwitchReply => ({ context: {} as SwitchReply["context"], receipt_id: receipt, undoable: true });

/** A call that stays open until the test settles it. */
function deferred<T>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => ((resolve = res), (reject = rej)));
  return { promise, resolve, reject };
}

const api = (add: AddApi["add"]): AddApi => ({ add, undo: vi.fn() });

describe("useAddServer", () => {
  beforeEach(() => invoke.mockReset());

  it("writes one engine at a time, in the order given, and starts the next only after the last answered", async () => {
    const gates = [deferred<SwitchReply>(), deferred<SwitchReply>(), deferred<SwitchReply>()];
    const started: string[] = [];
    const add = vi.fn((id: string) => {
      started.push(id);
      return gates[started.length - 1].promise;
    });
    const { result } = renderHook(() => useAddServer(api(add)));
    let done!: Promise<unknown>;
    act(() => {
      done = result.current.add({ engines: ENGINES, server: SERVER });
    });
    expect(started).toEqual(["claude-code"]);
    await act(async () => gates[0].resolve(reply("r1")));
    expect(started).toEqual(["claude-code", "codex"]);
    await act(async () => gates[1].resolve(reply("r2")));
    expect(started).toEqual(["claude-code", "codex", "gemini-cli"]);
    await act(async () => gates[2].resolve(reply("r3")));
    await done;
    expect(result.current.outcomes.map((o) => [o.engineId, o.status])).toEqual([
      ["claude-code", "added"],
      ["codex", "added"],
      ["gemini-cli", "added"],
    ]);
    expect(result.current.adding).toBe(false);
  });

  it("shows each engine's outcome as it lands", async () => {
    const gate = deferred<SwitchReply>();
    const add = vi.fn().mockResolvedValueOnce(reply("r1")).mockReturnValueOnce(gate.promise);
    const { result } = renderHook(() => useAddServer(api(add)));
    act(() => void result.current.add({ engines: ENGINES.slice(0, 2), server: SERVER }));
    await vi.waitFor(() => expect(result.current.outcomes).toHaveLength(1));
    expect(result.current.adding).toBe(true);
    await act(async () => gate.resolve(reply("r2")));
    expect(result.current.outcomes).toHaveLength(2);
  });

  it("passes the server, the repository and the copy source to every call", async () => {
    const add = vi.fn().mockResolvedValue(reply("r"));
    const { result } = renderHook(() => useAddServer(api(add)));
    await act(() => result.current.add({ engines: ENGINES.slice(0, 2), server: SERVER, project: "/repo", copyFrom: "key-1" }));
    expect(add).toHaveBeenNthCalledWith(1, "claude-code", SERVER, "/repo", "key-1");
    expect(add).toHaveBeenNthCalledWith(2, "codex", SERVER, "/repo", "key-1");
  });

  it("goes on after a refusal, keeps the code, and never undoes the engines already written", async () => {
    const add = vi.fn().mockResolvedValueOnce(reply("r1")).mockRejectedValueOnce("needs_trust").mockResolvedValueOnce(reply("r3"));
    const { result } = renderHook(() => useAddServer(api(add)));
    await act(() => result.current.add({ engines: ENGINES, server: SERVER }));
    expect(add).toHaveBeenCalledTimes(3);
    expect(result.current.outcomes).toMatchObject([
      { engineId: "claude-code", engineName: "Claude Code", status: "added" },
      { engineId: "codex", engineName: "Codex", status: "refused", code: "needs_trust" },
      { engineId: "gemini-cli", status: "added" },
    ]);
  });

  it("reads a rejection that is not a code as an empty code, never as text", async () => {
    const add = vi.fn().mockRejectedValue(new Error("secret path /Users/x"));
    const { result } = renderHook(() => useAddServer(api(add)));
    await act(() => result.current.add({ engines: ENGINES.slice(0, 1), server: SERVER }));
    expect(result.current.outcomes[0]).toMatchObject({ status: "refused", code: "" });
    expect(JSON.stringify(result.current.outcomes)).not.toContain("/Users/x");
  });

  it("sends nothing for a second press while a write is in flight", async () => {
    const gate = deferred<SwitchReply>();
    const add = vi.fn().mockReturnValue(gate.promise);
    const { result } = renderHook(() => useAddServer(api(add)));
    let first!: Promise<unknown>;
    let second: unknown;
    await act(async () => {
      first = result.current.add({ engines: ENGINES.slice(0, 1), server: SERVER });
      second = await result.current.add({ engines: ENGINES, server: SERVER });
    });
    expect(second).toBeNull();
    expect(add).toHaveBeenCalledTimes(1);
    await act(async () => gate.resolve(reply("r")));
    await first;
  });

  it("Try again re-sends only the engine that was refused, with the same request", async () => {
    const add = vi.fn().mockResolvedValueOnce(reply("r1")).mockRejectedValueOnce("write_failed").mockResolvedValueOnce(reply("r2"));
    const { result } = renderHook(() => useAddServer(api(add)));
    await act(() => result.current.add({ engines: ENGINES.slice(0, 2), server: SERVER, project: "/repo" }));
    await act(() => result.current.retry("codex"));
    expect(add).toHaveBeenCalledTimes(3);
    expect(add).toHaveBeenLastCalledWith("codex", SERVER, "/repo", undefined);
    expect(result.current.outcomes).toMatchObject([
      { engineId: "claude-code", status: "added" },
      { engineId: "codex", status: "added" },
    ]);
  });

  it("never re-sends an engine that was added, and ignores Try again before there is anything to retry", async () => {
    const add = vi.fn().mockResolvedValue(reply("r"));
    const { result } = renderHook(() => useAddServer(api(add)));
    expect(await act(() => result.current.retry("codex"))).toBeNull();
    await act(() => result.current.add({ engines: ENGINES.slice(0, 1), server: SERVER }));
    expect(await act(() => result.current.retry("claude-code"))).toBeNull();
    expect(add).toHaveBeenCalledTimes(1);
  });

  it("a retry that is refused again keeps the engine refused, with the new code", async () => {
    const add = vi.fn().mockRejectedValueOnce("write_failed").mockRejectedValueOnce("unparseable");
    const { result } = renderHook(() => useAddServer(api(add)));
    await act(() => result.current.add({ engines: ENGINES.slice(0, 1), server: SERVER }));
    await act(() => result.current.retry("claude-code"));
    expect(result.current.outcomes[0]).toMatchObject({ status: "refused", code: "unparseable" });
  });

  it("a new add replaces the last one's outcomes, and reset clears them", async () => {
    const add = vi.fn().mockResolvedValue(reply("r"));
    const { result } = renderHook(() => useAddServer(api(add)));
    await act(() => result.current.add({ engines: ENGINES, server: SERVER }));
    await act(() => result.current.add({ engines: ENGINES.slice(1, 2), server: SERVER }));
    expect(result.current.outcomes.map((o) => o.engineId)).toEqual(["codex"]);
    act(() => result.current.reset());
    expect(result.current.outcomes).toEqual([]);
    expect(result.current.request).toBeNull();
  });

  it("the live api sends add_mcp_server with the repository and the copy source only when there are some", async () => {
    invoke.mockResolvedValue(reply("r"));
    const { result } = renderHook(() => useAddServer());
    await act(() => result.current.add({ engines: ENGINES.slice(0, 1), server: SERVER }));
    expect(invoke).toHaveBeenLastCalledWith("add_mcp_server", { engineId: "claude-code", server: SERVER });
    await act(() => result.current.add({ engines: ENGINES.slice(0, 1), server: SERVER, project: "/repo", copyFrom: "k" }));
    expect(invoke).toHaveBeenLastCalledWith("add_mcp_server", { engineId: "claude-code", server: SERVER, project: "/repo", copyFrom: "k" });
  });
});

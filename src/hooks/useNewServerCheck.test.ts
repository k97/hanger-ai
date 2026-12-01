// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { renderHook, act, cleanup } from "@testing-library/react";
import { useNewServerCheck, CHECK_DEBOUNCE_MS, CHECK_TIMEOUT_MS, type CheckApi } from "./useNewServerCheck";
import type { NewServer, NewServerCheck } from "../types/newServer";

/**
 * The verdict behind the engine rows (docs/plans/2026-12-01-add-server-redesign.md, 4.2 and A3): `check_new_server`
 * after the entry settles, the earlier answer kept as stale while a new one is in flight, five seconds and no answer
 * is its own state, and a window that regains focus asks again.
 */

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

const SERVER: NewServer = { name: "alpha", launch: { kind: "command", command: "npx", args: ["-y", "alpha"] }, env: [], headers: [] };
const OTHER: NewServer = { ...SERVER, name: "beta" };
const ANSWER: NewServerCheck = { fields: [], findings: [], engines: [{ engine_id: "codex", take: { kind: "ok" }, note: null }] };
const LATER: NewServerCheck = { fields: [], findings: [], engines: [{ engine_id: "codex", take: { kind: "limit", code: "needs_trust" }, note: null }] };

function deferred<T>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => ((resolve = res), (reject = rej)));
  return { promise, resolve, reject };
}
const api = (check: CheckApi["check"]): CheckApi => ({ check });
const tick = (ms: number) => act(async () => void (await vi.advanceTimersByTimeAsync(ms)));

describe("useNewServerCheck", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    invoke.mockReset();
  });
  afterEach(() => {
    cleanup();
    vi.useRealTimers();
  });

  it("is idle, and asks nothing, with no entry", async () => {
    const check = vi.fn();
    const { result } = renderHook(() => useNewServerCheck(null, {}, api(check)));
    await tick(CHECK_TIMEOUT_MS * 2);
    expect(result.current.status).toBe("idle");
    expect(result.current.check).toBeNull();
    expect(check).not.toHaveBeenCalled();
  });

  it("asks at once for the first entry, says it is checking, then holds the answer", async () => {
    const gate = deferred<NewServerCheck>();
    const check = vi.fn().mockReturnValue(gate.promise);
    const { result } = renderHook(() => useNewServerCheck(SERVER, { project: "/repo", copyFrom: "k" }, api(check)));
    expect(result.current.status).toBe("checking");
    await tick(0);
    expect(check).toHaveBeenCalledWith(SERVER, "/repo", "k");
    await act(async () => gate.resolve(ANSWER));
    expect(result.current.status).toBe("ready");
    expect(result.current.check).toEqual(ANSWER);
  });

  it("waits for a pause after an edit, asks once for the last one, and keeps the old answer as stale meanwhile", async () => {
    const check = vi.fn().mockResolvedValueOnce(ANSWER).mockResolvedValueOnce(LATER);
    const { result, rerender } = renderHook(({ s }) => useNewServerCheck(s, {}, api(check)), { initialProps: { s: SERVER } });
    await tick(0);
    expect(result.current.status).toBe("ready");
    rerender({ s: { ...SERVER, name: "b" } });
    rerender({ s: OTHER });
    expect(result.current.status).toBe("checking");
    expect(result.current.check).toEqual(ANSWER);
    await tick(CHECK_DEBOUNCE_MS - 1);
    expect(check).toHaveBeenCalledTimes(1);
    await tick(1);
    expect(check).toHaveBeenCalledTimes(2);
    expect(check).toHaveBeenLastCalledWith(OTHER, undefined, undefined);
    expect(result.current.check).toEqual(LATER);
    expect(result.current.status).toBe("ready");
  });

  it("asks again when the scope changes, with or without the repository", async () => {
    const check = vi.fn().mockResolvedValue(ANSWER);
    const { rerender } = renderHook(({ project }) => useNewServerCheck(SERVER, { project }, api(check)), {
      initialProps: { project: "/repo" as string | undefined },
    });
    await tick(0);
    rerender({ project: undefined });
    await tick(CHECK_DEBOUNCE_MS);
    expect(check).toHaveBeenNthCalledWith(1, SERVER, "/repo", undefined);
    expect(check).toHaveBeenNthCalledWith(2, SERVER, undefined, undefined);
  });

  it("five seconds with no answer is its own state, and a late answer still lands", async () => {
    const gate = deferred<NewServerCheck>();
    const { result } = renderHook(() => useNewServerCheck(SERVER, {}, api(vi.fn().mockReturnValue(gate.promise))));
    await tick(CHECK_TIMEOUT_MS - 1);
    expect(result.current.status).toBe("checking");
    await tick(1);
    expect(result.current.status).toBe("timeout");
    await act(async () => gate.resolve(ANSWER));
    expect(result.current.status).toBe("ready");
  });

  it("a refusal of the whole call is a failure with its code, and a rejection that is not a code has none", async () => {
    const { result } = renderHook(() => useNewServerCheck(SERVER, {}, api(vi.fn().mockRejectedValue("not_found"))));
    await tick(0);
    expect(result.current).toMatchObject({ status: "failed", code: "not_found" });
    const other = renderHook(() => useNewServerCheck(SERVER, {}, api(vi.fn().mockRejectedValue(new Error("/Users/x")))));
    await tick(0);
    expect(other.result.current).toMatchObject({ status: "failed", code: "" });
  });

  it("an answer that arrives after a newer question is not shown", async () => {
    const slow = deferred<NewServerCheck>();
    const check = vi.fn().mockReturnValueOnce(slow.promise).mockResolvedValueOnce(LATER);
    const { result, rerender } = renderHook(({ s }) => useNewServerCheck(s, {}, api(check)), { initialProps: { s: SERVER } });
    await tick(0);
    rerender({ s: OTHER });
    await tick(CHECK_DEBOUNCE_MS);
    expect(result.current.check).toEqual(LATER);
    await act(async () => slow.resolve(ANSWER));
    expect(result.current.check).toEqual(LATER);
  });

  it("asks again when the window regains focus, and stops listening when it unmounts", async () => {
    const check = vi.fn().mockResolvedValue(ANSWER);
    const { unmount } = renderHook(() => useNewServerCheck(SERVER, {}, api(check)));
    await tick(0);
    await act(async () => void window.dispatchEvent(new Event("focus")));
    await tick(0);
    expect(check).toHaveBeenCalledTimes(2);
    unmount();
    window.dispatchEvent(new Event("focus"));
    await tick(CHECK_DEBOUNCE_MS);
    expect(check).toHaveBeenCalledTimes(2);
  });

  it("the live call sends the entry, and the repository and copy source only when there are some", async () => {
    invoke.mockResolvedValue(ANSWER);
    renderHook(() => useNewServerCheck(SERVER, {}));
    await tick(0);
    expect(invoke).toHaveBeenLastCalledWith("check_new_server", { server: SERVER });
    renderHook(() => useNewServerCheck(SERVER, { project: "/repo", copyFrom: "k" }));
    await tick(0);
    expect(invoke).toHaveBeenLastCalledWith("check_new_server", { server: SERVER, project: "/repo", copyFrom: "k" });
  });
});

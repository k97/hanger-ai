// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, act, waitFor } from "@testing-library/react";
import { useProjectContexts } from "./useProjectContexts";
import type { EngineContext } from "../types/engineContext";

/**
 * One repository's engine contexts (Task 9 of
 * docs/plans/2026-11-28-slice2-per-project-plan.md): read with the
 * repository's root as `project`, and a switch reply's context replaces
 * that engine's entry.
 */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

const ROOT = "/home/user/project";

const ctx = (engine_id: string, state: "on" | "off"): EngineContext => ({
  engine_id,
  engine_key: engine_id.replace("-", "_"),
  engine_name: engine_id,
  applies: null,
  switches_by_name: false, can_add_servers: false, can_add_servers_in_project: false,
  items: [
    {
      key: `/home/user/.claude.json:${engine_id}-beta`,
      name: "beta",
      tier: "user",
      config_path: "~/.claude.json",
      state,
      read_only: null,
      estimated_tokens: null,
      tool_count: null,
    },
  ],
  on_count: state === "on" ? 1 : 0,
  off_count: state === "off" ? 1 : 0,
  measured_on_count: 0,
  on_tokens_measured: 0,
});

// A block body: a function returned from beforeEach is run as its teardown,
// and mockReset returns the spy, which would call `invoke` once more.
beforeEach(() => {
  invoke.mockReset();
});

describe("useProjectContexts", () => {
  it("reads the contexts with the repository's root as the project", async () => {
    invoke.mockResolvedValue([ctx("claude-code", "on")]);
    const { result } = renderHook(() => useProjectContexts(ROOT));
    expect(result.current.contexts).toBeNull();
    await waitFor(() => expect(result.current.contexts).not.toBeNull());
    expect(invoke).toHaveBeenCalledWith("get_engine_contexts", { project: ROOT });
    expect(result.current.contexts!.map((c) => c.engine_id)).toEqual(["claude-code"]);
  });

  it("replaces only the replying engine's entry", async () => {
    invoke.mockResolvedValue([ctx("claude-code", "on"), ctx("codex", "on")]);
    const { result } = renderHook(() => useProjectContexts(ROOT));
    await waitFor(() => expect(result.current.contexts).not.toBeNull());
    act(() => result.current.record(ctx("codex", "off")));
    expect(result.current.contexts!.map((c) => [c.engine_id, c.items[0].state])).toEqual([
      ["claude-code", "on"],
      ["codex", "off"],
    ]);
  });

  it("ignores a null reply", async () => {
    invoke.mockResolvedValue([ctx("claude-code", "on")]);
    const { result } = renderHook(() => useProjectContexts(ROOT));
    await waitFor(() => expect(result.current.contexts).not.toBeNull());
    const before = result.current.contexts;
    act(() => result.current.record(null));
    expect(result.current.contexts).toBe(before);
  });

  it("reads again when the refresh key moves, never from a reply", async () => {
    invoke.mockResolvedValue([ctx("claude-code", "on")]);
    const { result, rerender } = renderHook(({ k }) => useProjectContexts(ROOT, k), { initialProps: { k: 1 } });
    await waitFor(() => expect(result.current.contexts).not.toBeNull());
    expect(invoke).toHaveBeenCalledTimes(1);
    invoke.mockResolvedValue([ctx("claude-code", "off")]);
    rerender({ k: 2 });
    await waitFor(() => expect(result.current.contexts![0].items[0].state).toBe("off"));
    expect(invoke).toHaveBeenCalledTimes(2);
  });

  it("stays unread when the read fails", async () => {
    invoke.mockImplementation(async () => {
      throw new Error("boom");
    });
    const { result } = renderHook(() => useProjectContexts(ROOT));
    await act(async () => {});
    expect(invoke.mock.calls).toEqual([["get_engine_contexts", { project: ROOT }]]);
    expect(result.current.contexts).toBeNull();
  });
});

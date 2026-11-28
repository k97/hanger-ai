// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { renderHook, act, cleanup } from "@testing-library/react";
import { useMcpProposals, POLL_MS } from "./useMcpProposals";

/**
 * The app asks for waiting proposals every 3 s while the window is visible,
 * and once more when it gains focus (P1's global constraints): no event, so
 * the README's three events stay true.
 */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

let visibility: DocumentVisibilityState = "visible";

const listCalls = () => invoke.mock.calls.filter(([cmd]) => cmd === "list_mcp_proposals").length;

describe("useMcpProposals", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    invoke.mockReset();
    invoke.mockResolvedValue({ proposals: [], count: 0 });
    visibility = "visible";
    vi.spyOn(document, "visibilityState", "get").mockImplementation(() => visibility);
  });
  afterEach(() => {
    // Unmount every hook, or an earlier test's focus listener answers too.
    cleanup();
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it("polls every POLL_MS while visible, from mount", () => {
    expect(POLL_MS).toBe(3000);
    renderHook(() => useMcpProposals());
    expect(listCalls()).toBe(1);
    act(() => void vi.advanceTimersByTime(3000));
    expect(listCalls()).toBe(2);
    act(() => void vi.advanceTimersByTime(3000));
    expect(listCalls()).toBe(3);
  });

  it("does not poll while hidden", () => {
    visibility = "hidden";
    renderHook(() => useMcpProposals());
    act(() => void vi.advanceTimersByTime(9000));
    expect(listCalls()).toBe(0);
  });

  it("asks once on window focus", () => {
    visibility = "hidden";
    renderHook(() => useMcpProposals());
    act(() => void window.dispatchEvent(new Event("focus")));
    expect(listCalls()).toBe(1);
  });

  it("stops on unmount", () => {
    const hook = renderHook(() => useMcpProposals());
    hook.unmount();
    act(() => void vi.advanceTimersByTime(9000));
    act(() => void window.dispatchEvent(new Event("focus")));
    expect(listCalls()).toBe(1);
  });

  it("hands back what the backend answered", async () => {
    const pending = { proposals: [], count: 0 };
    invoke.mockResolvedValue(pending);
    const hook = renderHook(() => useMcpProposals());
    await act(async () => {
      await Promise.resolve();
    });
    expect(hook.result.current.pending).toEqual(pending);
  });
});

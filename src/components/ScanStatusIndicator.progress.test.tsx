// @vitest-environment happy-dom
/** The foot line while session files are read, over a mocked Tauri API: logic, not UI evidence. */
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, cleanup, act } from "@testing-library/react";
import { ScanStatusIndicator } from "./ScanStatusIndicator";
import type { ScanStatus } from "../hooks/useScanStatus";
import type { UsageProgress } from "../types/usage";

/** Set, the `usage-progress` listener is not up until the test calls `listening`. */
let holdListener = false;
let listening: () => void;
/** What `get_usage_progress` answers; a test may hold the answer back. */
let ask: () => Promise<unknown>;
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string) => (cmd === "get_usage_progress" ? ask() : null)),
}));
let emit: ((e: { payload: UsageProgress }) => void) | null = null;
const unlisten = vi.fn();
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, handler: (e: { payload: UsageProgress }) => void) => {
    if (name !== "usage-progress") return () => {};
    emit = handler;
    if (holdListener) await new Promise<void>((r) => (listening = r));
    return unlisten;
  }),
}));

afterEach(() => {
  cleanup();
  emit = null;
  holdListener = false;
  unlisten.mockClear();
});

const idle: ScanStatus = { phase: "idle", activeRootLabel: null, queued: 0 };
const scanning: ScanStatus = { phase: "scanning", activeRootLabel: "ledger-web", queued: 2 };
const resolving: ScanStatus = { phase: "resolving", activeRootLabel: null, queued: 0 };
const first = (percent: number | null): UsageProgress => ({ first_read_done: false, percent });
const later = (percent: number | null): UsageProgress => ({ first_read_done: true, percent });
const foot = () => document.body.textContent;

describe("the foot line during a read", () => {
  it("the foot line shows a scan over a read, and a read over the stamp", () => {
    ask = async () => null;
    const stamp = new Date(Date.now() - 4 * 60_000);
    const line = (status: ScanStatus, progress: UsageProgress | null) => (
      <ScanStatusIndicator status={status} progress={progress} scannedAt={stamp} />
    );
    const { rerender } = render(line(scanning, first(38)));
    expect(foot()).toBe("Scanning ledger-web · 2 queued");
    rerender(line(resolving, first(38)));
    expect(foot()).toBe("Resolving links");
    rerender(line(idle, first(38)));
    expect(foot()).toBe("Reading session files · 38%");
    rerender(line(idle, later(0)));
    expect(foot()).toBe("Catching up on session files · 0%");
    // Not a live region: the figure moves too often to be read out.
    expect(document.querySelector("[aria-live], [role=status]")).toBeNull();
    for (const none of [first(null), later(null), null]) {
      rerender(line(idle, none));
      expect(foot()).toBe("Scanned 4 min ago");
    }
  });

  it("a caller that keeps no stamp shows a read, and nothing without one", () => {
    ask = async () => null;
    const { rerender, container } = render(<ScanStatusIndicator status={idle} progress={first(12)} />);
    expect(foot()).toBe("Reading session files · 12%");
    rerender(<ScanStatusIndicator status={idle} progress={first(null)} />);
    expect(container.firstChild).toBeNull();
  });
});

describe("useUsageProgress, through the foot line", () => {
  const draw = async () => {
    const view = render(<ScanStatusIndicator status={idle} />);
    await act(async () => {});
    return view;
  };
  const tell = (payload: UsageProgress) => act(async () => emit!({ payload }));

  it("asks once, then follows the events, and stops listening", async () => {
    ask = vi.fn(async () => first(20));
    const view = await draw();
    expect(foot()).toBe("Reading session files · 20%");
    await tell(first(55));
    expect(foot()).toBe("Reading session files · 55%");
    await tell(later(null));
    expect(foot()).toBe("");
    expect(ask).toHaveBeenCalledTimes(1);
    view.unmount();
    await act(async () => {});
    expect(unlisten).toHaveBeenCalled();
  });

  it("an answer that lands after a newer event does not overwrite it", async () => {
    let answer!: (v: UsageProgress) => void;
    ask = () => new Promise((r) => (answer = r));
    await draw();
    await tell(later(null));
    await act(async () => answer(first(38)));
    expect(foot()).toBe("");
  });

  it("asks only once it is listening, so a read cannot end between the two unheard", async () => {
    holdListener = true;
    ask = vi.fn(async () => first(20));
    await draw();
    expect(ask).not.toHaveBeenCalled();
    await act(async () => listening());
    expect(ask).toHaveBeenCalledTimes(1);
    expect(foot()).toBe("Reading session files · 20%");
  });

  it("a rejected or empty answer shows nothing", async () => {
    ask = async () => {
      throw "usage_progress_failed";
    };
    await draw();
    expect(foot()).toBe("");
    cleanup();
    ask = async () => undefined;
    await draw();
    expect(foot()).toBe("");
  });
});

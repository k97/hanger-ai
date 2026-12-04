// @vitest-environment happy-dom
import { render, screen, cleanup, renderHook, waitFor, act } from "@testing-library/react";
import { describe, it, expect, afterEach, vi } from "vitest";
import UsageSection from "./UsageSection";
import { useUsageQuery } from "../hooks/useUsage";
import type { AssetUsage, CallFigures, EngineLine } from "../types/usage";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invoke(...a) }));
let changed: (() => void) | null = null;
const unlisten = vi.fn();
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, handler: () => void) => {
    if (name === "usage-changed") changed = handler;
    return unlisten;
  }),
}));

afterEach(() => {
  cleanup();
  invoke.mockReset();
  unlisten.mockReset();
  changed = null;
});

const DAY = 86_400_000;
const NOV_4 = new Date(2026, 10, 4, 12).getTime();
const NOV_29 = new Date(2026, 10, 29, 12).getTime();
/** The user's own locale decides the order of day and month, so the expected text asks it too. */
const day = (ms: number) => new Date(ms).toLocaleDateString(undefined, { day: "numeric", month: "short" });

const line = (engine_key: string, name: string, over: Partial<EngineLine> = {}): EngineLine => ({
  engine_key,
  name,
  calls: 0,
  counts_kind: true,
  since_ms: null,
  nothing_held: false,
  unread: false,
  ...over,
});
const claude = (over: Partial<EngineLine> = {}) => line("claude_code", "Claude Code", over);
const codex = (over: Partial<EngineLine> = {}) => line("codex", "Codex", over);
const gemini = (over: Partial<EngineLine> = {}) =>
  line("gemini", "Gemini CLI", { calls: null, counts_kind: false, ...over });

const figures = (over: Partial<CallFigures> = {}): CallFigures => ({
  total: 42,
  by_model: 30,
  typed: 12,
  sessions: 17,
  tools_called: null,
  tool_count: null,
  last: { ts_ms: Date.now(), repo: "ledger-web" },
  ...over,
});

type Counted = Extract<AssetUsage, { state: "counted" }>;
const counted = (over: Partial<Counted> = {}): AssetUsage => ({
  state: "counted",
  since_ms: NOV_4,
  calls: figures(),
  engines: [claude({ calls: 42 }), gemini()],
  preloaded: false,
  ...over,
});

const rows = () => screen.queryAllByTestId("usage-engine-row").map((r) => r.textContent);
const section = () => screen.getByTestId("usage-section").textContent ?? "";

describe("UsageSection", () => {
  it("prints the backend's figures and the split for a skill", () => {
    render(<UsageSection usage={counted()} noun="skill" />);
    expect(screen.getByRole("heading", { name: "Usage" })).toBeTruthy();
    expect(screen.getByText(`since ${day(NOV_4)}`)).toBeTruthy();
    expect(screen.getByText("Calls")).toBeTruthy();
    expect(screen.getByText("30 by the model, 12 typed as a command")).toBeTruthy();
    // Once as the total, once on Claude Code's line.
    expect(screen.getAllByText("42")).toHaveLength(2);
    expect(screen.getByText("Sessions")).toBeTruthy();
    expect(screen.getByText("17")).toBeTruthy();
    expect(screen.getByText("Last call")).toBeTruthy();
    expect(screen.getByText("Today")).toBeTruthy();
    expect(screen.getByText("in ledger-web")).toBeTruthy();
    expect(rows()).toEqual(["Claude Code42", "Gemini CLINot counted"]);
  });

  it("says Yesterday, else the day, and no repository when none holds the call", () => {
    const yesterday = new Date();
    yesterday.setDate(yesterday.getDate() - 1);
    const { rerender } = render(
      <UsageSection usage={counted({ calls: figures({ last: { ts_ms: yesterday.getTime(), repo: null } }) })} noun="skill" />
    );
    expect(screen.getByText("Yesterday")).toBeTruthy();
    expect(section()).not.toContain("in ledger-web");

    const older = Date.now() - 9 * DAY;
    rerender(<UsageSection usage={counted({ calls: figures({ last: { ts_ms: older, repo: null } }) })} noun="skill" />);
    expect(screen.getByText(day(older))).toBeTruthy();
  });

  // A class contract only: happy-dom lays nothing out, so that the label stays on one line and the repository line
  // ends in an ellipsis still waits on a real frame.
  it("keeps Last call on one line and cuts a long repository line, its full text in a title", () => {
    const repo = "a-repository-whose-name-is-far-wider-than-the-inspector";
    render(<UsageSection usage={counted({ calls: figures({ last: { ts_ms: Date.now(), repo } }) })} noun="skill" />);
    const label = screen.getByText("Last call");
    const where = screen.getByText(`in ${repo}`);
    expect(label.className).toContain("whitespace-nowrap");
    expect(label.className).toContain("shrink-0");
    expect(where.className).toContain("truncate");
    expect(where.className).toContain("max-w-full");
    expect(where.getAttribute("title")).toBe(`in ${repo}`);
    // One flex box holds both. Split across ListCardRow's two slots, the label's box starts from nothing and the long
    // line takes the whole row.
    expect(label.parentElement?.contains(where)).toBe(true);
  });

  it("omits the head caption when there is no date", () => {
    render(<UsageSection usage={counted({ since_ms: null, calls: null, engines: [claude({ calls: null })] })} noun="skill" />);
    expect(section()).not.toContain("since");
  });

  it("says Not counted for an uncounted loader, never 0", () => {
    render(<UsageSection usage={counted()} noun="skill" />);
    const geminiRow = rows()[1];
    expect(geminiRow).toContain("Not counted");
    expect(geminiRow).not.toContain("0");
  });

  it("with no calls names the engine counted and the one not", () => {
    render(<UsageSection usage={counted({ calls: figures({ total: 0, by_model: 0, typed: 0, sessions: 0, last: null }), engines: [claude(), gemini()] })} noun="skill" />);
    expect(screen.getByText("No calls from Claude Code")).toBeTruthy();
    expect(screen.getByText("Gemini CLI loads this skill, and Hanger does not count skill calls in Gemini CLI.")).toBeTruthy();
    expect(screen.queryByText("Calls")).toBeNull();
    expect(screen.queryByText("Sessions")).toBeNull();
    expect(screen.queryByText("Last call")).toBeNull();
    expect(rows()).toEqual(["Claude Code0", "Gemini CLINot counted"]);
  });

  it("joins several uncounted loaders with and, and several counted engines with or", () => {
    render(
      <UsageSection
        usage={counted({ calls: figures({ total: 0, last: null }), engines: [claude(), codex(), gemini(), line("zed", "Zed", { calls: null, counts_kind: false })] })}
        noun="server"
      />
    );
    expect(screen.getByText("No calls from Claude Code or Codex")).toBeTruthy();
    expect(screen.getByText("Gemini CLI and Zed load this server, and Hanger does not count server calls in them.")).toBeTruthy();
  });

  it("a blocked counted engine reads No figure now and gets no does-not-count sentence", () => {
    render(<UsageSection usage={counted({ since_ms: null, calls: null, engines: [claude({ calls: null })] })} noun="skill" />);
    expect(rows()).toEqual(["Claude CodeNo figure now"]);
    expect(section()).not.toContain("does not count");
    expect(section()).not.toContain("No calls");
  });

  it("explains an asset only an uncounted engine loads", () => {
    render(<UsageSection usage={counted({ since_ms: null, calls: null, engines: [gemini()] })} noun="skill" />);
    expect(screen.getByText("Gemini CLI loads this skill, and Hanger does not count skill calls in Gemini CLI.")).toBeTruthy();
    expect(screen.queryByText("Calls")).toBeNull();
  });

  it("says a held figure from an unread engine may be incomplete", () => {
    render(<UsageSection usage={counted({ engines: [claude({ calls: 3, unread: true })] })} noun="skill" />);
    expect(rows()).toEqual(["Claude Code3, may be incomplete"]);
  });

  it("gives a later engine its own date, and an engine with no history no zero", () => {
    const { rerender } = render(
      <UsageSection
        usage={counted({ calls: figures({ total: 0, last: null }), engines: [claude({ since_ms: NOV_29 }), codex()] })}
        noun="server"
      />
    );
    expect(rows()).toEqual([`Claude Code0 since ${day(NOV_29)}`, "Codex0"]);
    expect(screen.getByText("No calls from Codex")).toBeTruthy();

    rerender(
      <UsageSection
        usage={counted({ calls: figures({ total: 0, last: null }), engines: [claude({ calls: null, nothing_held: true }), codex({ since_ms: null })] })}
        noun="server"
      />
    );
    expect(rows()).toEqual(["Claude CodeNo call data yet", "Codex0"]);
    expect(screen.getByText("No calls from Codex")).toBeTruthy();
  });

  it("puts the date before may be incomplete", () => {
    render(<UsageSection usage={counted({ engines: [claude({ calls: 3, since_ms: NOV_29, unread: true })] })} noun="skill" />);
    expect(rows()).toEqual([`Claude Code3 since ${day(NOV_29)}, may be incomplete`]);
  });

  it("says a subagent preloads the skill", () => {
    const sentence = "A subagent preloads this skill, so it is not listed as unused.";
    const { rerender } = render(<UsageSection usage={counted({ preloaded: true })} noun="skill" />);
    expect(screen.getByText(sentence)).toBeTruthy();
    rerender(<UsageSection usage={counted()} noun="skill" />);
    expect(screen.queryByText(sentence)).toBeNull();
  });

  it("says a subagent's calls are requests for it", () => {
    render(<UsageSection usage={counted({ calls: figures({ total: 27 }), engines: [claude({ calls: 27 })] })} noun="subagent" />);
    expect(screen.getByText("Requests for this subagent")).toBeTruthy();
  });

  it("prints no figure while off, unread or empty", () => {
    const { rerender } = render(<UsageSection usage={{ state: "off" }} noun="skill" />);
    expect(screen.getByText("Counting is off")).toBeTruthy();
    expect(screen.getByText("Turn it on in Settings → Data.")).toBeTruthy();
    expect(screen.queryByText("Calls")).toBeNull();

    rerender(<UsageSection usage={{ state: "not_read_yet" }} noun="skill" />);
    expect(screen.getByText("Session files not all read yet")).toBeTruthy();
    expect(screen.queryByText("Calls")).toBeNull();

    rerender(<UsageSection usage={{ state: "no_calls_held", engines: ["Claude Code", "Codex"] }} noun="server" />);
    expect(screen.getByText("Hanger holds no calls from Claude Code or Codex yet.")).toBeTruthy();
    expect(screen.queryByText("Calls")).toBeNull();
    expect(section()).not.toContain("since");
  });

  it("counts a server's tools, with and without a tool count", () => {
    const server = (over: Partial<CallFigures>) => (
      <UsageSection usage={counted({ calls: figures(over), engines: [claude({ calls: 42 })] })} noun="server" />
    );
    const { rerender } = render(server({ tools_called: 6, tool_count: 18 }));
    expect(screen.getByText("6 tools called · 18 listed")).toBeTruthy();
    rerender(server({ tools_called: 1, tool_count: 18 }));
    expect(screen.getByText("1 tool called · 18 listed")).toBeTruthy();
    rerender(server({ tools_called: 6, tool_count: null }));
    expect(screen.getByText("6 tools called")).toBeTruthy();
    rerender(server({ tools_called: 1, tool_count: null }));
    expect(screen.getByText("1 tool called")).toBeTruthy();
    // More names called than the server lists now: both figures still stand.
    rerender(server({ tools_called: 6, tool_count: 3 }));
    expect(screen.getByText("6 tools called · 3 listed")).toBeTruthy();
  });

  const READ_NOTE = "Figures appear when the first read finishes.";
  const bar = () => screen.queryByRole("progressbar", { name: "Reading session files" });
  const first = (percent: number | null) => ({ first_read_done: false, percent });
  const later = (percent: number | null) => ({ first_read_done: true, percent });

  it("Usage shows the bar and caption on a first read, and keeps figures on a later one", () => {
    const unread: AssetUsage = { state: "not_read_yet" };
    const { rerender } = render(<UsageSection usage={unread} noun="skill" progress={first(38)} />);
    expect(section()).toBe(`UsageReading session files38%${READ_NOTE}`);
    expect(bar()!.getAttribute("aria-valuenow")).toBe("38");

    // No percent: a read under 1 s, stopped, or not running.
    for (const none of [first(null), null]) {
      rerender(<UsageSection usage={unread} noun="skill" progress={none} />);
      expect(section()).toBe("UsageSession files not all read yet");
      expect(bar()).toBeNull();
    }

    rerender(<UsageSection usage={counted()} noun="skill" progress={later(60)} />);
    expect(screen.getByText("Calls")).toBeTruthy();
    expect(rows()).toEqual(["Claude Code42", "Gemini CLINot counted"]);
    expect(screen.getByText("Catching up on session files · 60%")).toBeTruthy();
    expect(bar()).toBeNull();
    expect(section()).not.toContain(READ_NOTE);

    rerender(<UsageSection usage={counted({ preloaded: true })} noun="skill" progress={later(0)} />);
    expect(screen.getByText("Catching up on session files · 0%")).toBeTruthy();
    expect(screen.getByText("A subagent preloads this skill, so it is not listed as unused.")).toBeTruthy();

    rerender(<UsageSection usage={{ state: "no_calls_held", engines: ["Codex"] }} noun="server" progress={later(60)} />);
    expect(screen.getByText("Hanger holds no calls from Codex yet.")).toBeTruthy();
    expect(screen.getByText("Catching up on session files · 60%")).toBeTruthy();

    rerender(<UsageSection usage={counted()} noun="skill" progress={later(null)} />);
    expect(section()).not.toContain("Catching up");
  });

  it("says nothing of a read while counting is off, before a reply, or beside figures a first read has not finished", () => {
    const { container, rerender } = render(<UsageSection usage={{ state: "off" }} noun="skill" progress={first(38)} />);
    expect(section()).toBe("UsageCounting is offTurn it on in Settings → Data.");
    rerender(<UsageSection usage={null} noun="skill" progress={first(38)} />);
    expect(container.textContent).toBe("");
    // The first-read key is written before the sweep ends, so a counted reply can run ahead of the progress.
    rerender(<UsageSection usage={counted()} noun="skill" progress={first(99)} />);
    expect(section()).not.toContain("Reading");
  });

  it("draws nothing while an unread reply is older than the read that has since finished", () => {
    const { container, rerender } = render(<UsageSection usage={{ state: "not_read_yet" }} noun="skill" progress={later(null)} />);
    expect(container.textContent).toBe("");
    rerender(<UsageSection usage={{ state: "not_read_yet" }} noun="skill" progress={later(5)} />);
    expect(container.textContent).toBe("");
  });

  it("asks for the progress itself when none is given", async () => {
    invoke.mockImplementation(async (cmd: string) => (cmd === "get_usage_progress" ? first(7) : null));
    render(<UsageSection usage={{ state: "not_read_yet" }} noun="skill" />);
    await waitFor(() => expect(section()).toBe(`UsageReading session files7%${READ_NOTE}`));
  });

  it("draws nothing for no reply, an empty count or a reply it does not know", () => {
    const { container, rerender } = render(<UsageSection usage={null} noun="skill" />);
    expect(container.textContent).toBe("");
    rerender(<UsageSection usage={counted({ since_ms: null, calls: null, engines: [] })} noun="skill" />);
    expect(container.textContent).toBe("");
    rerender(<UsageSection usage={[] as unknown as AssetUsage} noun="skill" />);
    expect(container.textContent).toBe("");
  });
});

describe("useUsageQuery", () => {
  const path = (p: string) => ({ target: { kind: "asset", path: p } });

  it("asks on mount, on new args, on a new scan, on focus and on usage-changed", async () => {
    invoke.mockResolvedValue("a");
    const { result, rerender, unmount } = renderHook(
      ({ p, scan }) => useUsageQuery<string>("get_asset_usage", path(p), scan),
      { initialProps: { p: "/a", scan: 1 } }
    );
    await waitFor(() => expect(result.current).toBe("a"));
    expect(invoke).toHaveBeenLastCalledWith("get_asset_usage", path("/a"));
    // Equal args in a new object ask nothing.
    rerender({ p: "/a", scan: 1 });
    expect(invoke).toHaveBeenCalledTimes(1);
    rerender({ p: "/a", scan: 2 });
    expect(invoke).toHaveBeenCalledTimes(2);
    act(() => void window.dispatchEvent(new Event("focus")));
    expect(invoke).toHaveBeenCalledTimes(3);
    act(() => changed!());
    expect(invoke).toHaveBeenCalledTimes(4);
    unmount();
    window.dispatchEvent(new Event("focus"));
    expect(invoke).toHaveBeenCalledTimes(4);
    await waitFor(() => expect(unlisten).toHaveBeenCalled());
  });

  it("never shows one asset's reply under another, however late it lands", async () => {
    const answers: Record<string, (v: string) => void> = {};
    invoke.mockImplementation((_: string, args: { target: { path: string } }) => new Promise((r) => (answers[args.target.path] = r)));
    const { result, rerender } = renderHook(({ p }) => useUsageQuery<string>("get_asset_usage", path(p)), {
      initialProps: { p: "/a" },
    });
    await act(async () => answers["/a"]("for a"));
    expect(result.current).toBe("for a");
    const lateA = answers["/a"];
    rerender({ p: "/b" });
    expect(result.current).toBeNull();
    await act(async () => answers["/b"]("for b"));
    await act(async () => lateA("for a, late"));
    expect(result.current).toBe("for b");
  });

  it("reads a rejected, missing or thrown reply as null, and asks nothing without args", async () => {
    invoke.mockResolvedValueOnce("a").mockRejectedValueOnce("usage_query_failed");
    const { result } = renderHook(() => useUsageQuery<string>("get_asset_usage", path("/a")));
    await waitFor(() => expect(result.current).toBe("a"));
    await act(async () => void window.dispatchEvent(new Event("focus")));
    expect(result.current).toBeNull();
    // A mock that answers undefined, not a promise.
    invoke.mockReturnValue(undefined);
    await act(async () => void window.dispatchEvent(new Event("focus")));
    expect(result.current).toBeNull();
    cleanup();
    invoke.mockReset();
    const idle = renderHook(() => useUsageQuery<string>("get_asset_usage", null));
    expect(idle.result.current).toBeNull();
    expect(invoke).not.toHaveBeenCalled();
  });
});

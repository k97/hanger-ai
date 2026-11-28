// @vitest-environment happy-dom
/** App reads `get_engine_status` beside the engine contexts (T19 Task 9): on
 *  mount and once per scan with the daily check allowed to be cached, and
 *  with `forceCheck` only when the card's Refresh asks. The Settings row
 *  writes `engine_update_checks`. */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup, act, within } from "@testing-library/react";
import App from "../App";
import { invoke } from "@tauri-apps/api/core";
import type { EngineContext } from "../types/engineContext";
import fixture from "./fixtures/engineStatusReply.json";

vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
  debug: vi.fn(),
  trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn(), revealItemInDir: vi.fn(), openPath: vi.fn() }));

let mockPreferences: Record<string, string> = {};
let eventListeners: Record<string, Function> = {};
let releaseRefresh: (() => void) | null = null;
let holdPlain = false;
let releasePlain: (() => void) | null = null;
const staleReply = () => {
  const r = structuredClone(fixture);
  r.engines[1].version = "9.9.9";
  return r;
};

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn((event: string, callback: any) => {
    eventListeners[event] = callback;
    return Promise.resolve(() => {
      delete eventListeners[event];
    });
  }),
}));

const codex: EngineContext = {
  engine_id: "codex",
  engine_key: "codex",
  engine_name: "Codex",
  applies: null,
  switches_by_name: false, can_add_servers: false, can_add_servers_in_project: false,
  items: [],
  on_count: 0,
  off_count: 0,
  measured_on_count: 0,
  on_tokens_measured: 0,
};

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "get_preference") return mockPreferences[args?.key] ?? null;
    if (cmd === "set_preference") return null;
    if (cmd === "get_linked_directories") return [];
    if (cmd === "get_asset_counts") return { total: 0, byCategory: {}, engines: {} };
    if (cmd === "get_kept_off_servers") return { servers: [], count: 0, only_kept_count: 0 };
    if (cmd === "get_engine_contexts") return [codex];
    if (cmd === "get_engine_status") {
      if (args?.forceCheck) await new Promise<void>((resolve) => (releaseRefresh = resolve));
      if (holdPlain) {
        holdPlain = false;
        await new Promise<void>((resolve) => (releasePlain = resolve));
        return staleReply();
      }
      return fixture;
    }
    if (cmd === "search_assets") return { hits: [], total: 0 };
    if (cmd === "start_scan") return "mock-scan-id";
    return null;
  }),
}));

const calls = (cmd: string) =>
  vi
    .mocked(invoke)
    .mock.calls.filter((c) => c[0] === cmd)
    .map((c) => c[1] as any);

const completeScan = async () => {
  await waitFor(() => expect(eventListeners["scan://complete"]).toBeDefined());
  await act(async () => {
    await eventListeners["scan://complete"]({
      payload: { inventory: { agents: [], skills: [], tools: [], rules: [], subagents: [], project_scans: [] } },
    });
  });
};

beforeEach(() => {
  cleanup();
  eventListeners = {};
  releaseRefresh = null;
  releasePlain = null;
  holdPlain = false;
  vi.mocked(invoke).mockClear();
  mockPreferences = {
    onboarding_complete: "true",
    consent_crash: "true",
    consent_usage: "true",
    sidebar_collapsed: "false",
    selected_sidebar_item: "global:Tools",
    selected_engine: "codex",
    inspector_open: "false",
  };
});
afterEach(cleanup);

describe("App reads engine status beside the engine contexts", () => {
  it("reads it on mount and again after a scan, never forcing the check", async () => {
    render(<App />);
    await waitFor(() => expect(calls("get_engine_status")).toEqual([{ forceCheck: false }]));
    await completeScan();
    await waitFor(() => expect(calls("get_engine_status")).toEqual([{ forceCheck: false }, { forceCheck: false }]));
  });

  it("Refresh forces the check and is disabled while it is pending", async () => {
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: /Show overview/ }));
    const card = await screen.findByTestId("overview-card");
    fireEvent.click(await within(card).findByRole("button", { name: /0\.171\.0/ }));
    fireEvent.click(within(card).getByRole("button", { name: "Refresh" }));
    await waitFor(() => expect(calls("get_engine_status")).toContainEqual({ forceCheck: true }));
    const busy = (await within(card).findByRole("button", { name: "Refreshing…" })) as HTMLButtonElement;
    expect(busy.disabled).toBe(true);
    await act(async () => releaseRefresh?.());
    await waitFor(() => expect((within(card).getByRole("button", { name: "Refresh" }) as HTMLButtonElement).disabled).toBe(false));
  });
});

describe("a slow plain read never overwrites a Refresh", () => {
  it("drops the older reply when it lands after the forced one", async () => {
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: /Show overview/ }));
    const card = await screen.findByTestId("overview-card");
    fireEvent.click(await within(card).findByRole("button", { name: /0\.171\.0/ }));
    holdPlain = true;
    await waitFor(() => expect(eventListeners["scan://complete"]).toBeDefined());
    await act(async () => {
      void eventListeners["scan://complete"]({
        payload: { inventory: { agents: [], skills: [], tools: [], rules: [], subagents: [], project_scans: [] } },
      });
    });
    await waitFor(() => expect(releasePlain).not.toBeNull());
    fireEvent.click(within(card).getByRole("button", { name: "Refresh" }));
    await waitFor(() => expect(releaseRefresh).not.toBeNull());
    await act(async () => releaseRefresh?.());
    await act(async () => releasePlain?.());
    expect(within(card).queryByRole("button", { name: /9\.9\.9/ })).toBeNull();
    expect(within(card).getByRole("button", { name: /0\.171\.0/ })).toBeTruthy();
  });
});

describe("Settings' Update checks row", () => {
  it("writes off, then on", async () => {
    render(<App />);
    fireEvent.click(await screen.findByLabelText("Settings"));
    const group = await screen.findByRole("group", { name: "Update checks" });
    expect(within(group).getByRole("button", { name: "On" }).getAttribute("aria-pressed")).toBe("true");
    fireEvent.click(within(group).getByRole("button", { name: "Off" }));
    await waitFor(() =>
      expect(calls("set_preference")).toContainEqual({ key: "engine_update_checks", value: "off" })
    );
    expect(within(group).getByRole("button", { name: "Off" }).getAttribute("aria-pressed")).toBe("true");
    fireEvent.click(within(group).getByRole("button", { name: "On" }));
    await waitFor(() =>
      expect(calls("set_preference")).toContainEqual({ key: "engine_update_checks", value: "on" })
    );
  });

  it("reads the stored preference", async () => {
    mockPreferences.engine_update_checks = "off";
    render(<App />);
    fireEvent.click(await screen.findByLabelText("Settings"));
    const group = await screen.findByRole("group", { name: "Update checks" });
    await waitFor(() => expect(within(group).getByRole("button", { name: "Off" }).getAttribute("aria-pressed")).toBe("true"));
  });
});

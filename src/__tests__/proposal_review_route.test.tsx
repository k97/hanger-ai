// @vitest-environment happy-dom
/** Review on the waiting pill takes the palette's route (P1 Task 6, fix
 *  round 1): a global item moves to Global from any screen, a repository's
 *  included, and the inspector lands on the item's primary tab as a palette
 *  pick does, with the approval band at its top. */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup, within } from "@testing-library/react";
import App from "../App";
import type { PendingProposals } from "../types/mcpProposals";

vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(),
  error: vi.fn(),
  info: vi.fn(),
  debug: vi.fn(),
  trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));

const mockPreferences: Record<string, string> = {};
let eventListeners: Record<string, Function> = {};

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn((event: string, callback: any) => {
    eventListeners[event] = callback;
    return Promise.resolve(() => {
      delete eventListeners[event];
    });
  }),
}));

const zeroCat = () => ({ total: 0, global: 0, project: 0 });
const counts = {
  total_assets: 1,
  skill: { total: 1, global: 1, project: 0 },
  tool: zeroCat(),
  rule: zeroCat(),
  subagent: zeroCat(),
  engines: {},
};

/** `list_mcp_proposals` with one skill going off. */
const WAITING: PendingProposals = {
  proposals: [
    {
      id: "00000000-0000-4000-8000-000000000001",
      at_ms: 1795566217263,
      expires_at_ms: 1795566817263,
      asked_by: "Engine A",
      undo: false,
      name: "figma",
      to: "off",
      target: { kind: "skill" },
      change: { type: "move_skill" },
    },
  ],
  count: 1,
};

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "get_preference") return mockPreferences[args?.key] ?? null;
    if (cmd === "set_preference") {
      if (args?.key) mockPreferences[args.key] = String(args.value);
      return null;
    }
    if (cmd === "get_linked_directories") return ["/Users/u/Work/proj"];
    if (cmd === "get_asset_counts") return counts;
    if (cmd === "get_inventory") return { agents: [], skills: [], tools: [], rules: [], subagents: [], project_scans: [] };
    if (cmd === "list_mcp_proposals") return WAITING;
    if (cmd === "start_scan") return "mock-scan-id";
    return null;
  }),
}));

const inventory = {
  agents: [],
  tools: [],
  rules: [],
  subagents: [],
  project_scans: [],
  skills: [
    {
      id: "/Users/u/.agents/skills/figma",
      name: "figma",
      description: "",
      version: "1",
      path: "/Users/u/.agents/skills/figma",
      scope: { Global: { agent: "agents" } },
    },
  ],
};

describe("Review on the waiting pill", () => {
  let scrollSpy: ReturnType<typeof vi.spyOn>;
  beforeEach(() => {
    cleanup();
    eventListeners = {};
    Object.assign(mockPreferences, {
      onboarding_complete: "true",
      consent_crash: "true",
      consent_usage: "true",
      sidebar_collapsed: "false",
      sidebar_width: "240",
      // On a repository: a global item still moves to Global, as a palette pick does.
      selected_sidebar_item: "/Users/u/Work/proj",
      inspector_open: "false",
    });
    scrollSpy = vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
  });
  afterEach(() => {
    cleanup();
    scrollSpy.mockRestore();
  });

  it("moves to Global from a repository and opens the item with the band at the inspector's top", async () => {
    const { unmount } = render(<App />);
    await screen.findByTestId("icon-rail");
    eventListeners["scan://complete"]({ payload: { inventory } });

    fireEvent.click(await screen.findByRole("button", { name: "Review" }));

    await waitFor(() => expect(mockPreferences.selected_sidebar_item).toBe("profile"));
    expect(mockPreferences.inspector_open).toBe("true");
    const aside = document.querySelector("aside") as HTMLElement;
    await waitFor(() => expect(within(aside).getByTestId("proposal-band")).toBeTruthy());
    expect(within(aside).getByRole("tab", { name: "Content" }).getAttribute("aria-selected")).toBe("true");
    unmount();
  });

  it("draws the pill and the band as one: with the band under the notice, the pill steps aside", async () => {
    // Class-contract only: happy-dom lays nothing out, so that the band no longer
    // leaves a pill over the pane's text is for the retake; this pins that the two never stack.
    const { unmount } = render(<App />);
    await screen.findByTestId("icon-rail");
    eventListeners["scan://complete"]({ payload: { inventory: { agents: [], skills: [], tools: [], rules: [], subagents: [], project_scans: [] } } });

    expect(await screen.findByTestId("proposal-pill")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Review" }));

    await waitFor(() => expect(screen.getByTestId("proposal-band")).toBeTruthy());
    expect(screen.queryByTestId("proposal-pill")).toBeNull();
    unmount();
  });
});

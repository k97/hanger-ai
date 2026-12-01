// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup } from "@testing-library/react";
import App from "../App";
import { invoke } from "@tauri-apps/api/core";

/**
 * Hanger's own Update, through App (S2b re-check, finding 2): a skill with an install record whose store folder is the selected
 * one shows Hanger's Update control under its name, pressing it asks `propose_skill_update` for that name, and the header's ⋮
 * has no gh Update. The pieces have their own tests; a wiring that drops the control leaves all of them green, so this renders App.
 */

const SKILL_PATH = "~/Work/demo/skills/update-skill";

const mockPreferences: Record<string, string> = {
  onboarding_complete: "true",
  consent_crash: "true",
  consent_usage: "true",
  sidebar_collapsed: "false",
  selected_sidebar_item: "~/Work/demo",
  inspector_open: "true",
};

const mockInventory = {
  agents: [],
  skills: [
    {
      id: "skill-1",
      name: "Update Skill",
      description: "A skill gh lists",
      version: "1.0.0",
      path: SKILL_PATH,
      source_origin: "~/Source/skills/update-skill",
      is_symlink: true,
      scope: { Project: { agent: "claude", root: "~/Work/demo" } },
    },
  ],
  tools: [],
  rules: [],
  subagents: [],
  project_scans: [{ path: "~/Work/demo", layered: false, rule_chains: {}, parse_warnings: [] }],
};

const counts = { total: 1, global: 0, project: 1 };
const none = { total: 0, global: 0, project: 0 };
const mockCounts = {
  total_assets: 1,
  total: 1,
  skill: counts,
  tool: none,
  rule: none,
  subagent: none,
  byCategory: { skill: counts, tool: none, rule: none, subagent: none },
  engines: {},
};

const GH_LISTING = {
  status: "ready",
  count: 1,
  skills: [
    {
      name: "update-skill",
      path: SKILL_PATH,
      source_url: "https://github.com/someone/update-skill",
      version: "v1",
      pinned: false,
      switch: { key: "skill:update-skill", read_only: null },
    },
  ],
};

let sources: unknown[] = [];
let proposed: unknown = { state: "up_to_date" };
let eventListeners: Record<string, (evt: any) => void> = {};

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "get_preference") return mockPreferences[args?.key] ?? null;
    if (cmd === "set_preference") return null;
    if (cmd === "get_linked_directories") return ["~/Work/demo"];
    if (cmd === "get_asset_counts") return mockCounts;
    if (cmd === "get_inventory") return mockInventory;
    if (cmd === "get_gh_skills") return GH_LISTING;
    if (cmd === "get_skill_sources") return sources;
    if (cmd === "propose_skill_update") return proposed;
    if (cmd === "update_gh_skill") return { name: args.name, changed: false, previous_version: "v1", receipt_id: null, undoable: false };
    if (cmd === "start_scan") {
      eventListeners["scan://complete"]?.({ payload: { inventory: mockInventory } });
      return "scan-1";
    }
    return null;
  }),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn((event: string, callback: any) => {
    eventListeners[event] = callback;
    return Promise.resolve(() => {
      delete eventListeners[event];
    });
  }),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/plugin-log", () => ({
  info: vi.fn(),
  warn: vi.fn(),
  error: vi.fn(),
  debug: vi.fn(),
  trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));

async function openTheSkill() {
  render(<App />);
  const row = await screen.findByText("Update Skill");
  fireEvent.click(row.closest("div") || row);
  // The inspector is on the skill: its Details tab exists.
  await screen.findByRole("tab", { name: "Details" });
}

const RECORD = { name: "update-skill", repo: "someone/update-skill", commit: "a".repeat(40), changed_locally: false, path: SKILL_PATH };

describe("Hanger's Update, through App", () => {
  beforeEach(() => {
    cleanup();
    eventListeners = {};
    sources = [];
    proposed = { state: "up_to_date" };
    vi.mocked(invoke).mockClear();
  });

  it("a skill with a record shows Hanger's Update under its name, and its press asks for that skill", async () => {
    sources = [RECORD];
    await openTheSkill();
    const button = await screen.findByRole("button", { name: "Update" });
    expect(screen.getByText("Installed by Hanger from someone/update-skill at aaaaaaaaaaaa.")).toBeTruthy();
    fireEvent.click(button);
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("propose_skill_update", { name: "update-skill" }));
    expect(await screen.findByText("update-skill is up to date.")).toBeTruthy();
    // And gh's Update is not in the ⋮ for it.
    fireEvent.click(await screen.findByRole("button", { name: "More actions" }));
    await screen.findByRole("menu", { name: "More actions" });
    expect(screen.queryByRole("menuitem", { name: "Update" })).toBeNull();
    expect(invoke).not.toHaveBeenCalledWith("update_gh_skill", expect.anything());
  });

  it("the same skill with no record shows no Hanger control", async () => {
    await openTheSkill();
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("get_skill_sources"));
    await new Promise((r) => setTimeout(r, 50));
    expect(screen.queryByRole("button", { name: "Update" })).toBeNull();
    expect(screen.queryByText(/Installed by Hanger/)).toBeNull();
  });
});

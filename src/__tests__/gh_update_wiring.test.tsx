// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup } from "@testing-library/react";
import App from "../App";
import { invoke } from "@tauri-apps/api/core";

/**
 * The only route to `gh skill update` is App: the listing (`get_gh_skills`), the install records
 * (`get_skill_sources`) and the inspector's Update control. Each piece has its own test; this one renders App,
 * because a wiring that drops the control leaves all of them green (S3 review F2).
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

describe("the inspector's gh Update, through App", () => {
  beforeEach(() => {
    cleanup();
    eventListeners = {};
    sources = [];
    vi.mocked(invoke).mockClear();
  });

  it("a gh-listed skill with no Hanger record shows Update, and the click asks for that skill's update", async () => {
    await openTheSkill();
    fireEvent.click(await screen.findByRole("button", { name: "Update" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("update_gh_skill", { name: "update-skill" }));
  });

  it("the same skill with a Hanger record shows no Update, once the records have answered", async () => {
    sources = [{ name: "update-skill", repo: "someone/update-skill", commit: "a".repeat(40) }];
    await openTheSkill();
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("get_skill_sources"));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("get_gh_skills"));
    // Let both answers land and render before asserting an absence.
    await new Promise((r) => setTimeout(r, 50));
    expect(screen.queryByRole("button", { name: "Update" })).toBeNull();
  });

  it("Update is in the header ⋮ and not below the title; its click asks for that skill's update", async () => {
    await openTheSkill();
    expect(screen.queryByRole("button", { name: "Update" })).toBeNull();
    fireEvent.click(await screen.findByRole("button", { name: "More actions" }));
    fireEvent.click(await screen.findByRole("menuitem", { name: "Update" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("update_gh_skill", { name: "update-skill" }));
  });

  it("the same skill with a Hanger record has no Update in the ⋮, once the records have answered", async () => {
    sources = [{ name: "update-skill", repo: "someone/update-skill", commit: "a".repeat(40) }];
    await openTheSkill();
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("get_skill_sources"));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("get_gh_skills"));
    await new Promise((r) => setTimeout(r, 50));
    fireEvent.click(await screen.findByRole("button", { name: "More actions" }));
    const menu = await screen.findByRole("menu", { name: "More actions" });
    expect(menu.textContent).toContain("Copy path");
    expect(screen.queryByRole("menuitem", { name: "Update" })).toBeNull();
  });
});

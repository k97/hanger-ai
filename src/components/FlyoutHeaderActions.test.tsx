// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, cleanup } from "@testing-library/react";
import Flyout from "./Flyout";
import { Inventory } from "../App";
import { useMcpSwitch } from "../hooks/useMcpSwitch";

/**
 * Round 61, answer 1: the actions trigger lives in the inspector header's
 * title row, before the On/Off switch at the row's right end. happy-dom
 * lays nothing out, so the claim here is DOM order and which row it sits in;
 * the right-edge placement needs a frame from the running app.
 */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn(), revealItemInDir: vi.fn() }));

const STORE_PATH = "/Users/demo/.agents/skills/figma";
const inventory: Inventory = {
  agents: [],
  skills: [
    { id: "skill-figma", name: "figma", description: "", version: "", path: STORE_PATH, scope: "Global", drifted: false } as never,
  ],
  tools: [],
  rules: [],
  subagents: [],
  project_scans: [],
};
const selected = { name: "figma", category: "Skills", path: STORE_PATH };

function Harness({ withActions }: { withActions: boolean }) {
  const switcher = useMcpSwitch({ onChanged: () => {} });
  return (
    <Flyout
      onOpenConfig={() => {}}
      inventory={inventory}
      selectedAsset={selected as never}
      mcpProcesses={[]}
      linkedProjects={[]}
      onRefresh={() => {}}
      switcher={switcher}
      engineContexts={[]}
      headerActions={withActions ? <span data-testid="probe-actions" /> : undefined}
    />
  );
}

beforeEach(() => {
  invoke.mockReset();
  invoke.mockImplementation((cmd: string) =>
    Promise.resolve(cmd === "get_skill_switch" ? { key: "skill:figma", read_only: null } : null)
  );
});
afterEach(cleanup);

describe("the inspector header's actions slot", () => {
  it("sits in the title row, before the skill switch", async () => {
    render(<Harness withActions />);
    const sw = await screen.findByTestId("skill-header-switch");
    const slot = screen.getByTestId("probe-actions");
    const header = screen.getByTestId("inspector-header");
    expect(header.contains(slot)).toBe(true);
    expect(slot.compareDocumentPosition(sw) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    // The title row, not the row under it where the Update control sits.
    expect(slot.closest("h2")).toBeNull();
    expect(slot.parentElement?.contains(sw)).toBe(true);
    expect(screen.getByRole("heading", { level: 2 }).parentElement?.contains(slot)).toBe(true);
  });

  it("is absent, and the switch still draws, when the caller passes none", async () => {
    render(<Harness withActions={false} />);
    expect(await screen.findByTestId("skill-header-switch")).toBeTruthy();
    expect(screen.queryByTestId("probe-actions")).toBeNull();
  });
});

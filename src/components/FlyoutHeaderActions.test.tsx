// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, cleanup, waitFor } from "@testing-library/react";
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

/**
 * The 58px jump, 2026-12-02 (frame 09c): `get_skill_switch` answers after the
 * skill is selected, and the actions group sits at the row's right edge, so
 * with no switch drawn yet the editor button, chevron and ⋮ sat the switch's
 * width (26 + the gap + "On", 58 with the group's own gap) further right,
 * then moved left when it landed. The switch's space is held until the answer.
 *
 * A class-contract test, not a measurement: happy-dom lays nothing out, so
 * the pixels are NOT claimed here. What it pins is that the group is one
 * node throughout, that the held space is last in it, hidden, and drawn from
 * the real switch's own classes (so it is the same width in the browser),
 * and that it goes when the answer says there is no switch to hold room for.
 * The jump itself needs a frame from the running app.
 */
describe("the inspector header holds the skill switch's space while its state loads", () => {
  function hold() {
    let answer!: (info: unknown) => void;
    invoke.mockImplementation((cmd: string) =>
      cmd === "get_skill_switch" ? new Promise((r) => (answer = r)) : Promise.resolve(null)
    );
    return (info: unknown) => answer(info);
  }

  it("draws a hidden placeholder of the switch's own markup, then the switch in its place", async () => {
    const answer = hold();
    render(<Harness withActions />);
    const group = screen.getByTestId("probe-actions").parentElement!;
    const groupClass = group.className;

    const space = screen.getByTestId("header-switch-space");
    expect(screen.queryByTestId("skill-header-switch")).toBeNull();
    expect(space.parentElement).toBe(group);
    expect(group.lastElementChild).toBe(space);
    expect(space.getAttribute("aria-hidden")).toBe("true");
    expect(space.classList.contains("invisible")).toBe(true);
    expect(space.querySelector("button")).toBeNull();
    const spaceTrack = space.querySelector("[data-testid=layer-switch]")!.className;
    const spaceWord = space.querySelector("[data-word]")!.getAttribute("data-word");
    // Held without a text node: nothing reads "On" before the answer says so.
    expect(space.textContent).toBe("");

    answer({ key: "skill:figma", read_only: null });
    const real = await screen.findByTestId("skill-header-switch");
    expect(screen.queryByTestId("header-switch-space")).toBeNull();
    expect(screen.getByTestId("probe-actions").parentElement).toBe(group);
    expect(group.className).toBe(groupClass);
    expect(group.lastElementChild).toBe(real);
    // Same wrapper, track and word as the placeholder: one width, not two that agree by luck.
    expect(real.className).toBe(space.className.replace(" invisible", ""));
    expect(real.querySelector("[data-testid=layer-switch]")!.className).toBe(spaceTrack);
    expect(real.textContent).toBe(spaceWord);
  });

  it("lets the space go when the skill has no switch: not in the store, or read-only", async () => {
    for (const info of [null, { key: "skill:figma", read_only: "inside_another_folder" }]) {
      const answer = hold();
      render(<Harness withActions />);
      expect(screen.getByTestId("header-switch-space")).toBeTruthy();
      answer(info);
      await waitFor(() => expect(screen.queryByTestId("header-switch-space")).toBeNull());
      expect(screen.queryByTestId("skill-header-switch")).toBeNull();
      cleanup();
    }
  });
});

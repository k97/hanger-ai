// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup, waitFor, within } from "@testing-library/react";
import PresetsSheet, { PresetMenu } from "./ProfileControl";
import type { ProfileSummary } from "../types/profiles";

/**
 * The preset control (Gate L2 of
 * docs/plans/2026-11-28-slice4-recent-profiles-plan.md): the card's menu,
 * and the Presets sheet's save field and list.
 */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

afterEach(cleanup);

/** `profiles::list` and `profiles::save`'s real output (profiles_tests.rs's
 *  bench), serialised by serde; `One` is a one-server file. */
const NOW = Date.now();
const CODING: ProfileSummary = { name: "Coding", saved_at_ms: NOW - 4 * 60_000, server_count: 4 };
const ONE: ProfileSummary = { name: "One", saved_at_ms: NOW - 2 * 3_600_000, server_count: 1 };

let profiles: ProfileSummary[];
function route(overrides: Record<string, (args: any) => unknown> = {}) {
  invoke.mockImplementation(async (cmd: string, args: any) => {
    if (overrides[cmd]) return overrides[cmd](args);
    if (cmd === "list_profiles") return profiles;
    if (cmd === "delete_profile") {
      profiles = profiles.filter((p) => p.name !== args.name);
      return null;
    }
    return null;
  });
}

beforeEach(() => {
  invoke.mockReset();
  profiles = [CODING, ONE];
  route();
});

const calls = (cmd: string) => invoke.mock.calls.filter((c) => c[0] === cmd);

describe("PresetMenu", () => {
  it("opens a menu of Save preset…, Load preset… and Recent changes, each calling its own", () => {
    const onSave = vi.fn();
    const onLoad = vi.fn();
    const onRecent = vi.fn();
    render(<PresetMenu onSave={onSave} onLoad={onLoad} onRecent={onRecent} />);
    fireEvent.click(screen.getByRole("button", { name: "Presets" }));
    const menu = screen.getByRole("menu", { name: "Presets" });
    expect(within(menu).getAllByRole("menuitem").map((m) => m.textContent)).toEqual([
      "Save preset…",
      "Load preset…",
      "Recent changes",
    ]);
    fireEvent.click(within(menu).getByRole("menuitem", { name: "Load preset…" }));
    expect(onLoad).toHaveBeenCalledTimes(1);
    expect(onSave).not.toHaveBeenCalled();
    expect(onRecent).not.toHaveBeenCalled();
  });
});

describe("PresetsSheet", () => {
  it("lists each preset with the backend's figure, its singular at one, and its age", async () => {
    render(<PresetsSheet onLoad={async () => true} />);
    const rows = await screen.findAllByRole("listitem");
    expect(rows.map((r) => r.querySelector("[data-preset-line]")?.textContent)).toEqual([
      "Coding · 4 servers · saved 4 min ago",
      "One · 1 server · saved 2 hours ago",
    ]);
  });

  it("with none saved, says so once the list has answered", async () => {
    profiles = [];
    render(<PresetsSheet onLoad={async () => true} />);
    expect(await screen.findByText("No presets yet. Save which servers are on and off now to make one.")).toBeTruthy();
    expect(screen.queryByRole("list")).toBeNull();
  });

  it("draws no list before it arrives", async () => {
    let answer: (p: ProfileSummary[]) => void = () => {};
    invoke.mockImplementation(() => new Promise<ProfileSummary[]>((r) => (answer = r)));
    render(<PresetsSheet onLoad={async () => true} />);
    expect(screen.queryByRole("list")).toBeNull();
    expect(screen.queryByText(/No presets yet/)).toBeNull();
    expect(screen.getByRole("textbox", { name: "Save as preset" })).toBeTruthy();
    answer(profiles);
    expect(await screen.findAllByRole("listitem")).toHaveLength(2);
  });

  it("save_shows_the_name_error_without_a_dialog", async () => {
    const confirm = vi.spyOn(window, "confirm");
    route({
      save_profile: (args) => {
        if (!args.replace) throw "already_there";
        return { ...CODING, saved_at_ms: NOW };
      },
    });
    render(<PresetsSheet onLoad={async () => true} />);
    fireEvent.change(screen.getByRole("textbox", { name: "Save as preset" }), { target: { value: "coding" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));

    expect(await screen.findByText("A preset with that name already exists.")).toBeTruthy();
    expect(calls("save_profile")).toEqual([["save_profile", { name: "coding", replace: false }]]);
    fireEvent.click(screen.getByRole("button", { name: "Replace" }));
    await waitFor(() => expect(calls("save_profile")).toHaveLength(2));
    expect(calls("save_profile")[1]).toEqual(["save_profile", { name: "coding", replace: true }]);
    // The saved spelling, from the backend.
    expect(await screen.findByText("Saved Coding: 4 servers.")).toBeTruthy();
    expect(screen.queryByText("A preset with that name already exists.")).toBeNull();
    expect(confirm).not.toHaveBeenCalled();
    confirm.mockRestore();
  });

  it("Cancel puts the name error away and saves nothing", async () => {
    route({ save_profile: () => Promise.reject("already_there") });
    render(<PresetsSheet onLoad={async () => true} />);
    fireEvent.change(screen.getByRole("textbox", { name: "Save as preset" }), { target: { value: "Coding" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    await screen.findByText("A preset with that name already exists.");
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByText("A preset with that name already exists.")).toBeNull();
    expect(calls("save_profile")).toHaveLength(1);
  });

  it("a refused name gets the rule, with no Replace", async () => {
    route({ save_profile: () => Promise.reject("name_refused") });
    render(<PresetsSheet onLoad={async () => true} />);
    fireEvent.change(screen.getByRole("textbox", { name: "Save as preset" }), { target: { value: "../x" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));
    expect(
      await screen.findByText("Use up to 64 letters, numbers, spaces, dots, dashes or underscores, starting with a letter or number.")
    ).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Replace" })).toBeNull();
  });

  it("Save preset… opens the sheet with the field focused", async () => {
    render(<PresetsSheet focusSave onLoad={async () => true} />);
    expect(document.activeElement).toBe(screen.getByRole("textbox", { name: "Save as preset" }));
  });

  it("Delete is one click, says what it does, and reads the list again", async () => {
    render(<PresetsSheet onLoad={async () => true} />);
    const row = (await screen.findAllByRole("listitem"))[0];
    const del = within(row).getByRole("button", { name: "Delete" });
    expect(document.getElementById(del.getAttribute("aria-describedby")!)?.textContent).toBe(
      "Deletes the preset's file. No server changes."
    );
    fireEvent.click(del);
    await waitFor(() => expect(calls("delete_profile")).toEqual([["delete_profile", { name: "Coding" }]]));
    await waitFor(() => expect(screen.getAllByRole("listitem")).toHaveLength(1));
  });

  it("Load opens the preview under its row, and its Load hands the plan's changes to the load", async () => {
    const plan = {
      changes: [{ engine_id: "codex", engine_name: "Codex", key: "/Users/demo/.codex/config.toml:alpha", name: "alpha", enabled: false }],
      skipped: [],
      change_count: 1,
      already_count: 3,
      skipped_count: 0,
    };
    route({ preview_profile: () => plan });
    const onLoad = vi.fn(async () => true);
    render(<PresetsSheet onLoad={onLoad} />);
    const row = (await screen.findAllByRole("listitem"))[0];
    fireEvent.click(within(row).getByRole("button", { name: "Load" }));
    expect(await within(row).findByText("Load Coding")).toBeTruthy();
    const preview = within(row).getByRole("region", { name: "Load Coding" });
    fireEvent.click(within(preview).getByRole("button", { name: "Load" }));
    await waitFor(() =>
      expect(onLoad).toHaveBeenCalledWith({ name: "Coding", everythingElseOff: false, changes: plan.changes })
    );
    await waitFor(() => expect(within(row).queryByText("Load Coding")).toBeNull());
  });

  it("a load that did not start, its keys busy, keeps the preview open", async () => {
    route({
      preview_profile: () => ({
        changes: [{ engine_id: "codex", engine_name: "Codex", key: "/Users/demo/.codex/config.toml:alpha", name: "alpha", enabled: false }],
        skipped: [],
        change_count: 1,
        already_count: 3,
        skipped_count: 0,
      }),
    });
    const onLoad = vi.fn(async () => false);
    render(<PresetsSheet onLoad={onLoad} />);
    const row = (await screen.findAllByRole("listitem"))[0];
    fireEvent.click(within(row).getByRole("button", { name: "Load" }));
    const preview = await within(row).findByRole("region", { name: "Load Coding" });
    fireEvent.click(within(preview).getByRole("button", { name: "Load" }));
    await waitFor(() => expect(onLoad).toHaveBeenCalledTimes(1));
    await new Promise((r) => setTimeout(r, 20));
    expect(within(row).getByRole("region", { name: "Load Coding" })).toBeTruthy();
  });
});

/**
 * The explainer under the heading: what a preset is and four steps that name
 * the screen's own controls. The claims the steps make are pinned elsewhere:
 * "never adds a server" and "switch off the servers it doesn't name" by
 * profiles_tests.rs (`a_preview_sorts_changes_and_skips_by_reason`,
 * `everything_else_off_adds_the_unnamed_on_servers`); "Undo takes back what
 * changed" by useMcpSwitch.test.ts
 * (`loading_a_profile_sets_one_notice_whose_undo_walks_it_back`). Where the
 * words sit, how wide they run and how they read in the app's two themes
 * need a real-app frame: happy-dom lays out nothing.
 */
describe("the Presets explainer", () => {
  const explainer = () => screen.getByText(/^A preset saves which MCP servers are on and off\./);
  const steps = () => within(screen.getByRole("group", { name: "How to use it" })).getAllByText(/^\d\.$/).map((n) => n.nextSibling!.textContent!);

  it("is there with presets, with none, and before the list has answered", async () => {
    const { unmount } = render(<PresetsSheet onLoad={async () => true} />);
    expect(explainer()).toBeTruthy();
    expect(steps()).toHaveLength(4);
    await screen.findAllByRole("listitem");
    expect(explainer()).toBeTruthy();
    unmount();

    profiles = [];
    render(<PresetsSheet onLoad={async () => true} />);
    await screen.findByText(/No presets yet/);
    expect(explainer()).toBeTruthy();
    expect(steps()).toHaveLength(4);
  });

  it("sits under the heading and above the save field and the list", async () => {
    render(<PresetsSheet onLoad={async () => true} />);
    const heading = screen.getByRole("heading", { name: "Presets" });
    const field = screen.getByRole("textbox", { name: "Save as preset" });
    const list = (await screen.findAllByRole("listitem"))[0];
    const after = (a: Node, b: Node) => Boolean(a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING);
    expect(after(heading, explainer())).toBe(true);
    expect(after(explainer(), field)).toBe(true);
    expect(after(explainer(), list)).toBe(true);
  });

  it("is not dismissible: it draws no button of its own", () => {
    render(<PresetsSheet onLoad={async () => true} />);
    const group = screen.getByRole("group", { name: "How to use it" });
    expect(within(group).queryAllByRole("button")).toHaveLength(0);
    expect(explainer().closest("button")).toBeNull();
  });

  it("names, in order, the labels the screen's controls really carry", async () => {
    route({
      preview_profile: () => ({ changes: [], skipped: [], change_count: 0, already_count: 2, skipped_count: 0 }),
    });
    render(<PresetsSheet onLoad={async () => true} />);
    const row = (await screen.findAllByRole("listitem"))[0];
    const [one, two, three, four] = steps();
    const quoted = (step: string) => step.match(/"([^"]+)"/)![1];
    const button = (step: string, verb: string) => step.match(new RegExp(`${verb} (\\w+)`))![1];

    expect(one).toMatch(/MCP servers/);
    // Step 2: the field the label names, then the button, both found by that name.
    screen.getByRole("textbox", { name: quoted(two) });
    const save = screen.getByRole("button", { name: button(two, "press") });
    expect(two.indexOf(quoted(two))).toBeLessThan(two.lastIndexOf(save.textContent!));
    // Step 3: the row's button, then the preview and its switch.
    fireEvent.click(within(row).getByRole("button", { name: button(three, "Press") }));
    const preview = await within(row).findByRole("region", { name: "Load Coding" });
    within(preview).getByRole("switch", { name: quoted(three) });
    // Step 4: the preview's own button.
    within(preview).getByRole("button", { name: button(four, "Press") });
    expect(four).toContain("Undo");
  });

  it("uses no em dash", () => {
    render(<PresetsSheet onLoad={async () => true} />);
    const text = [explainer().textContent!, ...steps()].join(" ");
    expect(text).not.toMatch(/\u2014/);
  });
});

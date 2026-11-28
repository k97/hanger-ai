// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup, waitFor, within } from "@testing-library/react";
import ProfilePreviewSheet from "./ProfilePreview";
import type { ProfilePlan } from "../types/profiles";

/**
 * The preview of a preset's load (Task 8 of
 * docs/plans/2026-11-28-slice4-recent-profiles-plan.md): the backend's
 * figures, the lines under each, and the checkbox that asks again.
 */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

afterEach(cleanup);
// Braced: an arrow returning the mock would hand vitest a teardown, which
// calls the mock after the test.
beforeEach(() => {
  invoke.mockReset();
});

/** `profiles::preview`'s real output for the `Mixed` profile of
 *  src-tauri/tests/profiles_tests.rs, serialised by serde, the temp
 *  folder's paths shortened. */
const PLAN: ProfilePlan = {
  changes: [
    { engine_id: "codex", engine_name: "Codex", key: "/Users/demo/.codex/config.toml:alpha", name: "alpha", enabled: false },
    { engine_id: "gemini", engine_name: "Gemini CLI", key: "/Users/demo/.gemini/settings.json:gamma", name: "gamma", enabled: true },
    { engine_id: "antigravity", engine_name: "Antigravity CLI", key: "/Users/demo/.gemini/config/mcp_config.json:delta", name: "delta", enabled: false },
  ],
  skipped: [
    { engine_id: "codex", engine_name: "Codex", name: "ghost", reason: { kind: "not_declared" } },
    { engine_id: "opencode", engine_name: "OpenCode", name: "omega", reason: { kind: "read_only", reason: "engine_not_confirmed" } },
  ],
  change_count: 3,
  already_count: 1,
  skipped_count: 2,
};

const NOTHING: ProfilePlan = { changes: [], skipped: [], change_count: 0, already_count: 4, skipped_count: 0 };

describe("ProfilePreview", () => {
  it("the_preview_shows_the_backends_figures", async () => {
    invoke.mockResolvedValue(PLAN);
    const onLoad = vi.fn();
    render(<ProfilePreviewSheet name="Mixed" onLoad={onLoad} onCancel={() => {}} />);

    expect(await screen.findByText("Load Mixed")).toBeTruthy();
    expect(invoke).toHaveBeenCalledWith("preview_profile", { name: "Mixed", everythingElseOff: false });
    expect(screen.getByText("3 will change")).toBeTruthy();
    expect(screen.getByText("1 already set that way")).toBeTruthy();
    expect(screen.getByText("2 Hanger will leave alone")).toBeTruthy();

    const changes = within(screen.getByRole("list", { name: "3 will change" })).getAllByRole("listitem");
    expect(changes.map((li) => li.textContent)).toEqual(["alpha off for Codex", "gamma on for Gemini CLI", "delta off for Antigravity CLI"]);
    const skipped = within(screen.getByRole("list", { name: "2 Hanger will leave alone" })).getAllByRole("listitem");
    expect(skipped.map((li) => li.textContent)).toEqual([
      "Codex doesn't declare ghost.",
      "Hanger can't switch OpenCode servers yet. Nothing has confirmed how OpenCode turns one off.",
    ]);

    invoke.mockResolvedValue({ ...PLAN, change_count: 4 });
    fireEvent.click(screen.getByRole("checkbox", { name: "Turn everything else off" }));
    await waitFor(() => expect(invoke).toHaveBeenLastCalledWith("preview_profile", { name: "Mixed", everythingElseOff: true }));
    expect(await screen.findByText("4 will change")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Load" }));
    expect(onLoad).toHaveBeenCalledWith(true, PLAN.changes);
  });

  it("Load waits while the checkbox's second preview is still on its way", async () => {
    invoke.mockResolvedValueOnce(PLAN);
    let answer: (p: ProfilePlan) => void = () => {};
    invoke.mockReturnValueOnce(new Promise<ProfilePlan>((r) => (answer = r)));
    const onLoad = vi.fn();
    render(<ProfilePreviewSheet name="Mixed" onLoad={onLoad} onCancel={() => {}} />);
    await screen.findByText("3 will change");
    const load = () => screen.getByRole("button", { name: "Load" }) as HTMLButtonElement;
    expect(load().disabled).toBe(false);
    fireEvent.click(screen.getByRole("checkbox", { name: "Turn everything else off" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledTimes(2));
    expect(load().disabled).toBe(true);
    fireEvent.click(load());
    expect(onLoad).not.toHaveBeenCalled();
    answer({ ...PLAN, change_count: 4 });
    await screen.findByText("4 will change");
    expect(load().disabled).toBe(false);
  });

  it("draws nothing until the plan arrives", async () => {
    let answer: (p: ProfilePlan) => void = () => {};
    invoke.mockReturnValue(new Promise<ProfilePlan>((r) => (answer = r)));
    const { container } = render(<ProfilePreviewSheet name="Mixed" onLoad={() => {}} onCancel={() => {}} />);
    expect(container.textContent).toBe("");
    answer(PLAN);
    expect(await screen.findByText("Load Mixed")).toBeTruthy();
  });

  it("with nothing to change, says so and Load is disabled; groups with no entries are not drawn", async () => {
    invoke.mockResolvedValue(NOTHING);
    const onLoad = vi.fn();
    render(<ProfilePreviewSheet name="Mixed" onLoad={onLoad} onCancel={() => {}} />);
    expect(await screen.findByText("Nothing to change.")).toBeTruthy();
    expect(screen.getByText("4 already set that way")).toBeTruthy();
    expect(screen.queryByText(/Hanger will leave alone/)).toBeNull();
    const load = screen.getByRole("button", { name: "Load" }) as HTMLButtonElement;
    expect(load.disabled).toBe(true);
  });

  it("a refused preview says why, and Cancel closes it", async () => {
    invoke.mockImplementation(async () => {
      throw "unreadable";
    });
    const onCancel = vi.fn();
    render(<ProfilePreviewSheet name="Mixed" onLoad={() => {}} onCancel={onCancel} />);
    expect(await screen.findByText("Hanger can't read that preset's file.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onCancel).toHaveBeenCalled();
  });
});

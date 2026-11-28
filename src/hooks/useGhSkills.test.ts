// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, act, waitFor } from "@testing-library/react";
import { useGhSkills } from "./useGhSkills";
import {
  INSTALLED,
  INSTALLED_READ_ONLY,
  LOCAL_SKILL,
  UNCHANGED,
  UPDATED,
  skillsOf,
} from "../__tests__/ghSkillFixtures";

/**
 * The one place a `gh skill` write is made: what the notice says, that the
 * app is told to rescan once after each write, and how Undo finds its
 * receipt.
 */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

type Reply = { ok: unknown } | { err: unknown };
function backend(replies: Record<string, Reply>) {
  invoke.mockImplementation(async (cmd: string) => {
    const r = replies[cmd];
    if (!r) return undefined;
    if ("err" in r) throw r.err;
    return r.ok;
  });
}

/** What App passes: its rescan, which invokes `start_scan`. */
function mount() {
  const onChanged = vi.fn(() => {
    void invoke("start_scan");
  });
  const hook = renderHook(() => useGhSkills({ onChanged, scannedAt: null }));
  return { onChanged, ...hook };
}

const cmds = () => invoke.mock.calls.map((c) => c[0]);

beforeEach(() => {
  invoke.mockReset();
});

describe("useGhSkills", () => {
  it("reads get_gh_skills and hands on its status, skills and count", async () => {
    // A count that is not the list's length: the figure is the reply's.
    backend({ get_gh_skills: { ok: { ...skillsOf([LOCAL_SKILL]), count: 7 } } });
    const { result } = mount();
    await waitFor(() => expect(result.current.status).toBe("ready"));
    expect(result.current.skills).toEqual([LOCAL_SKILL]);
    expect(result.current.count).toBe(7);
    expect(result.current.failure).toBeNull();
  });

  it("a get_gh_skills that errs gives the code's ruled line and no status", async () => {
    backend({ get_gh_skills: { err: "not_run" } });
    const { result } = mount();
    await waitFor(() => expect(result.current.failure).not.toBeNull());
    expect(result.current.failure).toBe("gh didn't finish in time. Check the skill before you try again.");
    expect(result.current.status).toBeNull();
  });

  it("install calls install_gh_skill and then start_scan, once", async () => {
    backend({ get_gh_skills: { ok: skillsOf([]) }, install_gh_skill: { ok: INSTALLED } });
    const { result, onChanged } = mount();
    await waitFor(() => expect(result.current.status).toBe("ready"));
    invoke.mockClear();
    await act(async () => {
      await result.current.install("SpaceZephyr/myskill", "pdf");
    });
    expect(invoke).toHaveBeenCalledWith("install_gh_skill", { repo: "SpaceZephyr/myskill", skill: "pdf" });
    expect(cmds()).toEqual(["install_gh_skill", "start_scan"]);
    expect(onChanged).toHaveBeenCalledTimes(1);
    expect(result.current.notice).toMatchObject({
      kind: "done",
      line: "Installed pdf in the global store.",
      receiptId: INSTALLED.receipt_id,
      undoable: true,
      undoTip: "Switches pdf off. Hanger keeps it, so you can switch it back on.",
    });
  });

  it("an install with read_only set says so and offers no Undo", async () => {
    backend({ get_gh_skills: { ok: skillsOf([]) }, install_gh_skill: { ok: INSTALLED_READ_ONLY } });
    const { result } = mount();
    await act(async () => {
      await result.current.install("SpaceZephyr/myskill", "pdf");
    });
    expect(result.current.notice).toMatchObject({
      kind: "done",
      line: "Installed pdf, but Hanger can't switch it, so this can't be undone here.",
      undoable: false,
    });
  });

  it("Undo calls undo_vendor_change with the reply's receipt_id, then rescans", async () => {
    backend({
      get_gh_skills: { ok: skillsOf([]) },
      install_gh_skill: { ok: INSTALLED },
      undo_vendor_change: { ok: { receipt_id: "kept:00000000-0000-4000-8000-00000000000a" } },
    });
    const { result, onChanged } = mount();
    await act(async () => {
      await result.current.install("SpaceZephyr/myskill", "pdf");
    });
    invoke.mockClear();
    await act(async () => {
      await result.current.undo(INSTALLED.receipt_id!);
    });
    expect(invoke).toHaveBeenCalledWith("undo_vendor_change", { receiptId: INSTALLED.receipt_id });
    expect(cmds()).toEqual(["undo_vendor_change", "start_scan"]);
    expect(onChanged).toHaveBeenCalledTimes(2);
    expect(result.current.notice).toMatchObject({
      kind: "done",
      line: "pdf is off for every engine. Hanger keeps the skill.",
      undoable: false,
    });
  });

  it("a failed write gives the code's ruled line and no raw text, and does not rescan", async () => {
    backend({ get_gh_skills: { ok: skillsOf([]) }, install_gh_skill: { err: "already_there" } });
    const { result, onChanged } = mount();
    await act(async () => {
      await result.current.install("SpaceZephyr/myskill", "pdf");
    });
    expect(result.current.notice).toEqual({
      kind: "failed",
      line: "A skill called pdf is already in the global store, or Hanger is keeping one that's switched off.",
    });
    expect(onChanged).not.toHaveBeenCalled();

    backend({ get_gh_skills: { ok: skillsOf([]) }, install_gh_skill: { err: new Error("spawn /Users/demo/secret failed") } });
    await act(async () => {
      await result.current.install("SpaceZephyr/myskill", "pdf");
    });
    expect(result.current.notice?.kind).toBe("failed");
    expect(result.current.notice?.line).not.toMatch(/secret|spawn|Error/);
  });

  it("update: a changed update has no Undo, unchanged says so", async () => {
    backend({ get_gh_skills: { ok: skillsOf([LOCAL_SKILL]) }, update_gh_skill: { ok: UPDATED } });
    const { result, onChanged } = mount();
    await act(async () => {
      await result.current.update("h1-sample");
    });
    expect(invoke).toHaveBeenCalledWith("update_gh_skill", { name: "h1-sample" });
    expect(result.current.notice).toMatchObject({ line: "Updated h1-sample. This update can't be undone.", undoable: false });
    expect(onChanged).toHaveBeenCalledTimes(1);

    backend({ get_gh_skills: { ok: skillsOf([LOCAL_SKILL]) }, update_gh_skill: { ok: UNCHANGED } });
    await act(async () => {
      await result.current.update("h1-sample");
    });
    expect(result.current.notice).toMatchObject({ line: "h1-sample is already up to date.", undoable: false });
    // Nothing changed, so nothing to rescan.
    expect(onChanged).toHaveBeenCalledTimes(1);
  });

  it("an update refused as not_undoable takes its line from the listed skill", async () => {
    const pinned = { ...LOCAL_SKILL, pinned: true };
    backend({ get_gh_skills: { ok: skillsOf([pinned]) }, update_gh_skill: { err: "not_undoable" } });
    const { result } = mount();
    await waitFor(() => expect(result.current.count).toBe(1));
    await act(async () => {
      await result.current.update("h1-sample");
    });
    expect(result.current.notice).toEqual({
      kind: "failed",
      line: "h1-sample is pinned to one version, so gh won't update it.",
    });
  });

  describe("installedNames", () => {
    it("drops a skill when its install is undone", async () => {
      backend({
        get_gh_skills: { ok: skillsOf([]) },
        install_gh_skill: { ok: INSTALLED },
        undo_vendor_change: { ok: {} },
      });
      const { result } = mount();
      await waitFor(() => expect(result.current.status).toBe("ready"));
      await act(async () => {
        await result.current.install("SpaceZephyr/myskill", "pdf");
      });
      expect(result.current.installedNames.has("pdf")).toBe(true);
      await act(async () => {
        await result.current.undo(INSTALLED.receipt_id!);
      });
      expect(result.current.installedNames.has("pdf")).toBe(false);
    });

    it("a fresh list without the skill clears it", async () => {
      backend({ get_gh_skills: { ok: skillsOf([]) }, install_gh_skill: { ok: INSTALLED } });
      const hook = renderHook(({ at }) => useGhSkills({ onChanged: vi.fn(), scannedAt: at }), {
        initialProps: { at: 1 },
      });
      await waitFor(() => expect(hook.result.current.status).toBe("ready"));
      await act(async () => {
        await hook.result.current.install("SpaceZephyr/myskill", "pdf");
      });
      expect(hook.result.current.installedNames.has("pdf")).toBe(true);
      hook.rerender({ at: 2 });
      await waitFor(() => expect(hook.result.current.installedNames.has("pdf")).toBe(false));
    });

    it("lists a skill whose folder is in the store, and not one with switch null", async () => {
      const kept = { ...LOCAL_SKILL, name: "gone", switch: null };
      backend({ get_gh_skills: { ok: skillsOf([LOCAL_SKILL, kept]) } });
      const { result } = mount();
      await waitFor(() => expect(result.current.status).toBe("ready"));
      expect(result.current.installedNames.has("h1-sample")).toBe(true);
      expect(result.current.installedNames.has("gone")).toBe(false);
    });

    it("names a skill right after install, before the list refreshes", async () => {
      backend({ get_gh_skills: { ok: skillsOf([]) }, install_gh_skill: { ok: INSTALLED } });
      const { result } = mount();
      await waitFor(() => expect(result.current.status).toBe("ready"));
      expect(result.current.installedNames.has("pdf")).toBe(false);
      await act(async () => {
        await result.current.install("SpaceZephyr/myskill", "pdf");
      });
      expect(result.current.installedNames.has("pdf")).toBe(true);
    });
  });
});

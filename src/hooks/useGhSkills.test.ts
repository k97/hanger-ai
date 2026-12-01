// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, act, waitFor } from "@testing-library/react";
import { useGhSkills } from "./useGhSkills";
import { LOCAL_SKILL, UNCHANGED, UPDATED, skillsOf } from "../__tests__/ghSkillFixtures";

/**
 * The one place a `gh skill` write is made: what the notice says, and that the
 * app is told to rescan once after a write that changed something.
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

  it("a failed write gives the code's ruled line and no raw text, and does not rescan", async () => {
    backend({ get_gh_skills: { ok: skillsOf([LOCAL_SKILL]) }, update_gh_skill: { err: "not_run" } });
    const { result, onChanged } = mount();
    await act(async () => {
      await result.current.update("h1-sample");
    });
    expect(result.current.notice).toEqual({
      kind: "failed",
      line: "gh didn't finish in time. Check the skill before you try again.",
    });
    expect(onChanged).not.toHaveBeenCalled();

    backend({ get_gh_skills: { ok: skillsOf([LOCAL_SKILL]) }, update_gh_skill: { err: new Error("spawn /Users/demo/secret failed") } });
    await act(async () => {
      await result.current.update("h1-sample");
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
});

// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { renderHook, waitFor, render, screen, fireEvent, cleanup, within } from "@testing-library/react";
import { useInspectorSkillUpdate } from "./useInspectorSkillUpdate";
import { useUpdatableGhSkill } from "./useUpdatableGhSkill";
import type { GhSkill } from "../types/vendorCli";
import AssetActions from "../components/AssetActions";
import HangerSkillUpdate from "../components/HangerSkillUpdate";
import { LOCAL_SKILL } from "../__tests__/ghSkillFixtures";

/** Which Update the inspector draws for the selected skill (plan R2, R9 and S2b): a skill with a Hanger install record gets Hanger's
 *  own control under its name and NOT gh's Update in the header's ⋮; a skill gh installed keeps gh's Update in the ⋮. The wiring
 *  `App.tsx` uses, stood up here with the real header actions. */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

afterEach(cleanup);
beforeEach(() => invoke.mockReset());

const PATH = LOCAL_SKILL.path;
const ROW = { name: "h1-sample", repo: "owner1/skills", commit: "a".repeat(40), changed_locally: false, path: PATH };
const asset = { category: "Skills", path: PATH };

/** What App does: gh's decision first (`useUpdatableGhSkill`), then the inspector's choice. */
function useBoth(asset: { category?: string; path?: string }, skills: GhSkill[]) {
  const gh = useUpdatableGhSkill(asset.path, skills, null);
  return useInspectorSkillUpdate(asset, gh, null);
}

function Header({ ghMenu }: { ghMenu: typeof LOCAL_SKILL | null }) {
  return (
    <AssetActions
      chosenEditor="Zed"
      findings={{ issues: [], count: 0, severity: "warning" }}
      onOpenInEditor={vi.fn()}
      onOpenWith={vi.fn()}
      onPickEditor={vi.fn()}
      onLink={vi.fn()}
      onCopyPath={vi.fn()}
      onReveal={vi.fn()}
      onReview={vi.fn()}
      onUpdate={ghMenu ? vi.fn() : undefined}
    />
  );
}

const menuItems = async () => {
  fireEvent.click(screen.getByRole("button", { name: "More actions" }));
  const menu = await screen.findByRole("menu", { name: "More actions" });
  return within(menu).queryAllByRole("menuitem").map((i) => i.textContent);
};

describe("useInspectorSkillUpdate", () => {
  it("a skill with a Hanger record shows Hanger's Update control and not gh's Update in the menu", async () => {
    invoke.mockImplementation(async (cmd: string) => (cmd === "get_skill_sources" ? [ROW] : undefined));
    const { result } = renderHook(() => useBoth(asset, [LOCAL_SKILL]));
    await waitFor(() => expect(result.current.hanger.source?.name).toBe("h1-sample"));
    // gh would offer its Update for this very listing (it has a source and no pin), were it not for the record.
    expect(result.current.ghMenu).toBeNull();
    expect(result.current.ghLine).toBeNull();
    render(<Header ghMenu={result.current.ghMenu} />);
    expect(await menuItems()).not.toContain("Update");
    cleanup();
    render(<HangerSkillUpdate source={result.current.hanger.source!} pending={false} line={null} onUpdate={vi.fn()} />);
    expect(screen.getByRole("button", { name: "Update" })).toBeTruthy();
  });

  it("a skill gh installed keeps gh's Update in the menu and shows no Hanger control", async () => {
    invoke.mockImplementation(async (cmd: string) => (cmd === "get_skill_sources" ? [] : undefined));
    const { result } = renderHook(() => useBoth(asset, [LOCAL_SKILL]));
    await waitFor(() => expect(result.current.ghMenu?.name).toBe("h1-sample"));
    expect(result.current.hanger.source).toBeNull();
    render(<Header ghMenu={result.current.ghMenu} />);
    expect(await menuItems()).toContain("Update");
  });

  it("before the records have answered, neither Update is offered", async () => {
    invoke.mockImplementation(async (cmd: string) => (cmd === "get_skill_sources" ? [ROW] : undefined));
    const renders: { ghMenu: unknown; ghLine: unknown; source: unknown }[] = [];
    const { result } = renderHook(() => {
      const got = useBoth(asset, [LOCAL_SKILL]);
      renders.push({ ghMenu: got.ghMenu, ghLine: got.ghLine, source: got.hanger.source });
      return got;
    });
    // The first render has no answer: a slow or failed read must not draw gh's Update on a skill that might have a record.
    expect(renders[0]).toEqual({ ghMenu: null, ghLine: null, source: null });
    await waitFor(() => expect(result.current.hanger.source).not.toBeNull());
    expect(result.current.ghMenu).toBeNull();
  });

  it("only a skill is offered either", async () => {
    invoke.mockImplementation(async (cmd: string) => (cmd === "get_skill_sources" ? [ROW] : undefined));
    const { result } = renderHook(() => useBoth({ category: "Rules", path: PATH }, [LOCAL_SKILL]));
    await waitFor(() => expect(invoke).toHaveBeenCalled());
    expect(result.current.hanger.source).toBeNull();
    expect(result.current.ghMenu).toBeNull();
  });
});

// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, waitFor, act } from "@testing-library/react";
import { useHangerSkillUpdate } from "./useHangerSkillUpdate";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

const STORE = "/Users/demo/.agents/skills";
const ROW = { name: "pdf-tools", repo: "owner1/skills", commit: "a".repeat(40), changed_locally: false, path: `${STORE}/pdf-tools` };

let pending: ((v: unknown) => void) | null = null;

beforeEach(() => {
  invoke.mockReset();
  pending = null;
  invoke.mockImplementation(async (cmd: string) => (cmd === "get_skill_sources" ? [ROW] : undefined));
});

const ready = async (path: string | undefined) => {
  const hook = renderHook(({ p }) => useHangerSkillUpdate(p, null), { initialProps: { p: path } });
  await waitFor(() => expect(invoke).toHaveBeenCalledWith("get_skill_sources", undefined));
  return hook;
};

describe("useHangerSkillUpdate", () => {
  it("has a source only for the store folder the records are of", async () => {
    const hit = await ready(`${STORE}/pdf-tools`);
    await waitFor(() => expect(hit.result.current.source?.name).toBe("pdf-tools"));
    const miss = await ready("/Users/demo/Work/app/.claude/skills/pdf-tools");
    await waitFor(() => expect(invoke).toHaveBeenCalled());
    expect(miss.result.current.source).toBeNull();
  });

  it("asks propose_skill_update for the name and says the skill is up to date", async () => {
    const { result } = await ready(`${STORE}/pdf-tools`);
    await waitFor(() => expect(result.current.source).not.toBeNull());
    invoke.mockImplementation(async (cmd: string) => (cmd === "propose_skill_update" ? { state: "up_to_date" } : [ROW]));
    await act(async () => {
      await result.current.update();
    });
    expect(invoke).toHaveBeenCalledWith("propose_skill_update", { name: "pdf-tools" });
    expect(result.current.line).toBe("pdf-tools is up to date.");
    expect(result.current.pending).toBe(false);
  });

  it("says an update is waiting once one is filed", async () => {
    const { result } = await ready(`${STORE}/pdf-tools`);
    await waitFor(() => expect(result.current.source).not.toBeNull());
    invoke.mockImplementation(async (cmd: string) => (cmd === "propose_skill_update" ? { state: "filed", proposal_id: "x" } : [ROW]));
    await act(async () => {
      await result.current.update();
    });
    expect(result.current.line).toBe("The update to pdf-tools is waiting for your approval.");
  });

  it("turns a refusal's code into its line, and a rejection that is not a code into the one that quotes nothing", async () => {
    const { result } = await ready(`${STORE}/pdf-tools`);
    await waitFor(() => expect(result.current.source).not.toBeNull());
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "propose_skill_update") throw "not_in_store";
      return [ROW];
    });
    await act(async () => {
      await result.current.update();
    });
    expect(result.current.line).toBe("pdf-tools isn't in the global store. If you switched it off, switch it on and try again.");
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "propose_skill_update") throw new Error("secret /Users/x/path");
      return [ROW];
    });
    await act(async () => {
      await result.current.update();
    });
    expect(result.current.line).toBe("Hanger couldn't prepare an update to pdf-tools. Nothing was changed.");
  });

  it("is held while a check runs, and a second press while it runs asks nothing more", async () => {
    const { result } = await ready(`${STORE}/pdf-tools`);
    await waitFor(() => expect(result.current.source).not.toBeNull());
    invoke.mockImplementation((cmd: string) => (cmd === "propose_skill_update" ? new Promise((r) => (pending = r)) : Promise.resolve([ROW])));
    let first: Promise<void> = Promise.resolve();
    act(() => {
      first = result.current.update();
    });
    await waitFor(() => expect(result.current.pending).toBe(true));
    await act(async () => {
      await result.current.update();
    });
    expect(invoke.mock.calls.filter(([c]) => c === "propose_skill_update")).toHaveLength(1);
    await act(async () => {
      pending?.({ state: "up_to_date" });
      await first;
    });
    expect(result.current.pending).toBe(false);
  });

  it("forgets the last line when another skill is selected", async () => {
    const { result, rerender } = await ready(`${STORE}/pdf-tools`);
    await waitFor(() => expect(result.current.source).not.toBeNull());
    invoke.mockImplementation(async (cmd: string) => (cmd === "propose_skill_update" ? { state: "up_to_date" } : [ROW]));
    await act(async () => {
      await result.current.update();
    });
    expect(result.current.line).not.toBeNull();
    rerender({ p: `${STORE}/other` });
    expect(result.current.line).toBeNull();
  });
});

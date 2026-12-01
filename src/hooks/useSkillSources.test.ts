// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, waitFor } from "@testing-library/react";
import { useSkillSources } from "./useSkillSources";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

const TERRAFORM = { name: "terraform", repo: "Mindrally/skills", commit: "a".repeat(40) };

beforeEach(() => {
  invoke.mockReset();
});

describe("useSkillSources (docs/ipc.md entry 70)", () => {
  it("is null until get_skill_sources answers, then the answer", async () => {
    invoke.mockResolvedValue([TERRAFORM]);
    const { result } = renderHook(() => useSkillSources(null));
    expect(result.current).toBeNull();
    await waitFor(() => expect(result.current).toEqual([TERRAFORM]));
    expect(invoke).toHaveBeenCalledWith("get_skill_sources", undefined);
  });

  it("stays null when the command errs, so nothing is claimed about the records", async () => {
    invoke.mockRejectedValue("failed");
    const { result } = renderHook(() => useSkillSources(null));
    await waitFor(() => expect(invoke).toHaveBeenCalled());
    expect(result.current).toBeNull();
  });

  it("a reply that is not a list is not known, and changes nothing on screen", async () => {
    // A webview with no backend answers `undefined`; a wrong shape must not reach `.map`.
    invoke.mockResolvedValue(undefined);
    let renders = 0;
    const { result } = renderHook(() => {
      renders += 1;
      return useSkillSources(null);
    });
    await waitFor(() => expect(invoke).toHaveBeenCalled());
    await new Promise((r) => setTimeout(r, 0));
    expect(result.current).toBeNull();
    expect(renders).toBe(1);
  });

  it("asks again when a scan lands, and drops the old answer if the new one errs", async () => {
    invoke.mockResolvedValue([TERRAFORM]);
    const { result, rerender } = renderHook(({ at }: { at: number | null }) => useSkillSources(at), { initialProps: { at: 1 as number | null } });
    await waitFor(() => expect(result.current).toEqual([TERRAFORM]));
    invoke.mockRejectedValue("failed");
    rerender({ at: 2 });
    await waitFor(() => expect(result.current).toBeNull());
    expect(invoke).toHaveBeenCalledTimes(2);
  });
});

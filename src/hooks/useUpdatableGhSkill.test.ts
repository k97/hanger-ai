// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, waitFor } from "@testing-library/react";
import { useUpdatableGhSkill } from "./useUpdatableGhSkill";
import type { GhSkill } from "../types/vendorCli";

/**
 * The inspector's gh Update decision, as App uses it (dev review, finding 2). The hook reads the install
 * records itself, so there is no argument to get wrong: a test that renders it with a record is what fails
 * when the records stop reaching the decision, which no text match on App.tsx could show.
 */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

const STORE = "/Users/demo/.agents/skills";
const listed = (name: string): GhSkill => ({ name, path: `${STORE}/${name}`, source_url: `https://github.com/someone/${name}`, version: "v1", pinned: false, switch: null });
const TERRAFORM = listed("terraform");
const PDF = listed("pdf");
const RECORD = { name: "terraform", repo: "Mindrally/skills", commit: "a".repeat(40) };

beforeEach(() => {
  invoke.mockReset();
});

describe("useUpdatableGhSkill", () => {
  it("a_skill_with_a_record_gets_no_update_once_the_records_answer_and_a_gh_skill_does", async () => {
    invoke.mockResolvedValue([RECORD]);
    const terraform = renderHook(() => useUpdatableGhSkill(TERRAFORM.path, [TERRAFORM, PDF], null));
    const pdf = renderHook(() => useUpdatableGhSkill(PDF.path, [TERRAFORM, PDF], null));
    // The gh skill's button is drawn only after the records have answered, and then it is drawn.
    await waitFor(() => expect(pdf.result.current).toBe(PDF));
    // The Hanger skill's never is, before or after.
    expect(terraform.result.current).toBeNull();
    expect(invoke).toHaveBeenCalledWith("get_skill_sources", undefined);
  });

  it("is null before the records answer", () => {
    invoke.mockReturnValue(new Promise(() => {}));
    const { result } = renderHook(() => useUpdatableGhSkill(PDF.path, [PDF], null));
    expect(result.current).toBeNull();
  });

  it("stays null when the records cannot be read: it fails closed", async () => {
    invoke.mockRejectedValue("failed");
    const { result } = renderHook(() => useUpdatableGhSkill(PDF.path, [PDF], null));
    await waitFor(() => expect(invoke).toHaveBeenCalled());
    await new Promise((r) => setTimeout(r, 0));
    expect(result.current).toBeNull();
  });
});

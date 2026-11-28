// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, act } from "@testing-library/react";
import { useMcpSwitch } from "./useMcpSwitch";
import type { Preview, Proposal } from "../types/mcpProposals";

/**
 * A decision on a waiting proposal goes through the one switch state
 * (P1 Task 6): an approval sets the same notice a switch sets, and its Undo
 * takes the proposal back with `undo_mcp_proposal`, never the switch's own
 * Undo, so the proposal reads `undone` afterwards.
 */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

const ID = "00000000-0000-4000-8000-000000000001";

const SERVER: Preview = {
  id: ID,
  at_ms: 1795566217263,
  expires_at_ms: 1795566817263,
  asked_by: "Engine A",
  undo: false,
  name: "alpha",
  to: "off",
  target: { kind: "server", engine_id: "x", engine_name: "Engine X", config_path: "~/.x/config.toml" },
  change: { type: "lines", lines: ["+ enabled = false"] },
};

const SKILL: Preview = { ...SERVER, name: "figma", target: { kind: "skill" }, change: { type: "move_skill" } };

/** `docs/ipc.md` entry 26's reply to an approval that changed something. */
const applied = (receipt: string | null): Proposal => ({
  id: ID,
  at_ms: 1795566217263,
  asked_by: "x",
  ask: { verb: "server", engine_id: "x", key: "~/.x/config.toml:alpha", enabled: false },
  status: { state: "applied", receipt_id: receipt },
});

function setup() {
  const onChanged = vi.fn();
  const hook = renderHook(() => useMcpSwitch({ onChanged }));
  return { onChanged, result: hook.result };
}

describe("useMcpSwitch — proposals", () => {
  beforeEach(() => invoke.mockReset());

  it("approve sends the id and approve: true, and the notice carries Undo", async () => {
    invoke.mockResolvedValueOnce(applied("file:r1"));
    const { result, onChanged } = setup();
    await act(async () => {
      await result.current.decideProposal(SERVER, true);
    });
    expect(invoke).toHaveBeenCalledWith("decide_mcp_proposal", { id: ID, approve: true });
    expect(result.current.notice).toEqual({
      kind: "done",
      line: "alpha is off for Engine X.",
      receiptEngineId: "x",
      receiptId: "file:r1",
      undoable: true,
      pending: false,
    });
    expect(onChanged).toHaveBeenCalledTimes(1);
  });

  it("a preset load that stopped partway says so, and a whole one does not", async () => {
    const PRESET: Preview = {
      ...SERVER,
      name: "Coding",
      to: null,
      target: { kind: "profile", profile: "Coding", change_count: 2, skipped_count: 0 },
    };
    const loaded = (stopped?: string): Proposal => ({
      ...applied("profile-load:u"),
      ask: { verb: "apply_profile", profile: "Coding", everything_else_off: false },
      status: { state: "applied", receipt_id: "profile-load:u", ...(stopped ? { stopped_at: stopped } : {}) },
    });
    invoke.mockResolvedValueOnce(loaded("write_failed"));
    const { result } = setup();
    await act(async () => {
      await result.current.decideProposal(PRESET, true);
    });
    expect(result.current.notice).toMatchObject({
      line: "Loaded part of the Coding preset. One switch failed, so Hanger stopped there.",
      receiptId: "profile-load:u",
    });
    invoke.mockResolvedValueOnce(loaded());
    await act(async () => {
      await result.current.decideProposal(PRESET, true);
    });
    expect(result.current.notice).toMatchObject({ line: "Loaded the Coding preset." });
  });

  it("decline sends approve: false and sets no notice", async () => {
    invoke.mockResolvedValueOnce({ ...applied(null), status: { state: "declined" } });
    const { result, onChanged } = setup();
    await act(async () => {
      await result.current.decideProposal(SERVER, false);
    });
    expect(invoke).toHaveBeenCalledWith("decide_mcp_proposal", { id: ID, approve: false });
    expect(result.current.notice).toBeNull();
    expect(onChanged).not.toHaveBeenCalled();
  });

  it("Undo after an approval calls undo_mcp_proposal with the proposal's id, never undo_mcp_switch", async () => {
    invoke.mockResolvedValueOnce(applied("file:r1"));
    const { result, onChanged } = setup();
    await act(async () => {
      await result.current.decideProposal(SERVER, true);
    });
    invoke.mockResolvedValueOnce({ ...applied(null), status: { state: "undone", receipt_id: "file:r2" } });
    await act(async () => {
      await result.current.undo();
    });
    expect(invoke).toHaveBeenLastCalledWith("undo_mcp_proposal", { id: ID });
    expect(invoke.mock.calls.map(([cmd]) => cmd)).not.toContain("undo_mcp_switch");
    expect(result.current.notice).toMatchObject({ kind: "done", line: "alpha is back on for Engine X.", undoable: false });
    expect(onChanged).toHaveBeenCalledTimes(2);
  });

  it("an approval that changed nothing carries no Undo", async () => {
    invoke.mockResolvedValueOnce(applied(null));
    const { result } = setup();
    await act(async () => {
      await result.current.decideProposal(SERVER, true);
    });
    expect(result.current.notice).toMatchObject({ kind: "done", receiptId: null, undoable: false });
  });

  it("an approved skill's notice is the skill switch's line, under the skills receipt", async () => {
    invoke.mockResolvedValueOnce({ ...applied("kept:k1"), ask: { verb: "skill", key: "skill:figma", enabled: false } });
    const { result } = setup();
    await act(async () => {
      await result.current.decideProposal(SKILL, true);
    });
    expect(result.current.notice).toMatchObject({
      kind: "done",
      line: "figma is off for every engine.",
      receiptEngineId: "skills",
      undoable: true,
    });
  });

  it("not_saved is a done notice without Undo, not a failure", async () => {
    invoke.mockRejectedValueOnce("not_saved");
    const { result, onChanged } = setup();
    await act(async () => {
      await result.current.decideProposal(SERVER, true);
    });
    expect(result.current.notice).toMatchObject({
      kind: "done",
      line: "Hanger made the change but couldn't record it, so there's no Undo here. Switch it back from its own row.",
      undoable: false,
    });
    expect(onChanged).toHaveBeenCalledTimes(1);
  });

  it("a rejection shows its line", async () => {
    invoke.mockRejectedValueOnce("not_waiting");
    const { result } = setup();
    await act(async () => {
      await result.current.decideProposal(SERVER, true);
    });
    expect(result.current.notice).toEqual({ kind: "failed", line: "This change was already approved or declined." });

    invoke.mockRejectedValueOnce("cli_failed");
    await act(async () => {
      await result.current.decideProposal(SERVER, true);
    });
    expect(result.current.notice).toEqual({
      kind: "failed",
      line: "Engine X's command didn't make the change. Nothing was lost.",
    });

    invoke.mockRejectedValueOnce("write_failed");
    await act(async () => {
      await result.current.decideProposal(SKILL, true);
    });
    expect(result.current.notice).toEqual({
      kind: "failed",
      line: "Hanger couldn't move figma. The list shows where things stand now.",
    });
  });
});

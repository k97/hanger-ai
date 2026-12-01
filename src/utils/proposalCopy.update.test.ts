import { describe, it, expect } from "vitest";
import { approvedLine, askLine, changeCopy, decideFailureLine, installFlagLine, installUndoLine, proposalUndoneLine, undoFailureLine } from "./proposalCopy";
import type { Change, InstallFlag, Preview } from "../types/mcpProposals";

/** The person's own Update (plan 2026-12-01, S2b.5): its words, none of them an engine's or the Agent's. */

const update = (flag: Partial<Extract<InstallFlag, { type: "update" }>> = {}, over: Partial<Preview> = {}): Preview => ({
  id: "00000000-0000-4000-8000-0000000000a1",
  at_ms: 1,
  expires_at_ms: 2,
  asked_by: "You",
  undo: false,
  name: "pdf-tools",
  to: null,
  target: { kind: "skill_install", name: "pdf-tools", repo: "owner1/skills", commit_short: "222222222222", engines: [] },
  change: {
    type: "install_skill",
    files: [],
    file_count: 0,
    total_bytes: 0,
    runs_code_count: 0,
    binary_count: 0,
    flags: [{ type: "update", changes: [{ path: "SKILL.md", status: "changed" }], local_changes: false, ...flag }],
    query: null,
  } as Change,
  ...over,
});

describe("proposalCopy words an Update", () => {
  it("a_person_filed_update_is_not_attributed_to_an_engine", () => {
    const line = askLine(update());
    expect(line).toBe("Update pdf-tools from owner1/skills");
    expect(line).not.toMatch(/engine|Agent|asks/i);
    // And an install keeps its own asker, so the fallback for a proposal with none is not touched.
    expect(askLine({ ...update(), asked_by: null, change: { type: "install_skill", files: [], file_count: 0, total_bytes: 0, runs_code_count: 0, binary_count: 0, flags: [], query: null } })).toBe("An engine asks to install pdf-tools from owner1/skills");
  });

  it("the_card_says_it_replaces_the_copy_and_that_the_old_folder_is_kept", () => {
    expect(changeCopy(update())).toEqual({ line: "This replaces your copy of pdf-tools. Hanger keeps the old folder, so Undo can put it back.", code: [] });
  });

  it("local changes are a line of their own, and an Update with none says nothing more", () => {
    const local = installFlagLine({ type: "update", changes: [], local_changes: true }, "pdf-tools");
    expect(local).toBe("You've changed pdf-tools since it was installed. This update replaces your changes, and Hanger keeps them in the old folder.");
    expect(installFlagLine({ type: "update", changes: [], local_changes: false }, "pdf-tools")).toBeNull();
  });

  it("the notices say updated, and took the update back, never installed or took it out", () => {
    expect(approvedLine(update())).toBe("Updated pdf-tools.");
    expect(proposalUndoneLine(update())).toBe("Took the update to pdf-tools back.");
  });

  it("the decision's own failures for an Update have lines that are true of an Update", () => {
    const p = update();
    const line = (code: string) => decideFailureLine(code, p);
    expect(line("not_in_store")).toBe("pdf-tools isn't in the global store now, so Hanger didn't update it.");
    expect(line("not_recorded")).toBe("pdf-tools was updated, but Hanger couldn't save its record. Hanger will finish that the next time it starts.");
    expect(line("changed_since_read")).toBe("The card for pdf-tools changed after you opened it, so Hanger changed nothing.");
    expect(line("cross_volume")).toBe("The global store is on another disk from Hanger's data folder, so Hanger can't update pdf-tools. Nothing was changed.");
    expect(line("write_failed")).toBe("Hanger couldn't update pdf-tools. Its old folder is kept.");
    expect(line("already_there")).toBe("Something else took the place of pdf-tools while Hanger was updating it. Hanger left that alone and kept the old folder.");
    expect(line("not_undoable")).toBe("Hanger can't update pdf-tools from this change. Nothing was changed.");
    // The same codes on an install keep the install's words.
    const install = update({}, { change: { type: "install_skill", files: [], file_count: 0, total_bytes: 0, runs_code_count: 0, binary_count: 0, flags: [], query: null } });
    expect(decideFailureLine("write_failed", install)).toBe("Hanger couldn't write pdf-tools to the global store. Nothing was installed.");
    // An Undo of an Update whose backup is gone.
    expect(decideFailureLine("backup_gone", update({}, { undo: true }))).toBe("Hanger can't find the folder it set aside, so it left pdf-tools as it is.");
  });
});

describe("Recent changes words an Update's Undo", () => {
  const found = (over = {}) => ({ already_gone: false, changed_since_install: false, links_removed: 0, backup: "~/Library/Application Support/x/backups/skills/abc/pdf-tools", update: true, ...over });
  it("says the old version is back and where the new folder is, not that the skill left the store", () => {
    expect(installUndoLine("pdf-tools", found())).toBe("Took the update to pdf-tools back. Hanger kept the new folder at ~/Library/Application Support/x/backups/skills/abc/pdf-tools.");
    expect(installUndoLine("pdf-tools", found({ changed_since_install: true }))).toBe(
      "You'd changed pdf-tools. Hanger put the old version back and kept your version at ~/Library/Application Support/x/backups/skills/abc/pdf-tools."
    );
    expect(installUndoLine("pdf-tools", found({ already_gone: true, backup: null }))).toBe("pdf-tools was already gone, so there was nothing to take back.");
  });
  it("an install's Undo keeps its words", () => {
    expect(installUndoLine("pdf-tools", found({ update: false }))).toMatch(/^Took pdf-tools out of the global store\./);
    expect(installUndoLine("pdf-tools", { already_gone: false, changed_since_install: false, links_removed: 0, backup: "~/x" })).toBe("Took pdf-tools out of the global store. Hanger kept the folder at ~/x.");
  });
});

describe("an Update whose folder is already gone (S2b re-check, finding 1)", () => {
  const BACKUP = "~/Library/Application Support/x/backups/skills/abc/pdf-tools";
  const gone = (over = {}) => ({ already_gone: true, changed_since_install: false, links_removed: 0, backup: BACKUP, update: true, ...over });

  it("Recent changes says the folder was gone, that nothing was taken back, and where the old version is", () => {
    expect(installUndoLine("pdf-tools", gone())).toBe("pdf-tools was already gone, so there was nothing to take back. The old version is at ~/Library/Application Support/x/backups/skills/abc/pdf-tools.");
    expect(installUndoLine("pdf-tools", gone({ backup: null }))).toBe("pdf-tools was already gone, so there was nothing to take back.");
    // An install's keeps its own words.
    expect(installUndoLine("pdf-tools", gone({ update: false, backup: null }))).toBe("pdf-tools was already gone.");
  });

  it("the band's Undo of an Update words its own codes, and is not told it cannot update", () => {
    const p = update();
    expect(undoFailureLine("already_gone", p)).toBe("pdf-tools was already gone, so there was nothing to take back.");
    expect(undoFailureLine("not_undoable", p)).toBe("Hanger can't take the update to pdf-tools back now. Nothing was changed.");
    expect(undoFailureLine("backup_gone", p)).toBe("Hanger can't find the folder it set aside, so it left pdf-tools as it is.");
    // Decisions keep theirs: the same code on an approval still says it cannot update.
    expect(decideFailureLine("not_undoable", p)).toBe("Hanger can't update pdf-tools from this change. Nothing was changed.");
  });
});

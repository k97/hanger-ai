import { describe, it, expect } from "vitest";
import { readFileSync } from "node:fs";
import { approvedLine, askLine, changeCopy, decideFailureLine, installRedoFailureLine, installRedoneLine, installUndoLine, proposalUndoneLine } from "./proposalCopy";
import type { Change, Preview } from "../types/mcpProposals";

const install = (over: Partial<Preview> = {}, change?: Change): Preview => ({
  id: "00000000-0000-4000-8000-0000000000a1",
  at_ms: 1,
  expires_at_ms: 2,
  asked_by: "Hanger's Agent",
  undo: false,
  name: "pdf-tools",
  to: null,
  target: { kind: "skill_install", name: "pdf-tools", repo: "owner1/skills", commit_short: "c6c7ee0fccac", engines: [] },
  change: change ?? { type: "install_skill", files: [], file_count: 0, total_bytes: 0, runs_code_count: 0, binary_count: 0, flags: [], query: null },
  ...over,
});

describe("proposalCopy names the install kind", () => {
  it("each_proposal_copy_helper_names_the_install_kind", () => {
    const p = install();
    expect(askLine(p)).toBe("Hanger's Agent asks to install pdf-tools from owner1/skills");
    expect(changeCopy(p)).toEqual({ line: "Hanger will add pdf-tools from owner1/skills to the global store. These are all of its files:", code: [] });
    expect(approvedLine(p)).toBe("Installed pdf-tools in the global store.");
    // Nothing here says the folder was kept: no Undo exists until S2.5, which adds that sentence with the move-aside it describes.
    expect(proposalUndoneLine(p)).toBe("Took pdf-tools out of the global store.");
    // An Undo's card names the install it takes back, and is not read as a switch of some engine.
    expect(askLine(install({ undo: true }))).toBe("Hanger's Agent asks to take pdf-tools back out of the global store");
  });

  it("is not read as a switch for an engine or a file", () => {
    for (const line of [askLine(install()), askLine(install({ undo: true })), changeCopy(install()).line, approvedLine(install())]) {
      expect(line).not.toMatch(/for every engine|switch/i);
    }
  });

  it("an unavailable install says why in the install's own words, and a code nobody knows quotes nothing", () => {
    const p = install({}, { type: "unavailable", code: "staging_changed" });
    expect(changeCopy(p).line).toBe("Hanger can't make this change now. The files for pdf-tools changed on this Mac after Hanger fetched them, so it wrote nothing.");
    expect(decideFailureLine("staging_changed", p)).toBe("The files for pdf-tools changed on this Mac after Hanger fetched them, so it wrote nothing.");
    expect(decideFailureLine("expired", p)).toBe("This change expired. Ask the engine again.");
    expect(decideFailureLine("no_such_code", p)).not.toContain("no_such_code");
  });
});

describe("installUndoLine: what Recent changes says after an install's Undo", () => {
  const BACKUP = "~/Library/Application Support/com.rkarthik.hanger/backups/skills/00000000-0000-4000-8000-0000000000b1/pdf-tools";
  const found = (over: Partial<{ already_gone: boolean; changed_since_install: boolean; links_removed: number; backup: string | null }> = {}) => ({
    already_gone: false,
    changed_since_install: false,
    links_removed: 0,
    backup: BACKUP,
    ...over,
  });

  it("names where an unchanged folder was kept", () => {
    expect(installUndoLine("pdf-tools", found())).toBe(`Took pdf-tools out of the global store. Hanger kept the folder at ${BACKUP}.`);
  });

  it("says a skill the person had changed was moved aside with their changes, and where", () => {
    // Review of S2c, finding 2: a replaced or edited skill is moved aside too (R6), so the notice must say so and name the place.
    expect(installUndoLine("pdf-tools", found({ changed_since_install: true }))).toBe(
      `You'd changed pdf-tools. Hanger moved your version out of the global store, to ${BACKUP}.`
    );
  });

  it("says a skill that was not there was already gone", () => {
    expect(installUndoLine("pdf-tools", found({ already_gone: true, backup: null }))).toBe("pdf-tools was already gone.");
  });

  it("has no line for an Undo that reports nothing about an install", () => {
    expect(installUndoLine("pdf", undefined)).toBeNull();
  });
});

// S2.6: a line for every code the install's decision can fail with, and a line each for the Redo that follows an Undo.
describe("an install's decision failures", () => {
  const NAME = "pdf-tools";
  const LINES: [string, string][] = [
    ["name_refused", "pdf-tools can't be a folder name in the global store, so Hanger wrote nothing."],
    ["already_there", "A skill called pdf-tools is already in the global store, or Hanger is keeping one that's switched off."],
    ["staging_changed", "The files for pdf-tools changed on this Mac after Hanger fetched them, so it wrote nothing."],
    ["cross_volume", "The global store is on another disk from Hanger's data folder, so Hanger can't move pdf-tools into it. Nothing was installed."],
    ["write_failed", "Hanger couldn't write pdf-tools to the global store. Nothing was installed."],
    ["changed_since_read", "The card for pdf-tools changed after you opened it, so Hanger installed nothing."],
    ["not_undoable", "Hanger can't install pdf-tools from this change. Nothing was installed."],
  ];

  it.each(LINES)("install_failure_%s_has_its_own_line", (code, line) => {
    expect(decideFailureLine(code, install())).toBe(line);
  });

  it("every_code_the_installer_can_fail_with_has_a_line_of_its_own", () => {
    // `InstallError::code()` is the producer: a code added there with no line here would read as the generic one.
    const source = readFileSync("src-tauri/src/skill_source/install.rs", "utf8");
    const body = source.slice(source.indexOf("pub fn code(self)"));
    const codes = [...body.slice(0, body.indexOf("\n    }\n}")).matchAll(/=> "([a-z_]+)"/g)].map((m) => m[1]);
    expect(codes.length).toBeGreaterThanOrEqual(5);
    const generic = decideFailureLine("no_such_code", install());
    for (const code of codes) expect(decideFailureLine(code, install()), code).not.toBe(generic);
  });

  it("an_undo_of_an_install_keeps_the_skill_switch_lines_for_its_codes", () => {
    const undo = install({ undo: true });
    expect(decideFailureLine("changed_since_read", undo)).toBe("A link to pdf-tools changed while Hanger was working. Nothing was moved. Try again.");
    expect(decideFailureLine("write_failed", undo)).toBe("Hanger couldn't move pdf-tools. The list shows where things stand now.");
  });

  it("a_code_nobody_knows_quotes_nothing", () => {
    expect(decideFailureLine("no_such_code", install())).not.toContain(NAME);
  });
});

describe("Redo of an install", () => {
  it("says the skill is back, and how many links could not be", () => {
    expect(installRedoneLine("pdf-tools", { links_restored: 2, links_not_restored: 0 })).toBe("pdf-tools is back in the global store.");
    expect(installRedoneLine("pdf-tools", { links_restored: 1, links_not_restored: 1 })).toBe("pdf-tools is back in the global store. Hanger couldn't put back 1 link to it.");
    expect(installRedoneLine("pdf-tools", { links_restored: 0, links_not_restored: 3 })).toBe("pdf-tools is back in the global store. Hanger couldn't put back 3 links to it.");
  });

  const FAILURES: [string, string][] = [
    ["not_undoable", "Hanger can't put pdf-tools back now. Nothing was changed."],
    ["already_there", "There's a skill named pdf-tools in the global store again. Hanger changed nothing and kept its copy."],
    ["changed_since_read", "A link to pdf-tools changed while Hanger was working. Nothing was moved. Try again."],
    ["changed_since_kept", "pdf-tools changed while Hanger kept it, so Hanger left it where it is."],
    ["other_volume", "The global store is on another disk from Hanger's keep, so Hanger can't move this skill without copying it."],
    ["write_failed", "Hanger couldn't move pdf-tools. The list shows where things stand now."],
    ["not_recorded", "pdf-tools is back in the global store, but Hanger couldn't save its record."],
  ];
  it.each(FAILURES)("redo_failure_%s_has_its_own_line", (code, line) => {
    expect(installRedoFailureLine(code, "pdf-tools")).toBe(line);
  });

  it("a_code_nobody_knows_says_nothing_was_changed_and_quotes_nothing", () => {
    expect(installRedoFailureLine("no_such_code", "pdf-tools")).toBe("Hanger couldn't make that change. Nothing was changed.");
  });
});

describe("an install's Undo that moved the folder and could not save the record (S2d review F1)", () => {
  it("says the skill is out and the record is not saved, not that nothing changed", () => {
    expect(decideFailureLine("not_recorded", install({ undo: true }))).toBe("pdf-tools is out of the global store, but Hanger couldn't save its record.");
  });
});

import { describe, it, expect } from "vitest";
import { approvedLine, askLine, changeCopy, decideFailureLine, proposalUndoneLine } from "./proposalCopy";
import type { Change, Preview } from "../types/mcpProposals";

const install = (over: Partial<Preview> = {}, change?: Change): Preview => ({
  id: "00000000-0000-4000-8000-0000000000a1",
  at_ms: 1,
  expires_at_ms: 2,
  asked_by: "Hanger's Agent",
  undo: false,
  name: "pdf-tools",
  to: null,
  target: { kind: "skill_install", name: "pdf-tools", repo: "owner1/skills", commit_short: "c6c7ee0fccac", engines: [], replaces: false },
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
    expect(decideFailureLine("install_unavailable", p)).toBe("Hanger can't write pdf-tools yet, so nothing was installed.");
    expect(decideFailureLine("expired", p)).toBe("This change expired. Ask the engine again.");
    expect(decideFailureLine("no_such_code", p)).not.toContain("no_such_code");
  });
});

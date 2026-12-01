import { describe, it, expect } from "vitest";
import { updateOutcomeLine, updateProvenanceLine, updateRefusalLine } from "./updateCopy";
import type { SkillSourceRow } from "../types/skillSources";

const row = (over: Partial<SkillSourceRow> = {}): SkillSourceRow => ({ name: "pdf-tools", repo: "owner1/skills", commit: "c6c7ee0fccacd621aa968a4aa2a486caafe6e794", changed_locally: false, path: "/Users/demo/.agents/skills/pdf-tools", ...over });

describe("the inspector's lines for a skill Hanger installed", () => {
  it("says where it came from, and whether the person has changed it since", () => {
    expect(updateProvenanceLine(row())).toBe("Installed by Hanger from owner1/skills at c6c7ee0fccac.");
    expect(updateProvenanceLine(row({ changed_locally: true }))).toBe("Installed by Hanger from owner1/skills at c6c7ee0fccac. You've changed it since.");
  });

  it("answers an up-to-date skill and a waiting update in words", () => {
    expect(updateOutcomeLine({ state: "up_to_date" }, "pdf-tools")).toBe("pdf-tools is up to date.");
    expect(updateOutcomeLine({ state: "filed", proposal_id: "x" }, "pdf-tools")).toBe("The update to pdf-tools is waiting for your approval.");
  });

  it("gives each refusal its own line, and a code nobody knows a line that quotes nothing", () => {
    const line = (code: string) => updateRefusalLine(code, "pdf-tools", "owner1/skills");
    expect(line("no_record")).toBe("Hanger has no record of installing pdf-tools, so it can't update it.");
    expect(line("not_in_store")).toBe("pdf-tools isn't in the global store. If you switched it off, switch it on and try again.");
    expect(line("queue_full")).toBe("5 changes are already waiting for you. Decide one, then try again.");
    expect(line("already_waiting")).toBe("An update to pdf-tools is already waiting for you.");
    expect(line("repo_moved")).toBe("owner1/skills has moved or been replaced on GitHub, so Hanger didn't update pdf-tools.");
    expect(line("rate_limited")).toBe("GitHub has paused requests from this Mac for now. Try again later.");
    expect(line("unreachable")).toBe("Hanger couldn't reach GitHub. Nothing was changed.");
    expect(line("source_gone")).toBe("Hanger couldn't find pdf-tools in owner1/skills any more. Nothing was changed.");
    for (const unknown of ["too_large", "something_new", "", "constructor", "toString"]) {
      expect(line(unknown), unknown).toBe("Hanger couldn't prepare an update to pdf-tools. Nothing was changed.");
    }
    // A failure that is not a code (a rejection with an object) is the same line, and quotes nothing it was given.
    expect(updateRefusalLine({ message: "secret path /Users/x" } as unknown as string, "pdf-tools", "owner1/skills")).not.toContain("secret");
  });
});

import { describe, it, expect } from "vitest";
import { hangerSourceOf } from "./hangerSkillOf";
import type { SkillSourceRow } from "../types/skillSources";

const STORE = "/Users/demo/.agents/skills";
const row = (name: string): SkillSourceRow => ({ name, repo: "owner1/skills", commit: "a".repeat(40), changed_locally: false, path: `${STORE}/${name}` });

describe("hangerSourceOf: which skill the inspector offers Hanger's own Update for", () => {
  it("is the record of the store folder the selection is", () => {
    const pdf = row("pdf-tools");
    expect(hangerSourceOf(`${STORE}/pdf-tools`, [row("other"), pdf])).toBe(pdf);
    expect(hangerSourceOf(`${STORE}/pdf-tools/`, [pdf])).toBe(pdf);
  });

  it("is nothing while the records are not known, for no selection, and for a name with no record", () => {
    expect(hangerSourceOf(`${STORE}/pdf-tools`, null)).toBeNull();
    expect(hangerSourceOf(undefined, [row("pdf-tools")])).toBeNull();
    expect(hangerSourceOf(`${STORE}/other`, [row("pdf-tools")])).toBeNull();
  });

  it("is nothing for a folder of the same name that is not the store folder the record is of", () => {
    // A project's own skill, or an engine's own folder: an Update would replace the store's folder, not that one.
    expect(hangerSourceOf("/Users/demo/Work/app/.claude/skills/pdf-tools", [row("pdf-tools")])).toBeNull();
    expect(hangerSourceOf("/Users/demo/.claude/skills/pdf-tools", [row("pdf-tools")])).toBeNull();
    expect(hangerSourceOf("/Users/demo/Work/app/.agents/skills/pdf-tools", [row("pdf-tools")])).toBeNull();
  });
});

import { describe, it, expect } from "vitest";
import { keptSkillFor } from "./keptSkillFor";
import type { KeptSkill } from "../types/skillSwitch";

const k = (name: string, id: string): KeptSkill => ({
  key: `kept-skill:${id}`,
  name,
  at_ms: 1,
  links_count: 0,
  interrupted: false,
  back_in_store: false,
});

describe("keptSkillFor", () => {
  it("returns the kept skill whose name matches, with its key", () => {
    expect(keptSkillFor([k("a", "1"), k("pdf", "2")], "pdf")?.key).toBe("kept-skill:2");
  });
  it("is null with no match or no list", () => {
    expect(keptSkillFor([k("a", "1")], "pdf")).toBeNull();
    expect(keptSkillFor(undefined, "pdf")).toBeNull();
  });
});

// @vitest-environment happy-dom
import { describe, it, expect } from "vitest";
import { annotatedKey } from "../utils/agentKeys";

const SKILL_DIR = "/Users/x/.claude/skills/agent-browser";

describe("annotatedKey", () => {
  it("falls back from a SKILL.md path to its directory, and answers nothing for a miss", () => {
    const has = (k: string) => k === SKILL_DIR;
    expect(annotatedKey(has, `${SKILL_DIR}/SKILL.md`)).toBe(SKILL_DIR);
    expect(annotatedKey(has, SKILL_DIR)).toBe(SKILL_DIR);
    expect(annotatedKey(has, "/elsewhere")).toBeUndefined();
  });
});

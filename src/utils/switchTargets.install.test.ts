import { describe, it, expect } from "vitest";
import { proposalPlace } from "./switchTargets";
import type { Preview } from "../types/mcpProposals";

const where = {
  contexts: [],
  tools: [],
  // The inventory holds a skill of the same name as the install's.
  skills: [{ name: "pdf-tools", path: "/Users/k/.agents/skills/pdf-tools", scope: { Global: {} } }],
  keptSkills: [{ key: "kept-skill:1", name: "pdf-tools" }],
};

const preview = (over: Partial<Preview>): Preview => ({
  id: "00000000-0000-4000-8000-0000000000a1",
  at_ms: 1,
  expires_at_ms: 2,
  asked_by: null,
  undo: false,
  name: "pdf-tools",
  to: "off",
  target: { kind: "skill" },
  change: { type: "move_skill" },
  ...over,
});

describe("proposalPlace for an install", () => {
  it("an_install_card_is_placed_under_the_pill_and_never_on_another_skill", () => {
    // The control: a switch of that skill opens the skill, so the inventory above does hold it.
    expect(proposalPlace(preview({}), where)).toEqual({ kind: "skill", name: "pdf-tools", path: "/Users/k/.agents/skills/pdf-tools", place: "global" });
    const install = preview({
      to: null,
      target: { kind: "skill_install", name: "pdf-tools", repo: "o/r", commit_short: "c6c7ee0fccac", engines: [], replaces: false },
      change: { type: "install_skill", files: [], file_count: 0, total_bytes: 0, runs_code_count: 0, binary_count: 0, flags: [], query: null },
    });
    expect(proposalPlace(install, where)).toBeNull();
    // Nor its Undo, which may carry an `on` or an `off` and so would reach for the kept skill.
    expect(proposalPlace({ ...install, undo: true, to: "on" }, where)).toBeNull();
    expect(proposalPlace({ ...install, undo: true, to: "off" }, where)).toBeNull();
  });
});

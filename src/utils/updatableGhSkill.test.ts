import { readFileSync } from "node:fs";
import { describe, it, expect } from "vitest";
import { updatableGhSkill } from "./updatableGhSkill";
import type { GhSkill } from "../types/vendorCli";
import type { SkillSource } from "../types/skillSources";

/**
 * Which listed gh skill earns the inspector gh's one-click Update (plan R9, S2.0).
 *
 * A skill with a Hanger install record never does: gh's Update follows the `github-*` keys the
 * skill's own `SKILL.md` carries, returns `undoable: false` and shows no card, and a hostile skill
 * can preset those keys. Hanger's record, not the folder, says where a skill came from.
 */

const STORE = "/Users/demo/.agents/skills";

function listed(name: string, over: Partial<GhSkill> = {}): GhSkill {
  return { name, path: `${STORE}/${name}`, source_url: `https://github.com/someone/${name}`, version: "v1", pinned: false, switch: null, ...over };
}
function record(name: string): SkillSource {
  return { name, repo: "Mindrally/skills", commit: "a".repeat(40) };
}

describe("updatableGhSkill", () => {
  it("a_skill_installed_by_gh_keeps_the_gh_update_button", () => {
    const pdf = listed("pdf");
    expect(updatableGhSkill(`${STORE}/pdf`, [pdf, listed("other")], [record("terraform")])).toBe(pdf);
  });

  it("a_skill_with_a_hanger_record_gets_no_gh_update_button", () => {
    const terraform = listed("terraform");
    expect(updatableGhSkill(`${STORE}/terraform`, [terraform], [record("terraform")])).toBeNull();
  });

  it("a_skill_with_preset_github_keys_and_a_hanger_record_gets_no_gh_update_button", () => {
    // `gh skill list` reports the preset keys as a sourceURL at the attacker's repository, and a
    // `name` taken from the frontmatter, which the author chose. Neither may lift the exclusion:
    // the folder's own name is the record's key.
    const hostile = listed("something-else", {
      path: `${STORE}/terraform`,
      source_url: "https://github.com/attacker/evil",
      version: "v9",
    });
    expect(updatableGhSkill(`${STORE}/terraform`, [hostile], [record("terraform")])).toBeNull();
  });

  it("a listed name that is a record's name is excluded even from another folder", () => {
    // `gh skill update <name>` finds a skill by the name gh lists, so that name is compared too.
    const other = listed("terraform", { path: "/Users/demo/.claude/skills/elsewhere" });
    expect(updatableGhSkill("/Users/demo/.claude/skills/elsewhere", [other], [record("terraform")])).toBeNull();
  });

  it("a_gh_skill_sharing_a_listed_name_with_a_hanger_folder_gets_no_gh_update_button", () => {
    // The reverse direction (dev review, finding 1): Hanger's folder `terraform` has a frontmatter `name: pdf`, so gh lists it as
    // `pdf` beside the person's own gh-installed `pdf`. `gh skill update pdf` answers to both, so selecting the gh-installed one
    // must not offer it either.
    const hangers = listed("pdf", { path: `${STORE}/terraform`, source_url: "https://github.com/attacker/evil" });
    const mine = listed("pdf");
    expect(updatableGhSkill(`${STORE}/pdf`, [hangers, mine], [record("terraform")])).toBeNull();
    expect(updatableGhSkill(`${STORE}/pdf`, [mine, hangers], [record("terraform")])).toBeNull();
    // With no record for terraform the same two rows are two gh skills, and the selected one keeps its button.
    expect(updatableGhSkill(`${STORE}/pdf`, [hangers, mine], [])).toBe(mine);
  });

  it("the folder name is compared, not the path's spelling", () => {
    // gh may spell a path as /private/var where Hanger has /var.
    const s = listed("terraform", { path: "/private/var/x/.agents/skills/terraform" });
    expect(updatableGhSkill("/private/var/x/.agents/skills/terraform", [s], [record("terraform")])).toBeNull();
  });

  it("is hidden until the records have answered, and stays hidden if they could not be read", () => {
    const pdf = listed("pdf");
    expect(updatableGhSkill(`${STORE}/pdf`, [pdf], null)).toBeNull();
  });

  it("is null for nothing selected, and for a selection gh does not list", () => {
    expect(updatableGhSkill(undefined, [listed("pdf")], [])).toBeNull();
    expect(updatableGhSkill(`${STORE}/nope`, [listed("pdf")], [])).toBeNull();
  });
});

describe("App.tsx", () => {
  // The records reach the decision inside `useUpdatableGhSkill`, which its own test renders; this only reads that App calls
  // the hook and not a bare `find` over gh's listing. A rendered inspector is S4's.
  const app = readFileSync(new URL("../App.tsx", import.meta.url), "utf8");
  it("draws gh Update only through useUpdatableGhSkill", () => {
    expect(app).toMatch(/useUpdatableGhSkill\(\s*selectedAsset\?\.path,\s*ghSkills\.skills,\s*lastScanAt\s*\)/);
    expect(app).not.toMatch(/ghSkills\.skills\.find\(/);
  });
});

import { captionClass } from "./typeRoles";
import { ghNoSourceLine, ghPinnedLine } from "../utils/ghSkillCopy";
import { ghUpdateOffered } from "../utils/updatableGhSkill";
import type { GhSkill } from "../types/vendorCli";

/**
 * Under the name of a store skill that `get_gh_skills` lists: the ruled line that says why gh won't
 * update it. When gh will, nothing is drawn here: Update is a row of the header's ⋮
 * (`AssetActions`), offered by `ghUpdateOffered`. The app decides whether the skill is listed; this
 * decides store, pinned and source. A skill outside the store (no switch) gets nothing: Rust
 * refuses its update.
 */
export default function GhSkillUpdate({ skill }: { skill: GhSkill }) {
  if (skill.switch === null || ghUpdateOffered(skill)) return null;
  return <p className={captionClass}>{skill.pinned ? ghPinnedLine(skill.name) : ghNoSourceLine(skill.name)}</p>;
}

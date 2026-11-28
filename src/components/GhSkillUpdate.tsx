import { miniBtnClass } from "./miniButton";
import { captionClass } from "./typeRoles";
import { ghNoSourceLine, ghPinnedLine } from "../utils/ghSkillCopy";
import type { GhSkill } from "../types/vendorCli";

/**
 * Update, on the inspector of a store skill that `get_gh_skills` lists: the
 * button, or in its place the ruled line that says why gh won't. The app
 * decides whether the skill is listed; this decides store, pinned and source.
 * A skill outside the store (no switch) gets nothing: Rust refuses its update.
 */
export default function GhSkillUpdate({
  skill,
  onUpdate,
  pending,
}: {
  skill: GhSkill;
  onUpdate: () => void;
  /** An update, or another gh write, is running. */
  pending: boolean;
}) {
  if (skill.switch === null) return null;
  if (skill.pinned) return <p className={captionClass}>{ghPinnedLine(skill.name)}</p>;
  if (skill.source_url === null) return <p className={captionClass}>{ghNoSourceLine(skill.name)}</p>;
  return (
    <div>
      <button type="button" onClick={onUpdate} disabled={pending} className={`${miniBtnClass} disabled:opacity-50 disabled:cursor-default`}>
        Update
      </button>
    </div>
  );
}

import { miniBtnClass } from "./miniButton";
import { captionClass } from "./typeRoles";
import { updateProvenanceLine } from "../utils/updateCopy";
import type { SkillSourceRow } from "../types/skillSources";

/**
 * Update, on the inspector of a skill Hanger installed itself: where it came from (the install record's repository and commit,
 * third-party text drawn as a text node), whether the person has changed the folder since, the button, and what the last press
 * said. The button files a proposal the person then approves in the band; it never changes the store itself. The app decides
 * which skill this is for (`hangerSourceOf`); gh's own Update is never drawn for the same skill (`updatableGhSkill`).
 */
export default function HangerSkillUpdate({
  source,
  pending,
  line,
  onUpdate,
}: {
  source: SkillSourceRow;
  /** A check is running. */
  pending: boolean;
  /** What the last press said; `null` before one. */
  line: string | null;
  onUpdate: () => void;
}) {
  return (
    <div className="flex flex-col gap-1">
      <p className={captionClass}>{updateProvenanceLine(source)}</p>
      <div>
        <button type="button" onClick={onUpdate} disabled={pending} className={`${miniBtnClass} disabled:opacity-50 disabled:cursor-default`}>
          Update
        </button>
      </div>
      {line !== null && (
        <p role="status" className={captionClass}>
          {line}
        </p>
      )}
    </div>
  );
}

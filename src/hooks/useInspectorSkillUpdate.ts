import { useHangerSkillUpdate, type HangerSkillUpdateApi } from "./useHangerSkillUpdate";
import { useUpdatableGhSkill } from "./useUpdatableGhSkill";
import { ghUpdateOffered } from "../utils/updatableGhSkill";
import type { GhSkill } from "../types/vendorCli";

export interface InspectorSkillUpdate {
  /** Hanger's own Update for a skill it installed: `source` is `null` when it is not offered. */
  hanger: HangerSkillUpdateApi;
  /** The gh skill whose Update is a row of the header's ⋮, or `null`. Never a skill with a Hanger record. */
  ghMenu: GhSkill | null;
  /** The gh skill under whose name `GhSkillUpdate` may draw its ruled line (it draws nothing when the ⋮ has the Update), or `null`. */
  ghLine: GhSkill | null;
}

/**
 * Which Update the inspector draws for the selected asset. A skill with a Hanger install record gets Hanger's own control and none of
 * gh's, because gh's Update follows keys the skill's own files carry (`updatableGhSkill`, plan R2 and R9); a skill gh installed keeps gh's
 * Update in the ⋮; anything that is not a skill gets neither. Both read the install records (`get_skill_sources`) and are nothing until
 * they have answered.
 */
export function useInspectorSkillUpdate(
  asset: { category?: string; path?: string } | null | undefined,
  ghSkills: readonly GhSkill[],
  scannedAt: Date | number | null
): InspectorSkillUpdate {
  const isSkill = asset?.category === "Skills";
  const hanger = useHangerSkillUpdate(asset?.path, scannedAt);
  const gh = useUpdatableGhSkill(asset?.path, ghSkills, scannedAt);
  return {
    hanger: isSkill ? hanger : { ...hanger, source: null },
    ghMenu: isSkill && gh && ghUpdateOffered(gh) ? gh : null,
    ghLine: isSkill && !hanger.source ? gh : null,
  };
}

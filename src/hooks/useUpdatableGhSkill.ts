import { useSkillSources } from "./useSkillSources";
import { updatableGhSkill } from "../utils/updatableGhSkill";
import type { GhSkill } from "../types/vendorCli";

/**
 * The listed gh skill the inspector may offer `gh skill update` for, or `null`: the install records
 * (`get_skill_sources`) are read here, so a caller cannot hand the decision a list of its own.
 * See `updatableGhSkill` for the rule and why a skill Hanger installed never qualifies.
 */
export function useUpdatableGhSkill(
  path: string | undefined,
  skills: readonly GhSkill[],
  scannedAt: Date | number | null
): GhSkill | null {
  return updatableGhSkill(path, skills, useSkillSources(scannedAt));
}

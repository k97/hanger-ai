import type { KeptSkill } from "../types/skillSwitch";

/** The kept copy Hanger holds of a skill from GitHub, matched by name. */
export const keptSkillFor = (kept: readonly KeptSkill[] | undefined, name: string): KeptSkill | null =>
  kept?.find((k) => k.name === name) ?? null;

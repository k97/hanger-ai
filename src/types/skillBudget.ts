/** `get_skill_budgets` (docs/ipc.md entry 31): Claude Code's skill-listing
 *  budget. A null `estimated_tokens` always comes with `at_most` and
 *  `over_cap` false. */
export interface SkillBudget {
  engine_id: string;
  skills_counted: number;
  estimated_tokens: number | null;
  over_cap: boolean;
  at_most: boolean;
}

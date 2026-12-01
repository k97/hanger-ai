/**
 * `get_skill_sources` (docs/ipc.md entry 70): the skills Hanger installed itself, one row each,
 * from Hanger's own install records (src-tauri/src/skill_source/records.rs), by hand and kept equal
 * to `SkillSource` there. `name` is the store folder's name.
 */
export interface SkillSource {
  name: string;
  repo: string;
  /** The commit Hanger resolved and staged: 40 hex. */
  commit: string;
}

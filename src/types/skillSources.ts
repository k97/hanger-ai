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

/** `get_skill_sources` as it answers now (docs/ipc.md entry 70): a source and the standing of its folder in the store. */
export interface SkillSourceRow extends SkillSource {
  /** The store folder is no longer what the install wrote (a byte, a mode bit, a file added or removed). Read each time. */
  changed_locally: boolean;
  /** The store folder the row is read from; a selected skill is matched to its record by it. */
  path: string;
}

/** `propose_skill_update` (docs/ipc.md entry 73): nothing to update, or a proposal now waiting in the band. */
export type SkillUpdateOutcome = { state: "up_to_date" } | { state: "filed"; proposal_id: string };

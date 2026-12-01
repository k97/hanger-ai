import type { SkillSourceRow } from "../types/skillSources";

/**
 * The install record of the selected skill, when it is the global store folder Hanger installed, or `null`: the inspector offers
 * Hanger's own Update for it (`propose_skill_update`). Matched by the store folder's path, which the backend reads the record
 * from, so a project's or an engine's folder of the same name is never mistaken for it: an Update replaces the store's folder.
 * `sources` is `null` until the records have answered, and then nothing is offered.
 */
export function hangerSourceOf(path: string | undefined, sources: readonly SkillSourceRow[] | null): SkillSourceRow | null {
  if (!path || sources === null) return null;
  const folder = path.replace(/\/+$/, "");
  return sources.find((s) => s.path === folder) ?? null;
}

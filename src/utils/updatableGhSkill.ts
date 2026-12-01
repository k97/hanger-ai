import type { GhSkill } from "../types/vendorCli";
import type { SkillSource } from "../types/skillSources";

const folderName = (path: string) => path.split("/").filter(Boolean).pop() ?? "";

/**
 * The listed gh skill whose folder is `path`, when it may be updated through `gh skill update`;
 * otherwise `null`.
 *
 * Never for a skill Hanger installed itself. gh's Update follows the `github-*` keys the skill's own
 * `SKILL.md` carries, shows no card and cannot be undone, and a hostile skill can preset those keys
 * at its own repository (plan R2, R9). So a skill with a Hanger record is excluded by the store
 * folder's name, which is the record's key. The `name` gh prints comes from the frontmatter, which
 * the author chose, and the path may be spelled `/private/var` where Hanger has `/var`; neither can
 * lift the exclusion. `sources` is `null` until the records have answered and when they could not be
 * read, and then no skill is offered.
 */
export function updatableGhSkill(
  path: string | undefined,
  skills: readonly GhSkill[],
  sources: readonly SkillSource[] | null
): GhSkill | null {
  if (!path || sources === null) return null;
  const found = skills.find((s) => s.path === path);
  if (!found) return null;
  const hangers = new Set(sources.map((s) => s.name));
  const hangerOwned = (s: GhSkill) => hangers.has(folderName(s.path)) || hangers.has(s.name);
  // Also the other way round: `gh skill update <name>` answers to every skill listed under that name, so a gh skill that
  // shares its listed name with a Hanger folder is excluded too.
  const sharesName = skills.some((s) => s !== found && hangerOwned(s) && s.name === found.name);
  return hangerOwned(found) || sharesName ? null : found;
}

/**
 * Whether gh will offer an update for a listed skill: a folder in the store, not pinned, with a
 * source. The inspector's header ⋮ draws Update when this holds; `GhSkillUpdate` says why when it
 * does not.
 */
export const ghUpdateOffered = (skill: GhSkill): boolean =>
  skill.switch !== null && !skill.pinned && skill.source_url !== null;

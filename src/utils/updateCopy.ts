import { MAX_WAITING } from "../types/mcpProposals";
import type { SkillSourceRow, SkillUpdateOutcome } from "../types/skillSources";

/**
 * The lines of Hanger's own Update, in the inspector of a skill Hanger installed. Every line is literally true of the code:
 * `propose_skill_update` writes nothing to the store (the swap happens only when the person approves), so a failure says
 * "Nothing was changed" only where that holds, and a code nobody knows gets the line that quotes nothing.
 */

/** Where the skill came from: the record's repository and the first 12 characters of its commit. */
export function updateProvenanceLine(source: SkillSourceRow): string {
  const from = `Installed by Hanger from ${source.repo} at ${source.commit.slice(0, 12)}.`;
  return source.changed_locally ? `${from} You've changed it since.` : from;
}

/** What the button's answer says: nothing to update, or an update now waiting for approval. */
export function updateOutcomeLine(outcome: SkillUpdateOutcome, name: string): string {
  return outcome.state === "up_to_date" ? `${name} is up to date.` : `The update to ${name} is waiting for your approval.`;
}

const REFUSALS: Record<string, (name: string, repo: string) => string> = {
  no_record: (n) => `Hanger has no record of installing ${n}, so it can't update it.`,
  not_in_store: (n) => `${n} isn't in the global store. If you switched it off, switch it on and try again.`,
  queue_full: () => `${MAX_WAITING} changes are already waiting for you. Decide one, then try again.`,
  already_waiting: (n) => `An update to ${n} is already waiting for you.`,
  repo_moved: (n, repo) => `${repo} has moved or been replaced on GitHub, so Hanger didn't update ${n}.`,
  rate_limited: () => "GitHub has paused requests from this Mac for now. Try again later.",
  unreachable: () => "Hanger couldn't reach GitHub. Nothing was changed.",
  source_gone: (n, repo) => `Hanger couldn't find ${n} in ${repo} any more. Nothing was changed.`,
};

/** Why an Update was not prepared, by `propose_skill_update`'s code. */
export function updateRefusalLine(code: unknown, name: string, repo: string): string {
  if (typeof code === "string" && Object.prototype.hasOwnProperty.call(REFUSALS, code)) return REFUSALS[code](name, repo);
  return `Hanger couldn't prepare an update to ${name}. Nothing was changed.`;
}

import type { VendorFailureCode } from "../types/vendorCli";

/**
 * The words of the `gh skill` surface, as ruled (the naming gate of
 * docs/plans/2026-11-28-slice5-skills-plugins-plan.md, Task 6). Figures come
 * from the backend's replies; nothing here counts anything.
 */

// `not_recorded` and `backup_gone` are an install Undo's codes (`installUndoNotRecordedLine`, `installUndoBackupGoneLine`); gh never answers them.
const FAILURE_LINES: Record<Exclude<VendorFailureCode, "not_recorded" | "backup_gone">, (name: string) => string> = {
  not_installed: () => "Hanger couldn't find gh on this machine.",
  refused_value: () =>
    "Hanger won't pass that to gh. Use letters, numbers, dots, dashes and underscores, and don't start with a dash.",
  not_run: () => "gh didn't finish in time. Check the skill before you try again.",
  cli_refused: () => "gh didn't make the change.",
  unparseable: () => "Hanger couldn't read gh's answer.",
  already_there: (name) =>
    `A skill called ${name} is already in the global store, or Hanger is keeping one that's switched off.`,
  not_undoable: () => "This can't be undone now.",
  not_user_scope: () => "This plugin is set up for one project. Change it in Claude Code.",
  marketplace_in_use: () => "Plugins from this marketplace are still installed. Uninstall them first.",
  ambiguous_name: (name) =>
    `More than one skill in the global store goes by ${name}, so Hanger didn't update any of them. Give one of them another name and try again.`,
};

/** The line for a rejected command. Anything but a known code (a thrown
 *  Error carries paths and stderr) gets `cli_refused`'s line, never its text. */
export function ghFailureLine(code: unknown, name = ""): string {
  const known = typeof code === "string" && Object.prototype.hasOwnProperty.call(FAILURE_LINES, code);
  return FAILURE_LINES[known ? (code as keyof typeof FAILURE_LINES) : "cli_refused"](name);
}

export const ghUpToDateLine = (name: string) => `${name} is already up to date.`;
export const ghUpdatedNoUndoLine = (name: string) => `Updated ${name}. This update can't be undone.`;
export const ghPinnedLine = (name: string) => `${name} is pinned to one version, so gh won't update it.`;
export const ghNoSourceLine = (name: string) => `gh doesn't know where ${name} came from, so it can't update it.`;

/**
 * Every string the approval surface shows: the pill, the band, ⌘K's action
 * and the notice after a decision. The words are Gate N's ("N: The approval
 * surface", docs/plans/2026-11-28-mcp-phase2-plan.md), verbatim, plus Gate
 * G3's `not_saved` line. Names and engines come from the backend's preview;
 * no engine name is written here.
 *
 * The change lines are an exhaustive `Record` over `Change["type"]`, so a
 * kind added to `../types/mcpProposals` fails `tsc` until it has a line here.
 * A switch's own code reads as the switch's own line (`switchCopy`).
 */

import type { Change, InstallFlag, PendingProposals, Preview } from "../types/mcpProposals";
import type { InstallRedone, InstallUndoFound } from "../types/vendorCli";
import { ghFailureLine } from "./ghSkillCopy";
import { countNoun } from "./prose";
import { failureLine, skillFailureLine, skillSwitchedLine, switchedLine } from "./switchCopy";

export const REVIEW = "Review";
export const APPROVE = "Approve";
export const DECLINE = "Decline";
/** ⌘K's action, in the Switch group, while something waits. */
export const REVIEW_WAITING_ACTION = "Review waiting changes";

/** G3: the decision was made and Hanger couldn't record it. */
export const NOT_SAVED_LINE =
  "Hanger made the change but couldn't record it, so there's no Undo here. Switch it back from its own row.";

/** How Hanger's own agent is named. The backend sends it as a write's `asked_by`
 *  (`approve.rs` `AGENT_ASKER_NAME`); a read carries no client name to quote, so
 *  it is always this. */
const AGENT = "Hanger's Agent";

/** An Update the person asked for: its install card carries the update flag. It is theirs, so it has no asker's name to quote. */
function isUpdate(p: Preview): boolean {
  return p.target.kind === "skill_install" && p.change.type === "install_skill" && p.change.flags.some((f) => f.type === "update");
}

function asker(p: Preview): string {
  return p.asked_by ?? "An engine";
}

function engineOf(p: Preview): string {
  switch (p.target.kind) {
    case "server":
      return `for ${p.target.engine_name}`;
    // A skill switch, a preset and a read are not for one engine; an install is asked for in its own words (`askLine`).
    case "skill":
    case "profile":
    case "read":
    case "skill_install":
      return "for every engine";
  }
}

// A preset's failure never names an engine or a server: the proposal's status
// carries only a code (`stopped_at`), not the failing step's engine or name, so
// "Hanger stopped at {server} for {engine}" could not be literally true here.
// Only codes whose switch line quotes neither are used as they are; a code that
// would read "the  command" gets the line that quotes nothing.
const ENGINE_FREE_CODES = ["not_undoable", "write_failed", "read_only", "not_found"];

export function profileFailureLine(code: string): string {
  if (code === "changed_since_read") return failureLine(code, { engine: "", server: "", file: "A config file" });
  return ENGINE_FREE_CODES.includes(code)
    ? failureLine(code, { engine: "", server: "" })
    : failureLine("not_a_code", { engine: "", server: "" });
}

/** Codes that fail before any write, so an Undo that ends in one put nothing back. */
const NOTHING_LANDED = ["not_undoable", "not_found", "cli_not_found", "cli_failed", "wrong_engine"];

export const partialLoadLine = (name: string) =>
  `Loaded part of the ${name} preset. One switch failed, so Hanger stopped there.`;
export const partialUndoLine = (name: string) =>
  `Hanger put some of the ${name} preset's switches back, then stopped. Take back the rest from Recent changes.`;

/** A preview with no direction: `approve.rs` \`unknown()\`, for an Undo whose
 *  earlier proposal can't be loaded (swept after a day, missing, corrupt).
 *  Ruled in Task 6's fix round 1. */
export const UNKNOWN_CHANGE_LINE =
  "Hanger can't tell what this change was any more, so it can't make it. Decline it and ask the engine again.";

/** Where an add or remove lands, as a plain engine name. */
function engineName(p: Preview): string {
  return p.target.kind === "server" ? p.target.engine_name : "";
}

/** Whether the change puts the entry in the file. An Undo of a remove puts it
 *  back; an Undo of an add takes it out. */
function putsIn(p: Preview): boolean {
  return (p.entry === "add") !== p.undo;
}

/** What a read is for, in the agent's words: the tail of its ask and of its grant. */
function readWhat(p: Preview): string {
  return p.target.kind === "read" && p.target.tool === "reach"
    ? `which engines reach ${p.name}`
    : `${p.name}'s MCP servers`;
}

/** The pill's line for one waiting proposal, and the band's head. A read has
 *  no `clientInfo` to quote, so it is the agent's own (naming draft, Task 3). */
export function askLine(p: Preview): string {
  if (p.target.kind === "read") return `${AGENT} asks to read ${readWhat(p)}`;
  if (p.target.kind === "skill_install") {
    if (isUpdate(p) && !p.undo) return `Update ${p.name} from ${p.target.repo}`;
    return p.undo ? `${asker(p)} asks to take ${p.name} back out of the global store` : `${asker(p)} asks to install ${p.name} from ${p.target.repo}`;
  }
  if (p.target.kind === "profile") {
    return p.undo ? `${asker(p)} asks to take back the ${p.name} preset` : `${asker(p)} asks to load the ${p.name} preset`;
  }
  if (p.entry) {
    if (p.undo) {
      return putsIn(p)
        ? `${asker(p)} asks to put ${p.name} back in ${engineName(p)}`
        : `${asker(p)} asks to take ${p.name} back out of ${engineName(p)}`;
    }
    return p.entry === "add"
      ? `${asker(p)} asks to add ${p.name} to ${engineName(p)}`
      : `${asker(p)} asks to remove ${p.name} from ${engineName(p)}`;
  }
  if (p.to === null) return UNKNOWN_CHANGE_LINE;
  if (!p.undo) return `${asker(p)} asks to switch ${p.name} ${p.to} ${engineOf(p)}`;
  return p.to === "on"
    ? `${asker(p)} asks to switch ${p.name} back on ${engineOf(p)}`
    : `${asker(p)} asks to switch ${p.name} off ${engineOf(p)} again`;
}

/** More than one waiting: the backend's `count`. */
function countLine(count: number): string {
  return `${count} changes are waiting for you`;
}

/** The pill: the one proposal's line, or the backend's count when two or
 *  more wait. */
export function pillLine(pending: PendingProposals): string {
  const only = pending.count < 2 ? pending.proposals[0] : undefined;
  return only ? askLine(only) : countLine(pending.count);
}

/** The switch's own line for a code, for this preview's item. */
function switchLine(code: string, p: Preview): string {
  switch (p.target.kind) {
    case "profile":
      return profileFailureLine(code);
    case "server":
      return failureLine(code, { engine: p.target.engine_name, server: p.name, file: p.target.config_path });
    case "skill_install":
      return installFailureLine(code, p.name, p.undo, isUpdate(p));
    case "skill":
    case "read":
      return skillFailureLine(code, p.name);
  }
}

/** The decision's failures for an install, by `InstallError::code()` and the two the decision adds (`changed_since_read` from
 *  `shown_holds`, `not_undoable` for a proposal that is not a plain install). An Undo of an install is the skill switch's own move,
 *  so its codes keep the switch's lines. A code nobody knows gets the switch's line that quotes nothing. */
const INSTALL_FAILURE_LINES: Record<string, (name: string) => string> = {
  name_refused: (n) => `${n} can't be a folder name in the global store, so Hanger wrote nothing.`,
  already_there: (n) => ghFailureLine("already_there", n),
  staging_changed: (n) => `The files for ${n} changed on this Mac after Hanger fetched them, so it wrote nothing.`,
  cross_volume: (n) => `The global store is on another disk from Hanger's data folder, so Hanger can't move ${n} into it. Nothing was installed.`,
  write_failed: (n) => `Hanger couldn't write ${n} to the global store. Nothing was installed.`,
  changed_since_read: (n) => `The card for ${n} changed after you opened it, so Hanger installed nothing.`,
  not_undoable: (n) => `Hanger can't install ${n} from this change. Nothing was installed.`,
};

/** An install's Undo moved the folder and could not save the record of it, so it is not "nothing was changed". */
export const installUndoNotRecordedLine = (name: string) => `${name} is out of the global store, but Hanger couldn't save its record.`;

/** An Update's own words for the codes an install words as "nothing was installed", and the two only an Update answers
 *  (`not_in_store`; `not_recorded`, where the swap finished and its record did not, and the next start writes it). */
const UPDATE_FAILURE_LINES: Record<string, (name: string) => string> = {
  ...INSTALL_FAILURE_LINES,
  already_there: (n) => `Something else took the place of ${n} while Hanger was updating it. Hanger left that alone and kept the old folder.`,
  cross_volume: (n) => `The global store is on another disk from Hanger's data folder, so Hanger can't update ${n}. Nothing was changed.`,
  write_failed: (n) => `Hanger couldn't update ${n}. Its old folder is kept.`,
  changed_since_read: (n) => `The card for ${n} changed after you opened it, so Hanger changed nothing.`,
  not_undoable: (n) => `Hanger can't update ${n} from this change. Nothing was changed.`,
  not_in_store: (n) => `${n} isn't in the global store now, so Hanger didn't update it.`,
  not_recorded: (n) => `${n} was updated, but Hanger couldn't save its record. Hanger will finish that the next time it starts.`,
};

/** The band's Undo of an Update: its own words for the codes the approval words as "can't update", and the one only an Undo answers
 *  (`already_gone`: the store folder was removed by hand, the record is marked undone and nothing was taken back). */
function updateUndoFailureLine(code: string, p: Preview): string {
  switch (code) {
    case "already_gone":
      return `${p.name} was already gone, so there was nothing to take back.`;
    case "not_undoable":
      return `Hanger can't take the update to ${p.name} back now. Nothing was changed.`;
    case "backup_gone":
      return installUndoBackupGoneLine(p.name);
    default:
      return decideFailureLine(code, p);
  }
}

/** An Update's Undo found the folder it set aside gone: nothing moved, and the new files stay. */
export const installUndoBackupGoneLine = (name: string) => `Hanger can't find the folder it set aside, so it left ${name} as it is.`;

function installFailureLine(code: string, name: string, undo: boolean, update: boolean): string {
  if (undo && code === "not_recorded") return installUndoNotRecordedLine(name);
  if (undo && code === "backup_gone") return installUndoBackupGoneLine(name);
  const lines = update ? UPDATE_FAILURE_LINES : INSTALL_FAILURE_LINES;
  if (undo || !Object.prototype.hasOwnProperty.call(lines, code)) return skillFailureLine(code, name);
  return lines[code](name);
}

/** The file a server change lands in. A skill's change is never `lines` or
 *  `withheld`; its name stands in. */
function fileOf(p: Preview): string {
  switch (p.target.kind) {
    case "server":
      return p.target.config_path;
    case "skill":
    case "profile":
    case "read":
    case "skill_install":
      return p.name;
  }
}

/** What the band says the change is: a line, then any lines shown verbatim. */
export interface ChangeCopy {
  line: string;
  code: string[];
}

const CHANGE_LINES: { [K in Change["type"]]: (c: Extract<Change, { type: K }>, p: Preview) => ChangeCopy } = {
  lines: (c, p) => ({
    line:
      p.target.kind === "profile"
        ? p.undo
          ? `Hanger will take back ${countNoun(p.target.change_count, "change", "changes")} the ${p.name} preset made:`
          : `Hanger will switch ${countNoun(p.target.change_count, "server", "servers")} to match the ${p.name} preset:`
        : p.entry === "add" && !p.undo && p.target.kind === "server" && p.target.engine_id === "claude-code"
          ? `Hanger will run claude mcp add-json to add ${p.name} with this entry:`
          : `Hanger will change ${fileOf(p)}:`,
    code: c.lines,
  }),
  withheld: (_, p) => ({
    line: p.entry
      ? `Hanger will ${p.entry === "add" ? (p.undo ? `take ${p.name} out of` : `add ${p.name} to`) : p.undo ? `put ${p.name} back in` : `take ${p.name} out of`} ${fileOf(p)}. The lines can hold a secret, so they aren't shown.`
      : `Hanger will change ${fileOf(p)}. The lines hold more than the switch, so they aren't shown.`,
    code: [],
  }),
  command: (c) => ({ line: "Hanger will run:", code: [c.argv.join(" ")] }),
  move_skill: (_, p) => ({
    line:
      p.to === "on"
        ? `Hanger will put ${p.name} back in the global store.`
        : `Hanger will move ${p.name} out of the global store into its keep.`,
    code: [],
  }),
  nothing: (_, p) => ({
    line:
      p.target.kind === "read"
        ? "Hanger changes nothing. Approving lets the agent read this for the rest of this run."
        : "It's already that way. Approving changes nothing.",
    code: [],
  }),
  unavailable: (c, p) => ({ line: `Hanger can't make this change now. ${switchLine(c.code, p)}`, code: [] }),
  // The files and flags are drawn by the card (`SkillInstallCard`); this is the line above it.
  install_skill: (_, p) => ({
    line: isUpdate(p)
      ? `This replaces your copy of ${p.name}. Hanger keeps the old folder, so Undo can put it back.`
      : `Hanger will add ${p.name} from ${p.target.kind === "skill_install" ? p.target.repo : ""} to the global store. These are all of its files:`,
    code: [],
  }),
};

export function changeCopy(p: Preview): ChangeCopy {
  return (CHANGE_LINES[p.change.type] as (c: Change, p: Preview) => ChangeCopy)(p.change, p);
}

/** The decision's own refusals. Every other code is the switch's. */
const DECIDE_LINES: Record<"not_waiting" | "expired" | "not_found", string> = {
  not_waiting: "This change was already approved or declined.",
  expired: "This change expired. Ask the engine again.",
  not_found: "Hanger can't find that change any more.",
};

/** The line for a decision or its Undo that did not happen. A code nobody
 *  knows gets the switch's line that quotes nothing. */
export function decideFailureLine(code: string, p: Preview): string {
  if (p.target.kind === "profile" && p.undo) return undoFailureLine(code, p);
  return Object.prototype.hasOwnProperty.call(DECIDE_LINES, code)
    ? DECIDE_LINES[code as keyof typeof DECIDE_LINES]
    : switchLine(code, p);
}

/** The line for a refused Undo. A preset's Undo that stopped partway may
 *  have put some switches back, so its line says that, then the code's. */
export function undoFailureLine(code: string, p: Preview): string {
  if (isUpdate(p)) return updateUndoFailureLine(code, p);
  if (p.target.kind !== "profile") return decideFailureLine(code, p);
  if (Object.prototype.hasOwnProperty.call(DECIDE_LINES, code) || NOTHING_LANDED.includes(code)) {
    return Object.prototype.hasOwnProperty.call(DECIDE_LINES, code)
      ? DECIDE_LINES[code as keyof typeof DECIDE_LINES]
      : profileFailureLine(code);
  }
  return `${partialUndoLine(p.name)} ${profileFailureLine(code)}`;
}

const addedLine = (p: Preview) => `${p.name} is added to ${engineName(p)}.`;
const removedLine = (p: Preview) => `${p.name} is removed from ${engineName(p)}.`;
const backInLine = (p: Preview) => `${p.name} is back in ${engineName(p)}.`;

/** The notice after an approval: what a switch to `to` says. `stoppedAt` is a
 *  preset load's `stopped_at`. */
export function approvedLine(p: Preview, stoppedAt?: string): string {
  const on = p.to === "on";
  if (p.target.kind === "read") return `${AGENT} can read ${readWhat(p)} for the rest of this run.`;
  if (p.target.kind === "skill_install") return p.undo ? installUndoneLine(p.name) : isUpdate(p) ? `Updated ${p.name}.` : approvedInstallLine(p.name);
  if (p.entry) return putsIn(p) ? (p.undo ? backInLine(p) : addedLine(p)) : removedLine(p);
  if (p.target.kind === "profile") {
    if (stoppedAt) return partialLoadLine(p.name);
    return p.undo ? `Took back the ${p.name} preset.` : `Loaded the ${p.name} preset.`;
  }
  if (p.target.kind === "skill") return skillSwitchedLine(on ? "back_on" : "off", p.name, 0);
  const names = { engine: p.target.engine_name, server: p.name, file: p.target.config_path };
  return switchedLine(p.undo ? (on ? "undo_on" : "undo_off") : on ? "on" : "off", names);
}

/** The band's Undo of an install: Undo moves the folder into Hanger's backups and keeps it (plan R6). The band's reply does not carry
 *  where, so this line says only what is true of every install; Recent changes says where (`installUndoLine`). */
const installUndoneLine = (name: string) => `Took ${name} out of the global store.`;
/** The approved-install line: what the notice says once an install lands. */
const approvedInstallLine = (name: string) => `Installed ${name} in the global store.`;

/** The install card's one-line warning, under its facts. */
export const INSTALL_CARD_WARNING =
  "Skills from GitHub aren't checked by GitHub or by Hanger. Read it before you install it.";

/** The notice under a Recent changes row after an install's Undo. Undo never refuses, so a skill the person had replaced or edited
 *  is moved aside too: the line says so and says where it went. `null` when the reply says nothing about an install. */
export function installUndoLine(name: string, found: InstallUndoFound | undefined): string | null {
  if (!found) return null;
  // An Update's folder that was already gone: the record is marked undone and nothing was taken back, and the old version is still where
  // the swap left it.
  if (found.update && found.already_gone) {
    const gone = `${name} was already gone, so there was nothing to take back.`;
    return found.backup === null ? gone : `${gone} The old version is at ${found.backup}.`;
  }
  if (found.already_gone || found.backup === null) return `${name} was already gone.`;
  if (found.update) {
    return found.changed_since_install
      ? `You'd changed ${name}. Hanger put the old version back and kept your version at ${found.backup}.`
      : `Took the update to ${name} back. Hanger kept the new folder at ${found.backup}.`;
  }
  return found.changed_since_install
    ? `You'd changed ${name}. Hanger moved your version out of the global store, to ${found.backup}.`
    : `Took ${name} out of the global store. Hanger kept the folder at ${found.backup}.`;
}

/** The notice under a Recent changes row after Redo: the skill is back, and any link the switch could not put back is counted. */
export function installRedoneLine(name: string, redone: InstallRedone): string {
  const back = `${name} is back in the global store.`;
  return redone.links_not_restored > 0 ? `${back} Hanger couldn't put back ${countNoun(redone.links_not_restored, "link", "links")} to it.` : back;
}

/** Why a Redo did not end clean. `not_undoable` and `not_recorded` are Redo's own; the rest are the skill switch's. */
export function installRedoFailureLine(code: string, name: string): string {
  switch (code) {
    case "not_undoable":
      return `Hanger can't put ${name} back now. Nothing was changed.`;
    case "not_recorded":
      return `${name} is back in the global store, but Hanger couldn't save its record.`;
    case "changed_since_kept":
      return `${name} changed while Hanger kept it, so Hanger left it where it is.`;
    default:
      return skillFailureLine(code, name);
  }
}

/** The notice after the app's own Undo of an approval: the way back. */
export function proposalUndoneLine(p: Preview): string {
  if (p.target.kind === "skill_install") return isUpdate(p) ? `Took the update to ${p.name} back.` : installUndoneLine(p.name);
  if (p.entry) return p.entry === "add" ? removedLine(p) : backInLine(p);
  const backOn = p.to !== "on";
  if (p.target.kind === "profile") return `Took back the ${p.name} preset.`;
  if (p.target.kind === "skill") return skillSwitchedLine(backOn ? "back_on" : "off", p.name, 0);
  // A read is never undone (`approve.rs` NOT_UNDOABLE); its grant line is the only one it has.
  if (p.target.kind === "read") return approvedLine(p);
  const names = { engine: p.target.engine_name, server: p.name, file: p.target.config_path };
  return switchedLine(backOn ? "undo_on" : "undo_off", names);
}

// ---- an install's card -------------------------------------------------------------------------------------

/** A file's size as the card says it: bytes under a kilobyte, then one decimal. A display of the backend's figure. */
export function bytesLabel(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

export const installReadingLine = () => "Reading this file…";

/** Why `read_install_file` did not answer: its own codes, and one line for any other. */
export function installFileFailureLine(code: string): string {
  if (code === "staging_changed") return "This file changed on this Mac after Hanger fetched it, so Hanger won't show it.";
  if (code === "not_found" || code === "not_waiting") return "Hanger can't read this file any more.";
  return "Hanger couldn't read this file.";
}

/** One line under the install's facts: what its `SKILL.md` or its folder says that the person should know. */
export function installFlagLine(flag: InstallFlag, folderName: string): string | null {
  switch (flag.type) {
    case "preset_keys":
      return "A line match found github-* settings in this skill. Hanger ignores them.";
    case "name_differs":
      return `Its SKILL.md names it "${flag.name}", not "${folderName}".`;
    case "name_taken":
      return `"${flag.name}" is also the name of a skill you already have.`;
    case "nested_skills":
      return `This folder holds ${countNoun(flag.count, "other skill", "other skills")}.`;
    // The marks are drawn on the file rows; only a folder the person changed has a line.
    case "update":
      return flag.local_changes ? `You've changed ${folderName} since it was installed. This update replaces your changes, and Hanger keeps them in the old folder.` : null;
  }
}

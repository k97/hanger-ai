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

import type { Change, PendingProposals, Preview } from "../types/mcpProposals";
import { failureLine, skillFailureLine, skillSwitchedLine, switchedLine } from "./switchCopy";

export const REVIEW = "Review";
export const APPROVE = "Approve";
export const DECLINE = "Decline";
/** ⌘K's action, in the Switch group, while something waits. */
export const REVIEW_WAITING_ACTION = "Review waiting changes";

/** G3: the decision was made and Hanger couldn't record it. */
export const NOT_SAVED_LINE =
  "Hanger made the change but couldn't record it, so there's no Undo here. Switch it back from its own row.";

function asker(p: Preview): string {
  return p.asked_by ?? "An engine";
}

function engineOf(p: Preview): string {
  return p.target.kind === "server" ? `for ${p.target.engine_name}` : "for every engine";
}

/** "1 server" or "3 servers", of the backend's count. */
function serversOf(n: number): string {
  return n === 1 ? "1 server" : `${n} servers`;
}

/** A preview with no direction: `approve.rs` \`unknown()\`, for an Undo whose
 *  earlier proposal can't be loaded (swept after a day, missing, corrupt).
 *  Ruled in Task 6's fix round 1. */
export const UNKNOWN_CHANGE_LINE =
  "Hanger can't tell what this change was any more, so it can't make it. Decline it and ask the engine again.";

/** The pill's line for one waiting proposal, and the band's head. */
export function askLine(p: Preview): string {
  if (p.target.kind === "profile") {
    return p.undo ? `${asker(p)} asks to take back the ${p.name} preset` : `${asker(p)} asks to load the ${p.name} preset`;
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
  if (p.target.kind === "profile") return failureLine(code, { engine: "", server: p.name, file: "" });
  return p.target.kind === "server"
    ? failureLine(code, { engine: p.target.engine_name, server: p.name, file: p.target.config_path })
    : skillFailureLine(code, p.name);
}

/** The file a server change lands in. A skill's change is never `lines` or
 *  `withheld`; its name stands in. */
function fileOf(p: Preview): string {
  return p.target.kind === "server" ? p.target.config_path : p.name;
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
          ? `Hanger will put back ${serversOf(p.target.change_count)} the ${p.name} preset changed:`
          : `Hanger will switch ${serversOf(p.target.change_count)} to match the ${p.name} preset:`
        : `Hanger will change ${fileOf(p)}:`,
    code: c.lines,
  }),
  withheld: (_, p) => ({
    line: `Hanger will change ${fileOf(p)}. The lines hold more than the switch, so they aren't shown.`,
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
  nothing: () => ({ line: "It's already that way. Approving changes nothing.", code: [] }),
  unavailable: (c, p) => ({ line: `Hanger can't make this change now. ${switchLine(c.code, p)}`, code: [] }),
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
  return Object.prototype.hasOwnProperty.call(DECIDE_LINES, code)
    ? DECIDE_LINES[code as keyof typeof DECIDE_LINES]
    : switchLine(code, p);
}

/** The notice after an approval: what a switch to `to` says. */
export function approvedLine(p: Preview): string {
  const on = p.to === "on";
  if (p.target.kind === "profile") return p.undo ? `Took back the ${p.name} preset.` : `Loaded the ${p.name} preset.`;
  if (p.target.kind === "skill") return skillSwitchedLine(on ? "back_on" : "off", p.name, 0);
  const names = { engine: p.target.engine_name, server: p.name, file: p.target.config_path };
  return switchedLine(p.undo ? (on ? "undo_on" : "undo_off") : on ? "on" : "off", names);
}

/** The notice after the app's own Undo of an approval: the way back. */
export function proposalUndoneLine(p: Preview): string {
  const backOn = p.to !== "on";
  if (p.target.kind === "profile") return `Took back the ${p.name} preset.`;
  if (p.target.kind === "skill") return skillSwitchedLine(backOn ? "back_on" : "off", p.name, 0);
  const names = { engine: p.target.engine_name, server: p.name, file: p.target.config_path };
  return switchedLine(backOn ? "undo_on" : "undo_off", names);
}

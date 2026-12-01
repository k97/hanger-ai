import { useCallback, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import posthog, { isPostHogConfigured } from "../posthog";
import type { EngineContext, SwitchReply } from "../types/engineContext";
import type { SkillSwitchReply } from "../types/skillSwitch";
import type { PlannedSwitch, ProfileLoad } from "../types/profiles";
import type { Preview, Proposal } from "../types/mcpProposals";
import type { AddOutcome } from "../types/newServer";
import { captureAdded, type AddSource } from "../addTelemetry";
import { joinNames } from "../utils/prose";
import {
  addFailureLine,
  addRefusalLine,
  entryPartlyUndoneLine,
  codeOf,
  entryLine,
  failureLine,
  groupSwitchedLine,
  linksNotRestoredLine,
  loadUndoErrorLine,
  profileErrorLine,
  profileLoadNotice,
  skillFailureLine,
  skillSwitchedLine,
  projectSwitchedLine,
  stillOnLine,
  switchedLine,
} from "../utils/switchCopy";
import { approvedLine, decideFailureLine, NOT_SAVED_LINE, proposalUndoneLine, undoFailureLine } from "../utils/proposalCopy";

/**
 * The one place a server or a skill is switched off or on, and switched back.
 *
 * Every switch on screen calls this hook and nothing else calls
 * `set_mcp_server_enabled`, `remove_mcp_server`, `undo_mcp_switch`, `set_skill_enabled`,
 * `undo_skill_switch`, `load_profile`, `undo_profile_load`,
 * `decide_mcp_proposal` or `undo_mcp_proposal` (an engine's proposal, approved
 * in Hanger's window, is a switch too). Each instance has one notice, one
 * receipt to undo, and one place that asks for the rescan that keeps the
 * lists, their counts and ⌘K's search index true: a rescan rebuilds the index
 * from what it finds, so a skill switched off stops turning up in search
 * (docs/plans/2026-11-26-skill-switch.md, Task 7). The one exception is
 * Recent changes: `useRecentChanges` undoes a kept server or skill by its row's
 * receipt, with no notice, and calls the same `onChanged` App passes here.
 *
 * There are two instances. App holds one for every surface but the
 * repository view, which runs its own for "Turn off here" (Task 9 of
 * docs/plans/2026-11-28-slice2-per-project-plan.md). So two notices can be up
 * at once, at the same spot, the repository's over App's, and each Undo takes
 * back only its own instance's receipt. A known limit: one state needs App to
 * hand RepoPane its switch.
 */

/** What the notice under the main column says. */
export type SwitchNoticeState =
  | {
      kind: "done";
      line: string;
      /** The engine the receipt was made for; Undo is honoured only there. */
      receiptEngineId: string;
      receiptId: string | null;
      undoable: boolean;
      /** An Undo of this receipt is in flight. */
      pending: boolean;
      /** The Undo button's tooltip, where its words need saying (`gh skill`). */
      undoTip?: string;
    }
  | { kind: "failed"; line: string };

export interface SwitchRequest {
  engineId: string;
  engineName: string;
  /** A `ContextItem.key` from that engine's context. */
  key: string;
  serverName: string;
  /** The file it is declared in, for the lines that name one. */
  file?: string;
  enabled: boolean;
  /** A linked root, byte for byte: switches this one repository only. */
  project?: string;
}

/** Removing a server from one engine; `key` is a `ContextItem.key`. */
export interface RemoveRequest {
  engineId: string;
  engineName: string;
  key: string;
  serverName: string;
  /** A linked repository's path: the server is removed from that repository's own file. */
  project?: string;
}

/**
 * An add or a copy the screen already sent, to every engine it ticked: what each answered, in the order
 * they were written. The Add server form announces a group of one.
 */
export interface EntryGroup {
  kind: "added" | "copied";
  /** Where the server came from, for the `mcp_server_added` event. */
  source: AddSource;
  serverName: string;
  /** The repository the server went into, so each Undo asks the same one. */
  project?: string;
  outcomes: readonly AddOutcome[];
}

/** A skill switch: `skill:<name>` off, or `kept-skill:<uuid>` back on
 *  (docs/ipc.md entry 22). */
export interface SkillSwitchRequest {
  key: string;
  skillName: string;
  enabled: boolean;
}

/** Skills have no engine; their busy keys and receipts sit under this one. */
const SKILLS = "skills";
/** A decision's busy key, by proposal id. */
const PROPOSALS = "proposals";

/** The engine a proposal's receipt belongs to. */
function receiptEngineOf(p: Preview): string {
  switch (p.target.kind) {
    case "server":
      return p.target.engine_id;
    // An install's receipt, like a skill switch's, sits under the skills id.
    case "skill":
    case "skill_install":
    case "profile":
    case "read":
      return SKILLS;
  }
}

/** A preset's load has no one engine; its receipt sits under this one. */
const PROFILES = "profiles";

/** Loading a saved preset (docs/ipc.md entry 36). `changes` are the
 *  preview's planned switches: their busy keys are held while it runs. */
export interface ProfileLoadRequest {
  name: string;
  everythingElseOff: boolean;
  changes: readonly PlannedSwitch[];
}

/**
 * One click of the switch in a server's inspector header, which covers every
 * engine (docs/plans/2026-11-25-decisions-round-5.md): its requests, each
 * built by `switchRequestFor` and all in one direction, and the engines that
 * carry the server and that Hanger can't switch, named after an off.
 */
export interface GroupSwitchRequest {
  serverName: string;
  requests: readonly SwitchRequest[];
  stillOn: readonly string[];
}

export interface McpSwitch {
  notice: SwitchNoticeState | null;
  /** `${engineId}\u0000${key}` for every switch with a request in flight. */
  busyKeys: ReadonlySet<string>;
  switchServer(a: SwitchRequest): Promise<EngineContext | null>;
  /** Switches a skill off or a kept skill back on. Its busy key is
   *  `busyKeyOf("skills", key)`. */
  switchSkill(a: SkillSwitchRequest): Promise<SkillSwitchReply | null>;
  /** Removes a declared server from one engine (`remove_mcp_server`). Sets
   *  the notice; its Undo is `undo_mcp_switch` on the reply's receipt. */
  removeServer(a: RemoveRequest): Promise<EngineContext | null>;
  /** Says a server was added or copied to one or several engines: the screen made the calls, so this
   *  only sets one notice, one Undo for every engine written, and asks for one rescan. */
  announceEntries(g: EntryGroup): void;
  /** Sends a group's requests one at a time and sets one notice for them. */
  switchAll(a: GroupSwitchRequest): Promise<void>;
  /** Loads a preset and sets one notice whose receipt is the `load_id`.
   *  Resolves false, sending nothing, while a planned change's key is busy. */
  loadProfile(a: ProfileLoadRequest): Promise<boolean>;
  /** Approves or declines a waiting proposal (`decide_mcp_proposal`). An
   *  approval sets a switch's notice, whose Undo is `undo_mcp_proposal`. Its
   *  busy key is `busyKeyOf("proposals", id)`. */
  decideProposal(p: Preview, approve: boolean): Promise<void>;
  /** Undoes the last switch, or every receipt of the last group, last first.
   *  A group's replies go to `onContext`, so it returns null for one. */
  undo(): Promise<EngineContext | null>;
  dismiss(): void;
}

/** The last switch, so the Undo line and an Undo failure can name it, and
 *  Undo knows which command takes its receipt. */
type LastSwitch =
  | {
      kind: "mcp";
      engineName: string;
      serverName: string;
      file?: string;
      busyKey: string;
      /** The state the last change left the server in. */
      lastEnabled: boolean;
      /** Set for a per-project switch; its Undo sends it too. */
      project?: string;
    }
  | {
      /** An add, a copy or a remove: its Undo is the opposite. */
      kind: "entry";
      engineName: string;
      serverName: string;
      busyKey: string;
      removed: boolean;
      /** Set for an add or remove in a repository; its Undo sends it too. */
      project?: string;
    }
  | {
      /** An add or a copy that reached several engines: its Undo takes back each receipt, last made first. */
      kind: "entries";
      serverName: string;
      /** Set for an add in a repository; every Undo sends it too. */
      project?: string;
      engines: string[];
      receipts: GroupReceipt[];
    }
  | {
      kind: "skill";
      skillName: string;
      busyKey: string;
      /** The state the last change left the skill in. */
      lastEnabled: boolean;
    }
  | {
      kind: "profile";
      profileLabel: string;
      /** The planned changes' keys, held again by each Undo. */
      busyKeys: string[];
      /** The last reply was an Undo, so the next Undo loads again. */
      undone: boolean;
    }
  | {
      /** An approved proposal: its Undo is the proposal's own. */
      kind: "proposal";
      preview: Preview;
      busyKey: string;
    };

/** One receipt of a group, with what its Undo line and failure line name. */
interface GroupReceipt {
  engineId: string;
  engineName: string;
  file?: string;
  busyKey: string;
  receiptId: string;
}

/** The last group: its receipts in the order they were made, and the state
 *  they left the server in. */
interface LastGroup {
  serverName: string;
  /** The engines the group switched, in the order first switched: what its
   *  lines name, whichever way round an Undo runs. */
  engines: string[];
  receipts: GroupReceipt[];
  lastEnabled: boolean;
}

/**
 * One `.mcp.json` registration key can belong to two hosts, so the engine is
 * part of the key. Exported so a switch can ask `busyKeys` about itself.
 */
export function busyKeyOf(engineId: string, key: string): string {
  return `${engineId}\u0000${key}`;
}

/** The notice line after a skill switch or its Undo. */
function skillLine(enabled: boolean, skillName: string, reply: SkillSwitchReply): string {
  const parts = [skillSwitchedLine(enabled ? "back_on" : "off", skillName, reply.links_count)];
  if (reply.links_not_restored.length > 0) parts.push(linksNotRestoredLine(reply.links_not_restored));
  return parts.join(" ");
}

export function useMcpSwitch({
  onChanged,
  onContext,
}: {
  onChanged: () => void;
  /** Each reply's context in a group, as it lands, for App's one copy. A
   *  single switch returns its own instead. */
  onContext?: (ctx: EngineContext) => void;
}): McpSwitch {
  const [notice, setNotice] = useState<SwitchNoticeState | null>(null);
  const [busyKeys, setBusyKeys] = useState<ReadonlySet<string>>(() => new Set());
  // The ref is the guard: two clicks in one frame both run before React
  // re-renders, so state alone would let the second through.
  const busyRef = useRef<Set<string>>(new Set());
  const noticeRef = useRef<SwitchNoticeState | null>(null);
  const lastRef = useRef<LastSwitch | null>(null);
  // The last group, when the last thing switched was one; a single switch
  // clears it, and a group clears `lastRef`, so Undo takes back the last.
  const groupRef = useRef<LastGroup | null>(null);
  const onChangedRef = useRef(onChanged);
  onChangedRef.current = onChanged;
  const onContextRef = useRef(onContext);
  onContextRef.current = onContext;

  const show = useCallback((next: SwitchNoticeState | null) => {
    noticeRef.current = next;
    setNotice(next);
  }, []);

  const hold = useCallback((key: string): boolean => {
    if (busyRef.current.has(key)) return false;
    busyRef.current.add(key);
    setBusyKeys(new Set(busyRef.current));
    return true;
  }, []);

  const release = useCallback((key: string) => {
    busyRef.current.delete(key);
    setBusyKeys(new Set(busyRef.current));
  }, []);

  const switchServer = useCallback(
    async (a: SwitchRequest): Promise<EngineContext | null> => {
      const busyKey = busyKeyOf(a.engineId, a.key);
      if (!hold(busyKey)) return null;
      const names = { engine: a.engineName, server: a.serverName, file: a.file };
      try {
        const reply = await invoke<SwitchReply>("set_mcp_server_enabled", {
          engineId: a.engineId,
          key: a.key,
          enabled: a.enabled,
          ...(a.project !== undefined && { project: a.project }),
        });
        // Already as asked: nothing changed, so there is nothing to say,
        // undo or rescan.
        if (reply.receipt_id === null) return reply.context;
        groupRef.current = null;
        lastRef.current = {
          kind: "mcp",
          engineName: a.engineName,
          serverName: a.serverName,
          file: a.file,
          busyKey,
          lastEnabled: a.enabled,
          project: a.project,
        };
        show({
          kind: "done",
          line: (a.project !== undefined ? projectSwitchedLine : switchedLine)(a.enabled ? "on" : "off", names),
          receiptEngineId: a.engineId,
          receiptId: reply.receipt_id,
          undoable: reply.undoable,
          pending: false,
        });
        if (isPostHogConfigured) {
          posthog.capture("mcp_server_switch_changed", { enabled: a.enabled, scope: "single" });
        }
        onChangedRef.current();
        return reply.context;
      } catch (err) {
        show({ kind: "failed", line: failureLine(codeOf(err), names) });
        return null;
      } finally {
        release(busyKey);
      }
    },
    [hold, release, show]
  );

  const removeServer = useCallback(
    async (a: RemoveRequest): Promise<EngineContext | null> => {
      const busyKey = busyKeyOf(a.engineId, a.key);
      if (!hold(busyKey)) return null;
      const names = { engine: a.engineName, server: a.serverName };
      try {
        const reply = await invoke<SwitchReply>("remove_mcp_server", {
          engineId: a.engineId,
          key: a.key,
          ...(a.project !== undefined && { project: a.project }),
        });
        groupRef.current = null;
        lastRef.current = {
          kind: "entry",
          engineName: a.engineName,
          serverName: a.serverName,
          busyKey,
          removed: true,
          project: a.project,
        };
        show({
          kind: "done",
          line: entryLine("removed", names),
          receiptEngineId: a.engineId,
          receiptId: reply.receipt_id,
          undoable: reply.undoable,
          pending: false,
        });
        onChangedRef.current();
        return reply.context;
      } catch (err) {
        show({ kind: "failed", line: failureLine(codeOf(err), names) });
        return null;
      } finally {
        release(busyKey);
      }
    },
    [hold, release, show]
  );

  const announceEntries = useCallback(
    (g: EntryGroup) => {
      const added = g.outcomes.flatMap((o) => (o.status === "added" ? [o] : []));
      if (added.length === 0) return;
      const refused = g.outcomes.flatMap((o) => (o.status === "refused" ? [o] : []));
      captureAdded({
        engines_ticked: g.outcomes.length,
        engines_added: added.length,
        engines_refused: refused.length,
        scope: g.project === undefined ? "global" : "repository",
        source: g.source,
        first_refusal: refused[0]?.code,
      });
      const keyOf = (engineId: string) => busyKeyOf(engineId, g.serverName);
      const names = { engine: joinNames(added.map((o) => o.engineName)), server: g.serverName };
      groupRef.current = null;
      if (added.length === 1) {
        // One engine: the notice and Undo the Add server form has always had.
        const [a] = added;
        lastRef.current = {
          kind: "entry",
          engineName: a.engineName,
          serverName: g.serverName,
          busyKey: keyOf(a.engineId),
          removed: false,
          project: g.project,
        };
        show({
          kind: "done",
          line: entryLine(g.kind, names),
          receiptEngineId: a.engineId,
          receiptId: a.reply.receipt_id,
          undoable: a.reply.undoable,
          pending: false,
        });
      } else {
        const receipts = added.flatMap((o) =>
          o.reply.receipt_id === null
            ? []
            : [{ engineId: o.engineId, engineName: o.engineName, busyKey: keyOf(o.engineId), receiptId: o.reply.receipt_id }]
        );
        lastRef.current = {
          kind: "entries",
          serverName: g.serverName,
          project: g.project,
          engines: added.map((o) => o.engineName),
          receipts,
        };
        const lastReceipt = receipts[receipts.length - 1];
        show({
          kind: "done",
          line: entryLine(g.kind, names),
          // The receipt Undo starts with; it takes back every engine written.
          receiptEngineId: lastReceipt?.engineId ?? added[added.length - 1].engineId,
          receiptId: lastReceipt?.receiptId ?? null,
          undoable: receipts.length > 0 && added.every((o) => o.reply.undoable),
          pending: false,
        });
      }
      onChangedRef.current();
    },
    [show]
  );

  const switchSkill = useCallback(
    async (a: SkillSwitchRequest): Promise<SkillSwitchReply | null> => {
      const busyKey = busyKeyOf(SKILLS, a.key);
      if (!hold(busyKey)) return null;
      try {
        const reply = await invoke<SkillSwitchReply>("set_skill_enabled", { key: a.key, enabled: a.enabled });
        // Already as asked: nothing changed, so nothing to say, undo or rescan.
        if (reply.receipt_id === null) return reply;
        groupRef.current = null;
        lastRef.current = { kind: "skill", skillName: a.skillName, busyKey, lastEnabled: a.enabled };
        show({
          kind: "done",
          line: skillLine(a.enabled, a.skillName, reply),
          receiptEngineId: SKILLS,
          receiptId: reply.receipt_id,
          undoable: reply.undoable,
          pending: false,
        });
        if (isPostHogConfigured) {
          posthog.capture("skill_switch_changed", { enabled: a.enabled });
        }
        onChangedRef.current();
        return reply;
      } catch (err) {
        show({ kind: "failed", line: skillFailureLine(codeOf(err), a.skillName) });
        return null;
      } finally {
        release(busyKey);
      }
    },
    [hold, release, show]
  );

  /** Holds every key, or none when any is already held. */
  const holdAll = useCallback(
    (keys: readonly string[]): boolean => {
      if (keys.some((k) => busyRef.current.has(k))) return false;
      for (const k of keys) busyRef.current.add(k);
      setBusyKeys(new Set(busyRef.current));
      return true;
    },
    []
  );

  const releaseAll = useCallback((keys: readonly string[]) => {
    for (const k of keys) busyRef.current.delete(k);
    setBusyKeys(new Set(busyRef.current));
  }, []);

  const switchAll = useCallback(
    async ({ serverName, requests, stillOn }: GroupSwitchRequest): Promise<void> => {
      if (requests.length === 0) return;
      const keys = requests.map((r) => busyKeyOf(r.engineId, r.key));
      if (!holdAll(keys)) return;
      const enabled = requests[0].enabled;
      const receipts: GroupReceipt[] = [];
      const failed: string[] = [];
      let undoable = true;
      try {
        // One at a time: each engine's command writes that engine's file.
        for (const [i, r] of requests.entries()) {
          try {
            const reply = await invoke<SwitchReply>("set_mcp_server_enabled", {
              engineId: r.engineId,
              key: r.key,
              enabled: r.enabled,
            });
            onContextRef.current?.(reply.context);
            if (reply.receipt_id === null) continue;
            undoable = undoable && reply.undoable;
            receipts.push({
              engineId: r.engineId,
              engineName: r.engineName,
              file: r.file,
              busyKey: keys[i],
              receiptId: reply.receipt_id,
            });
          } catch (err) {
            failed.push(failureLine(codeOf(err), { engine: r.engineName, server: serverName, file: r.file }));
          }
        }
        if (receipts.length === 0) {
          // Nothing changed: every one failed, or all were already as asked.
          if (failed.length > 0) show({ kind: "failed", line: failed.join(" ") });
          return;
        }
        lastRef.current = null;
        const engines = [...new Set(receipts.map((x) => x.engineName))];
        groupRef.current = { serverName, engines, receipts, lastEnabled: enabled };
        const parts = [groupSwitchedLine(enabled ? "back_on" : "off", serverName, engines)];
        if (!enabled && stillOn.length > 0) parts.push(stillOnLine([...stillOn]));
        parts.push(...failed);
        const lastReceipt = receipts[receipts.length - 1];
        show({
          kind: "done",
          line: parts.join(" "),
          // The receipt Undo starts with; it takes back the whole group.
          receiptEngineId: lastReceipt.engineId,
          receiptId: lastReceipt.receiptId,
          undoable,
          pending: false,
        });
        if (isPostHogConfigured) {
          posthog.capture("mcp_server_switch_changed", {
            enabled,
            scope: "group",
          });
        }
        onChangedRef.current();
      } finally {
        releaseAll(keys);
      }
    },
    [holdAll, releaseAll, show]
  );

  /** The notice for a load or an Undo of one, from its reply alone. */
  const showProfile = useCallback(
    (label: string, reply: ProfileLoad, undone: boolean) => {
      const { failed, line } = profileLoadNotice(label, reply, undone);
      show(
        failed
          ? { kind: "failed", line }
          : {
              kind: "done",
              line,
              receiptEngineId: PROFILES,
              receiptId: reply.load_id,
              undoable: reply.load_id !== null,
              pending: false,
            }
      );
    },
    [show]
  );

  const loadProfile = useCallback(
    async (a: ProfileLoadRequest): Promise<boolean> => {
      const keys = a.changes.map((c) => busyKeyOf(c.engine_id, c.key));
      if (!holdAll(keys)) return false;
      try {
        const reply = await invoke<ProfileLoad>("load_profile", { name: a.name, everythingElseOff: a.everythingElseOff });
        for (const ctx of reply.contexts) onContextRef.current?.(ctx);
        groupRef.current = null;
        lastRef.current = { kind: "profile", profileLabel: a.name, busyKeys: keys, undone: false };
        showProfile(a.name, reply, false);
        if (reply.landed_count > 0) onChangedRef.current();
      } catch (err) {
        show({ kind: "failed", line: profileErrorLine(codeOf(err)) });
      } finally {
        releaseAll(keys);
      }
      return true;
    },
    [holdAll, releaseAll, show, showProfile]
  );

  const decideProposal = useCallback(
    async (p: Preview, approve: boolean): Promise<void> => {
      const busyKey = busyKeyOf(PROPOSALS, p.id);
      if (!hold(busyKey)) return;
      const done = (line: string, receiptId: string | null) => {
        groupRef.current = null;
        lastRef.current = { kind: "proposal", preview: p, busyKey };
        show({
          kind: "done",
          line,
          receiptEngineId: receiptEngineOf(p),
          receiptId,
          // An approved Undo is not itself undone from here (docs/ipc.md 27).
          undoable: receiptId !== null && !p.undo,
          pending: false,
        });
        onChangedRef.current();
      };
      try {
        const decided = await invoke<Proposal>("decide_mcp_proposal", { id: p.id, approve });
        if (!approve) return;
        const applied = decided.status.state === "applied" ? decided.status : null;
        done(approvedLine(p, applied?.stopped_at), applied ? applied.receipt_id : null);
      } catch (err) {
        const code = codeOf(err);
        // The switch ran and the proposal could not be told: done, no Undo.
        if (approve && code === "not_saved") done(NOT_SAVED_LINE, null);
        else show({ kind: "failed", line: decideFailureLine(code, p) });
      } finally {
        release(busyKey);
      }
    },
    [hold, release, show]
  );

  const undoGroup = useCallback(
    async (current: Extract<SwitchNoticeState, { kind: "done" }>, group: LastGroup): Promise<null> => {
      const keys = group.receipts.map((r) => r.busyKey);
      if (!holdAll(keys)) return null;
      show({ ...current, pending: true });
      // Last made, first undone. The Undo's own receipts, in the order it
      // made them, are what an Undo of this Undo takes back, last first.
      const next: GroupReceipt[] = [];
      let undoable = true;
      let changed = false;
      try {
        for (const r of [...group.receipts].reverse()) {
          try {
            const reply = await invoke<SwitchReply>("undo_mcp_switch", {
              engineId: r.engineId,
              receiptId: r.receiptId,
            });
            changed = true;
            onContextRef.current?.(reply.context);
            if (reply.receipt_id === null) continue;
            undoable = undoable && reply.undoable;
            next.push({ ...r, receiptId: reply.receipt_id });
          } catch (err) {
            groupRef.current = null;
            show({
              kind: "failed",
              line: failureLine(codeOf(err), { engine: r.engineName, server: group.serverName, file: r.file }),
            });
            return null;
          }
        }
        const nowEnabled = !group.lastEnabled;
        const line = groupSwitchedLine(nowEnabled ? "back_on" : "off_again", group.serverName, group.engines);
        if (next.length === 0) {
          groupRef.current = null;
          show({ kind: "done", line, receiptEngineId: current.receiptEngineId, receiptId: null, undoable: false, pending: false });
          return null;
        }
        groupRef.current = { ...group, receipts: next, lastEnabled: nowEnabled };
        const lastReceipt = next[next.length - 1];
        show({
          kind: "done",
          line,
          receiptEngineId: lastReceipt.engineId,
          receiptId: lastReceipt.receiptId,
          undoable,
          pending: false,
        });
        return null;
      } finally {
        if (changed) onChangedRef.current();
        releaseAll(keys);
      }
    },
    [holdAll, releaseAll, show]
  );

  /** Takes back every engine an add reached, last made first, and stops at the first that refuses. */
  const undoEntries = useCallback(
    async (current: Extract<SwitchNoticeState, { kind: "done" }>, last: Extract<LastSwitch, { kind: "entries" }>): Promise<null> => {
      const keys = last.receipts.map((r) => r.busyKey);
      if (!holdAll(keys)) return null;
      show({ ...current, pending: true });
      let changed = false;
      const removedFrom: string[] = [];
      try {
        for (const r of [...last.receipts].reverse()) {
          try {
            const reply = await invoke<SwitchReply>("undo_mcp_switch", {
              engineId: r.engineId,
              receiptId: r.receiptId,
              ...(last.project !== undefined && { project: last.project }),
            });
            changed = true;
            removedFrom.push(r.engineName);
            // A repository's context must not replace the machine's in App's list; the rescan rereads it.
            if (last.project === undefined) onContextRef.current?.(reply.context);
          } catch (err) {
            const refusal = addRefusalLine(codeOf(err), { engine: r.engineName, server: last.serverName, inRepository: last.project !== undefined });
            show({
              kind: "failed",
              line: removedFrom.length === 0 ? refusal : `${refusal} ${entryPartlyUndoneLine(last.serverName, removedFrom)}`,
            });
            return null;
          }
        }
        // Each Undo made a receipt of its own; none is offered, so nothing puts the server back from here.
        show({
          kind: "done",
          line: entryLine("undo_added", { engine: joinNames(last.engines), server: last.serverName }),
          receiptEngineId: current.receiptEngineId,
          receiptId: null,
          undoable: false,
          pending: false,
        });
        return null;
      } finally {
        if (changed) onChangedRef.current();
        releaseAll(keys);
      }
    },
    [holdAll, releaseAll, show]
  );

  const undo = useCallback(async (): Promise<EngineContext | null> => {
    const current = noticeRef.current;
    const group = groupRef.current;
    if (group && current && current.kind === "done" && current.undoable && !current.pending) {
      return undoGroup(current, group);
    }
    const last = lastRef.current;
    if (!current || current.kind !== "done" || !current.undoable || current.pending) return null;
    if (current.receiptId === null || !last) return null;
    if (last.kind === "profile") {
      if (!holdAll(last.busyKeys)) return null;
      show({ ...current, pending: true });
      let changed = false;
      try {
        const reply = await invoke<ProfileLoad>("undo_profile_load", { loadId: current.receiptId });
        for (const ctx of reply.contexts) onContextRef.current?.(ctx);
        changed = reply.landed_count > 0;
        // The reply's own load_id takes back this Undo, which loads again.
        lastRef.current = { ...last, undone: !last.undone };
        showProfile(last.profileLabel, reply, !last.undone);
      } catch (err) {
        show({ kind: "failed", line: loadUndoErrorLine(codeOf(err)) });
      } finally {
        if (changed) onChangedRef.current();
        releaseAll(last.busyKeys);
      }
      return null;
    }
    if (last.kind === "entries") return undoEntries(current, last);
    if (!hold(last.busyKey)) return null;
    show({ ...current, pending: true });
    if (last.kind === "proposal") {
      const p = last.preview;
      const back = (line: string) => {
        show({ kind: "done", line, receiptEngineId: current.receiptEngineId, receiptId: null, undoable: false, pending: false });
        onChangedRef.current();
      };
      try {
        await invoke<Proposal>("undo_mcp_proposal", { id: p.id });
        back(proposalUndoneLine(p));
      } catch (err) {
        const code = codeOf(err);
        if (code === "not_saved") back(NOT_SAVED_LINE);
        else show({ kind: "failed", line: undoFailureLine(code, p) });
      } finally {
        release(last.busyKey);
      }
      return null;
    }
    if (last.kind === "skill") {
      try {
        const reply = await invoke<SkillSwitchReply>("undo_skill_switch", { receiptId: current.receiptId });
        const nowEnabled = !last.lastEnabled;
        lastRef.current = { ...last, lastEnabled: nowEnabled };
        show({
          kind: "done",
          line: skillLine(nowEnabled, last.skillName, reply),
          receiptEngineId: SKILLS,
          receiptId: reply.receipt_id,
          undoable: reply.undoable,
          pending: false,
        });
        onChangedRef.current();
      } catch (err) {
        show({ kind: "failed", line: skillFailureLine(codeOf(err), last.skillName) });
      } finally {
        release(last.busyKey);
      }
      return null;
    }
    if (last.kind === "entry") {
      const names = { engine: last.engineName, server: last.serverName };
      try {
        const reply = await invoke<SwitchReply>("undo_mcp_switch", {
          engineId: current.receiptEngineId,
          receiptId: current.receiptId,
          ...(last.project !== undefined && { project: last.project }),
        });
        // The Undo of an add or a copy removes the server; of a remove, puts it back. Nothing undoes the Undo.
        show({
          kind: "done",
          line: entryLine(last.removed ? "undo_removed" : "undo_added", names),
          receiptEngineId: current.receiptEngineId,
          receiptId: null,
          undoable: false,
          pending: false,
        });
        onChangedRef.current();
        // A repository's context must not replace the machine's in App's list; the rescan rereads it.
        return last.project === undefined ? reply.context : null;
      } catch (err) {
        show({ kind: "failed", line: addFailureLine(codeOf(err), names) });
        return null;
      } finally {
        release(last.busyKey);
      }
    }
    const names = { engine: last.engineName, server: last.serverName, file: last.file };
    try {
      const reply = await invoke<SwitchReply>("undo_mcp_switch", {
        engineId: current.receiptEngineId,
        receiptId: current.receiptId,
        ...(last.project !== undefined && { project: last.project }),
      });
      const nowEnabled = !last.lastEnabled;
      lastRef.current = { ...last, lastEnabled: nowEnabled };
      show({
        kind: "done",
        line: (last.project !== undefined ? projectSwitchedLine : switchedLine)(nowEnabled ? "undo_on" : "undo_off", names),
        receiptEngineId: current.receiptEngineId,
        receiptId: reply.receipt_id,
        undoable: reply.undoable,
        pending: false,
      });
      onChangedRef.current();
      return reply.context;
    } catch (err) {
      show({ kind: "failed", line: failureLine(codeOf(err), names) });
      return null;
    } finally {
      release(last.busyKey);
    }
  }, [hold, holdAll, release, releaseAll, show, showProfile, undoEntries, undoGroup]);

  const dismiss = useCallback(() => show(null), [show]);

  return { notice, busyKeys, switchServer, removeServer, announceEntries, switchSkill, switchAll, loadProfile, decideProposal, undo, dismiss };
}

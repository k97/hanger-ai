import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { SwitchNoticeState } from "./useMcpSwitch";
import type {
  GhInstalled,
  GhSearch,
  GhSkill,
  GhSkills,
  GhStatus,
  GhUpdated,
  UndoReply,
} from "../types/vendorCli";
import {
  ghFailureLine,
  ghInstalledLine,
  ghInstalledReadOnlyLine,
  ghNoSourceLine,
  ghPinnedLine,
  ghUndoTip,
  ghUpToDateLine,
  ghUpdateUndoneLine,
  ghUpdatedLine,
  ghUpdatedNoUndoLine,
} from "../utils/ghSkillCopy";
import { skillSwitchedLine } from "../utils/switchCopy";

/**
 * The one place a `gh skill` command is called from the webview: the store's
 * gh-installed skills, search and preview (reads), and install, update and
 * Undo (writes). Each write that changes something asks the app for one
 * rescan through `onChanged`, which invokes `start_scan`, so the lists, their
 * counts and the search index follow. The notice is `useMcpSwitch`'s own
 * shape, so App draws it with the same pill and Undo.
 */

/** Every notice here carries this receipt owner; Undo is honoured only here. */
const GH = "gh";

/** What the last write was, so its Undo can say what it took back. */
type Last = { kind: "install" | "update"; name: string };

export interface GhSkillsApi {
  /** `null` until `get_gh_skills` answers, and when it errs. */
  status: GhStatus | null;
  skills: GhSkill[];
  /** The backend's `count`, never the length of `skills`. */
  count: number;
  /** The ruled line for a `get_gh_skills` that errs; `null` otherwise. */
  failure: string | null;
  notice: SwitchNoticeState | null;
  /** A write is running. */
  busy: boolean;
  search(query: string): Promise<GhSearch>;
  preview(repo: string, skill: string): Promise<string>;
  install(repo: string, skill: string): Promise<void>;
  update(name: string): Promise<void>;
  undo(receiptId: string): Promise<void>;
  dismiss(): void;
}

export function useGhSkills({
  onChanged,
  scannedAt,
}: {
  onChanged: () => void;
  /** Re-read the listing whenever a scan lands: a write's rescan ends here. */
  scannedAt: Date | number | null;
}): GhSkillsApi {
  const [listing, setListing] = useState<GhSkills | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [notice, setNotice] = useState<SwitchNoticeState | null>(null);
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  const lastRef = useRef<Last | null>(null);
  const skillsRef = useRef<GhSkill[]>([]);
  const onChangedRef = useRef(onChanged);
  onChangedRef.current = onChanged;
  skillsRef.current = listing?.skills ?? [];

  useEffect(() => {
    let cancelled = false;
    invoke<GhSkills>("get_gh_skills")
      .then((reply) => {
        if (cancelled) return;
        setListing(reply);
        setFailure(null);
      })
      .catch((err) => {
        if (cancelled) return;
        setListing(null);
        setFailure(ghFailureLine(err));
      });
    return () => {
      cancelled = true;
    };
  }, [scannedAt]);

  /** Runs one write: one at a time, its failure a ruled line. */
  const write = useCallback(async (run: () => Promise<void>, failed: (code: unknown) => string) => {
    if (busyRef.current) return;
    busyRef.current = true;
    setBusy(true);
    try {
      await run();
    } catch (err) {
      setNotice({ kind: "failed", line: failed(err) });
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  }, []);

  const install = useCallback(
    (repo: string, skill: string) =>
      write(
        async () => {
          const reply = await invoke<GhInstalled>("install_gh_skill", { repo, skill });
          lastRef.current = { kind: "install", name: reply.name };
          const undoable = reply.read_only === null && reply.receipt_id !== null;
          setNotice({
            kind: "done",
            line: reply.read_only === null ? ghInstalledLine(reply.name) : ghInstalledReadOnlyLine(reply.name),
            receiptEngineId: GH,
            receiptId: undoable ? reply.receipt_id : null,
            undoable,
            pending: false,
            undoTip: ghUndoTip(reply.name),
          });
          onChangedRef.current();
        },
        (err) => ghFailureLine(err, skill)
      ),
    [write]
  );

  const update = useCallback(
    (name: string) =>
      write(
        async () => {
          const reply = await invoke<GhUpdated>("update_gh_skill", { name });
          lastRef.current = { kind: "update", name: reply.name };
          // Nothing changed: nothing to say beyond that, undo or rescan.
          if (!reply.changed) {
            setNotice({
              kind: "done",
              line: ghUpToDateLine(reply.name),
              receiptEngineId: GH,
              receiptId: null,
              undoable: false,
              pending: false,
            });
            return;
          }
          // No earlier version means the receipt holds no way back.
          const undoable = reply.receipt_id !== null && reply.previous_version !== null;
          setNotice({
            kind: "done",
            line: undoable ? ghUpdatedLine(reply.name) : ghUpdatedNoUndoLine(reply.name),
            receiptEngineId: GH,
            receiptId: undoable ? reply.receipt_id : null,
            undoable,
            pending: false,
          });
          onChangedRef.current();
        },
        (err) => {
          // Update refuses a pinned or sourceless skill as `not_undoable`;
          // say which, from the listing the person was looking at.
          const row = skillsRef.current.find((s) => s.name === name);
          if (err === "not_undoable" && row?.pinned) return ghPinnedLine(name);
          if (err === "not_undoable" && row && row.source_url === null) return ghNoSourceLine(name);
          return ghFailureLine(err, name);
        }
      ),
    [write]
  );

  const undo = useCallback(
    (receiptId: string) => {
      const last = lastRef.current;
      const name = last?.name ?? "";
      return write(
        async () => {
          setNotice((n) => (n && n.kind === "done" ? { ...n, pending: true } : n));
          await invoke<UndoReply>("undo_vendor_change", { receiptId });
          setNotice({
            kind: "done",
            line:
              last?.kind === "update"
                ? ghUpdateUndoneLine(name)
                : `${skillSwitchedLine("off", name, 0)} Hanger keeps the skill.`,
            receiptEngineId: GH,
            receiptId: null,
            undoable: false,
            pending: false,
          });
          onChangedRef.current();
        },
        (err) => ghFailureLine(err, name)
      );
    },
    [write]
  );

  return {
    status: listing?.status ?? null,
    skills: listing?.skills ?? [],
    count: listing?.count ?? 0,
    failure,
    notice,
    busy,
    search: useCallback((query: string) => invoke<GhSearch>("search_gh_skills", { query }), []),
    preview: useCallback((repo: string, skill: string) => invoke<string>("preview_gh_skill", { repo, skill }), []),
    install,
    update,
    undo,
    dismiss: useCallback(() => setNotice(null), []),
  };
}

import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { SwitchNoticeState } from "./useMcpSwitch";
import type { GhSkill, GhSkills, GhStatus, GhUpdated } from "../types/vendorCli";
import {
  ghFailureLine,
  ghNoSourceLine,
  ghPinnedLine,
  ghUpToDateLine,
  ghUpdatedNoUndoLine,
} from "../utils/ghSkillCopy";

/**
 * The one place a `gh skill` command is called from the webview: the store's
 * gh-installed skills (a read) and their update (a write). An update that
 * changes something asks the app for one rescan through `onChanged`, which
 * invokes `start_scan`, so the lists, their counts and the search index
 * follow. The notice is `useMcpSwitch`'s own shape, so App draws it with the
 * same pill. Finding and installing a skill is the Agent's, through the
 * approval band.
 */

/** Every notice here carries this receipt owner. */
const GH = "gh";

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
  update(name: string): Promise<void>;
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

  const update = useCallback(
    (name: string) =>
      write(
        async () => {
          const reply = await invoke<GhUpdated>("update_gh_skill", { name });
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
          // An update's receipt has no reverse: it is listed in Recent changes, never undone.
          setNotice({
            kind: "done",
            line: ghUpdatedNoUndoLine(reply.name),
            receiptEngineId: GH,
            receiptId: null,
            undoable: false,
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

  return {
    status: listing?.status ?? null,
    skills: listing?.skills ?? [],
    count: listing?.count ?? 0,
    failure,
    notice,
    busy,
    update,
    dismiss: useCallback(() => setNotice(null), []),
  };
}

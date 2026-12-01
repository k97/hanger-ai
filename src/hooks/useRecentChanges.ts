import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { RecentChange, RecentChanges, RecentReply } from "../types/recentChanges";
import type { InstallRedone, UndoReply } from "../types/vendorCli";
import { installRedoneLine, installUndoLine } from "../utils/proposalCopy";

/**
 * The Recent changes list and its two writes (docs/ipc.md entries 29 to 31).
 *
 * Undo goes to whichever command holds the row's receipt: a file or key
 * write's `file:` id to `undo_recent_change`, a kept server's to
 * `undo_mcp_switch`, a kept skill's to `undo_skill_switch`, a vendor CLI write's `cmd:` id to
 * `undo_vendor_change`. An install's Undo can be taken back by `redo_vendor_change`. Restore is
 * `restore_backup`, for a file write only. A write rejects with the
 * backend's failure code, after the list is read again; a write that lands
 * calls `onChanged`, the callback `useMcpSwitch` takes, so the contexts and
 * the scan follow.
 */
export function useRecentChanges({
  onChanged,
  refreshKey,
}: {
  onChanged?: () => void;
  /** The host's changed tick: the list is read again whenever it moves, so a
   *  switch made elsewhere while the list is open shows up. */
  refreshKey?: number;
} = {}) {
  /** null until the first read lands. */
  const [changes, setChanges] = useState<RecentChanges | null>(null);

  const refresh = useCallback(async () => {
    setChanges(await invoke<RecentChanges>("get_recent_changes"));
  }, []);

  useEffect(() => {
    // The command does not fail; if the call itself does, nothing is drawn.
    refresh().catch(() => {});
  }, [refresh, refreshKey]);

  const write = async (run: () => Promise<void>) => {
    try {
      await run();
    } catch (err) {
      refresh().catch(() => {});
      throw err;
    }
    onChanged?.();
  };

  /** Resolves to a notice for the row when the Undo has something to say beyond the list changing (an install's Undo). */
  const undo = async (c: RecentChange): Promise<string | undefined> => {
    let notice: string | undefined;
    await write(async () => {
      if (c.source === "kept_server") {
        await invoke("undo_mcp_switch", { engineId: c.engine_id, receiptId: c.id });
        await refresh();
      } else if (c.source === "vendor_cli") {
        const reply = await invoke<UndoReply>("undo_vendor_change", { receiptId: c.id });
        notice = installUndoLine(c.name ?? "", reply?.install) ?? undefined;
        await refresh();
      } else if (c.source === "kept_skill") {
        await invoke("undo_skill_switch", { receiptId: c.id });
        await refresh();
      } else {
        setChanges((await invoke<RecentReply>("undo_recent_change", { receiptId: c.id })).changes);
      }
    });
    return notice;
  };

  /** An install whose Undo set its folder aside, put back by the row's own receipt id. Resolves to the row's notice. */
  const redo = async (c: RecentChange): Promise<string | undefined> => {
    let notice: string | undefined;
    await write(async () => {
      notice = installRedoneLine(c.name ?? "", await invoke<InstallRedone>("redo_vendor_change", { receiptId: c.id }));
      await refresh();
    });
    return notice;
  };

  const restore = (c: RecentChange) =>
    write(async () => {
      setChanges((await invoke<RecentReply>("restore_backup", { receiptId: c.id })).changes);
    });

  return { changes, undo, redo, restore, refresh };
}

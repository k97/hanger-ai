import { useId, useState } from "react";
import { ExclamationTriangleIcon } from "./icons";
import Tooltip from "./Tooltip";
import { captionClass, rowValueClass, sectionHeadClass } from "./typeRoles";
import { miniBtnClass, miniBtnFillClass, miniSetClass } from "./miniButton";
import { cn } from "../lib/utils";
import { useRecentChanges } from "../hooks/useRecentChanges";
import type { RecentChange, RecentChanges as RecentChangesList } from "../types/recentChanges";
import { timeAgo } from "../utils/timeAgo";
import {
  CANNOT_UNDO_NOW,
  NO_COPY_TO_RESTORE,
  NO_RECENT_CHANGES,
  RECENT_CHANGES_HEADING,
  RECENT_COVERAGE_LINE,
  codeOf,
  failureLine,
  keyRestoreLine,
  recentChangeLine,
  restoreFailureLine,
  restoreWarningLine,
  skillFailureLine,
  vendorFailureLine,
} from "../utils/switchCopy";
import { ASK_CLEARANCE_CLASS } from "../utils/askClearance";
import { installRedoFailureLine, installUndoNotRecordedLine, installUndoBackupGoneLine } from "../utils/proposalCopy";

/**
 * A mini button that may be unavailable. Unavailable is `aria-disabled`, not
 * `disabled`, so the pointer and the keyboard still reach it and its tooltip
 * can say why; the reason is also its description.
 */
function RowButton({
  label,
  reason,
  busy,
  onClick,
}: {
  label: string;
  reason: string | null;
  busy: boolean;
  onClick: () => void;
}) {
  const id = useId();
  const button = (
    <button
      type="button"
      disabled={busy}
      aria-disabled={reason !== null ? "true" : undefined}
      aria-describedby={reason !== null ? id : undefined}
      onClick={reason !== null ? undefined : onClick}
      className={`${miniBtnClass} disabled:opacity-50 aria-disabled:opacity-50 aria-disabled:cursor-default aria-disabled:hover:bg-page`}
    >
      {label}
    </button>
  );
  if (reason === null) return button;
  // The description sits beside the button, not in it, so the button's name
  // stays its label. The tip anchors on the first child.
  return (
    <Tooltip label={reason} placement="bottom">
      {button}
      <span id={id} className="sr-only">
        {reason}
      </span>
    </Tooltip>
  );
}

function Row({
  change,
  onUndo,
  onRedo,
  onRestore,
}: {
  change: RecentChange;
  /** Resolves to a notice for the row, when the Undo has one (an install's: where its folder went). */
  onUndo: (c: RecentChange) => Promise<string | void>;
  /** Resolves to the row's notice (an install put back). Without it no row offers Redo. */
  onRedo?: (c: RecentChange) => Promise<string | void>;
  onRestore: (c: RecentChange) => Promise<void>;
}) {
  const [warning, setWarning] = useState(false);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  // Kept entries and vendor writes keep no copy to restore.
  const offersNoRestore = change.source !== "file" && change.source !== "key";
  const names = { engine: change.engine_name ?? "", server: change.name ?? "", file: change.path || undefined };
  const line = recentChangeLine(change);
  // The path goes in the caption unless the line already names it.
  const showPath = change.path !== "" && !line.endsWith(change.path);

  const run = async (write: () => Promise<void>, lineFor: (code: string) => string) => {
    setBusy(true);
    setFailure(null);
    setNotice(null);
    try {
      await write();
    } catch (err) {
      setFailure(lineFor(codeOf(err)));
    } finally {
      setBusy(false);
    }
  };
  const undoFailureLine = (code: string): string => {
    if (change.source === "kept_skill") return skillFailureLine(code, names.server);
    if (change.source !== "vendor_cli") return failureLine(code, names);
    if (code === "not_recorded") return installUndoNotRecordedLine(names.server);
    if (code === "backup_gone") return installUndoBackupGoneLine(names.server);
    return vendorFailureLine(code, change.engine_id === "claude-code");
  };
  const undo = () =>
    run(
      async () => {
        setNotice((await onUndo(change)) ?? null);
      },
      undoFailureLine
    );
  const redo = () =>
    run(
      async () => {
        setNotice((await onRedo?.(change)) ?? null);
      },
      (code) => installRedoFailureLine(code, names.server)
    );
  const restore = () => {
    setWarning(false);
    void run(() => onRestore(change), (code) => restoreFailureLine(code, names));
  };

  const undoReason = !change.undoable ? CANNOT_UNDO_NOW : null;
  const restoreReason = change.restorable
    ? null
    : change.source === "key" && change.engine_name
      ? keyRestoreLine(change.engine_name)
      : NO_COPY_TO_RESTORE;

  return (
    <li
      aria-busy={busy || undefined}
      className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-4 items-start px-2.5 py-2 border-t border-line first:border-t-0"
    >
      <div className="flex flex-col min-w-0">
        <span className={rowValueClass}>
          {line}
          {change.project && <span className="text-ink-2"> in {change.project}</span>}
        </span>
        <span className={captionClass}>
          {timeAgo(new Date(change.at_ms), new Date())}
          {showPath && (
            <>
              {" · "}
              <span className="font-mono">{change.path}</span>
            </>
          )}
        </span>
      </div>
      <div className={miniSetClass}>
        <RowButton label="Undo" reason={undoReason} busy={busy} onClick={() => void undo()} />
        {change.redoable && onRedo && <RowButton label="Redo" reason={null} busy={busy} onClick={() => void redo()} />}
        {!offersNoRestore && (
          <RowButton
            label="Restore"
            reason={restoreReason}
            busy={busy}
            onClick={() => {
              setFailure(null);
              setWarning(true);
            }}
          />
        )}
      </div>
      {warning && (
        <div className="col-span-2 mt-2 flex gap-2 px-3 py-2.5 bg-plane rounded-soft">
          <ExclamationTriangleIcon size={14} className="shrink-0 mt-px text-state-warning" aria-hidden="true" />
          <div className="flex flex-col gap-2 min-w-0">
            <p className={cn(captionClass, "text-ink-2")}>{restoreWarningLine(change.path)}</p>
            <div className={miniSetClass}>
              <button type="button" onClick={restore} className={miniBtnFillClass}>
                Restore this copy
              </button>
              <button type="button" onClick={() => setWarning(false)} className={miniBtnClass}>
                Cancel
              </button>
            </div>
          </div>
        </div>
      )}
      {notice && <p role="status" className={cn(captionClass, "col-span-2 mt-1 text-ink-2")}>{notice}</p>}
      {failure && (
        <p role="alert" className={cn(captionClass, "col-span-2 mt-1 text-state-danger")}>
          {failure}
        </p>
      )}
    </li>
  );
}

export interface RecentChangesProps {
  /** null until the list arrives: then nothing is said about it. */
  changes: RecentChangesList | null;
  /** Resolves to a notice for the row, when the Undo has one (an install's: where its folder went). */
  onUndo: (c: RecentChange) => Promise<string | void>;
  /** An install's Redo; left out, no row offers it. */
  onRedo?: (c: RecentChange) => Promise<string | void>;
  onRestore: (c: RecentChange) => Promise<void>;
}

/**
 * Every write Hanger made to an engine's configuration, newest first, with
 * the servers and skills it keeps off (Gate L1, Option C, of
 * docs/plans/2026-11-28-slice4-recent-profiles-plan.md). Host-agnostic: it
 * takes the list and the two writes, so it can move into a popover later.
 * The figure is the backend's `count`; Restore writes only from its inline
 * warning's own button.
 */
export function RecentChanges({ changes, onUndo, onRedo, onRestore }: RecentChangesProps) {
  return (
    <div className="px-12 pt-5 pb-4 max-w-[872px] flex flex-col">
      <h3 className={`${sectionHeadClass} flex items-center gap-2 min-h-7 px-2.5 pb-1.5`}>
        {RECENT_CHANGES_HEADING}
        {changes && <span className="font-normal text-ink-3 tabular">{changes.count}</span>}
      </h3>
      {changes &&
        (changes.count === 0 ? (
          <p className={`${rowValueClass} px-2.5 py-2`}>{NO_RECENT_CHANGES}</p>
        ) : (
          <ol>
            {changes.changes.map((c) => (
              <Row key={c.id} change={c} onUndo={onUndo} onRedo={onRedo} onRestore={onRestore} />
            ))}
          </ol>
        ))}
      {changes && <p className={`${captionClass} px-2.5 pt-2.5 pb-3 border-t border-line`}>{RECENT_COVERAGE_LINE}</p>}
    </div>
  );
}

/** The sheet: the list read and written through `useRecentChanges`, and read
 *  again whenever `refreshKey` moves. */
export default function RecentChangesSheet({ onChanged, refreshKey }: { onChanged?: () => void; refreshKey?: number }) {
  const { changes, undo, redo, restore } = useRecentChanges({ onChanged, refreshKey });
  return (
    <div className={`flex-1 min-h-0 overflow-y-auto ${ASK_CLEARANCE_CLASS}`}>
      <RecentChanges changes={changes} onUndo={undo} onRedo={redo} onRestore={restore} />
    </div>
  );
}

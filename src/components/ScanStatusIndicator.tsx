import React from "react";
import { useScanStatus, ScanStatus } from "../hooks/useScanStatus";
import ScanStamp from "./ScanStamp";
import { useUsageProgress } from "../hooks/useUsage";
import type { UsageProgress } from "../types/usage";
import { usageReadingLine } from "../utils/usageCopy";

export interface ScanStatusIndicatorProps {
  status?: ScanStatus;
  /** How old the figure above the foot line is. Omitted, the slot is empty
   *  while nothing is running — the shape `NeedsReviewPane` keeps. Given —
   *  a Date, or `null` for a store nothing has scanned yet — the slot falls
   *  back to that age, so one place answers both questions in turn: which
   *  root a running scan is on, and how old the count is when none is. */
  scannedAt?: Date | null;
  /** Given in place of the hook's, as `status` is. */
  progress?: UsageProgress | null;
}

/** The foot line's status slot. It belongs there, next to the figure it is
 *  in the middle of changing — in the title bar it was a ticker with nothing
 *  around it to give it meaning. Live progress takes the slot while a scan
 *  runs, then while a long read of the session files does; the age of the
 *  last scan holds it the rest of the time, which is where that stamp moved
 *  from the hero banner on 2026-08-29. Not a live region. */
export const ScanStatusIndicator: React.FC<ScanStatusIndicatorProps> = ({
  status: statusProp,
  scannedAt,
  progress: progressProp,
}) => {
  const hookStatus = useScanStatus();
  const status = statusProp ?? hookStatus;
  const hookProgress = useUsageProgress();
  const progress = progressProp === undefined ? hookProgress : progressProp;
  // A number, 0 included, only while a read has run long enough to show.
  const reading =
    typeof progress?.percent === "number" ? usageReadingLine(progress.percent, progress.first_read_done) : null;

  // `undefined` is "this caller keeps no stamp", distinct from `null`,
  // "nothing has been scanned yet" — which has its own wording to print.
  if (status.phase === "idle" && reading === null) {
    return scannedAt === undefined ? null : (
      <ScanStamp scannedAt={scannedAt} className="text-micro text-ink-3 select-none font-flex" />
    );
  }

  // A scan takes the slot over a read.
  let label = reading ?? "";
  if (status.phase === "scanning") {
    label = `Scanning ${status.activeRootLabel ?? ""}`.trim();
    if (status.queued > 0) {
      label += ` · ${status.queued} queued`;
    }
  } else if (status.phase === "resolving") {
    label = "Resolving links";
  }

  return (
    <div
      data-testid="scan-status-indicator"
      className="flex items-center gap-2 text-micro text-ink-3 select-none font-flex"
    >
      <span className="w-1.5 h-1.5 rounded-pill bg-ink-2 motion-safe:animate-pulse" />
      <span>{label}</span>
    </div>
  );
};

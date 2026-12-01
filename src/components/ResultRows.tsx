import { useEffect, useId, useRef } from "react";
import EngineLabel from "./EngineLabel";
import { LaunchText } from "./ReadBackCard";
import { miniBtnClass, miniBtnFillClass } from "./miniButton";
import { captionClass, rowLabelClass, sectionHeadClass } from "./typeRoles";
import { ADDED, ADDING, NOT_ADDED, NOT_CONFIRMED, REMOVED, RESULT_LABEL, addedNote, resultLine, wroteNothing } from "../utils/addScreenCopy";
import { addRefusalLine } from "../utils/switchCopy";
import type { AddEngine, AddOutcome, NewServer } from "../types/newServer";

/**
 * What each engine answered (docs/plans/2026-12-01-add-server-redesign.md, 7.3 states 7 and 8), one row for each
 * engine that was ticked. A row says "Added" only for a write that has a receipt back, and "Not added" with the add
 * table's line for the code, the same line the row before Add showed. Undo is the receipt's, one engine at a time;
 * after it the row reads "Removed" and offers nothing more. A refused Undo says why only because it was pressed.
 */

export interface ResultRowsProps {
  server: NewServer;
  /** The engines that were ticked, in the order they were written. */
  engines: AddEngine[];
  outcomes: AddOutcome[];
  /** A write or a retry is in flight: nothing can be pressed until it lands. */
  adding: boolean;
  removed: ReadonlySet<string>;
  undoing: ReadonlySet<string>;
  undoRefused: Record<string, string>;
  inRepository: boolean;
  onUndo: (engineId: string) => void;
  onRetry: (engineId: string) => void;
  onDone: () => void;
}

export default function ResultRows({ server, engines, outcomes, adding, removed, undoing, undoRefused, inRepository, onUndo, onRetry, onDone }: ResultRowsProps) {
  const labelId = useId();
  const region = useRef<HTMLElement>(null);
  // The rows replace the form the person was in, so focus goes to them and the caption is read out.
  useEffect(() => region.current?.focus(), []);

  const answered = outcomes.filter((o) => !removed.has(o.engineId));
  const added = answered.flatMap((o) => (o.status === "added" ? [o.engineName] : []));
  // Only an engine known to have written nothing is named as unchanged; an unconfirmed one says so on its own row.
  const untouched = answered.flatMap((o) => (o.status === "refused" && wroteNothing(o.code) ? [o.engineName] : []));
  const caption = adding ? null : resultLine(added, untouched);

  return (
    <section ref={region} tabIndex={-1} aria-labelledby={labelId} className="flex flex-col gap-3 outline-none">
      <div className="flex flex-col gap-1">
        <p className={sectionHeadClass}>{server.name}</p>
        <code className="font-mono text-small leading-code text-ink-2 break-all">
          <LaunchText launch={server.launch} />
        </code>
      </div>
      <h3 id={labelId} className={rowLabelClass}>
        {RESULT_LABEL}
      </h3>
      <div className="flex flex-col divide-y divide-line">
        {engines.map((e) => {
          const o = outcomes.find((x) => x.engineId === e.id);
          const gone = removed.has(e.id);
          const names = { engine: e.name, server: server.name, inRepository };
          const note = o?.status === "added" && !gone ? addedNote(e.id, e.name, inRepository) : null;
          return (
            <div key={e.id} data-row className="flex flex-col gap-1 py-2 first:pt-0">
              <div className="flex items-center gap-2 min-w-0">
                <EngineLabel engineKey={e.engineKey} engineName={e.name} className="flex-1">
                  <span className="text-base-app text-ink-1">{e.name}</span>
                </EngineLabel>
                <span className={`text-small leading-caption shrink-0 ${o?.status === "refused" ? "text-state-danger" : gone || !o ? "text-ink-3" : "text-state-success"}`}>
                  {gone ? REMOVED : !o ? ADDING : o.status === "added" ? ADDED : o.code === "not_verified" ? NOT_CONFIRMED : NOT_ADDED}
                </span>
                {o?.status === "added" && !gone && o.reply.receipt_id !== null && o.reply.undoable && (
                  <button type="button" className={miniBtnClass} disabled={adding || undoing.has(e.id)} onClick={() => onUndo(e.id)}>
                    Undo
                  </button>
                )}
                {o?.status === "refused" && (
                  <button type="button" className={miniBtnClass} disabled={adding} onClick={() => onRetry(e.id)}>
                    Try again
                  </button>
                )}
              </div>
              {o?.status === "refused" && <p className={captionClass}>{addRefusalLine(o.code, names)}</p>}
              {note !== null && <p className={captionClass}>{note}</p>}
              {o?.status === "added" && !gone && undoRefused[e.id] !== undefined && (
                <p className={captionClass}>{addRefusalLine(undoRefused[e.id], names)}</p>
              )}
            </div>
          );
        })}
      </div>
      <p aria-live="polite" className={captionClass}>
        {caption}
      </p>
      <div>
        <button type="button" className={miniBtnFillClass} disabled={adding} onClick={onDone}>
          Done
        </button>
      </div>
    </section>
  );
}

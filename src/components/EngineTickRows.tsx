import { useId } from "react";
import EngineLabel from "./EngineLabel";
import { captionClass, rowLabelClass } from "./typeRoles";
import { NOTE_LINES, addRefusalLine } from "../utils/switchCopy";
import { addedNote } from "../utils/addScreenCopy";
import type { AddEngine, NewServerCheck } from "../types/newServer";

/**
 * "Save in" and "Add to" (docs/plans/2026-12-01-add-server-redesign.md, 7.2 and 7.3). Ticks are checkboxes, not
 * switches: they are a choice submitted with a button, and nothing happens when one is clicked. A row says why an
 * engine can't take the server before Add, in the add table's line for the verdict's own code, which is the line a
 * result row shows for the same code.
 */

/**
 * The engines ticked: those the verdict says can take the server, less any the person cleared. A tick the person
 * set stays as they set it across later verdicts; one that has become limited is cleared whatever they chose.
 */
export function tickedIds(engines: AddEngine[], check: NewServerCheck | null, touched: Record<string, boolean>): Set<string> {
  const ok = new Set(check?.engines.flatMap((v) => (v.take.kind === "ok" ? [v.engine_id] : [])) ?? []);
  return new Set(engines.filter((e) => ok.has(e.id) && (touched[e.id] ?? true)).map((e) => e.id));
}

export interface EngineTickRowsProps {
  engines: AddEngine[];
  check: NewServerCheck | null;
  ticked: ReadonlySet<string>;
  serverName: string;
  /** The add is to a repository's own file: a line that differs by scope takes the repository form. */
  inRepository: boolean;
  onToggle: (engineId: string, on: boolean) => void;
  /** The add targets could not be read: an empty list is then Hanger's failure, not a finding. */
  unreadable?: boolean;
  /**
   * The id of the line that says why none of these can be ticked, when the judge refused the entry itself: every
   * engine then answers with that one refusal, which is about a field and already has its line there. No row
   * repeats it; each disabled tick is described by this line instead.
   */
  blockedBy?: string;
}

export default function EngineTickRows({ engines, check, ticked, serverName, inRepository, onToggle, unreadable = false, blockedBy }: EngineTickRowsProps) {
  const id = useId();
  return (
    <fieldset className="flex flex-col gap-1.5 min-w-0">
      <legend className={`${rowLabelClass} mb-1.5`}>Add to</legend>
      {unreadable && engines.length === 0 && <p className={captionClass}>Hanger couldn't read the engines.</p>}
      {engines.map((e) => {
        const verdict = check?.engines.find((v) => v.engine_id === e.id);
        const take = verdict?.take;
        // Notes ride on a row the engine can take, and are not shown when the entry itself was refused. They are
        // lines, never a refusal: the tick stays on and Add stays on.
        const notes =
          take?.kind === "ok" && !blockedBy
            ? [addedNote(e.id, e.name, inRepository), verdict?.note ? NOTE_LINES[verdict.note]({ engine: e.name, server: serverName, inRepository }) : null].filter((n) => n !== null)
            : [];
        const limit = take?.kind === "limit" && !blockedBy ? addRefusalLine(take.code, { engine: e.name, server: serverName, inRepository }) : null;
        const whyId = `${id}-${e.id}-why`;
        return (
          <div key={e.id} className="flex flex-col gap-0.5">
            <label className={`flex items-center gap-2 ${take?.kind === "ok" ? "text-ink-1 cursor-pointer" : "text-ink-3 cursor-not-allowed"}`}>
              <input
                type="checkbox"
                // The native box is drawn the same disabled or not in both themes; opacity is what says it is off.
                className="disabled:opacity-40 disabled:cursor-not-allowed"
                checked={ticked.has(e.id)}
                disabled={take?.kind !== "ok"}
                aria-describedby={limit || notes.length > 0 ? whyId : take?.kind === "limit" ? blockedBy : undefined}
                onChange={(ev) => onToggle(e.id, ev.target.checked)}
              />
              <EngineLabel engineKey={e.engineKey} engineName={e.name}>
                <span className="text-base-app">{e.name}</span>
              </EngineLabel>
            </label>
            {(limit || notes.length > 0) && (
              <span id={whyId} className={`${captionClass} pl-6`}>
                {limit ?? notes.map((n) => <span key={n} className="block">{n}</span>)}
              </span>
            )}
          </div>
        );
      })}
    </fieldset>
  );
}

/** Where the server is saved: Global, or the repository the add started from. */
export function SaveIn({ value, onChange }: { value: "global" | "repository"; onChange: (v: "global" | "repository") => void }) {
  return (
    <fieldset className="flex flex-col gap-1.5 min-w-0">
      <legend className={`${rowLabelClass} mb-1.5`}>Save in</legend>
      {(
        [
          ["global", "Global"],
          ["repository", "This repository"],
        ] as const
      ).map(([v, label]) => (
        <label key={v} className="flex items-center gap-2 text-ink-1 cursor-pointer">
          <input type="radio" name="save-in" checked={value === v} onChange={() => onChange(v)} />
          <span className="text-base-app">{label}</span>
        </label>
      ))}
    </fieldset>
  );
}

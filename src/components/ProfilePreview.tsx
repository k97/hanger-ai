import { useEffect, useId, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { captionClass, groupLabelClass, rowValueClass, sectionHeadClass } from "./typeRoles";
import { miniBtnClass, miniBtnFillClass, miniSetClass } from "./miniButton";
import { cn } from "../lib/utils";
import { Switch } from "./ui/switch";
import type { PlannedSwitch, ProfilePlan } from "../types/profiles";
import {
  codeOf,
  EVERYTHING_ELSE_OFF,
  EVERYTHING_ELSE_OFF_HINT,
  LOAD_BUTTON,
  NOTHING_TO_CHANGE,
  plannedLine,
  presetAlreadyHead,
  presetChangesHead,
  presetPreviewHead,
  presetSkippedHead,
  profileErrorLine,
  skippedLine,
} from "../utils/switchCopy";

/** One group's head and its lines; the list is named by its head. */
function Group({ head, lines }: { head: string; lines?: string[] }) {
  const id = useId();
  return (
    <div className="flex flex-col gap-0.5">
      <span id={id} className={cn(groupLabelClass, "tabular")}>
        {head}
      </span>
      {lines && (
        <ul aria-labelledby={id}>
          {lines.map((line, i) => (
            <li key={i} className={rowValueClass}>
              {line}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

export interface ProfilePreviewProps {
  name: string;
  /** null until the plan arrives: then nothing is drawn. */
  plan: ProfilePlan | null;
  /** A refused preview's line, drawn in place of the plan. */
  error?: string | null;
  everythingElseOff: boolean;
  onToggleEverythingElseOff: (next: boolean) => void;
  /** The plan shown was asked with the other checkbox state, and the new one
   *  is on its way: Load waits for it. */
  stale?: boolean;
  onLoad: () => void;
  onCancel: () => void;
}

/**
 * What loading a preset would change, as `preview_profile` worked it out
 * (docs/ipc.md entry 35): the backend's three figures, a line per change and
 * per skip, the "Turn everything else off" checkbox, and Load and Cancel.
 * Presentational and host-agnostic; the Presets sheet draws it under the
 * preset's row. A group with no entries is not drawn.
 */
export function ProfilePreview({
  name,
  plan,
  error = null,
  everythingElseOff,
  onToggleEverythingElseOff,
  stale = false,
  onLoad,
  onCancel,
}: ProfilePreviewProps) {
  const headId = useId();
  const hintId = useId();
  const switchId = useId();
  if (!plan && !error) return null;
  const nothing = plan !== null && plan.change_count === 0;
  return (
    <section aria-labelledby={headId} className="flex flex-col gap-3 px-3 py-2.5 bg-plane rounded-soft">
      <h4 id={headId} className={sectionHeadClass}>
        {presetPreviewHead(name)}
      </h4>
      {error && (
        <p role="alert" className={cn(captionClass, "text-state-danger")}>
          {error}
        </p>
      )}
      {plan && (
        <>
          {nothing ? (
            <p className={rowValueClass}>{NOTHING_TO_CHANGE}</p>
          ) : (
            <Group
              head={presetChangesHead(plan.change_count)}
              lines={plan.changes.map((c) => plannedLine(c.name, c.engine_name, c.enabled))}
            />
          )}
          {plan.already_count > 0 && <Group head={presetAlreadyHead(plan.already_count)} />}
          {plan.skipped_count > 0 && (
            <Group head={presetSkippedHead(plan.skipped_count)} lines={plan.skipped.map(skippedLine)} />
          )}
          <div className="flex flex-col">
            <div className="flex items-center gap-2">
              <Switch
                id={switchId}
                checked={everythingElseOff}
                onCheckedChange={(on) => onToggleEverythingElseOff(on)}
                aria-describedby={hintId}
              />
              <label htmlFor={switchId} className={`${rowValueClass} cursor-pointer select-none`}>
                {EVERYTHING_ELSE_OFF}
              </label>
            </div>
            <span id={hintId} className={cn(captionClass, "pl-11")}>
              {EVERYTHING_ELSE_OFF_HINT}
            </span>
          </div>
        </>
      )}
      <div className={miniSetClass}>
        {plan && (
          <button
            type="button"
            onClick={onLoad}
            disabled={nothing || stale}
            className={`${miniBtnFillClass} disabled:opacity-50 disabled:cursor-default`}
          >
            {LOAD_BUTTON}
          </button>
        )}
        <button type="button" onClick={onCancel} className={miniBtnClass}>
          Cancel
        </button>
      </div>
    </section>
  );
}

/**
 * The preview, asked of `preview_profile` when it opens and again whenever
 * the checkbox moves. Load hands the checkbox and the plan's changes, whose
 * busy keys `useMcpSwitch.loadProfile` holds, to `onLoad`.
 */
export default function ProfilePreviewSheet({
  name,
  onLoad,
  onCancel,
}: {
  name: string;
  onLoad: (everythingElseOff: boolean, changes: PlannedSwitch[]) => void;
  onCancel: () => void;
}) {
  const [everythingElseOff, setEverythingElseOff] = useState(false);
  // The plan with the checkbox state it was asked with.
  const [shown, setShown] = useState<{ plan: ProfilePlan; off: boolean } | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    (async () => {
      try {
        const p = await invoke<ProfilePlan>("preview_profile", { name, everythingElseOff });
        if (!live) return;
        setShown({ plan: p, off: everythingElseOff });
        setError(null);
      } catch (err) {
        if (!live) return;
        setShown(null);
        setError(profileErrorLine(codeOf(err)));
      }
    })();
    return () => {
      live = false;
    };
  }, [name, everythingElseOff]);

  return (
    <ProfilePreview
      name={name}
      plan={shown?.plan ?? null}
      error={error}
      everythingElseOff={everythingElseOff}
      onToggleEverythingElseOff={setEverythingElseOff}
      stale={shown !== null && shown.off !== everythingElseOff}
      onLoad={() => shown && onLoad(shown.off, shown.plan.changes)}
      onCancel={onCancel}
    />
  );
}

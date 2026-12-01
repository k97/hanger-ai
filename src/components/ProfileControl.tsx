import { useCallback, useEffect, useId, useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import OverflowMenu, { menuActionClass } from "./OverflowMenu";
import { DropdownMenuItem } from "./ui/dropdown-menu";
import { ChevronDownIcon } from "./icons";
import Tooltip from "./Tooltip";
import ProfilePreviewSheet from "./ProfilePreview";
import { captionClass, quietLineClass, rowLabelClass, rowValueClass, sectionHeadClass } from "./typeRoles";
import { miniBtnClass, miniBtnFillClass, miniSetClass } from "./miniButton";
import { cn } from "../lib/utils";
import type { ProfileLoadRequest } from "../hooks/useMcpSwitch";
import type { ProfileSummary } from "../types/profiles";
import { timeAgo } from "../utils/timeAgo";
import {
  codeOf,
  LOAD_BUTTON,
  LOAD_PRESET,
  NO_PRESETS,
  PRESETS_HEADING,
  PRESET_DELETE_TIP,
  PRESET_EXISTS,
  PRESET_EXPLAINER,
  PRESET_NAME,
  PRESET_SAVE_HINT,
  PRESET_STEPS,
  PRESET_STEPS_HEAD,
  RECENT_CHANGES_HEADING,
  SAVE_AS_PRESET,
  SAVE_BUTTON,
  SAVE_PRESET,
  presetRowLine,
  presetSavedLine,
  profileErrorLine,
} from "../utils/switchCopy";
import { ASK_CLEARANCE_CLASS } from "../utils/askClearance";

/**
 * The overview card's preset menu (Gate L2 of
 * docs/plans/2026-11-28-slice4-recent-profiles-plan.md): a small button
 * whose menu holds Save preset…, Load preset… and Recent changes. Each item
 * only says where to go; the host routes it.
 */
export function PresetMenu({
  onSave,
  onLoad,
  onRecent,
}: {
  onSave: () => void;
  onLoad: () => void;
  onRecent: () => void;
}) {
  return (
    <OverflowMenu
      trigger={(triggerProps) => (
        <button type="button" className={cn(miniBtnClass, "pr-2")} {...triggerProps}>
          {PRESETS_HEADING}
          <ChevronDownIcon size={12} aria-hidden="true" className="text-ink-3" />
        </button>
      )}
      ariaLabel={PRESETS_HEADING}
      align="right"
      className="min-w-[184px] p-1"
    >
      {() => (
        <>
          <DropdownMenuItem onClick={onSave} className={menuActionClass}>
            {SAVE_PRESET}
          </DropdownMenuItem>
          <DropdownMenuItem onClick={onLoad} className={menuActionClass}>
            {LOAD_PRESET}
          </DropdownMenuItem>
          <DropdownMenuItem onClick={onRecent} className={menuActionClass}>
            {RECENT_CHANGES_HEADING}
          </DropdownMenuItem>
        </>
      )}
    </OverflowMenu>
  );
}

function Row({
  profile,
  open,
  onOpen,
  onDelete,
  preview,
}: {
  profile: ProfileSummary;
  open: boolean;
  onOpen: () => void;
  onDelete: (name: string) => Promise<void>;
  preview: ReactNode;
}) {
  const tipId = useId();
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const remove = async () => {
    setBusy(true);
    setFailure(null);
    try {
      await onDelete(profile.name);
    } catch (err) {
      setFailure(profileErrorLine(codeOf(err)));
    } finally {
      setBusy(false);
    }
  };
  return (
    <li
      aria-busy={busy || undefined}
      className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-4 items-center px-2.5 py-2 border-t border-line first:border-t-0"
    >
      <span data-preset-line className={cn(rowValueClass, "truncate")}>
        {presetRowLine(profile.name, profile.server_count, timeAgo(new Date(profile.saved_at_ms), new Date()))}
      </span>
      <div className={miniSetClass}>
        <button type="button" onClick={onOpen} disabled={open || busy} className={`${miniBtnClass} disabled:opacity-50 disabled:cursor-default`}>
          {LOAD_BUTTON}
        </button>
        {/* One click, no Undo (the plan's Delete); the tip says what it does. */}
        <Tooltip label={PRESET_DELETE_TIP} placement="bottom">
          <button
            type="button"
            onClick={() => void remove()}
            disabled={busy}
            aria-describedby={tipId}
            className={`${miniBtnClass} disabled:opacity-50 disabled:cursor-default`}
          >
            Delete
          </button>
          <span id={tipId} className="sr-only">
            {PRESET_DELETE_TIP}
          </span>
        </Tooltip>
      </div>
      {failure && (
        <p role="alert" className={cn(captionClass, "col-span-2 mt-1 text-state-danger")}>
          {failure}
        </p>
      )}
      {open && <div className="col-span-2 mt-2">{preview}</div>}
    </li>
  );
}

export interface ProfileControlProps {
  /** null until the list arrives: then no list is drawn. Empty, it says so. */
  profiles: ProfileSummary[] | null;
  /** Focus the save field on mount ("Save preset…"). */
  focusSave?: boolean;
  /** Resolves with the saved summary; rejects with a `ProfileError` code. */
  onSave: (name: string, replace: boolean) => Promise<ProfileSummary>;
  /** Rejects with a `ProfileError` code. */
  onDelete: (name: string) => Promise<void>;
  /** The preview drawn under a preset's row once its Load is pressed;
   *  `close` puts it away. */
  preview: (name: string, close: () => void) => ReactNode;
}

/**
 * The Presets sheet's body: the save field, then the saved presets with
 * Load and Delete. Host-agnostic: it takes the list and the writes. A save
 * whose name is taken says so inline with Replace and Cancel, never a
 * dialog. Every figure is the backend's `server_count`.
 */
export function ProfileControl({ profiles, focusSave = false, onSave, onDelete, preview }: ProfileControlProps) {
  const fieldId = useId();
  const hintId = useId();
  const stepsId = useId();
  const field = useRef<HTMLInputElement>(null);
  const [name, setName] = useState("");
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [openName, setOpenName] = useState<string | null>(null);

  useEffect(() => {
    if (focusSave) field.current?.focus();
  }, [focusSave]);

  const save = async (replace: boolean) => {
    setSaving(true);
    setSaved(null);
    setError(null);
    try {
      const summary = await onSave(name.trim(), replace);
      setSaved(presetSavedLine(summary.name, summary.server_count));
      setName("");
    } catch (err) {
      setError(codeOf(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="px-12 pt-5 pb-4 max-w-[872px] flex flex-col gap-4">
      <h3 className={`${sectionHeadClass} flex items-center min-h-7 px-2.5`}>{PRESETS_HEADING}</h3>
      <div className="flex flex-col gap-2 px-2.5 max-w-[560px]">
        <p className={quietLineClass}>{PRESET_EXPLAINER}</p>
        <div role="group" aria-labelledby={stepsId} className="flex flex-col gap-0.5">
          <p id={stepsId} className={captionClass}>
            {PRESET_STEPS_HEAD}
          </p>
          {PRESET_STEPS.map((step, i) => (
            <p key={i} className={cn(quietLineClass, "flex gap-1.5")}>
              <span className="tabular">{i + 1}.</span>
              <span>{step}</span>
            </p>
          ))}
        </div>
      </div>
      <form
        className="flex flex-col gap-1.5 px-2.5"
        onSubmit={(e) => {
          e.preventDefault();
          void save(false);
        }}
      >
        <label htmlFor={fieldId} className={rowLabelClass}>
          {SAVE_AS_PRESET}
        </label>
        <div className="flex items-center gap-1.5">
          <input
            ref={field}
            id={fieldId}
            type="text"
            value={name}
            placeholder={PRESET_NAME}
            aria-describedby={hintId}
            onChange={(e) => {
              setName(e.target.value);
              setError(null);
            }}
            className="flex-1 min-w-0 max-w-[320px] h-[26px] px-2.5 rounded-control border border-line-2 bg-page text-small text-ink-1 placeholder:text-ink-3 font-sans"
          />
          <button
            type="submit"
            disabled={saving || name.trim() === ""}
            className={`${miniBtnFillClass} disabled:opacity-50 disabled:cursor-default`}
          >
            {SAVE_BUTTON}
          </button>
        </div>
        <p id={hintId} className={captionClass}>
          {PRESET_SAVE_HINT}
        </p>
        {saved && (
          <p role="status" className={cn(captionClass, "text-ink-2")}>
            {saved}
          </p>
        )}
        {error === "already_there" ? (
          <div role="alert" className="flex items-center gap-2 flex-wrap">
            <span className={cn(captionClass, "text-ink-2")}>{PRESET_EXISTS}</span>
            <div className={miniSetClass}>
              <button type="button" onClick={() => void save(true)} disabled={saving} className={miniBtnFillClass}>
                Replace
              </button>
              <button type="button" onClick={() => setError(null)} className={miniBtnClass}>
                Cancel
              </button>
            </div>
          </div>
        ) : (
          error !== null && (
            <p role="alert" className={cn(captionClass, "text-state-danger")}>
              {profileErrorLine(error)}
            </p>
          )
        )}
      </form>
      {profiles && profiles.length === 0 && <p className={`${rowValueClass} px-2.5`}>{NO_PRESETS}</p>}
      {profiles && profiles.length > 0 && (
        <ul>
          {profiles.map((p) => (
            <Row
              key={p.name}
              profile={p}
              open={openName === p.name}
              onOpen={() => setOpenName(p.name)}
              onDelete={async (n) => {
                await onDelete(n);
                if (openName === n) setOpenName(null);
              }}
              preview={openName === p.name ? preview(p.name, () => setOpenName(null)) : null}
            />
          ))}
        </ul>
      )}
    </div>
  );
}

/**
 * The sheet: `selectedSidebarItem` "presets" (Gate L2), the list read from
 * `list_profiles` and read again after a save or a delete. A preset's load
 * goes to `onLoad`, which is `useMcpSwitch().loadProfile`, so its notice and
 * its one Undo are the switch's own.
 */
export default function PresetsSheet({
  focusSave,
  onLoad,
}: {
  focusSave?: boolean;
  /** Resolves false when the load did not start; the preview stays open. */
  onLoad: (a: ProfileLoadRequest) => Promise<boolean>;
}) {
  const [profiles, setProfiles] = useState<ProfileSummary[] | null>(null);
  const refresh = useCallback(async () => {
    setProfiles(await invoke<ProfileSummary[]>("list_profiles"));
  }, []);
  useEffect(() => {
    // The command does not fail; if the call itself does, no list is drawn.
    refresh().catch(() => {});
  }, [refresh]);

  return (
    <div className={`flex-1 min-h-0 overflow-y-auto ${ASK_CLEARANCE_CLASS}`}>
      <ProfileControl
        profiles={profiles}
        focusSave={focusSave}
        onSave={async (name, replace) => {
          const summary = await invoke<ProfileSummary>("save_profile", { name, replace });
          refresh().catch(() => {});
          return summary;
        }}
        onDelete={async (name) => {
          try {
            await invoke("delete_profile", { name });
          } finally {
            refresh().catch(() => {});
          }
        }}
        preview={(name, close) => (
          <ProfilePreviewSheet
            name={name}
            onCancel={close}
            onLoad={(everythingElseOff, changes) => {
              void onLoad({ name, everythingElseOff, changes }).then((started) => started && close());
            }}
          />
        )}
      />
    </div>
  );
}

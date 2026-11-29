import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save, open } from "@tauri-apps/plugin-dialog";
import { ComputerDesktopIcon, GlobeAltIcon, MoonIcon, SunIcon } from "./icons";
import EditorSetting from "./EditorSetting";
import type { DetectedEditor } from "./EditorPicker";
import { captionClass, sectionHeadClass } from "./typeRoles";
import { UPDATE_CHECKS_DESCRIPTION, UPDATE_CHECKS_LABEL } from "../utils/overviewCopy";

export type ThemePref = "light" | "dark" | "auto";

const THEME_OPTIONS: { value: ThemePref; label: string; Icon: typeof SunIcon }[] = [
  { value: "light", label: "Light", Icon: SunIcon },
  { value: "dark", label: "Dark", Icon: MoonIcon },
  { value: "auto", label: "Auto", Icon: ComputerDesktopIcon },
];

export interface SettingsPaneProps {
  themePref: ThemePref;
  onTheme: (pref: ThemePref) => void;
  detectedEditors: DetectedEditor[];
  chosenEditor: string | null;
  onChooseEditor: (name: string) => void;
  onChooseOtherApp: () => void;
  updateChecksOn: boolean;
  onUpdateChecks: (on: boolean) => void;
  consentCrash: boolean;
  onConsentCrash: (on: boolean) => void;
  consentUsage: boolean;
  onConsentUsage: (on: boolean) => void;
  /** After an import lands: the store changed under every pane, so rescan. */
  onImported: () => void;
}

const labelClass = "text-micro font-medium tracking-[.06em] text-ink-3 font-flex";
const choiceOn =
  "h-[30px] px-3 rounded-pill border border-transparent bg-tint text-tint-ink font-medium text-small font-flex cursor-pointer transition-colors duration-nav ease-spring inline-flex items-center justify-center gap-1.5";
const choiceOff =
  "h-[30px] px-3 rounded-pill border border-line-2 text-ink-2 text-small font-flex cursor-pointer transition-colors duration-nav ease-spring hover:bg-plane-2 inline-flex items-center justify-center gap-1.5";

/** Settings & maintenance, as a screen of its own (it was an overlay until 0.9.1). The
 *  export/import state lives here: leaving the screen drops a pending import, as closing
 *  the overlay did. */
export default function SettingsPane({
  themePref,
  onTheme,
  detectedEditors,
  chosenEditor,
  onChooseEditor,
  onChooseOtherApp,
  updateChecksOn,
  onUpdateChecks,
  consentCrash,
  onConsentCrash,
  consentUsage,
  onConsentUsage,
  onImported,
}: SettingsPaneProps) {
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  // Two-step destructive confirm for import: picker first, then an inline
  // confirm state — never a blocking dialog.
  const [pendingImportPath, setPendingImportPath] = useState<string | null>(null);

  return (
    <div className="flex-1 min-h-0 overflow-y-auto font-sans">
      <div className="px-12 pt-5 pb-4 max-w-[640px] flex flex-col gap-4">
        <h3 className={`${sectionHeadClass} flex items-center gap-2 border-b border-line pb-3`}>
          <GlobeAltIcon size={16} className="text-ink-2" />
          Hanger Settings & Maintenance
        </h3>

        <p className={captionClass}>
          Export Hanger's local configurations, classifications, target-memory links, and drift checksums to a portable JSON backup file, or restore them atomically.
        </p>

        {error && (
          <div className="p-2.5 rounded-inner bg-plane text-state-danger border border-line text-small leading-caption font-mono break-all animate-fade-in">
            {error}
          </div>
        )}

        {notice && (
          <div className="p-2.5 rounded-inner bg-plane text-state-success border border-line text-small leading-caption animate-fade-in">
            {notice}
          </div>
        )}

        <div className="flex flex-col gap-3 mt-2">
          <button
            onClick={async () => {
              setError(null);
              setNotice(null);
              try {
                const exportPath = await save({
                  title: "Export Hanger Settings",
                  filters: [{ name: "JSON Backup", extensions: ["json"] }],
                });
                if (exportPath) {
                  await invoke("export_preferences", { targetPath: exportPath });
                  setNotice(`Settings exported to ${exportPath}`);
                }
              } catch (err: any) {
                setError(`Export failed: ${err}`);
              }
            }}
            className="w-full h-[30px] px-4 rounded-pill bg-fill text-on-fill font-medium text-small text-center cursor-pointer transition-transform duration-press ease-spring active:scale-[0.96]"
          >
            Export Settings to JSON...
          </button>

          {pendingImportPath && (
            <div
              data-testid="import-confirm"
              className="p-2.5 rounded-inner bg-plane border border-line text-small leading-caption flex flex-col gap-2 animate-fade-in"
            >
              <span className="text-state-danger">
                Importing {pendingImportPath.split("/").pop()} overwrites classifications, target mappings, and checksums. The import is local and atomic.
              </span>
              <div className="flex items-center gap-2">
                <button
                  onClick={async () => {
                    setError(null);
                    try {
                      await invoke("import_preferences", { sourcePath: pendingImportPath });
                      setPendingImportPath(null);
                      setNotice("Settings imported — rescanning.");
                      onImported();
                    } catch (err: any) {
                      setPendingImportPath(null);
                      setError(`Import failed: ${err}`);
                    }
                  }}
                  className="h-[27px] px-3 rounded-pill bg-fill text-on-fill font-medium text-small cursor-pointer transition-transform duration-press ease-spring active:scale-[0.96]"
                >
                  Confirm Import
                </button>
                <button
                  onClick={() => setPendingImportPath(null)}
                  className="h-[27px] px-3 rounded-pill border border-line-2 text-ink-2 hover:text-ink-1 hover:bg-plane-2 font-medium text-small cursor-pointer transition-colors duration-hover ease-spring"
                >
                  Cancel
                </button>
              </div>
            </div>
          )}

          <button
            onClick={async () => {
              setError(null);
              setNotice(null);
              try {
                const importPath = await open({
                  title: "Import Hanger Settings",
                  multiple: false,
                  filters: [{ name: "JSON Backup", extensions: ["json"] }],
                });
                if (importPath && typeof importPath === "string") {
                  setPendingImportPath(importPath);
                }
              } catch (err: any) {
                setError(`Import failed: ${err}`);
              }
            }}
            className="w-full h-[30px] px-4 rounded-pill border border-line-2 hover:bg-plane-2 text-ink-2 hover:text-ink-1 font-medium text-small text-center cursor-pointer transition-colors duration-hover ease-spring"
          >
            Import Settings from JSON...
          </button>

          <div className="border-t border-line pt-4 mt-2 flex flex-col gap-3">
            <span className={labelClass}>Appearance</span>
            <div className="flex gap-1.5 w-full" role="group" aria-label="Theme colour">
              {THEME_OPTIONS.map(({ value, label, Icon }) => (
                <button
                  key={value}
                  // Reflects the preference, not the painted result, so Auto
                  // reads as chosen even while it is resolving to dark.
                  aria-pressed={themePref === value}
                  onClick={() => onTheme(value)}
                  className={`${themePref === value ? choiceOn : choiceOff} flex-1 rounded-pill`}
                >
                  <Icon size={13} />
                  {label}
                </button>
              ))}
            </div>
          </div>

          <EditorSetting
            editors={detectedEditors}
            chosen={chosenEditor}
            onChoose={onChooseEditor}
            onChooseOther={onChooseOtherApp}
          />

          <div className="border-t border-line pt-4 mt-2 flex flex-col gap-3">
            <span className={labelClass}>{UPDATE_CHECKS_LABEL}</span>
            <div className="flex gap-1.5" role="group" aria-label={UPDATE_CHECKS_LABEL}>
              {([true, false] as const).map((on) => (
                <button
                  key={String(on)}
                  type="button"
                  aria-pressed={updateChecksOn === on}
                  onClick={() => onUpdateChecks(on)}
                  className={updateChecksOn === on ? choiceOn : choiceOff}
                >
                  {on ? "On" : "Off"}
                </button>
              ))}
            </div>
            <p className={captionClass}>{UPDATE_CHECKS_DESCRIPTION}</p>
          </div>

          <div className="border-t border-line pt-4 mt-2 flex flex-col gap-3">
            <span className={labelClass}>Telemetry & Analytics Consent</span>
            <div className="flex flex-col gap-2.5">
              <label className="flex items-center justify-between text-small text-ink-2 select-none cursor-pointer">
                <span>Enable Crash Reporting</span>
                <input
                  type="checkbox"
                  checked={consentCrash}
                  onChange={(e) => onConsentCrash(e.target.checked)}
                  className="w-4 h-4 accent-[var(--fill)] cursor-pointer"
                />
              </label>
              <label className="flex items-center justify-between text-small text-ink-2 select-none cursor-pointer">
                <span>Enable Usage Analytics</span>
                <input
                  type="checkbox"
                  checked={consentUsage}
                  onChange={(e) => onConsentUsage(e.target.checked)}
                  className="w-4 h-4 accent-[var(--fill)] cursor-pointer"
                />
              </label>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}

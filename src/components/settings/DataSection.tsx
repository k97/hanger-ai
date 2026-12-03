import { useId, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save, open } from "@tauri-apps/plugin-dialog";
import SettingsSection from "../SettingsSection";
import SettingsGroup from "../SettingsGroup";
import SettingsRow from "../SettingsRow";
import { miniBtnClass } from "../miniButton";
import { Switch } from "../ui/switch";
import ReadingProgress from "../ReadingProgress";
import { useUsageProgress } from "../../hooks/useUsage";
import { captionClass } from "../typeRoles";
import { USAGE_KEEPS_LINE, USAGE_SWITCH_DESCRIPTION } from "../../utils/usageCopy";
import type { SettingsSectionProps } from "./types";

const confirmBoxClass =
  "p-2.5 rounded-inner bg-plane border border-line text-small leading-caption flex flex-col gap-2 animate-fade-in";
const confirmClass =
  "h-[27px] px-3 rounded-pill bg-fill text-on-fill font-medium text-small cursor-pointer transition-transform duration-press ease-spring active:scale-[0.96] disabled:opacity-50 disabled:cursor-default";
const cancelClass =
  "h-[27px] px-3 rounded-pill border border-line-2 text-ink-2 hover:text-ink-1 hover:bg-plane-2 font-medium text-small cursor-pointer transition-colors duration-hover ease-spring disabled:opacity-50 disabled:cursor-default";

/** Export, import and the call counts. Their state lives here: leaving the section drops a pending
 *  confirm, as leaving the screen did when it was one page. */
export default function DataSection({ onImported, usageCounting, onUsageCounting }: SettingsSectionProps) {
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  // Two-step destructive confirm for import: picker first, then an inline
  // confirm state — never a blocking dialog.
  const [pendingImportPath, setPendingImportPath] = useState<string | null>(null);
  const [confirmingClear, setConfirmingClear] = useState(false);
  const [importing, setImporting] = useState(false);
  const countId = useId();
  const percent = useUsageProgress()?.percent;

  return (
    <SettingsSection title="Data">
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

      <SettingsGroup footer="Export Hanger's local configurations, classifications, target-memory links, and drift checksums to a portable JSON backup file, or restore them atomically.">
        <SettingsRow label="Export settings" description="Save a JSON backup of Hanger's local data.">
          <button
            type="button"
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
            className={miniBtnClass}
          >
            Export…
          </button>
        </SettingsRow>
        <SettingsRow
          label="Import settings"
          description="Restore from a JSON backup. Nothing is overwritten until you confirm."
          below={
            pendingImportPath && (
              <div
                data-testid="import-confirm"
                className={confirmBoxClass}
              >
                <span className="text-state-danger">
                  Importing {pendingImportPath.split("/").pop()} overwrites classifications, target mappings, and checksums. The import is local and atomic.
                </span>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    disabled={importing}
                    onClick={async () => {
                      setError(null);
                      setImporting(true);
                      try {
                        await invoke("import_preferences", { sourcePath: pendingImportPath });
                        setPendingImportPath(null);
                        setNotice("Settings imported — rescanning.");
                        onImported();
                      } catch (err: any) {
                        // The confirm stays up, so the import can be tried again or dropped.
                        setError(`Import failed: ${err}`);
                      } finally {
                        setImporting(false);
                      }
                    }}
                    className={confirmClass}
                  >
                    Confirm Import
                  </button>
                  <button
                    type="button"
                    disabled={importing}
                    onClick={() => setPendingImportPath(null)}
                    className={cancelClass}
                  >
                    Cancel
                  </button>
                </div>
              </div>
            )
          }
        >
          <button
            type="button"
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
            className={miniBtnClass}
          >
            Import…
          </button>
        </SettingsRow>
      </SettingsGroup>

      <SettingsGroup>
        <SettingsRow
          label="Count calls from session files"
          description={USAGE_SWITCH_DESCRIPTION}
          htmlFor={countId}
          below={
            <>
              <p className={captionClass}>{USAGE_KEEPS_LINE}</p>
              {/* Turned off, the last percent heard is not a read any more. */}
              {usageCounting !== false && typeof percent === "number" && (
                <div className="mt-3">
                  <ReadingProgress percent={percent} />
                </div>
              )}
            </>
          }
        >
          <Switch
            id={countId}
            checked={usageCounting ?? false}
            disabled={usageCounting === null}
            onCheckedChange={(on) => onUsageCounting(on)}
            // Unknown claims neither state: no aria-checked, and the bead rests mid-track.
            {...(usageCounting === null && { "aria-checked": undefined, className: "[--sw-p:0.5]" })}
          />
        </SettingsRow>
        <SettingsRow
          label="Clear call history"
          description="Removes what Hanger has counted. Your session files are not changed."
          below={
            confirmingClear && (
              <div className={confirmBoxClass}>
                <span className="text-state-danger">Calls made before now will not be counted again.</span>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
                    onClick={async () => {
                      // Closed before the call, so a second press cannot send it twice.
                      setConfirmingClear(false);
                      try {
                        await invoke("clear_usage_history");
                        setNotice("Call history cleared.");
                      } catch {
                        setError("Call history could not be cleared.");
                      }
                    }}
                    className={confirmClass}
                  >
                    Clear history
                  </button>
                  <button type="button" onClick={() => setConfirmingClear(false)} className={cancelClass}>
                    Cancel
                  </button>
                </div>
              </div>
            )
          }
        >
          <button
            type="button"
            onClick={() => {
              setError(null);
              setNotice(null);
              setConfirmingClear(true);
            }}
            className={miniBtnClass}
          >
            Clear…
          </button>
        </SettingsRow>
      </SettingsGroup>
    </SettingsSection>
  );
}

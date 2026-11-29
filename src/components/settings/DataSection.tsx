import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { save, open } from "@tauri-apps/plugin-dialog";
import SettingsSection from "../SettingsSection";
import SettingsGroup from "../SettingsGroup";
import SettingsRow from "../SettingsRow";
import { miniBtnClass } from "../miniButton";
import type { SettingsSectionProps } from "./types";

/** Export and import. Their state lives here: leaving the section drops a pending import,
 *  as leaving the screen did when it was one page. */
export default function DataSection({ onImported }: SettingsSectionProps) {
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  // Two-step destructive confirm for import: picker first, then an inline
  // confirm state — never a blocking dialog.
  const [pendingImportPath, setPendingImportPath] = useState<string | null>(null);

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
                className="p-2.5 rounded-inner bg-plane border border-line text-small leading-caption flex flex-col gap-2 animate-fade-in"
              >
                <span className="text-state-danger">
                  Importing {pendingImportPath.split("/").pop()} overwrites classifications, target mappings, and checksums. The import is local and atomic.
                </span>
                <div className="flex items-center gap-2">
                  <button
                    type="button"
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
                    type="button"
                    onClick={() => setPendingImportPath(null)}
                    className="h-[27px] px-3 rounded-pill border border-line-2 text-ink-2 hover:text-ink-1 hover:bg-plane-2 font-medium text-small cursor-pointer transition-colors duration-hover ease-spring"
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
    </SettingsSection>
  );
}

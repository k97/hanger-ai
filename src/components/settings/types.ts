import type { DetectedEditor } from "../EditorPicker";

export type ThemePref = "light" | "dark" | "auto";

/** What every Settings section receives from the screen; each uses the ones it needs. */
export interface SettingsSectionProps {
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

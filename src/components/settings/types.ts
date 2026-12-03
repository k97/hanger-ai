import type { DetectedEditor } from "../EditorPicker";

export type ThemePref = "light" | "dark" | "auto";

/** The section the Ask bar sends a person without a key to. Here rather than in `sections`, which
 *  imports every section: one that names it would close a cycle. */
export const AI_KEYS_SECTION = "ai-keys";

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
  /** Null while unknown: until `get_usage_state` answers, and if it fails. */
  usageCounting: boolean | null;
  onUsageCounting: (on: boolean) => void;
  /** Whether the usage notice is unanswered, and when the last scan finished: when either
   *  changes, what Hanger reads may have, so Permissions asks again. */
  usageNoticeDue?: boolean;
  scannedAt?: Date | null;
  /** Moves the screen to another section. */
  onSection: (id: string) => void;
}

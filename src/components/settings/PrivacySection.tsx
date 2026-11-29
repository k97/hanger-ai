import { useId } from "react";
import SettingsSection from "../SettingsSection";
import SettingsGroup from "../SettingsGroup";
import SettingsRow from "../SettingsRow";
import type { SettingsSectionProps } from "./types";

const checkboxClass = "w-4 h-4 accent-[var(--fill)] cursor-pointer";

export default function PrivacySection({ consentCrash, onConsentCrash, consentUsage, onConsentUsage }: SettingsSectionProps) {
  const crashId = useId();
  const usageId = useId();
  return (
    <SettingsSection title="Privacy">
      <SettingsGroup footer="Changes take effect at once.">
        <SettingsRow
          label="Crash reports"
          description="Sends a report when Hanger crashes or hits an unhandled error."
          htmlFor={crashId}
        >
          <input
            id={crashId}
            type="checkbox"
            checked={consentCrash}
            onChange={(e) => onConsentCrash(e.target.checked)}
            className={checkboxClass}
          />
        </SettingsRow>
        <SettingsRow
          label="Usage analytics"
          description="Sends counts, categories and screen names. Never paths, names or file content."
          htmlFor={usageId}
        >
          <input
            id={usageId}
            type="checkbox"
            checked={consentUsage}
            onChange={(e) => onConsentUsage(e.target.checked)}
            className={checkboxClass}
          />
        </SettingsRow>
      </SettingsGroup>
    </SettingsSection>
  );
}

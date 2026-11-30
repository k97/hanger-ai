import { useId } from "react";
import { ComputerDesktopIcon, MoonIcon, SunIcon } from "../icons";
import EditorSetting from "../EditorSetting";
import SettingsSection from "../SettingsSection";
import SettingsGroup from "../SettingsGroup";
import SettingsRow from "../SettingsRow";
import { Switch } from "../ui/switch";
import { UPDATE_CHECKS_DESCRIPTION, UPDATE_CHECKS_LABEL } from "../../utils/overviewCopy";
import type { SettingsSectionProps, ThemePref } from "./types";

const THEME_OPTIONS: { value: ThemePref; label: string; Icon: typeof SunIcon }[] = [
  { value: "light", label: "Light", Icon: SunIcon },
  { value: "dark", label: "Dark", Icon: MoonIcon },
  { value: "auto", label: "Auto", Icon: ComputerDesktopIcon },
];

const choiceOn =
  "h-[30px] px-3 rounded-pill border border-transparent bg-tint text-tint-ink font-medium text-small font-flex cursor-pointer transition-colors duration-nav ease-spring inline-flex items-center justify-center gap-1.5";
const choiceOff =
  "h-[30px] px-3 rounded-pill border border-line-2 text-ink-2 text-small font-flex cursor-pointer transition-colors duration-nav ease-spring hover:bg-plane-2 inline-flex items-center justify-center gap-1.5";

export default function GeneralSection({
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
}: SettingsSectionProps) {
  const updateId = useId();
  const crashId = useId();
  const usageId = useId();
  return (
    <SettingsSection title="General">
      <SettingsGroup>
        <SettingsRow label="Theme" description="Light, dark, or follow your Mac.">
          <div className="flex gap-1.5" role="group" aria-label="Theme colour">
            {THEME_OPTIONS.map(({ value, label, Icon }) => (
              <button
                key={value}
                type="button"
                // Reflects the preference, not the painted result, so Auto
                // reads as chosen even while it is resolving to dark.
                aria-pressed={themePref === value}
                onClick={() => onTheme(value)}
                className={themePref === value ? choiceOn : choiceOff}
              >
                <Icon size={13} />
                {label}
              </button>
            ))}
          </div>
        </SettingsRow>
        <SettingsRow label="Editor" description="The app that opens your files from Hanger.">
          <EditorSetting
            editors={detectedEditors}
            chosen={chosenEditor}
            onChoose={onChooseEditor}
            onChooseOther={onChooseOtherApp}
          />
        </SettingsRow>
      </SettingsGroup>
      <SettingsGroup title="Engines">
        <SettingsRow label={UPDATE_CHECKS_LABEL} description={UPDATE_CHECKS_DESCRIPTION} htmlFor={updateId}>
          {/* Base UI passes onCheckedChange a second argument (event details); the handlers take one. */}
          <Switch id={updateId} checked={updateChecksOn} onCheckedChange={(on) => onUpdateChecks(on)} />
        </SettingsRow>
      </SettingsGroup>
      <SettingsGroup title="Privacy" footer="Changes take effect at once.">
        <SettingsRow
          label="Crash reports"
          description="Sends a report when Hanger crashes or hits an unhandled error."
          htmlFor={crashId}
        >
          <Switch id={crashId} checked={consentCrash} onCheckedChange={(on) => onConsentCrash(on)} />
        </SettingsRow>
        <SettingsRow
          label="Usage analytics"
          description="Sends counts, categories and screen names. Never paths, names or file content."
          htmlFor={usageId}
        >
          <Switch id={usageId} checked={consentUsage} onCheckedChange={(on) => onConsentUsage(on)} />
        </SettingsRow>
      </SettingsGroup>
    </SettingsSection>
  );
}

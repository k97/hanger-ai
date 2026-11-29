import SettingsSection from "../SettingsSection";
import SettingsGroup from "../SettingsGroup";
import { captionClass } from "../typeRoles";

/** Stands in until the Agent track's key entry lands; it then becomes this entry's component. */
export default function AiKeysPlaceholder() {
  return (
    <SettingsSection title="AI keys">
      <SettingsGroup>
        <p className={`px-4 py-3 ${captionClass}`}>AI provider keys can't be added in this build.</p>
      </SettingsGroup>
    </SettingsSection>
  );
}

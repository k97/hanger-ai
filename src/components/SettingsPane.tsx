import { SETTINGS_SECTIONS, resolveSettingsSection } from "./settings/sections";
import type { SettingsSectionProps } from "./settings/types";
import SettingsNav from "./SettingsNav";
import { Tabs, TabsContent } from "./ui/tabs";

export type { ThemePref } from "./settings/types";

export interface SettingsPaneProps extends SettingsSectionProps {
  /** The chosen section's id; an unknown one shows the first section. */
  section: string;
  onSection: (id: string) => void;
}

/** Settings, as a screen of its own (it was an overlay until 0.9.1): a section list on the
 *  left and the chosen section's groups on the right. Each section keeps its own state, and
 *  only the chosen one is mounted, so leaving a section drops what it was holding (a
 *  pending import). Sections come from SETTINGS_SECTIONS. */
export default function SettingsPane({ section, onSection, ...sectionProps }: SettingsPaneProps) {
  const resolved = resolveSettingsSection(section);
  return (
    <Tabs
      orientation="vertical"
      value={resolved}
      onValueChange={(value) => onSection(String(value))}
      className="flex-1 min-h-0 flex font-sans"
    >
      <div className="px-3 pt-5 border-r border-line shrink-0">
        <SettingsNav sections={SETTINGS_SECTIONS} />
      </div>
      <div className="flex-1 min-w-0 overflow-y-auto">
        <div className="px-10 pt-5 pb-8 max-w-[640px]">
          {SETTINGS_SECTIONS.map(({ id, component: Section }) => (
            <TabsContent key={id} value={id}>
              <Section {...sectionProps} />
            </TabsContent>
          ))}
        </div>
      </div>
    </Tabs>
  );
}

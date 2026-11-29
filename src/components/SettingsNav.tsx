import type { ComponentType } from "react";
import { TabsList, TabsTrigger } from "./ui/tabs";

export interface SettingsNavSection {
  id: string;
  label: string;
  icon: ComponentType<{ size?: number }>;
}

/**
 * The Settings section list: Base UI tabs drawn as the sidebar's own rows.
 * The caller owns the Tabs root (vertical, controlled by value), because
 * the panels sit beside this list and the root has to wrap both.
 * `activateOnFocus` makes the arrow keys select as well as move, the way a
 * settings list behaves; Base UI supplies the roles, the single tab stop,
 * wrapping and Home/End. The selected look rides on `data-active`, which
 * Base UI sets, and overrides the default trigger's own ink on that state.
 */
export default function SettingsNav({ sections }: { sections: SettingsNavSection[] }) {
  return (
    <TabsList variant="list" activateOnFocus aria-label="Settings sections" className="w-48 shrink-0">
      {sections.map(({ id, label, icon: Icon }) => (
        <TabsTrigger
          key={id}
          value={id}
          className="h-8 w-full justify-start gap-2 px-3 text-base-app text-sidebar-ink hover:text-sidebar-ink hover:bg-sidebar-sel data-active:bg-sidebar-sel data-active:text-sidebar-sel-ink data-active:font-medium"
        >
          <Icon size={14} />
          <span className="truncate">{label}</span>
        </TabsTrigger>
      ))}
    </TabsList>
  );
}

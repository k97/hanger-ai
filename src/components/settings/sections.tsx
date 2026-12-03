import type { ComponentType } from "react";
import { ArchiveBoxIcon, Cog6ToothIcon, InformationCircleIcon, KeyIcon, ShieldCheckIcon } from "../icons";
import { AI_KEYS_SECTION, type SettingsSectionProps } from "./types";
import GeneralSection from "./GeneralSection";
import AiKeysSection from "./AiKeysSection";
import DataSection from "./DataSection";
import PermissionsSection from "./PermissionsSection";
import AboutSection from "./AboutSection";

export interface SettingsSectionEntry {
  id: string;
  label: string;
  icon: ComponentType<{ size?: number }>;
  component: ComponentType<SettingsSectionProps>;
}

export { AI_KEYS_SECTION };

// Adding a section is one entry here; the nav, the panels and the crumb all read this list.
export const SETTINGS_SECTIONS: SettingsSectionEntry[] = [
  { id: "general", label: "General", icon: Cog6ToothIcon, component: GeneralSection },
  { id: AI_KEYS_SECTION, label: "AI keys", icon: KeyIcon, component: AiKeysSection },
  { id: "data", label: "Data", icon: ArchiveBoxIcon, component: DataSection },
  { id: "permissions", label: "Permissions", icon: ShieldCheckIcon, component: PermissionsSection },
  { id: "about", label: "About", icon: InformationCircleIcon, component: AboutSection },
];

export const DEFAULT_SETTINGS_SECTION = SETTINGS_SECTIONS[0].id;

/** Sections that were folded into another: a saved id keeps working. Privacy's two rows are
 *  a group in General since 0.9.2 (Karthik's note "move this into GENERAL", read as that). */
const RETIRED_SECTIONS: Record<string, string> = { privacy: "general" };

/** A saved or passed id that names no section lands on the default. */
export function resolveSettingsSection(id: string | null | undefined): string {
  if (id && id in RETIRED_SECTIONS) return RETIRED_SECTIONS[id];
  return SETTINGS_SECTIONS.some((s) => s.id === id) ? (id as string) : DEFAULT_SETTINGS_SECTION;
}

export function settingsSectionLabel(id: string | null | undefined): string {
  const resolved = resolveSettingsSection(id);
  return SETTINGS_SECTIONS.find((s) => s.id === resolved)!.label;
}

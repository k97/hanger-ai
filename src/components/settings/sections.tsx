import type { ComponentType } from "react";
import { ArchiveBoxIcon, Cog6ToothIcon, InformationCircleIcon, KeyIcon, ShieldCheckIcon } from "../icons";
import type { SettingsSectionProps } from "./types";
import GeneralSection from "./GeneralSection";
import AiKeysSection from "./AiKeysSection";
import PrivacySection from "./PrivacySection";
import DataSection from "./DataSection";
import AboutSection from "./AboutSection";

export interface SettingsSectionEntry {
  id: string;
  label: string;
  icon: ComponentType<{ size?: number }>;
  component: ComponentType<SettingsSectionProps>;
}

/** The section the Agent screen sends a person without a key to. */
export const AI_KEYS_SECTION = "ai-keys";

// Adding a section is one entry here; the nav, the panels and the crumb all read this list.
export const SETTINGS_SECTIONS: SettingsSectionEntry[] = [
  { id: "general", label: "General", icon: Cog6ToothIcon, component: GeneralSection },
  { id: AI_KEYS_SECTION, label: "AI keys", icon: KeyIcon, component: AiKeysSection },
  { id: "privacy", label: "Privacy", icon: ShieldCheckIcon, component: PrivacySection },
  { id: "data", label: "Data", icon: ArchiveBoxIcon, component: DataSection },
  { id: "about", label: "About", icon: InformationCircleIcon, component: AboutSection },
];

export const DEFAULT_SETTINGS_SECTION = SETTINGS_SECTIONS[0].id;

/** A saved or passed id that names no section lands on the default. */
export function resolveSettingsSection(id: string | null | undefined): string {
  return SETTINGS_SECTIONS.some((s) => s.id === id) ? (id as string) : DEFAULT_SETTINGS_SECTION;
}

export function settingsSectionLabel(id: string | null | undefined): string {
  const resolved = resolveSettingsSection(id);
  return SETTINGS_SECTIONS.find((s) => s.id === resolved)!.label;
}

// @vitest-environment happy-dom
import { describe, it, expect } from "vitest";
import AiKeysSection from "./AiKeysSection";
import {
  SETTINGS_SECTIONS,
  DEFAULT_SETTINGS_SECTION,
  resolveSettingsSection,
  settingsSectionLabel,
} from "./sections";

describe("the Settings section registry", () => {
  it("lists General, AI keys, Data, Permissions, About in that order (Privacy moved into General)", () => {
    expect(SETTINGS_SECTIONS.map((s) => s.id)).toEqual(["general", "ai-keys", "data", "permissions", "about"]);
    expect(SETTINGS_SECTIONS.map((s) => s.label)).toEqual(["General", "AI keys", "Data", "Permissions", "About"]);
  });

  it("has unique ids and a label, icon and component on every entry", () => {
    const ids = SETTINGS_SECTIONS.map((s) => s.id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const s of SETTINGS_SECTIONS) {
      expect(s.label.length).toBeGreaterThan(0);
      expect(typeof s.icon).toBe("function");
      expect(typeof s.component).toBe("function");
    }
  });

  it("points the ai-keys entry at the AI keys section, not the retired placeholder", () => {
    expect(SETTINGS_SECTIONS.find((s) => s.id === "ai-keys")?.component).toBe(AiKeysSection);
  });

  it("defaults to the first section", () => {
    expect(DEFAULT_SETTINGS_SECTION).toBe(SETTINGS_SECTIONS[0].id);
  });

  it("resolves a known id to itself and anything else to the default", () => {
    expect(resolveSettingsSection("data")).toBe("data");
    expect(resolveSettingsSection("nope")).toBe(DEFAULT_SETTINGS_SECTION);
    expect(resolveSettingsSection("")).toBe(DEFAULT_SETTINGS_SECTION);
    expect(resolveSettingsSection(null)).toBe(DEFAULT_SETTINGS_SECTION);
    expect(resolveSettingsSection(undefined)).toBe(DEFAULT_SETTINGS_SECTION);
  });

  it("maps a saved privacy section to General, the section that now holds its rows", () => {
    expect(resolveSettingsSection("privacy")).toBe("general");
    expect(settingsSectionLabel("privacy")).toBe("General");
  });

  it("labels a section by its resolved id", () => {
    expect(settingsSectionLabel("ai-keys")).toBe("AI keys");
    expect(settingsSectionLabel("about")).toBe("About");
    expect(settingsSectionLabel("unknown")).toBe("General");
  });
});

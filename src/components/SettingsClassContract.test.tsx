// @vitest-environment happy-dom
import { describe, it, expect, afterEach } from "vitest";
import { render, screen, cleanup } from "@testing-library/react";
import * as fs from "fs";
import * as path from "path";
import { Tabs, TabsList } from "./ui/tabs";
import SettingsSection from "./SettingsSection";
import SettingsGroup from "./SettingsGroup";
import SettingsRow from "./SettingsRow";
import SettingsNav from "./SettingsNav";
import { Cog6ToothIcon, KeyIcon } from "./icons";

/* A class-contract test. happy-dom lays nothing out: every offset and
   bounding box is 0, so it cannot say where a row's control lands, whether a
   long control wraps, or what colour a token resolves to. These tests pin
   the class strings the design names, and that no off-token style slipped
   in. Geometry goes to the screenshot steps. */

afterEach(cleanup);

const read = (f: string) => fs.readFileSync(path.join(__dirname, f), "utf8");
const FILES = ["SettingsSection.tsx", "SettingsGroup.tsx", "SettingsRow.tsx", "SettingsNav.tsx"];

describe("settings primitives: class contract (no layout is measured here)", () => {
  it("the section heading takes the section-head role", () => {
    render(<SettingsSection title="General">x</SettingsSection>);
    const cls = screen.getByRole("heading", { level: 3 }).className;
    expect(cls).toContain("text-base-app");
    expect(cls).toContain("font-medium");
    expect(cls).toContain("text-ink-1");
  });

  it("the group draws a flat card: a --line border and the inner radius, no fill", () => {
    render(
      <SettingsGroup title="G" footer="note">
        <div>a</div>
      </SettingsGroup>,
    );
    const card = screen.getByText("a").closest("[data-slot='settings-group-card']")!;
    expect(card.className).toContain("border");
    expect(card.className).toContain("border-line");
    expect(card.className).toContain("rounded-inner");
    expect(card.className).not.toMatch(/\bbg-/);
    expect(screen.getByText("G").className).toContain("text-ink-3"); // group label role
    const footer = screen.getByText("note").className;
    expect(footer).toContain("text-small");
    expect(footer).toContain("text-ink-3");
    expect(footer).toContain("mt-2");
  });

  it("the row's label is body ink-1, its description a caption, its control shrink-0", () => {
    render(
      <SettingsRow label="Label" description="Desc">
        <button>c</button>
      </SettingsRow>,
    );
    expect(screen.getByText("Label").className).toContain("text-base-app");
    expect(screen.getByText("Label").className).toContain("text-ink-1");
    expect(screen.getByText("Desc").className).toContain("text-small");
    expect(screen.getByText("Desc").className).toContain("text-ink-3");
    expect(screen.getByRole("button").closest("[data-slot='settings-row-control']")!.className).toContain(
      "shrink-0",
    );
  });

  it("the row wraps its control under the label when narrow, and the below slot is full width", () => {
    render(
      <SettingsRow label="Label" below={<span>confirm</span>}>
        <button>c</button>
      </SettingsRow>,
    );
    const line = screen.getByRole("button").closest("[data-slot='settings-row-control']")!.parentElement!;
    expect(line.className).toContain("flex-wrap");
    expect(screen.getByText("confirm").closest("[data-slot='settings-row-below']")!.className).toContain("w-full");
  });

  function renderNav() {
    render(
      <Tabs orientation="vertical" value="general">
        <SettingsNav
          sections={[
            { id: "general", label: "General", icon: Cog6ToothIcon },
            { id: "ai-keys", label: "AI keys", icon: KeyIcon },
          ]}
        />
      </Tabs>,
    );
  }

  it("a tab is h-8 rounded-pill; selected is the sidebar pair, the rest the sidebar ink", () => {
    renderNav();
    const tab = screen.getByRole("tab", { name: "AI keys" });
    for (const c of ["h-8", "rounded-pill", "text-sidebar-ink", "hover:bg-sidebar-sel"]) {
      expect(tab.className, c).toContain(c);
    }
    // Base UI sets data-active on the selected tab; the selected look rides on it.
    for (const c of ["data-active:bg-sidebar-sel", "data-active:text-sidebar-sel-ink", "data-active:font-medium"]) {
      expect(tab.className, c).toContain(c);
    }
    // The default tab's own active/hover ink must not survive the override.
    expect(tab.className).not.toContain("data-active:text-ink-1");
    expect(tab.className).not.toContain("hover:text-ink-1");
    // The one global focus ring is unlayered; a utility opt-out would be inert there (invariants.md).
    expect(tab.className).not.toContain("outline-none");
  });

  it("the list variant is a bare column: no pill track, no border, no fill", () => {
    render(
      <Tabs orientation="vertical" value="a">
        <TabsList variant="list" aria-label="x" />
      </Tabs>,
    );
    const cls = screen.getByRole("tablist").className;
    expect(cls).toContain("flex-col");
    for (const c of ["rounded-pill", "bg-plane", "border", "p-1"]) expect(cls, c).not.toContain(c);
  });

  it("the default TabsList is unchanged: the pill track", () => {
    render(
      <Tabs value="a">
        <TabsList aria-label="x" />
      </Tabs>,
    );
    const cls = screen.getByRole("tablist").className;
    for (const c of ["rounded-pill", "bg-plane", "border", "border-line", "p-1"]) expect(cls, c).toContain(c);
  });

  it("the sources use no raw colour and none of the guards' trigger words", () => {
    for (const f of FILES) {
      const src = read(f);
      expect(src, `${f} hex`).not.toMatch(/#[0-9a-fA-F]{3,8}\b/);
      expect(src, `${f} palette`).not.toMatch(/\b(?:text|bg|border)-(?:red|green|blue|gray|slate|zinc|neutral|white|black)\b/);
      expect(src, `${f} case`).not.toContain("uppercase");
      expect(src, `${f} elevation`).not.toMatch(/\bshadow/);
      expect(src, `${f} px text`).not.toMatch(/text-\[\d+px\]/);
    }
  });
});

// @vitest-environment happy-dom
import { describe, it, expect, afterEach, vi } from "vitest";
import { render, screen, cleanup, fireEvent, act } from "@testing-library/react";
import { useState } from "react";
import { Tabs, TabsContent } from "./ui/tabs";
import SettingsNav from "./SettingsNav";
import { Cog6ToothIcon, KeyIcon, ShieldCheckIcon } from "./icons";

afterEach(cleanup);

const SECTIONS = [
  { id: "general", label: "General", icon: Cog6ToothIcon },
  { id: "ai-keys", label: "AI keys", icon: KeyIcon },
  { id: "privacy", label: "Privacy", icon: ShieldCheckIcon },
];

/** The caller owns the root (SettingsPane does, in T2); this stands in for it. */
function Harness({ initial = "general", onChange }: { initial?: string; onChange?: (v: string) => void }) {
  const [value, setValue] = useState(initial);
  return (
    <Tabs
      orientation="vertical"
      value={value}
      onValueChange={(v) => {
        setValue(String(v));
        onChange?.(String(v));
      }}
    >
      <SettingsNav sections={SECTIONS} />
      {SECTIONS.map((s) => (
        <TabsContent key={s.id} value={s.id}>
          <p>{s.label} body</p>
        </TabsContent>
      ))}
    </Tabs>
  );
}

/** Base UI moves focus in a microtask after the key, and focus is what
 *  selects (`activateOnFocus`), so a key press is awaited. */
async function press(el: Element, key: string) {
  await act(async () => {
    fireEvent.keyDown(el, { key });
  });
}

const tabs = () => screen.getAllByRole("tab");
const selectedLabel = () => tabs().find((t) => t.getAttribute("aria-selected") === "true")?.textContent;

describe("SettingsNav roles and names", () => {
  it("is a vertical tablist named Settings sections, one tab per section, in order", () => {
    render(<Harness />);
    const list = screen.getByRole("tablist", { name: "Settings sections" });
    expect(list.getAttribute("aria-orientation")).toBe("vertical");
    expect(tabs().map((t) => t.textContent)).toEqual(["General", "AI keys", "Privacy"]);
  });

  it("marks only the controlled value selected, and shows only its panel", () => {
    render(<Harness initial="privacy" />);
    expect(selectedLabel()).toBe("Privacy");
    expect(tabs().filter((t) => t.getAttribute("aria-selected") === "true")).toHaveLength(1);
    const panel = screen.getByRole("tabpanel");
    expect(panel.textContent).toBe("Privacy body");
  });

  it("names the panel by its tab", () => {
    render(<Harness />);
    expect(screen.getByRole("tabpanel", { name: "General" })).toBeTruthy();
  });

  it("asks each icon for 14px and leaves the tab's name to its label", () => {
    // The real marks scale a nominal size by their optical factor, so a
    // stub records what SettingsNav asked for.
    const Stub = ({ size }: { size?: number }) => <svg data-size={size} aria-hidden="true" />;
    render(
      <Tabs orientation="vertical" value="a">
        <SettingsNav sections={[{ id: "a", label: "Alpha", icon: Stub }]} />
      </Tabs>,
    );
    const tab = screen.getByRole("tab", { name: "Alpha" });
    expect(tab.querySelector("svg")!.getAttribute("data-size")).toBe("14");
  });
});

describe("SettingsNav keyboard (Base UI's tabs, driven under happy-dom)", async () => {
  it("makes only the selected tab a tab stop", async () => {
    render(<Harness initial="ai-keys" />);
    expect(tabs().map((t) => t.getAttribute("tabindex"))).toEqual(["-1", "0", "-1"]);
  });

  it("selects the next tab on ArrowDown, because focus activates", async () => {
    const onChange = vi.fn();
    render(<Harness onChange={onChange} />);
    tabs()[0].focus();
    await press(tabs()[0], "ArrowDown");
    expect(selectedLabel()).toBe("AI keys");
    expect(onChange).toHaveBeenLastCalledWith("ai-keys");
    expect(document.activeElement).toBe(tabs()[1]);
    expect(tabs().map((t) => t.getAttribute("tabindex"))).toEqual(["-1", "0", "-1"]);
  });

  it("selects the previous tab on ArrowUp", async () => {
    render(<Harness initial="privacy" />);
    tabs()[2].focus();
    await press(tabs()[2], "ArrowUp");
    expect(selectedLabel()).toBe("AI keys");
  });

  it("wraps from the last tab to the first on ArrowDown, and back on ArrowUp", async () => {
    render(<Harness initial="privacy" />);
    tabs()[2].focus();
    await press(tabs()[2], "ArrowDown");
    expect(selectedLabel()).toBe("General");
    await press(tabs()[0], "ArrowUp");
    expect(selectedLabel()).toBe("Privacy");
  });

  it("jumps to the first on Home and the last on End", async () => {
    render(<Harness initial="ai-keys" />);
    tabs()[1].focus();
    await press(tabs()[1], "End");
    expect(selectedLabel()).toBe("Privacy");
    await press(tabs()[2], "Home");
    expect(selectedLabel()).toBe("General");
  });

  it("selects on click", async () => {
    render(<Harness />);
    fireEvent.click(screen.getByRole("tab", { name: "Privacy" }));
    expect(selectedLabel()).toBe("Privacy");
  });
});

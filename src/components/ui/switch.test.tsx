// @vitest-environment happy-dom
import { describe, it, expect, afterEach, vi } from "vitest";
import { useState } from "react";
import { render, screen, cleanup, fireEvent } from "@testing-library/react";
import * as fs from "fs";
import * as path from "path";
import { Switch } from "./switch";

afterEach(cleanup);

function Controlled({ onChange }: { onChange?: (on: boolean) => void }) {
  const [on, setOn] = useState(false);
  return (
    <>
      <label htmlFor="s">Usage analytics</label>
      <Switch
        id="s"
        checked={on}
        onCheckedChange={(next) => {
          setOn(next);
          onChange?.(next);
        }}
      />
    </>
  );
}

describe("Switch: behaviour", () => {
  it("is a switch named by its label, off until turned on", () => {
    render(<Controlled />);
    const sw = screen.getByRole("switch", { name: "Usage analytics" });
    expect(sw.getAttribute("aria-checked")).toBe("false");
  });

  it("a click toggles aria-checked and reports the new value", () => {
    const onChange = vi.fn();
    render(<Controlled onChange={onChange} />);
    const sw = screen.getByRole("switch", { name: "Usage analytics" });
    fireEvent.click(sw);
    expect(sw.getAttribute("aria-checked")).toBe("true");
    fireEvent.click(sw);
    expect(sw.getAttribute("aria-checked")).toBe("false");
    expect(onChange.mock.calls.map((c) => c[0])).toEqual([true, false]);
  });

  it("Space toggles it from the keyboard", () => {
    const onChange = vi.fn();
    render(<Controlled onChange={onChange} />);
    const sw = screen.getByRole("switch", { name: "Usage analytics" });
    sw.focus();
    fireEvent.keyDown(sw, { key: " " });
    fireEvent.keyUp(sw, { key: " " });
    expect(sw.getAttribute("aria-checked")).toBe("true");
    expect(onChange).toHaveBeenCalledWith(true);
  });

  it("clicking its label toggles it", () => {
    render(<Controlled />);
    fireEvent.click(screen.getByText("Usage analytics"));
    expect(screen.getByRole("switch", { name: "Usage analytics" }).getAttribute("aria-checked")).toBe("true");
  });

  it("a controlled switch follows its prop, not the click", () => {
    render(<Switch checked aria-label="Fixed" onCheckedChange={() => {}} />);
    const sw = screen.getByRole("switch", { name: "Fixed" });
    expect(sw.getAttribute("aria-checked")).toBe("true");
    fireEvent.click(sw);
    expect(sw.getAttribute("aria-checked")).toBe("true");
  });
});

/* A class-contract test. happy-dom lays nothing out: every offset and bounding
   box is 0, and no token resolves to a colour, so this cannot say where the
   thumb sits, how big the track is, or whether on and off look different. It
   pins the class strings that carry that design, and that no off-token style
   slipped in. Position, tint and the focus ring go to the screenshot steps. */
describe("Switch: class contract (no layout is measured here)", () => {
  it("the track is a pill that tints on and the thumb moves on data-checked", () => {
    render(<Switch checked aria-label="x" onCheckedChange={() => {}} />);
    const track = screen.getByRole("switch");
    for (const c of ["w-9", "h-5", "border-line-2", "rounded-pill", "data-checked:gel-fill", "data-unchecked:gel-track", "cursor-pointer"]) {
      expect(track.className, c).toContain(c);
    }
    // The flat fill and the flat off ground are gone: on is the gel, off the recessed track.
    for (const c of ["bg-fill", "bg-plane-2"]) expect(track.className, c).not.toContain(c);
    const thumb = track.querySelector("[data-slot='switch-thumb']")!;
    for (const c of ["size-3.5", "ml-0.5", "pointer-events-none", "rounded-pill", "data-checked:translate-x-4", "data-checked:bg-on-fill", "data-unchecked:bg-ink-3"]) {
      expect(thumb.className, c).toContain(c);
    }
  });

  it("the gel is one shared composition: GelMeter and the switch draw through the same two utilities", () => {
    const css = fs.readFileSync(path.join(__dirname, "../../styles/index.css"), "utf8");
    expect(css).toMatch(/@utility gel-fill \{\s*background-image: var\(--gel-gloss\), var\(--gel-aqua\);/);
    expect(css).toMatch(/@utility gel-track \{\s*background: var\(--bar-track\);/);
    const meter = fs.readFileSync(path.join(__dirname, "../GelMeter.tsx"), "utf8");
    expect(meter).toContain("gel-fill");
    expect(meter).toContain("gel-track");
    expect(meter).not.toContain("var(--gel-aqua)");
    expect(meter).not.toContain("var(--bar-track)");
  });

  it("leaves the focus ring to the global rule: no outline utility, no ring", () => {
    render(<Switch aria-label="x" />);
    const cls = screen.getByRole("switch").className;
    expect(cls).not.toContain("outline");
    expect(cls).not.toMatch(/\bring/);
  });

  it("the source uses no raw colour and none of the guards' trigger words", () => {
    const src = fs.readFileSync(path.join(__dirname, "switch.tsx"), "utf8");
    expect(src).not.toMatch(/#[0-9a-fA-F]{3,8}\b/);
    expect(src).not.toMatch(/\b(?:text|bg|border)-(?:red|green|blue|gray|slate|zinc|neutral|white|black)\b/);
    expect(src).not.toMatch(/\bshadow/);
    expect(src).not.toMatch(/dark:/);
  });
});

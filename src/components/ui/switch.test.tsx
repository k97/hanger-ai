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
  it("the track is a 36x20 pill with a pointer cursor and the thumb ignores the pointer", () => {
    render(<Switch checked aria-label="x" onCheckedChange={() => {}} />);
    const track = screen.getByRole("switch");
    for (const c of ["w-9", "h-5", "rounded-pill", "cursor-pointer"]) {
      expect(track.className, c).toContain(c);
    }
    // The flat fill, the flat off ground and (2026-12-02) the gel are gone from the track: it is glass now.
    for (const c of ["bg-fill", "bg-plane-2", "gel-fill", "gel-track", "border-line-2"]) expect(track.className, c).not.toContain(c);
    const thumb = track.querySelector("[data-slot='switch-thumb']")!;
    for (const c of ["ml-0.5", "pointer-events-none", "rounded-pill"]) {
      expect(thumb.className, c).toContain(c);
    }
    // The 14px thumb's size and travel are the track's variables now, not classes on the thumb.
    for (const c of ["size-3.5", "data-checked:translate-x-4", "data-checked:bg-on-fill", "data-unchecked:bg-ink-3"]) {
      expect(thumb.className, c).not.toContain(c);
    }
  });

  it("the gel stays GelMeter's: its two utilities are unchanged and the switch no longer draws through them", () => {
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

/* L5 "Inner light" with L1's glass-bead press (Karthik, 2026-12-02; the demo is
   docs/design-ref-prototypes/2026-12-02-liquid-glass-switch-variants.html).
   CLASS AND STYLESHEET CONTRACT, NOT PAINT. happy-dom lays nothing out, runs no
   transition and resolves no token, so these read index.css and tokens.css as
   text and the components' class strings. They can say which utilities exist,
   what drives them and what they must never contain; they cannot say the glow
   sits under the thumb or that the bead reads as glass. Those are screenshot
   claims (light and dark, 26x16 and 36x20, over the sheet's glass). */
const CSS = fs.readFileSync(path.join(__dirname, "../../styles/index.css"), "utf8");
const TOKENS = fs.readFileSync(path.join(__dirname, "../../styles/tokens.css"), "utf8");

/** The body of the first `header { ... }` in CSS, braces balanced. */
function block(header: RegExp, css = CSS): string {
  const m = header.exec(css);
  if (!m) return "";
  const open = css.indexOf("{", m.index);
  let depth = 0;
  for (let i = open; i < css.length; i++) {
    if (css[i] === "{") depth++;
    else if (css[i] === "}" && --depth === 0) return css.slice(open + 1, i);
  }
  return "";
}

const SWITCH_TOKENS = [
  "--switch-glass-fill",
  "--switch-glass-sheen",
  "--switch-glass-rim",
  "--switch-glow-core",
  "--switch-glow-mid",
  "--switch-glow-deep",
  "--switch-thumb",
  "--switch-thumb-lens",
  "--switch-thumb-rim",
  "--switch-thumb-sheen",
];

describe("Switch: the glass tokens", () => {
  const [light, dark] = TOKENS.split(/^\.dark\s*\{/m);
  it("every glass colour is declared in light and in dark, each with a comment on its line", () => {
    expect(dark).toBeDefined();
    for (const t of SWITCH_TOKENS) {
      for (const [name, half] of [["light", light], ["dark", dark]] as const) {
        const line = half.split("\n").find((l) => l.trim().startsWith(`${t}:`));
        expect(line, `${t} in ${name}`).toBeDefined();
        expect(line, `${t} in ${name} carries a comment`).toContain("/*");
      }
    }
  });

  it("the two blur radii are declared once, in the shared block", () => {
    expect(light).toMatch(/--switch-blur:\s*\d+px/);
    expect(light).toMatch(/--switch-lens-blur:\s*\d+px/);
  });
});

describe("Switch: the stylesheet's two utilities", () => {
  const track = block(/@utility glass-switch\s*\{/);
  const thumb = block(/@utility glass-switch-thumb\s*\{/);

  it("one animated number, registered, drives the glow and the thumb together", () => {
    for (const name of ["--sw-p", "--sw-press"]) {
      const reg = block(new RegExp(`@property ${name}\\s*\\{`));
      expect(reg, name).toMatch(/syntax:\s*"<number>"/);
      expect(reg, name).toMatch(/inherits:\s*true/);
    }
    expect(track).not.toBe("");
    // Transitioned on the track only, with the one spring and the two existing beats.
    expect(track).toMatch(/transition:[^;]*--sw-p var\(--dur-hover\) var\(--spring\)/);
    expect(track).toMatch(/transition:[^;]*--sw-press var\(--dur-press\) var\(--spring\)/);
    // The glow's centre and strength read the same number the thumb's translate reads.
    const glow = block(/&::before\s*\{/, track);
    expect(glow).toMatch(/radial-gradient\([^;]*var\(--sw-p\)/);
    expect(glow).toMatch(/opacity:[^;]*var\(--sw-p\)/);
    expect(thumb).toMatch(/translate:[^;]*var\(--sw-p\)/);
    // The thumb has no transition of its own on position or size: it would smear against the number.
    expect(thumb.split(/\n\s*:is\(/)[0]).not.toMatch(/transition:[^;]*(translate|transform|width)/);
  });

  it("the thumb stretches 1.5x and gives the travel back, so the bead stays inside the track", () => {
    expect(thumb).toMatch(/width:\s*calc\(var\(--sw-thumb\) \* \(1 \+ var\(--sw-press\) \* 0\.5\)\)/);
    expect(thumb).toMatch(/translate:\s*calc\(var\(--sw-p\) \* \(var\(--sw-travel\) - var\(--sw-thumb\) \* 0\.5 \* var\(--sw-press\)\)\)/);
  });

  it("answers the pointer-down (:active) on the track itself and on an enclosing enabled button, never a disabled one", () => {
    expect(track).toMatch(/&:active:not\(\[data-disabled\]\)/);
    // :is() so the nested selector opens with a symbol (Safari before 17.2 drops one that opens with `button`).
    expect(track).toMatch(/:is\(button:active:not\(:disabled\)\) &/);
    expect(track).toMatch(/--sw-press:\s*1/);
    expect(thumb).toMatch(/:active:not\(\[data-disabled\]\)/);
    expect(thumb).toMatch(/button:active:not\(:disabled\) \.glass-switch/);
    expect(thumb).toMatch(/background-color:\s*var\(--switch-thumb-lens\)/);
  });

  it("blurs the backdrop on the track and on the pressed thumb only", () => {
    expect(track).toMatch(/backdrop-filter:\s*blur\(var\(--switch-blur\)\)/);
    const restingThumb = thumb.split(/\n\s*:is\(/)[0];
    expect(restingThumb).not.toMatch(/backdrop-filter/);
    expect(thumb).toMatch(/backdrop-filter:\s*blur\(var\(--switch-lens-blur\)\)/);
  });

  it("reduced transparency: a solid token fill and no blur; the pressed bead keeps its rest fill", () => {
    const reduced = block(/@media \(prefers-reduced-transparency: reduce\)\s*\{/, track);
    expect(reduced).toMatch(/background-color:\s*var\(--plane-2\)/);
    expect(reduced).toMatch(/backdrop-filter:\s*none/);
    const reducedThumb = block(/@media \(prefers-reduced-transparency: reduce\)\s*\{/, thumb);
    expect(reducedThumb).toMatch(/background-color:\s*var\(--switch-thumb\)/);
    expect(reducedThumb).toMatch(/backdrop-filter:\s*none/);
  });

  it("is tokens and background layers only: no shadow, no raw colour, nothing !important", () => {
    for (const [name, body] of [["track", track], ["thumb", thumb]] as const) {
      expect(body, name).not.toBe("");
      expect(body, name).not.toMatch(/box-shadow|drop-shadow/);
      expect(body, name).not.toMatch(/#[0-9a-fA-F]{3,8}\b|rgba?\(/);
      expect(body, name).not.toContain("!important");
    }
  });

  it("the file's reduced-motion rule still reaches the track, its glow and the thumb", () => {
    const reduced = block(/@media \(prefers-reduced-motion: reduce\)\s*\{/);
    expect(reduced).toMatch(/\*,\s*\*::before,\s*\*::after/);
    expect(reduced).toMatch(/transition:\s*none\s*!important/);
  });

  it("disabled is not a stylesheet rule: grayscale comes from the caller's state, so a pending request never flashes it", () => {
    expect(track + thumb).not.toMatch(/grayscale/);
  });
});

describe("Switch: the glass switch's markup", () => {
  it("the root and thumb draw through the two utilities, with the 36x20 geometry as variables", () => {
    render(<Switch checked aria-label="x" onCheckedChange={() => {}} />);
    const track = screen.getByRole("switch");
    for (const c of ["glass-switch", "w-9", "h-5", "border", "[--sw-thumb:14px]", "[--sw-travel:16px]", "data-checked:[--sw-p:1]"]) {
      expect(track.className.split(/\s+/), c).toContain(c);
    }
    const thumb = track.querySelector("[data-slot='switch-thumb']")!;
    for (const c of ["glass-switch-thumb", "ml-0.5", "rounded-pill", "pointer-events-none"]) {
      expect(thumb.className.split(/\s+/), c).toContain(c);
    }
    // One animated number: the thumb carries no transform or transition class of its own.
    expect(thumb.className).not.toMatch(/translate-x|transition/);
  });

  it("the source draws no gel: that stays GelMeter's", () => {
    const src = fs.readFileSync(path.join(__dirname, "switch.tsx"), "utf8");
    expect(src).not.toMatch(/gel-fill|gel-track/);
  });
});

describe("Switch: disabled goes grayscale and dims; enabled does not", () => {
  it("a disabled switch carries Base UI's data-disabled and the grayscale and dim classes that read it", () => {
    render(<Switch disabled aria-label="x" />);
    const sw = screen.getByRole("switch");
    expect(sw.hasAttribute("data-disabled")).toBe(true);
    for (const c of ["data-disabled:grayscale", "data-disabled:opacity-50", "data-disabled:cursor-default"]) {
      expect(sw.className.split(/\s+/), c).toContain(c);
    }
  });

  it("an enabled switch has no data-disabled, so none of those classes applies", () => {
    render(<Switch aria-label="x" />);
    expect(screen.getByRole("switch").hasAttribute("data-disabled")).toBe(false);
  });

  it("a disabled switch does not toggle", () => {
    const onChange = vi.fn();
    render(<Switch disabled aria-label="x" onCheckedChange={onChange} />);
    fireEvent.click(screen.getByRole("switch"));
    expect(onChange).not.toHaveBeenCalled();
  });
});

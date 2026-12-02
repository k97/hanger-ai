import { describe, expect, it } from "vitest";
import fs from "fs";
import path from "path";

/**
 * The Ask bar's send button is the full gel, and the owner may swap it. Karthik chose "G1, Accent gel"
 * (docs/design-ref-prototypes/2026-12-02-model-picker-variants.html, "Send, full gel") knowing a white arrow on the aqua
 * misses 3:1, with "G3, Neutral ink gel" as the fallback. So the material has to stay swappable by editing tokens, not by
 * hunting classes. happy-dom paints nothing: this reads the two stylesheets as text, which is all a stylesheet test can do,
 * and says nothing about how the button looks.
 */
const read = (rel: string) => fs.readFileSync(path.resolve(__dirname, "..", rel), "utf8");
const css = read("styles/index.css");
// Comments carry the G3 swap as prose, so declarations are read with them stripped.
const tokens = read("styles/tokens.css").replace(/\/\*[\s\S]*?\*\//g, "");

/** The body of `@utility gel-send { ... }`, braces balanced. */
function utility(): string {
  const at = css.indexOf("@utility gel-send");
  if (at < 0) return "";
  let depth = 0;
  for (let i = css.indexOf("{", at); i < css.length; i++) {
    if (css[i] === "{") depth++;
    if (css[i] === "}" && --depth === 0) return css.slice(at, i + 1);
  }
  return "";
}

describe("the send button's gel", () => {
  const body = utility();

  it("is one utility, and it exists", () => {
    expect(body).not.toBe("");
    expect(css.match(/@utility gel-send\b/g)).toHaveLength(1);
  });

  it("takes its fill and its arrow from two tokens, and its edge and underglow from two more", () => {
    for (const t of ["--send-fill", "--send-arrow", "--send-edge", "--send-glow"]) expect(body, t).toContain(`var(${t})`);
  });

  it("holds no colour of its own: the gloss and rim are tokens, and no literal is painted", () => {
    expect(body).toContain("var(--gel-gloss)");
    expect(body).toContain("var(--glass-edge-side)");
    expect(body).not.toMatch(/#[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\(/);
  });

  it("casts nothing: the depth is background layers and one blurred shape", () => {
    expect(body).not.toMatch(/box-shadow|drop-shadow/);
  });

  it("answers the pointer on the Switch's own timings", () => {
    for (const t of ["--dur-hover", "--dur-press", "--spring"]) expect(body, t).toContain(`var(${t})`);
  });

  it("greys out disabled and aria-disabled alike (Stop uses the attribute), and never lifts or presses a disabled one", () => {
    // The rule that greys it, not just a mention: `:not(...)` on hover and press names both selectors without greying anything.
    expect(body).toMatch(/&:is\(:disabled, \[aria-disabled="true"\]\)\s*\{[^}]*grayscale\(1\)/);
    const rules = body.match(/&:(hover|active)[^{]*\{/g) ?? [];
    expect(rules.length).toBeGreaterThanOrEqual(2);
    for (const r of rules) expect(r, r).toMatch(/:not\(:is\(:disabled, \[aria-disabled="true"\]\)\)|:not\(:disabled\)/);
  });
});

describe("the send tokens", () => {
  const dark = tokens.indexOf("\n.dark");
  const light = tokens.slice(0, dark);
  const night = tokens.slice(dark);

  it("are declared once in each theme, so the Design page's scoped themes resolve them against their own gel", () => {
    for (const t of ["--send-fill", "--send-arrow", "--send-edge", "--send-glow"]) {
      expect(light.match(new RegExp(`${t}:`, "g")), `${t} in light`).toHaveLength(1);
      expect(night.match(new RegExp(`${t}:`, "g")), `${t} in dark`).toHaveLength(1);
    }
  });

  it("are G1 as drawn: the aqua gel, its lit edge and underglow, and the Switch bead's white for the arrow", () => {
    const value = (section: string, t: string) => section.match(new RegExp(`${t}:\\s*([^;]+);`))?.[1].trim();
    for (const section of [light, night]) {
      expect(value(section, "--send-fill")).toBe("var(--gel-aqua)");
      expect(value(section, "--send-edge")).toBe("var(--switch-glow-deep)");
      expect(value(section, "--send-arrow")).toBe("var(--switch-thumb)");
      expect(value(section, "--send-glow")).toBe("var(--switch-glow-mid)");
    }
  });
});

import { describe, it, expect } from "vitest";
import * as fs from "fs";
import * as path from "path";

// The shimmer is the "Working" line's moving highlight (docs/plans/2026-12-01-ask-streaming-and-ai-elements.md,
// T1.1). happy-dom paints nothing and runs no animation, so what this can pin is the stylesheet's class contract:
// the utility exists, its keyframes resolve, it moves only a property that needs no layout, it uses tokens, and the
// file's reduced-motion rule reaches it. That it actually moves, and reads well in both themes, is a screenshot claim.

const CSS = fs.readFileSync(path.resolve(__dirname, "../styles/index.css"), "utf-8");
const SRC = path.resolve(__dirname, "..");

/** The body of `@rule name { ... }`, braces balanced. */
function block(header: RegExp): string {
  const m = header.exec(CSS);
  if (!m) return "";
  let depth = 0;
  for (let i = CSS.indexOf("{", m.index); i < CSS.length; i++) {
    if (CSS[i] === "{") depth++;
    else if (CSS[i] === "}" && --depth === 0) return CSS.slice(CSS.indexOf("{", m.index) + 1, i);
  }
  return "";
}

describe("the shimmer utility", () => {
  const utility = block(/@utility animate-shimmer\s*\{/);
  const keyframes = block(/@keyframes hanger-shimmer\s*\{/);

  it("exists, and names keyframes that exist", () => {
    expect(utility).not.toBe("");
    expect(utility).toContain("hanger-shimmer");
    expect(keyframes).not.toBe("");
  });

  it("moves background-position and nothing that triggers layout", () => {
    expect(keyframes).toMatch(/background-position/);
    expect(keyframes).not.toMatch(/\b(width|height|top|left|margin|padding|font-size)\s*:/);
  });

  it("is made of tokens: no hex colour and no rgb() in it", () => {
    expect(utility + keyframes).not.toMatch(/#[0-9a-fA-F]{3,8}\b|rgba?\(/);
    expect(utility).toMatch(/var\(--color-ink-/);
  });

  it("is killed by the file's reduced-motion rule, and no rule re-enables it", () => {
    const reduced = block(/@media \(prefers-reduced-motion: reduce\)\s*\{/);
    expect(reduced).toMatch(/animation:\s*none\s*!important/);
    expect(reduced).toMatch(/\*/);
    // The rule is global, so the utility must not set `animation` with !important or sit inside another media query.
    expect(utility).not.toMatch(/!important/);
  });

  it("is the class the steps header applies to a live run, and only a live run", () => {
    const src = fs.readFileSync(path.join(SRC, "components/AskSteps.tsx"), "utf-8");
    expect(src).toMatch(/live && "animate-shimmer"|live \? "animate-shimmer"/);
  });
});

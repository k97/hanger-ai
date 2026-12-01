import { describe, it, expect } from "vitest";
import * as fs from "fs";
import * as path from "path";

// The Ask bar's caret (T2b.12 of docs/plans/2026-12-01-ask-streaming-and-ai-elements.md). happy-dom paints nothing and runs
// no animation, so this pins the stylesheet's class contract only: the utility exists, its keyframes resolve, it changes
// opacity and nothing that moves layout, it holds no colour of its own, and the file's reduced-motion rule reaches it. That it
// blinks, and that it stays a steady bar under reduced motion, is a screenshot claim.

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

describe("the caret utility", () => {
  const utility = block(/@utility animate-caret\s*\{/);
  const keyframes = block(/@keyframes hanger-caret\s*\{/);

  it("exists, and names keyframes that exist", () => {
    expect(utility).not.toBe("");
    expect(utility).toContain("hanger-caret");
    expect(keyframes).not.toBe("");
  });

  it("changes opacity and nothing that triggers layout, and starts fully drawn", () => {
    expect(keyframes).toMatch(/opacity/);
    expect(keyframes).not.toMatch(/\b(width|height|top|left|margin|padding|font-size|transform)\s*:/);
    // The first frame is opaque, and so is the element at rest: reduced motion removes the animation and leaves it as drawn.
    expect(/(?:0%|from)[^{]*\{[^}]*opacity:\s*1/.test(keyframes)).toBe(true);
    expect(utility).not.toMatch(/opacity/);
  });

  it("takes its colour from the class that draws it, so it holds no colour here", () => {
    expect(utility + keyframes).not.toMatch(/#[0-9a-fA-F]{3,8}\b|rgba?\(|var\(--/);
  });

  it("is killed by the file's reduced-motion rule, and no rule re-enables it", () => {
    const reduced = block(/@media \(prefers-reduced-motion: reduce\)\s*\{/);
    expect(reduced).toMatch(/animation:\s*none\s*!important/);
    expect(utility).not.toMatch(/!important/);
  });

  it("is applied by the caret, a hidden mark that holds no text", () => {
    const src = fs.readFileSync(path.join(SRC, "components/AskBarView.tsx"), "utf-8");
    const caret = /const Caret = \(\) => <span([^>]*)\/>;/.exec(src);
    expect(caret).not.toBeNull();
    expect(caret![1]).toContain("animate-caret");
    expect(caret![1]).toContain('aria-hidden="true"');
  });
});

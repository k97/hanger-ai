/** Frame s11 (2026-12-01): with the sidebar and inspector open the middle column is 368px and the list
 *  viewport (a MessageScroller viewport, a tab stop by default) is wider than it, so its focus ring, drawn
 *  2px OUTSIDE the box, lost its right edge to the column's clip and read as two white lines across the
 *  column. The ring stays the global one; the list viewports draw it inset. A CSS-text guard, after
 *  capsule_tokens.test.ts and ask_clearance.test.tsx: happy-dom cannot paint a ring or clip one, so what
 *  it shows on screen is a capture's to say. */
import { describe, it, expect } from "vitest";
import fs from "fs";
import path from "path";

const read = (rel: string) => fs.readFileSync(path.resolve(__dirname, "..", rel), "utf-8");
const css = read("styles/index.css");

describe("the list viewports' focus ring", () => {
  const rule = /\[data-list-viewport\]:focus-visible\s*\{([^}]*)\}/.exec(css);

  it("is inset by an override of the global ring that keeps the global ring itself", () => {
    expect(rule, "no [data-list-viewport]:focus-visible rule").not.toBeNull();
    expect(rule![1]).toMatch(/outline-offset:\s*-2px/);
    const global = /\n:focus-visible\s*\{([^}]*)\}/.exec(css);
    expect(global![1]).toMatch(/outline:\s*2px solid var\(--ink-1\)/);
    expect(global![1]).toMatch(/outline-offset:\s*2px/);
  });

  it("sits unlayered, after the global rule, so a utility cannot undo it and it wins by order", () => {
    const at = rule!.index;
    const depth = [...css.slice(0, at)].reduce((d, c) => d + (c === "{" ? 1 : c === "}" ? -1 : 0), 0);
    expect(depth).toBe(0);
    expect(at).toBeGreaterThan(css.indexOf("\n:focus-visible {"));
  });

  it.each(["components/ProfilePane.tsx", "components/RepoPane.tsx", "components/DesignSystemPane.tsx"])(
    "%s's MessageScroller viewport carries the attribute",
    (file) => {
      const m = /<MessageScroller\.Viewport([^>]*)>/.exec(read(file));
      expect(m, file).not.toBeNull();
      expect(m![1]).toContain("data-list-viewport");
    }
  );
});

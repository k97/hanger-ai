import { describe, it, expect } from "vitest";
import * as fs from "fs";
import * as path from "path";

// The inspector body's scrollbar draws over the content and takes no layout
// width (Karthik, 2026-12-02: "make the scrollbar absolute position rather
// than taking up space"). It used to be a custom 6px ::-webkit-scrollbar,
// which WebKit always draws as a classic bar that reserves its width, in
// both macOS scrollbar modes; measured in the running app 2026-12-02,
// offsetWidth - clientWidth was 6 with it and 0 with the native bar hidden
// (index.css, `scroll-overlay`). `OverlayThumb` draws the thumb in its place.
//
// Everything below is a class and markup contract, not a layout proof:
// happy-dom lays nothing out, so that the bar really takes no width, and
// where the thumb lands, were measured in the running app (see the commit
// that landed this).
//
// This file scans the four inspector components that share the bare scroll
// container shape, rather than pinning today's four call sites as a fixed
// list: a future bare `overflow-y-auto` added to one of these files without
// the utility fails this test. The scan is intentionally NOT run over the
// whole of src/components: other scrollers keep `scroll-thin` and their own
// insets, and nothing in a plain text scan can tell "by design" from "by
// omission" across the whole component tree.
const INSPECTOR_FILES = [
  "AssetDetail.tsx",
  "ReviewInspector.tsx",
  "LinkPanel.tsx",
  "McpServerDetail.tsx",
];

const COMPONENTS_DIR = path.resolve(__dirname, "../components");

function classNamesContaining(source: string, needle: string): string[] {
  const matches = source.match(/className="([^"]*)"/g) ?? [];
  return matches
    .map((m) => m.slice('className="'.length, -1))
    .filter((cls) => cls.split(/\s+/).includes(needle));
}

describe("scroll-overlay is declared", () => {
  const css = fs.readFileSync(path.resolve(__dirname, "../styles/index.css"), "utf-8");
  // Up to the first line-initial "}": the nested ::-webkit-scrollbar rule
  // closes on an indented "  }", so the first unindented "}" is the outer one.
  const body = css.match(/@utility scroll-overlay \{([\s\S]*?)\n\}/)?.[1] ?? "";

  it("exists in index.css", () => {
    expect(body, "@utility scroll-overlay not found in index.css").not.toBe("");
  });

  it("hides the native bar in both engines", () => {
    expect(body).toMatch(/scrollbar-width:\s*none;/);
    expect(body).toMatch(/&::-webkit-scrollbar\s*\{[^}]*display:\s*none;[^}]*\}/);
  });

  it("keeps the 6px each side the old bar's gutter held, as plain padding", () => {
    expect(body).toMatch(/padding-inline:\s*6px;/);
    expect(body).not.toMatch(/scrollbar-gutter/);
  });

  it("the retired gutter utility is gone", () => {
    expect(css).not.toMatch(/@utility scroll-gutter-stable/);
  });
});

describe("OverlayThumb draws from tokens and takes no pointer", () => {
  const source = fs.readFileSync(path.join(COMPONENTS_DIR, "OverlayThumb.tsx"), "utf-8");

  it("is out of the pointer's way and hidden from assistive tech", () => {
    expect(source).toMatch(/pointer-events-none/);
    expect(source).toMatch(/aria-hidden="true"/);
  });

  it("is a zero-height sticky host, so it adds no layout", () => {
    expect(source).toMatch(/sticky top-0 h-0/);
  });

  it("takes its colour, radius and fade from tokens", () => {
    expect(source).toMatch(/bg-line-2/);
    expect(source).toMatch(/rounded-pill/);
    expect(source).toMatch(/duration-hover/);
    expect(source).not.toMatch(/#[0-9a-fA-F]{3,8}\b/);
  });
});

describe("every bare overflow-y-auto scroll container in the inspector is an overlay scroller", () => {
  for (const file of INSPECTOR_FILES) {
    it(`${file}`, () => {
      const source = fs.readFileSync(path.join(COMPONENTS_DIR, file), "utf-8");
      const scrollers = classNamesContaining(source, "overflow-y-auto");
      // A file that stops being a scroll container entirely is not this
      // test's concern, but a file with zero matches here would silently
      // stop guarding anything: fail loudly instead of passing vacuously.
      expect(scrollers.length, `${file}: expected at least one overflow-y-auto container`).toBeGreaterThan(0);
      for (const cls of scrollers) {
        expect(
          cls.split(/\s+/),
          `${file}: found "overflow-y-auto" without "scroll-overlay" in className="${cls}"`
        ).toContain("scroll-overlay");
        expect(cls.split(/\s+/), `${file}: "scroll-thin" would draw a classic bar`).not.toContain("scroll-thin");
      }
      // The thumb is the scroller's first child; one per scroller.
      expect(
        (source.match(/<OverlayThumb \/>/g) ?? []).length,
        `${file}: each scroller needs one <OverlayThumb />`
      ).toBe(scrollers.length);
    });
  }
});

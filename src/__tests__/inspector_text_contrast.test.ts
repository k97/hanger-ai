/** Text that sits on the inspector's bare shell ground (no card under it): the caption under a title, the amber
 *  warning line, the 12px secondary labels. The ground is --sidebar, a translucent tint over the window's
 *  vibrancy, so what the ink sits on moves with the desktop behind the window. The fourth capture pass measured
 *  3.12:1 for the amber line and 3.16:1 for grey captions in light, 4.15:1 for captions in dark.
 *
 *  `.inspector-on-shell` re-points --color-ink-2, --color-ink-3 and --color-state-warning at the `-shell` tokens
 *  (it has to re-point the --color-* names: `@theme` registers them on :root, where `var(--ink-3)` is already
 *  substituted, so moving --ink-3 itself below :root changes nothing). The rest of the app keeps its tokens.
 *
 *  Token arithmetic only: happy-dom blends and paints nothing. How the lines read over a real desktop is a capture. */
import { describe, expect, it } from "vitest";
import fs from "fs";
import path from "path";

const src = (rel: string) => fs.readFileSync(path.resolve(__dirname, "..", rel), "utf-8");
const css = src("styles/index.css");
const tokens = src("styles/tokens.css");
const [light, dark] = tokens.split(/^\.dark\b/m);
const THEMES = { light, dark } as const;

const lin = (c: number) => ((c /= 255) <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const lum = (c: number[]) => 0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2]);
const ratio = (a: number[], b: number[]) => {
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};
const hex = (block: string, name: string) => {
  const m = new RegExp(`--${name}:\\s*#([0-9a-f]{6})`, "i").exec(block);
  expect(m, `--${name}`).not.toBeNull();
  return [0, 2, 4].map((i) => parseInt(m![1].slice(i, i + 2), 16));
};
const rgba = (block: string, name: string) => {
  const m = new RegExp(`--${name}:\\s*rgba\\((\\d+),\\s*(\\d+),\\s*(\\d+),\\s*([\\d.]+)\\)`).exec(block);
  expect(m, `--${name}`).not.toBeNull();
  return { rgb: [+m![1], +m![2], +m![3]], a: +m![4] };
};
const over = (fg: { rgb: number[]; a: number }, bg: number[]) => fg.rgb.map((c, i) => fg.a * c + (1 - fg.a) * bg[i]);

// The desktop behind the window. 64 is the one the fourth pass measured (a ground of 188 in light and 44 in dark
// back-solves to a backdrop of 67-69); 192 is a pale desktop, the worst for dark's light ink. A pure black or pure
// white desktop is not tested: over black no light ink holds 4.5:1 on a .65 tint without going near-black.
// 41 is the 2026-12-01 pass's: the light inspector's rendered ground was rgb(178), which through the .65 tint back-solves to a
// backdrop of 41, darker than the 64 above — the earlier tokens held 4.5:1 at 64 and measured 4.18 (ink-3) and 4.31 (amber) there.
const REALISTIC = [41, 64, 128, 192];
const INKS = ["ink-2-shell", "ink-3-shell", "state-warning-shell"] as const;

describe("the inspector's own text tokens", () => {
  it("are scoped to .inspector-on-shell by re-pointing the --color-* names, so nothing else in the app moves", () => {
    const rule = /\.inspector-on-shell\s*\{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(rule).toMatch(/--color-ink-2:\s*var\(--ink-2-shell\)/);
    expect(rule).toMatch(/--color-ink-3:\s*var\(--ink-3-shell\)/);
    expect(rule).toMatch(/--color-state-warning:\s*var\(--state-warning-shell\)/);
    for (const [theme, block] of Object.entries(THEMES)) for (const t of INKS) expect(block, `${theme} --${t}`).toMatch(new RegExp(`--${t}:`));
    // The :root tokens are the app's and keep their values (the shell ones sit beside them, not over them).
    expect(hex(light, "ink-3")).toEqual([0x63, 0x63, 0x63]);
    expect(hex(dark, "ink-3")).toEqual([0x8c, 0x8c, 0x8c]);
  });

  const value = (block: string, name: string) => {
    const m = new RegExp(`--${name}:\\s*(#[0-9a-f]{6}|var\\(--[a-z-]+\\))`, "i").exec(block);
    expect(m, `--${name}`).not.toBeNull();
    const v = m![1];
    return v.startsWith("var(") ? hex(block, v.slice(6, -1)) : hex(block, name);
  };

  for (const [theme, block] of Object.entries(THEMES)) {
    it(`${theme}: ink-2, ink-3 and the warning hold 4.5:1 on the shell ground over a 64, 128 or 192 desktop, and on the card over it`, () => {
      const shell = rgba(block, "sidebar");
      const card = rgba(block, "card-shell");
      for (const t of INKS) {
        const ink = value(block, t);
        for (const b of REALISTIC) {
          const ground = over(shell, [b, b, b]);
          expect(ratio(ink, ground), `${theme} ${t} on the ground over ${b}`).toBeGreaterThanOrEqual(4.5);
          expect(ratio(ink, over(card, ground)), `${theme} ${t} on the card over ${b}`).toBeGreaterThanOrEqual(4.5);
        }
      }
    });

    it(`${theme}: the unmoved tokens fail that check on the ground, so the re-point is what holds it`, () => {
      const shell = rgba(block, "sidebar");
      for (const t of ["ink-3", "state-warning"]) {
        const worst = Math.min(...REALISTIC.map((b) => ratio(hex(block, t), over(shell, [b, b, b]))));
        // dark's amber already passes; the other three are the capture's findings.
        if (theme === "dark" && t === "state-warning") expect(worst).toBeGreaterThanOrEqual(4.5);
        else expect(worst, `${theme} ${t}`).toBeLessThan(4.5);
      }
    });
  }

  it("keep the ink hierarchy: ink-2 is further from the ground than ink-3 in both themes", () => {
    for (const block of Object.values(THEMES)) {
      const ground = over(rgba(block, "sidebar"), [128, 128, 128]);
      expect(ratio(value(block, "ink-2-shell"), ground)).toBeGreaterThan(ratio(value(block, "ink-3-shell"), ground));
    }
  });
});

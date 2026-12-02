# Ask composer restyle: popover model picker (variant A) and the full-gel send button (G1)

Branch `k97/ask-composer-gel`, 2026-12-02. Frontend only; nothing under `src-tauri/` changed. I could not see the running app: nothing below claims it looks right.

## What was built

| Commit | What |
|---|---|
| `5d3d3c47` | Red tests: the picker contract (rewritten `AskBarView.models.test.tsx`), the chip and Send placement and the gel button (`AskBarView.composer.test.tsx`), the bar leaving Esc and a press inside the picker alone (`AskBar.test.tsx`), and `gel_send_contract.test.ts` (reads `index.css` and `tokens.css`). README test count regenerated in the same commit. |
| `84bb2ad5` | `ModelPicker.tsx`: a `ui/popover` + cmdk list in place of the Base UI menu. 420px dialog, opens upward from the chip's right edge (`align="end"`), `max-h-[min(360px,var(--available-height))]`, same collision padding as before. Left rail (All, then one mark per keyed vendor), "Search models" field, Auto first with "Uses {model}", models grouped under vendor labels in All, check on the current model. `ui/popover.tsx` passes `collisionPadding` through. `noMatchesLine` in `agentCopy.ts` is now the one copy of the palette's no-match line (`SearchPalette.tsx` uses it). `AskBar.tsx`: `[data-model-picker]` added to `KEEP_OPEN` and `OWNS_ESC`. Chip: `h-8`, `rowProseClass`, borderless. |
| `b3172d9b` | `AskBarView.tsx`: footer is one `ml-auto` group, chip then Send/Stop. `gel-send` utility in `index.css` and four tokens `--send-fill`, `--send-edge`, `--send-arrow`, `--send-glow` in `tokens.css` (both themes). Send/Stop are 28px (`size-7`), arrow 14, stop square 12. |
| `989d64c7` | Design system page: `ModelPicker` specimen note rewritten, new `SendButton · gel-send` specimen (rest, disabled, running). `DESIGN.md`: the Ask bar paragraph, the Esc/press-outside sentence and the token table. (Prefixed `feat`, not `docs`, because it carries `DesignSystemPane.tsx`.) |

Everything the old picker did is kept and has a test: skeleton rows, the failed line (stored model stays the one row), the empty line, the no-key line plus Open Settings, `onOpen` on every open (new test: second open), `onPick`, `onAuto`, the checked row scrolled to the middle on open, `finalFocus` to the field, the stored model winning the check, the chip labels (Select model / Auto / mark + model).

Keyboard (cmdk): the search field takes focus on open and keeps it; ↑/↓ move the highlight, Enter picks it, typing filters. The highlight opens on the checked row and lands on the first match as the text changes. Esc closes the popover and leaves the bar open.

Check attribute: a cmdk row is `role="option"` and cmdk spends `aria-selected` on the highlight, so the check is **`aria-checked`**, and tests read that. The highlight is cmdk's `data-selected`.

## Gates (run from the worktree root, on the committed tree, `git status` clean)

| Gate | Result |
|---|---|
| `npx vitest run` | exit 0, 324 test files, 3691 tests passed (the same figures on two consecutive runs) |
| `~/.bun/bin/bunx tsc --noEmit` | exit 0 |
| `gitleaks detect --source .` | exit 0, no leaks found (2952 commits) |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | exit 0, no leaks found |
| `cargo test` | not run: no `src-tauri` change |

Two full runs before the report commit were green. A third full run, after it, went red in two Design-page tests, `icon_rail.test.tsx` ("a dev-build entry beside Settings") and `window_chrome_sheet.test.tsx` ("design: the sheet leads with the corner"), 2 failed of 3691. Both files alone: exit 0, 37 passed. The full suite rerun on the same tree: exit 0, 324 files, 3691 tests. That is the known load-only flake the brief names, but this branch adds a specimen to that page, so watch whether it fires more often; I did not measure a rate. README tests figure regenerated (`readmeCounts.ts`) in `5d3d3c47`, the one commit that added a test file.

### Planted-mutation checks (reverted by inverse edit, files verified restored)

| Plant | Result |
|---|---|
| `[data-model-picker]` removed from `OWNS_ESC` | first version of my Esc tests stayed green (vacuous: closing the picker refocuses the field, which reopens the card). Rewrote them to read that the bar did not `preventDefault` the Esc; now the no-key Esc test fails under the plant. |
| `[data-model-picker]` removed from `KEEP_OPEN` | "does not collapse on a press inside the picker's portal" fails. |
| `aria-disabled` dropped from the gel's disabled rule | first version of `gel_send_contract` stayed green (the `:not(...)` rules still named the attribute). Strengthened to match the greying rule itself; now fails. |
| literal colour in the gel's underglow | two contract tests fail. |
| `--send-arrow` removed from the dark block | two token tests fail. |

Not mutation-checked: the rail, search and key tests (they were written red first and failed for the right reasons against the old picker), and the composer's placement tests.

## Contrast of G1's arrow on the real tokens

Script: `/private/tmp/claude-501/-Users-karthik-orca-workspaces-hanger-ai-ask-composer-gel/41b4e48a-36c8-414c-82a9-56e7ef665e74/scratchpad/send-contrast.mjs` (source in the appendix). It parses `tokens.css`, samples the arrow's span (25% to 75% of the disc), composites `--gel-gloss` over the fill gradient, then the arrow at its own alpha, and takes the WCAG 2.x ratio.

```
light: G1 white arrow (--switch-thumb) on aqua centre 1.95  worst 1.39
light: G1 black arrow (#000) on aqua          centre 10.26  worst 7.70
light: G3 --on-fill arrow on --fill gel       centre 13.76  worst 3.95
dark: G1 white arrow (--switch-thumb) on aqua centre 2.28  worst 1.66
dark: G1 black arrow (#000) on aqua          centre 8.72  worst 5.48
dark: G3 --on-fill arrow on --fill gel       centre 17.86  worst 14.36
```

G1 as built matches the prototype exactly (1.95 / 1.39 light, 2.28 / 1.66 dark): **below 3:1 in both themes, built anyway as the owner chose.** It is a finding, not fixed. The prototype's figures for the alternatives differ from mine at the worst point only: black arrow worst 8.04 light / 6.41 dark there, 7.70 / 5.48 here; G3 dark worst 16.23 there, 14.36 here. Centre values agree. I changed the sampling grid (2 to 100 points) and the worst values do not move, so the prototype sampled the span differently; I have not tuned mine to match.

The swap is one place, `tokens.css` (both theme blocks, comment at the block): G3 is `--send-fill: var(--fill); --send-edge: var(--fill); --send-arrow: var(--on-fill); --send-glow: transparent`. A dark arrow is `--send-arrow: var(--ink-1)`. The utility reads only those four, plus `--gel-gloss` and `--glass-edge-side`.

## Values I chose myself

- Popover alignment `end` (the chip is now at the right edge); `sideOffset` 6 and the collision padding (`top: 44`) unchanged from the menu.
- With one keyed vendor: no rail and no vendor heading (the prototype says that case is not drawn). With no key: a narrow `w-72 p-1` panel holding the line and an Open Settings button, no rail, no search.
- Search matches an id or the vendor's name, case-insensitive; Auto shows when the text is empty or a substring of "auto" (the prototype's rule). Failed, empty and loading lines show regardless of the text, as in the prototype.
- Highlight opens on the checked row (Auto when Auto is chosen) and moves to the first visible row as the text or the rail changes. The prototype has no keyboard at all.
- Rail pick and search start over on every open (the panel mounts only while open).
- Rail marks 16px (the prototype's), check mark 12 (see below), chip `px-2`, chevron 12, 4px between chip and Send (`gap-1`).
- The search input's ground is `bg-page` (the same ground as the popup), not `bg-transparent`: `tokens_contrast.test.ts` cannot resolve a transparent ground against `text-ink-1`, and I would not edit a guard.
- Send/Stop go from 32px to 28px, arrow 16 to 14 and stop 14 to 12, as drawn in the prototype.
- Underglow is a `::after` (the prototype used an extra `<i>`); `isolation: isolate` on the button.
- New copy constants: `SEARCH_MODELS_LABEL`, `ALL_VENDORS_LABEL`, `noMatchesLine` (`agentCopy.ts`).
- `sendButtonClass` is exported from `AskBarView.tsx` so the Design page draws the same button.
- The `SendButton · gel-send` specimen shows three states in the page's current theme: hover and pressed are the pointer's; light and dark side by side were not drawn.
- cmdk names its combobox by the root's `label` (`aria-labelledby` wins over `aria-label`), so the root carries "Search models" and the list carries "Run with".

## Where the prototype and the code disagree

1. **Alignment.** The prototype draws the popover start-aligned under a chip at the left; the chip now sits at the right, so it hangs from its right edge.
2. **No-match quotes.** Prototype: straight quotes. The search palette: curly. Built curly, from the one shared function, as the brief said "verbatim".
3. **"Not built" in the prototype.** Arrow keys, scrolling the checked row to the middle, and the empty-list line: all three are built, since the brief says nothing the current picker does may regress.
4. **Check icon size.** The prototype draws `CheckIcon` at 13 beside a comment that says 12. The dropdown menu's own check is 12; used 12.
5. **Chip chevron.** The prototype draws it at 10; the existing chip's is 12; kept 12.
6. **"Providers" label.** The prototype labels the rail (a `toolbar` named "Providers") and says the string is not in any copy file. That would be a third new string, so the rail is unlabelled buttons (All, and one named for each vendor). Say if you want the label.
7. **Check semantics.** Prototype: `aria-selected` on the checked option. Built `aria-checked`, because cmdk uses `aria-selected` for the highlight.
8. **Existing code vs the brief's wording.** "Same collision padding as today": yes. "Esc returns focus": preserved, but the bar's Esc and press-outside rules named menus by `role="menu"`, so the popover (a dialog) needed `data-model-picker` in two selectors in `AskBar.tsx`; the brief did not list that file.
9. **The brief's `.pop` max-height 360** is a plain cap in the prototype; built as `min(360px, --available-height)` so the popover still stops under the title band.
10. **Shared Switch class.** The brief asks to reuse the Switch's material where a shared class is possible. G1 shares only tokens and timings (`--switch-glow-deep`, `--switch-glow-mid`, `--switch-thumb`, `--dur-hover`, `--dur-press`, `--spring`). `gel-fill` is a two-layer `background-image` with no room for the rim layer in front of it, and the Switch's `glass-switch` is a backdrop-blurred track that an opaque disc does not need, so no shared class fit; stated in the utility's comment.

## What happy-dom could not assert (leave to a screenshot)

Everything geometric or painted: the popover's 420px width, the 360px cap and the upward opening (the tests read classes and Positioner props only); the right-edge alignment; the rail's height and its scrolling with many vendors; the highlight tint; the pulse; the search field's focus treatment (the palette's unlayered `[cmdk-input]:focus-visible` rule should cover it, unseen); that rows are not clipped by the popup's `overflow-hidden`; the checked row actually centring (the test pins that `scrollIntoView` is called on it); that cmdk's own `scrollIntoView` on the highlight does not fight it; the chip's `h-8` hit target and whether `max-w-[14rem]` truncates a long id. For the gel: the colours, the hover lift and pressed dim, the grayscale at half strength, the underglow, **and whether the footer or the group clips the 5px underglow at the button's foot** (it hangs `bottom: -5px`, a blur on top), in both themes; reduced motion.

## New strings, pending owner sign-off

- **"Search models"**: the search field's placeholder and accessible name (first-time label).
- **"All"**: the rail's first slot, its visible and accessible name.

I did not run these through `/humanizer`: they are two short labels, not prose, and the skill is for rewriting prose. Run it if you want the pass on record. The rest of the copy is existing (Run with, Auto, Select model, Uses {model}, the failed and empty lines, the no-key line, Open Settings) and `Nothing matches “{q}”.` is the palette's, moved into one function.

## Edits to existing tests, and why

- `AskBarView.models.test.tsx`: rewritten for the new roles (dialog, option, combobox, `aria-checked`) with every old behaviour test ported, plus new ones.
- `AskBarView.test.tsx`, `AskBar.test.tsx` (picker section): `menuitemradio` to `option`, `getByRole("menu")` to the combobox; forced by the role change, no assertion weakened.
- `AskBarView.composer.test.tsx`: chip class expectations `h-7` to `h-8` and the body role, forced by the chip change; new placement and gel tests added.
- `design_system_pane.test.tsx`: the pinned specimen inventory gains `SendButton · gel-send`.
- Bugs in my own new tests, fixed after the red commit: an `Open Settings` query that matched two buttons; the vacuous Esc assertion (above); the token test reading its own comment; the aria-disabled regex (above).
- Existing guards (`tokens_contrast`, `type-roles`, `no-off-token-styles`, `icon_weight`, `no-frontend-counting`, `design-system-coverage`, `readme-sync`) were not edited.

## What I did not do, and why

- No attach slot, "Full access" menu, mic or branch row, no reasoning panel, shortcut hints, favourites or speed toggles: out of scope, nothing drawn.
- No screenshot, no `tauri dev`, no check in the running app: the brief forbade starting it and I could not see it.
- Did not fix the contrast finding; the arrow colour and fill are four tokens.
- Did not draw hover and pressed in the Design page specimen (pointer states), nor a dark-theme row.
- `/simplify` was run as a self-review (one unused return value removed); no helper agent was started, as the brief says.
- No reduced-transparency handling: the gel has no backdrop blur to remove.
- `docs/ipc.md`, the README's other regions and `docs/findings.md` untouched.

## Appendix: the contrast script

```js
// Contrast of the send button's arrow on the gel, from the real tokens.css (run from the repo root).
// Method (the prototype's): sample the arrow's vertical span, 25%..75% of the disc; at each y composite --gel-gloss over
// the fill gradient, then the arrow colour (at its own alpha) over that; WCAG 2.x ratio. The gel is opaque: no backdrop.
import fs from "node:fs";
const css = fs.readFileSync("src/styles/tokens.css", "utf8");
const at = css.indexOf("\n.dark");
const themes = { light: css.slice(0, at), dark: css.slice(at) };
const tok = (sec, name) => sec.match(new RegExp(`${name}:\\s*([^;]+);`))[1].replace(/\/\*.*?\*\//g, "").trim();
const parseColor = (s) => {
  s = s.trim();
  if (s.startsWith("#")) { const h = s.slice(1); return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16)).concat(1); }
  const m = s.match(/rgba?\(([^)]+)\)/)[1].split(",").map(Number); return [m[0], m[1], m[2], m[3] ?? 1];
};
const stops = (g) => {
  const inner = g.slice(g.indexOf("(") + 1, g.lastIndexOf(")")).replace(/^180deg,\s*/, "");
  const parts = inner.match(/(#[0-9a-fA-F]{6}|rgba?\([^)]*\))\s*([\d.]+)%/g).map((p) => {
    const [, c, pos] = p.match(/(#[0-9a-fA-F]{6}|rgba?\([^)]*\))\s*([\d.]+)%/); return { c: parseColor(c), pos: +pos / 100 };
  });
  return parts;
};
const sample = (st, t) => { // premultiplied interpolation, as CSS gradients do
  let a = st[0], b = st[st.length - 1];
  for (let i = 0; i < st.length - 1; i++) if (t >= st[i].pos && t <= st[i + 1].pos) { a = st[i]; b = st[i + 1]; break; }
  const k = b.pos === a.pos ? 0 : (t - a.pos) / (b.pos - a.pos);
  const pm = (s) => [s.c[0] * s.c[3], s.c[1] * s.c[3], s.c[2] * s.c[3], s.c[3]];
  const [pa, pb] = [pm(a), pm(b)]; const m = pa.map((v, i) => v + (pb[i] - v) * k);
  return m[3] === 0 ? [0, 0, 0, 0] : [m[0] / m[3], m[1] / m[3], m[2] / m[3], m[3]];
};
const over = (top, bot) => { const a = top[3] + bot[3] * (1 - top[3]); return [0, 1, 2].map((i) => (top[i] * top[3] + bot[i] * bot[3] * (1 - top[3])) / a).concat(a); };
const lum = ([r, g, b]) => { const f = (c) => { c /= 255; return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; }; return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b); };
const ratio = (x, y) => { const [l1, l2] = [lum(x), lum(y)].sort((p, q) => q - p); return (l1 + 0.05) / (l2 + 0.05); };
const report = (label, fillStops, arrow, gloss) => {
  let centre = 0, worst = Infinity;
  for (let i = 0; i <= 100; i++) {
    const t = 0.25 + (0.5 * i) / 100;
    const bg = over(sample(gloss, t), fillStops ? sample(fillStops, t) : fillStops);
    const fg = over(arrow, bg); const r = ratio(fg, bg);
    if (i === 50) centre = r; worst = Math.min(worst, r);
  }
  console.log(`${label.padEnd(44)} centre ${centre.toFixed(2)}  worst ${worst.toFixed(2)}`);
};
for (const [name, sec] of Object.entries(themes)) {
  const gloss = stops(tok(sec, "--gel-gloss")), aqua = stops(tok(sec, "--gel-aqua"));
  const white = parseColor(tok(sec, "--switch-thumb"));
  report(`${name}: G1 white arrow (--switch-thumb) on aqua`, aqua, white, gloss);
  report(`${name}: G1 black arrow (#000) on aqua`, aqua, [0, 0, 0, 1], gloss);
  const fill = parseColor(tok(sec, "--fill")), onFill = parseColor(tok(sec, "--on-fill"));
  const flat = [{ c: fill, pos: 0 }, { c: fill, pos: 1 }];
  report(`${name}: G3 --on-fill arrow on --fill gel`, flat, onFill, gloss);
}
```

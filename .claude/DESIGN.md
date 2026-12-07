# Hanger — design reference, derived from code

Every statement here cites the source that makes it true. Nothing in this file
was taken from a specification, a prototype, or an earlier design document.
Where the code and an older document disagree, the code is what is recorded.

Derived 2026-08-14 against commit `b383a08` on `redesign/mono-tight`.

**Citation convention.** Most facts cite `file:line`. Six files were being
edited by a concurrent session in the same checkout while this was written, so
facts drawn from them are cited **by content at `b383a08`** rather than by line
— a line number in a file under active edit is wrong within the hour. Those
files are `src-tauri/src/mcp/dialect.rs`, `src-tauri/src/domain.rs`,
`src-tauri/src/scanner.rs`, `src/components/Flyout.tsx`,
`src/utils/mcpServerView.ts`, `src/components/McpServerDetail.tsx`. Each such
citation is marked `@b383a08`.

---

## 1. Colour and theming

### The palette is ink and paper

Every neutral is a value step, never a hue (`src/styles/tokens.css:2-4`). The
light palette declares eleven neutral roles (`tokens.css:5-16`):

| Token | Light | Dark | Role |
|---|---|---|---|
| `--page` | `#ffffff` | `#141414` | window ground. Dark came off the display floor on 2026-08-29 (`tokens.css:172`): at `#000000` nothing could sit below it, and the step up to the shell measured 2.26:1 where Codex's reads 1.58:1 |
| `--sidebar` | `rgba(252,252,252,.65)` | `rgba(42,42,42,.92)` | the shell's material: the left column and, since 2026-08-28, every column's cap band — a tint over the window's vibrancy (`tokens.css:6`, `:176`). **The alpha is the tint's authority over the backdrop, not a style choice** — see "The shell has no fixed value" below |
| `--sidebar-sel` | `#e6e6e6` | `#4a4a4a` | selection on the sidebar, neutral (`tokens.css:10`, `:186`); dark lifts +17 off the shell's rendered value |
| `--sidebar-sel-ink` | `#1f1f1f` | `#ececec` | text on `--sidebar-sel` |
| `--sidebar-ink` | `#3e4144` | `#cfd1d3` | sidebar rows and icons, one shade up from `--ink-2` |
| `--card` | `var(--page)` | `var(--page)` | a card's fill (`bg-card`, shadcn's own name): the page everywhere, and `--card-shell` inside `.inspector-on-shell` |
| `--card-shell` | `rgba(255,255,255,.7)` | `rgba(20,20,20,.6)` | a card's fill where the ground is the shell: `--page` at partial alpha, so the shell shows through. The alphas are the lowest that hold 4.5:1 for `--ink-3` over any backdrop (`inspector_card_fill.test.tsx`) |
| `--ink-2-shell`, `--ink-3-shell`, `--state-warning-shell` | `#404040`, `#444444`, `#5c3c00` | `#b8b8b8`, `#a0a0a0`, `var(--state-warning)` | the inks of text set directly on the inspector's shell ground, one step off `--ink-2`, `--ink-3` and `--state-warning`; `.inspector-on-shell` re-points `--color-ink-2`, `--color-ink-3` and `--color-state-warning` at them for its subtree only. Held at 4.5:1 over a 41-192 desktop (`inspector_text_contrast.test.ts`; 41 is the backdrop the light inspector's measured rgb(178) ground back-solves to) |
| `--plane` | `#f7f7f7` | `#1c1c1c` | list and card surface |
| `--plane-2` | `#efefef` | `#232323` | hover / press step |
| `--tint` | `#e8e8e8` | `#2c2c2c` | tonal container for selection |
| `--tint-plane` | `#e0e0e0` | `#303030` | tonal container on the plane (`tokens.css:16`, `:195`); `--tint` disappears there |
| `--tint-ink` | `#000000` | `#ffffff` | text on `--tint` |
| `--line` | `rgba(0,0,0,.09)` | `rgba(255,255,255,.12)` | hairline |
| `--line-2` | `rgba(0,0,0,.20)` | `rgba(255,255,255,.22)` | stronger border |
| `--ink-1` | `#000000` | `#ffffff` | primary text |
| `--ink-2` | `#4d4d4d` | `#b0b0b0` | secondary text |
| `--ink-3` | `#636363` | `#8c8c8c` | muted text |
| `--fill` / `--on-fill` | `#1f1f1f` / `#ffffff` | `#ececec` / `#000000` | the single strong action. One step off the extreme in both modes, reusing `--sidebar-sel-ink`'s values rather than inventing two: at pure black/white this was the only element left on the floor or ceiling after the ramp moved (`1e27b8c`), and it carries the most area of anything that saturated. 16.5:1 light, 15.6:1 dark |
| `--switch-glass-fill` | `rgba(0,0,0,.05)` | `rgba(255,255,255,.12)` | the glass switch's track body (`glass-switch`, §5). Light tints dark: the demo's white fill vanished on `--page` |
| `--switch-glass-sheen` | `rgba(255,255,255,.7)` | `rgba(255,255,255,.14)` | the lit top half of the track, a gradient layer fading out by 55% of its height |
| `--switch-glass-rim` | `rgba(0,0,0,.16)` | `rgba(255,255,255,.42)` | the track's 1px edge when off; a dark hairline in light, a lit edge in dark |
| `--switch-glow-core`, `--switch-glow-mid`, `--switch-glow-deep` | `rgba(120,240,236,.95)`, `rgba(0,195,191,.62)`, `rgba(0,150,147,.8)` | `rgba(120,240,236,.95)`, `rgba(18,179,175,.7)`, `rgba(11,138,135,.85)` | the aqua glow under the switch's thumb: bright centre, body, outer falloff (also the lit track's 1px edge). The brand hue of `--gel-aqua`, at glass alpha |
| `--switch-thumb`, `--switch-thumb-lens` | `rgba(255,255,255,.94)`, `rgba(255,255,255,.38)` | the same | the bead at rest (near-opaque white glass, both themes) and under the pointer (clear glass, the track shows through) |
| `--switch-thumb-rim` | `rgba(0,0,0,.18)` | `rgba(255,255,255,.42)` | the bead's 1px edge |
| `--switch-thumb-sheen` | `rgba(255,255,255,.9)` | the same | the soft top highlight on the bead |
| `--switch-blur`, `--switch-lens-blur` | `8px`, `3px` | the same | radii, not colours: the track's backdrop blur and the pressed bead's |
| `--send-fill`, `--send-edge`, `--send-arrow`, `--send-glow` | `var(--gel-aqua)`, `var(--switch-glow-deep)`, `var(--switch-thumb)`, `var(--switch-glow-mid)` | the same | the Ask bar's send button, the full gel (`gel-send`, `index.css`; §Ask bar). Aliases, declared in both themes so a scoped theme resolves them against its own gel; the owner's fallback, the ink gel, is `var(--fill)`, `var(--fill)`, `var(--on-fill)`, `transparent` |

Light values are at `tokens.css:5-25`; dark at `tokens.css:172-203`.

### The shell has no fixed value

`--sidebar` is the one token in the system whose rendered colour is not the
value written down. It is a tint painted over the window's vibrancy —
`windowEffects: ["sidebar"]` on a `transparent` window
(`src-tauri/tauri.conf.json:22-31`) — so what reaches the screen is

```
rendered = alpha · tint + (1 − alpha) · backdrop
```

and the backdrop is whatever the user has behind Hanger. **The alpha is
therefore a design decision about how far the desktop may move the chrome,
not a style choice.** At the `.75` shipped on 2026-08-28 the excursion was
±64 units: measured off the running dev app on 2026-08-29, that one token
rendered `#474747` and then `#424343` minutes apart, purely because a
window moved behind Hanger. At `.92` the excursion is ±20 and the shell has
a value of its own — `#373838` measured. The chrome still reads what is
behind the window, which is Karthik's 2026-08-27 ruling; it no longer takes
its *value* from it.

Two consequences that have already produced defects:

- **Never calibrate an opaque token by eye against the rail or a cap band.**
  `--sidebar-sel` was `#3a3a3c`, chosen against an assumed shell; by
  2026-08-29 it rendered 13 units *below* the shell, so a selected row was
  darker than its own column. It is now `#4a4a4a`, a +17 lift.
- **A screenshot of the chrome is evidence for one backdrop only.** Say what
  was behind the window, or measure the tint's contribution rather than the
  composite.

The reference for the relationship is Codex's dark mode, measured from
`docs/evidence/2026-08-29-dark-contrast/0-codex-reference-*.png`: shell
`#3a3b3b` over sheet `#181818`, a 1.58:1 step. Hanger now reads `#373838`
over `#141414`, 1.60:1 — the same relationship on a darker ground. Codex
also splits its cap band (shell material over the sidebar column only, sheet
colour over the content column); Hanger's runs full width, which is
`§ Not implemented`'s open question rather than a settled difference.

`--ink-2` and `--ink-3` are solid hex rather than alpha, and the comments state
why: they are the prototype's 66% and 44% inks quantised, with `--ink-3`
deliberately darkened to clear 4.5:1 on `--tint-plane`, the darkest tonal
surface it sits on (`tokens.css:15-16`).

### Saturated colour appears in exactly three places

System state, the brand mark, and the aqua (the meter's linked share as a gel, and the glow under an on switch as glass). `--brand` —
`#009a97` light, `#2fd8d4` dark (`tokens.css:25`, dark block) — paints the
hanger mark in the rail and nothing else; the token's own comment forbids it
as a UI state. `--gel-aqua` (`tokens.css:38`, `:179`) is a brand-family
gradient painted by `GelMeter` and by the legend dots beside it that mirror
its segments. The on `Switch` drew it too from 2026-11-30 (Karthik: "gel-like
when selected", like the progress bar) until 2026-12-02, when the switch took
its own glass, whose glow is the same hue at glass alpha (`--switch-glow-*`, §5).
In the meter it
marks only a share that is actually true: the linked
share in the link-state meter — `SummaryStrip.tsx` →
`SEGMENTS` has the one segment carrying `aqua`, and the legend dot that mirrors it —
never an all-quiet or empty state (Karthik's ruling, 2026-08-15).

**That ruling's MCP extension is withdrawn, 2026-08-28.** From `a066c9e`
until that date the strip's MCP mode painted an answered share aqua as well.
Karthik withdrew it together with the probe-coverage meter that drew it, and
the reason is that nothing in MCP mode is a share of anything: "answered /
not yet asked / can't be asked" measured whether Hanger had ASKED each
server, not whether anything was up, and it converges to a constant as the
probes complete. The MCP mode itself went with the engine lens
(`docs/plans/2026-11-25-ia-global-by-engine.md`); the strip's second mode is
now an engine's budget, which draws no meter either.
The 2026-08-15 ruling itself stands unchanged for the link-state meter.
`GelMeter`'s own docstring has not caught up: it still names the answered
share as a second permitted use (`GelMeter.tsx:10-14`), and no caller passes
it one.

State colour (`tokens.css:21-24`):

- `--state-success` `#0f7a52` light / `#4ec08c` dark (`tokens.css:22`, `:171`)
- `--state-warning` `#8a5a00` light / `#d9a441` dark (`tokens.css:23`, `:172`)
- `--state-danger` `#b3261e` light / `#e8635b` dark (`tokens.css:24`, `:173`)

One overlay token: `--scrim`, `rgba(0,0,0,.55)` light, `rgba(0,0,0,.8)` dark
(`tokens.css:42`, `:182`).

### Theming mechanism

Dark is a class on the document element, not a media query
(`src/App.tsx:645`):

```
document.documentElement.classList.toggle("dark", darkMode);
```

`.dark` redefines only the tokens that change (`tokens.css:121-186`); every
component consumes semantic names and therefore inverts for free.

Appearance is a three-way preference — pin light, pin dark, or follow the OS —
with Auto the default so a fresh install matches the desktop
(`App.tsx:200-203`):

```
const [themePref, setThemePref] = useState<ThemePref>("auto");
const [systemDark, setSystemDark] = useState<boolean>(prefersDark);
const darkMode = themePref === "auto" ? systemDark : themePref === "dark";
```

`prefersDark()` guards both `window` and `matchMedia` before calling, so a
non-browser environment cannot crash startup (`App.tsx:187-190`). The OS
preference is subscribed live (`App.tsx:411`), the choice persists under the
`theme` key (`App.tsx:239`), and a stored legacy boolean `dark_mode` is
superseded by it (`App.tsx:494-499`).

Because the theme can be pinned against the OS, any component needing the
resolved appearance takes it as a prop rather than re-reading a media query —
`IconRail` documents exactly this (`src/components/IconRail.tsx:8-10`).

### Tailwind binding

Tokens reach utilities through a Tailwind v4 `@theme` block
(`src/styles/index.css:4-113`), which maps each CSS variable into a utility
namespace — `--color-page`, `--color-plane`, `--color-state-danger` and so on
(`index.css:6-17`). Utilities are therefore semantic: `bg-plane`,
`text-ink-3`, `border-line`, `text-state-warning`. A second block,
`@theme inline`, registers shadcn's semantic names (`bg-muted`,
`border-border`, …) over the same tokens (§5, shadcn).

---

## 2. Typography

One system stack, five sizes, two weights.

```
--font-sans: -apple-system, BlinkMacSystemFont, system-ui, sans-serif;   tokens.css:65
--font-flex: -apple-system, BlinkMacSystemFont, system-ui, sans-serif;   tokens.css:66
--font-mono: ui-monospace, "SF Mono", Menlo, monospace;                  tokens.css:67
```

Two of those three names carry one stack: `--font-flex` is declared with
the same string as `--font-sans` (`tokens.css:65-66`), so it names a role —
the utility voice of eyebrows, stamps and chips — not a second face. No
webfont is loaded; on macOS the stack resolves to the system UI face, and
the page's Typography section (§9) shows all three stacks read from the
running theme rather than restating them.

The scale is closed at five steps — 11 / 12 / 13 / 16 / 32
(`tokens.css:68-72`, registered as `text-micro`, `text-small`, `text-base-app`,
`text-lg-app`, `text-display` at `index.css:97-102`). Two weights only:
`--fw-regular: 400`, `--fw-medium: 500` (`tokens.css:73-74`).

The five sizes carry roles, not free choice — the inspector, the pane list,
the sidebar family were audited against the scale and each size
given one job (`docs/v7-todo-content-typography/typography-audit.md`;
rulings recorded in `src/__tests__/type-roles.test.ts:9`, 2026-08-27):

| Size | Role | Ink | Utility | Source |
|---|---|---|---|---|
| 13 | body — labels, values, prose, list names, tabs | `--ink-1` for values and prose, `--ink-3` for labels, `--ink-2` for a row's prose under its mono name | `text-base-app` | `rowLabelClass`, `rowValueClass`, `sectionHeadClass`, `groupLabelClass`, `rowProseClass` (`typeRoles.ts:7,9-10,14,20`) |
| 12 | secondary — captions, mono values, paths, chips, counts, foot and stamp lines | `--ink-1` for `rowMonoClass` values, `--ink-2` / `--ink-3` for captions and grey mono labels | `text-small` | `captionClass`, `rowMonoClass`, `monoLabelClass`, `chipLabelClass` (Global's "Unused in 30 days" filter chip, at `--ink-1`) (`typeRoles.ts`); the pane lists' group heads (`GroupHead.tsx`) |
| 11 | filled badges and chips | `--ink-3` | `text-micro` | e.g. the inspector list's scope pill (`Flyout.tsx:868`) |
| 16 | titles and top content headings | `--ink-1` | `text-lg-app` | the inspector's title `h2` (`Flyout.tsx:654`), a document's `#` and `##` (`MarkdownDoc.tsx:89`); `###` and deeper step down to `sectionHeadClass` (`:93`) |
| 32 | display — the big stat numeral | `--ink-1` | `text-display` | `NeedsReviewPane.tsx` |

Four leadings sit beside the scale as tokens, not arbitrary per-call values —
`--lh-body: 20px`, `--lh-caption: 16px`, `--lh-code: 18px`, `--lh-display: 35px`
(`tokens.css:80-83`), registered as `--leading-body`, `--leading-caption`,
`--leading-code`, `--leading-display` (`index.css:109-112`) and consumed as
the utilities `leading-body`, `leading-caption`, `leading-code`,
`leading-display` — the last for the 32px stat figure
(`NeedsReviewPane.tsx`, `DesignSystemPane.tsx`).
`src/__tests__/leading-tokens.test.ts` pins both the token values and their
`@theme` registration.

Section heads inside the inspector and the pane lists'
group heads are sentence case, not the former 11px uppercase
eyebrow — `text-base-app font-medium text-ink-1` (`sectionHeadClass`,
`typeRoles.ts:7`; Karthik's ruling R1,
2026-08-27). The pane lists' group heads take the 12px secondary role,
`text-small font-medium text-ink-3` (`GroupHead.tsx`); the column headers
that carried it went with Task 4 of `docs/plans/2026-11-26-global-list.md`. `src/__tests__/type-roles.test.ts` enforces
this going forward: it bans Tailwind's default size names, arbitrary or
default leading utilities, and `uppercase` across the migrated files named in
its `ROLE_FILES` list.

Body text is set in `--font-sans` at the document root with
`-webkit-font-smoothing: antialiased` (`index.css:510`).

A `tabular` utility exists for figures that must not jitter as they change
(`index.css:157-159`) and is applied wherever counts render.

---

## 3. Spacing, geometry, motion

### Spacing is deliberately not themed

The `@theme` block registers no spacing scale, and the comment explains that
this is a correction rather than an omission (`index.css:96-103`): registering
names under `--spacing-<n>` silently redefines every numeric Tailwind utility
from 5 upward, which once rendered 28px chips at 48px. So numeric utilities
mean exactly N × 4px, and any off-grid value is stated at its call site as an
arbitrary value — `h-[30px]`, `px-[18px]`.

This is enforced, not merely documented: `src/__tests__/spacing-scale.test.ts:22-29`
fails if any `--spacing-<n>` is declared, and `:31-36` pins the base step to
`0.25rem` if one is set at all.

Two spacing constants are declared as tokens: `--gutter: 18px` and
`--step: 8px` (`tokens.css:76-77`). The 18px gutter is what appears throughout
the panes as `px-[18px]` / `mx-[18px]`.

### Radius

Four radii: `--radius-plane: 16px` for planes (`tokens.css:65`),
`--radius-inner: 12px` for inner surfaces (`:66`), `--radius-pill: 9999px`
for controls (`:68`), and `--radius-control: 8px` (`:161`) — no longer
legacy. Karthik ruled 2026-08-23 that buttons take two radii chosen by
size, not by role: a normal button (30px) stays `rounded-pill`, unchanged;
a mini button (26px) takes `rounded-control`, so the mini tier reads as
its own control rather than a shrunken pill. The value was 6px until
2026-08-28, when Karthik raised it by two — rounder, the way Codex's
small buttons are, and still short of a pill; the finding chip moves with
it, since `FindingChip.tsx:21` builds the chip from `miniBtnClass`. All four are registered as
utilities in the same `@theme` block (`index.css:113-117`). The mini tier
is `src/components/miniButton.ts`'s three exported class strings, each
`rounded-control` on the shared 26px `base` (`:12-13`): `miniBtnClass`
(`:16`), `miniBtnFillClass` (`:19`), `miniBtnTonalClass` (`:22`) — plus
`miniSetClass` (`:25`) for a row of them. The first caller is
`LinkMapPlacecard.tsx`'s engine-root and project actions, `Show its
assets` (`:399`) and `Open project` (`:407`): each a `miniBtnClass` button
inside a `miniSetClass` row (`:398`, `:406`) — there is no bespoke
`actionBtnClass`.

Controls are pills — with one squared exception. `--radius-soft` (10px,
`tokens.css:67`) rounds the icon rail's 32×32 buttons (`IconRail.tsx:19`),
per the prototype's `--r-soft`. Every other button class uses `rounded-pill` —
the toolbar buttons, the filter chips (`CategoryFilterCards.tsx:17`).

### Flat cards on the page

Card surfaces on content panes — the summary strip, list/table containers,
empty-state placeholders, the link map canvas — carry no fill: the `--line`
border and radius draw the edge alone (Karthik's ruling, 2026-08-15; e.g.
`ProfilePane.tsx`, `NeedsReviewPane.tsx`,
`LinkMapPane.tsx`). Sticky table headers are `bg-page`
so rows scrolling beneath stay hidden. `--plane` remains the fill of the
shell's left column (rail + source list), of control chrome (the filter
field), and of inline code and pathline chips — those are not page cards.

One exception to flatness (Karthik's ruling, 2026-08-15): surfaces that
appear **on request above the map canvas** — the detail card, the layers
panel — carry `--overlay-shadow` (`tokens.css`, Overlay block; registered
as the `shadow-overlay` utility, the only shadow the off-token guard
permits). The value is Apple's floating-surface recipe: a tight contact
shadow under a large soft ambient, ~3× heavier in dark where shadow is the
only depth cue. In-canvas SVG content and every static card stay flat.

**A second, smaller elevation exists for the segmented track's capsule.**
`--capsule` and `--capsule-shadow` sit beside `--overlay-shadow` in the same
Overlay block of `tokens.css` (`:51-56` light, `:187-190` dark; Karthik,
2026-08-22) — "no border, a tight contact elevation — a second, smaller one
beside the map's" (`:51-53`). The capsule's surface is its own token because
dark cannot cast a shadow that reads on black: light keeps the segmented
track's plane and lifts the capsule to `--page` under a light contact shadow
(`--capsule: var(--page)`, `:55`); dark instead lightens the capsule to
`--tint` and drops to a plain `0 1px 2px` shadow, the way iOS's selected-
segment capsule does (`:187-190`). Surface and elevation are bundled into
one `@utility capsule-raised` (`index.css:151-156`) rather than applied as
two classes, because the off-token guard permits only the `shadow-overlay`
utility in a `.tsx` file (§7) — a caller reaches for `capsule-raised` and
never spells `shadow` at all. `--color-capsule` separately registers
`bg-capsule` for the bare surface (`index.css:38-41`), but nothing in `src/`
uses it: `capsule-raised` already carries the surface, so no `.tsx` line has
reason to. The kind tabs' capsule, `TabsIndicator` (`ui/tabs.tsx`), is the
only caller (§5).

**The capsule's colour pair sits outside the contrast guard's reach, by
construction, not by oversight.** `tokens_contrast.test.ts` finds every pair
it checks by scanning `.tsx` files for a `bg-*` class name
(`:99-114` walks `src/` for them, `:119` the pattern); no `.tsx` line in `src/`
spells `bg-capsule`, because `capsule-raised` already carries the surface
(above), so the guard never sees this pair and structurally cannot while the
capsule stays a bundled utility. Measured by hand against the same WCAG
formula the guard runs: `--ink-1` on `--capsule` is 21:1 in light (black on
white, `tokens.css:21`, `:5`/`:62`) and ~14.0:1 in dark (white on `--tint`,
now `#2c2c2c`, `tokens.css:194`/`:224`) — comfortably above 4.5:1 today, but
that margin is asserted here, not enforced anywhere. It was ~15.7:1 against
the old `#232323`; the dark ramp moved on 2026-08-29 (§ The palette) and this
figure moved with it, which is exactly the kind of drift nothing here catches.

### Motion — one spring, three beats

```
--spring: cubic-bezier(0.2, 0.85, 0.25, 1);   tokens.css:80
--dur-hover: 160ms;                            tokens.css:81
--dur-nav:   180ms;                            tokens.css:82
--dur-press: 200ms;                            tokens.css:83
```

Tailwind v4 durations are not themeable, so the three beats are declared as
first-class utilities instead — `duration-hover`, `duration-nav`,
`duration-press` (`index.css:138-146`) — alongside `ease-spring`
(`index.css:124`).

Four entrance animations exist, each with a stated physical rationale:
`animate-drop` for a sheet falling from the title bar and `animate-rise` for a
toast from the foot (`index.css:234-239`, keyframes `:272-281`, `:300-309`);
`animate-materialize` for the Ask card, a glass surface that arrives by
growing its scale from 0.96 while its fill arrives, over a backdrop blurred at full strength
from the first frame (`index.css`, `AskBarView`);
`animate-shimmer`, which is not an entrance but a status: the Ask bar's "Working" line, whose
text is clipped out of a gradient of `--color-ink-3` and `--color-ink-1` that only moves its
`background-position` (no layout), resting on plain ink-3 at both ends so the reduced-motion rule
at the foot of `index.css`, which stops it, leaves the ordinary colour (`AskSteps`;
`shimmer-utility.test.ts` pins the contract, and that it moves and reads in both themes is a screenshot claim);
`animate-caret`, the other status motion: the caret after streaming text, a hard opacity blink that is fully drawn at rest, so
the same reduced-motion rule leaves it steady (`AskBarView`'s `Caret`; `caret-utility.test.ts` pins the contract);
`animate-tip` for tooltips, which scales from `0.97` rather than `0` because
"nothing in the world appears from nothing" (`:285-297`); and `animate-fade-in`
(`:259-269`), the one with no geometry, for a scrim — which has no edge to
arrive from and no size to settle into, so opacity is the whole of its motion.
It runs on the press beat like the two sheets, so a scrim and the sheet it
backs land together, and on `ease-out` rather than the spring, since a curve
is invisible on a value that only travels 0 → 1.

`animate-fade-in` was named by eight elements for some time before it existed.
Tailwind emits nothing for a class it does not recognise and reports no error,
so those elements simply rendered with no animation and nothing went red;
`animate-in`, `zoom-in-95`, `fade-in` and `slide-in-from-bottom` sat on seven
more, all from the `tailwindcss-animate` plugin, which this project has never
installed. `src/__tests__/animation-classes-resolve.test.ts` is the control:
every `animate-*` a component applies resolves to a declared utility or a
Tailwind built-in, and the plugin's vocabulary appears nowhere.

**The one layout property that animates.** The rail column eases its width on
collapse (`App.tsx`, `[data-rail-column]`; instant since 2026-08-29 — the width transition went, see Shell)
because its children have to reflow into the new size — a transform would scale
them. `sidebarWidth` has a second writer, though: the resize handle, which
writes it on every mousemove. Against a live transition each of those writes
restarts a fresh interpolation, so the column eases toward a target the cursor
has already left and trails it for the whole drag. `SourceListShell` marks the
drag on `document.body` and `index.css:226-228` turns the transition off while
the mark is set — a transition belongs to a state change, never to a value the
user has hold of. The source list inside carries no width transition at all: it
unmounts on collapse, so one there could only ever have animated the drag.
Pinned by `src/__tests__/sidebar_resize_motion.test.tsx`, whose class-contract
half is explicit that happy-dom cannot show the transition actually stopping.

All motion is removed under `prefers-reduced-motion: reduce`, transitions and
animations both, with `!important` (`index.css:504-510`).

**Icon motion.** A second vocabulary, `aim-*`, drives the animated marks in
`icons.tsx` (§4) and lives entirely in `index.css:262-363`: `aim-part` sets
the rotation origin a moving `<g>` reads (`--ox`/`--oy`, defaulting to the
24-grid centre, `:262-265`); `aim-spin`, `aim-spin-ccw`, `aim-draw`,
`aim-scan`, `aim-seek`, `aim-burst` and `aim-relay` are the seven motions
(`:266-317`), each its own `animation-name` and its own `@keyframes` block
(`:333-363`) rather than the shorthand, so the two composing rules below can
still set iteration count and fill mode on top; `aim-stagger` stitches a
per-element `--i` into a cascading delay, sitting directly on the animating
element since `animation-name` is not inherited (`:323-325`). Two rules carry
the meaning (ruling 4, `docs/v5-animate-icons/00-state-inventory.md` §1):
`aim-loop` plays while the work it names is running, infinite (`:326-328`);
`aim-once` plays on mount and holds, both ends (`:329-332`) — a finding stated
once, not a state sustained. `src/__tests__/icon_motion_vocabulary.test.ts` pins the
utilities and the two rules; `src/__tests__/animated_icons_family.test.ts`
pins that every `animation-name` these utilities declare has a matching
`@keyframes` block, and that `lucide-react` and the `aim-*` classes stay out
of every other file (§4's family rule).

### Focus

One global focus ring: a 2px `--ink-1` outline at 2px offset
(`index.css:518-521`). It sets no radius of its own: an outline takes the
element's corners, so the ring is a pill around a pill field and a 16px
plane around a plane. Until 2026-08-29 the rule also forced
`border-radius: 4px` on the element, and being unlayered it beat every
`rounded-*` utility — the palette's pill field snapped to 4px corners the
moment it took focus; `SearchPalette.test.tsx` pins the rule's text. `touch-action: manipulation` is set on buttons and
`[role="button"]` to drop the 300ms double-tap delay without disabling pinch
zoom (`index.css:536-539`). The app's one stated exception is the search
palette's input: it already sits inside a framed, single-purpose dialog, so it
opts out of the global rule; the pill field's own focus treatment — a
`--line-2` border, a page ground (`focus:border-line-2 focus:bg-page`) — is what signals
focus instead of a second ring drawn inside the panel's frame. The opt-out is
an **unlayered** CSS rule, `[cmdk-input]:focus-visible { outline: none; }`
(`index.css:530-532`), not a Tailwind utility: the global ring above is itself
unlayered, Tailwind's utilities live in `@layer utilities`, and an unlayered
declaration always outranks a layered one regardless of specificity (CSS
Cascade 5) — a `focus-visible:outline-none` class on the input cannot win
against it (`SearchPalette.tsx:132-137`).

The list panes' scroll viewport (`[data-list-viewport]`: Global's, a repository's, the Design system specimen's)
is a tab stop, and a narrow column clips what is drawn outside its box, so it draws the same ring inset:
an unlayered `[data-list-viewport]:focus-visible { outline-offset: -2px; }` after the global rule
(`list_viewport_focus_ring.test.ts`).

---

## 4. Icon system

Icons are not used raw. Every export in `src/components/icons.tsx` is wrapped
in `sized()` (`icons.tsx:122`), which does two things a plain import cannot.

**Stroke compensation.** Heroicons' outline set is drawn on a 24px grid at 1.5
stroke; at this shell's working sizes (12–16px in the shell, 20+ in empty
states) the smallest of them thins to ~0.75px and goes soft. `strokeFor()`
is one continuous rule, not size bands: `Math.max(1.5, 24 / box)` rounded to
two decimal places (`icons.tsx:104-106`). That lands the stroke at 1.0px for
a 16px box — the reference marks measure exactly 2 device px at 2×
(`docs/v7-todo-content-typography/icon-weight-review.md`) — and floors it at
the family's own 1.5 weight above 16px, where a mark's optical factor can
push its box past 16 and the stroke settles a little heavier: the rail's
1.12 marks land at 1.12px, measured 2.21 device px at 2×
(`docs/evidence/2026-08-28-icons/icon-stroke-measurements-after.txt`).

**Optical correction.** A per-mark `optical` ratio corrects for how much of the
24 grid each mark actually inks, because a 1:1 family swap inherits the
difference — most visibly in the icon rail, where four marks stack at one size
and any mismatch reads as a wobble (`icons.tsx:107-118`). The factors are stated
as measured ink-extent ratios, not estimates, and anything within 4% is left at
1. Examples: `ChevronDownIcon` 0.81 (`icons.tsx:146`), `Square2StackIcon` 1.2
(`:188`), `Cog6ToothIcon` 1.12 (`:152`).

The family is Heroicons 24/outline (`icons.tsx:30-79`), with seven static
marks on lucide because Heroicons has no equivalent: `FolderSymlink`,
`FolderTree`, `GitMerge`, `PanelLeft`, `PanelRight`, `Maximize2`, `Minimize2`
(`icons.tsx:81-89`, exported `:185-194`). Default size is 16 (`icons.tsx:95`).
The Design system page's Iconography section (§9) rosters every export of
this module by name and shows the stroke ladder by calling `strokeFor`,
which is exported for that one reader (`bc1c3c8`, 2026-08-28).

**Size and ink by role.** Three sizes cover the shell: 16 for shell marks —
the rail (`IconRail.tsx:73`), sidebar rows (`Sidebar.tsx:154`), the
inspector cap's kind icon (`InspectorCap.tsx:232`) and the titlebar panel
toggles (`InspectorCap.tsx:410`) — 14 for row marks (`AssetDetail.tsx:275`'s
identity rows, `MechanismGlyph.tsx:85`), and 12–13 for chevrons and inline
marks (`Flyout.tsx:683`, `CollapsibleGroup.tsx`; `InspectorCap.tsx:289`
carries a 13) (Karthik's ruling I2, 2026-08-28). A mark also takes the ink of
the text beside it rather than a fixed shade of its own: the cap's kind icon
sits in `--ink-3` (`InspectorCap.tsx:232,235`; ruling I3), and the row's
mechanism glyph does too in its unflagged states — symlink, copy, none
(`MechanismGlyph.tsx:21,22,25`) — while drift and broken keep their state
colour instead of following the ink ladder, `--state-warning` and
`--state-danger` (`:23-24`), ruling I4's stated exception.

Twenty more marks are animated, and every one of them is lucide too — not
because Heroicons lacks their geometry, but because it has no motion story,
and Ruling 3 (`docs/v5-animate-icons/00-state-inventory.md` §1) settled the
family question for all of them at once rather than per mark: looping marks
(`Disc3Icon`, `FolderSyncIcon`, `LoaderCircleIcon`, `RotateCcwIcon`,
`ServerRelayIcon`, `FrameIcon`, `FileTextIcon`, `Link2Icon`,
`icons.tsx:417-512`) spin or redraw only while `active`; entering marks
(`FolderClockIcon`, `PackageOpenIcon`, `FolderXIcon`, `SearchIcon`,
`InboxIcon`, `PlugZapIcon`, `ZapOffIcon`, `UnlinkIcon`, `MousePointerClickIcon`,
`MonitorCheckIcon`, `FolderPlusIcon`, `GitPullRequestClosedIcon`,
`icons.tsx:518-724`) play once on mount and hold. Geometry is Lucide (ISC),
hand-transcribed rather than imported, because per-element motion needs a
`<g>` around the moving subset and lucide-react's components render flat
(`icons.tsx:287-292`); `animated_icons.test.tsx` pins every transcription
against the installed package. `src/__tests__/animated_icons_family.test.ts`
makes the rule checkable going forward — `lucide-react` imported nowhere but
`icons.tsx`, and no `aim-*` class applied outside it or `index.css` — which is
what replaced picking a family mark by mark and produced `SpinnerIcon`, below.

Heroicons has no dedicated spinner, so the earliest loading sites reused
`ArrowPathIcon` under `animate-spin`, aliased as `SpinnerIcon` so they at
least read as loading rather than as a refresh affordance — a mark literally
borrowed for a job its geometry didn't fit. The alias has been retired:
`Disc3Icon`, `FolderSyncIcon` and `LoaderCircleIcon` are marks drawn to loop,
not a refresh glyph pressed into service, and every site that held
`SpinnerIcon` now holds one of them (§5, Panes).

The brand mark is separate: `HangerMark` renders the app icon's own SVG layers,
choosing the variant by the resolved appearance rather than by the source
file's name — mapping the names literally would paint the white glyph onto
`--page` and lose the mark (`src/components/HangerMark.tsx:1-11`, props
`:24-33`).

**Brand marks.** Engines and MCP hosts are drawn with the vendor's own mark
(`src/components/BrandIcon.tsx`), colour where the brand has colour, the
vendor's `currentColor` form where it is monochrome — `ink: true` for
Cursor, Windsurf, Zed, Copilot, OpenCode (the `BrandId` union,
`src/data/brands.ts:30-48`; the `source` field's doc comment at `:59`). Eleven marks — nine from
`@lobehub/icons-static-svg`, VS Code and Zed vendored in `src/assets/brand/`
(`brands.ts:26-27`, alongside the generic fallback at `:28`) — plus one in-house generic `>_` fallback are joined into
a sprite at module load (`BrandSprite.tsx:6-14`), mounted once in
`main.tsx:19` (import `:7`), and referenced everywhere by `<use
href="#brand-…">` (`BrandIcon.tsx:52-53`), so a mark's geometry exists once
in the document however many rows show it. `src/data/brands.ts` resolves
every identifier the UI holds — engine keys, host ids, scope agent ids,
display names — through one alias table (`brands.ts:80-100`, `resolveBrand`
`:103-108`). `src/__tests__/brand-coverage.test.ts` parses the Rust
registries the backend draws engine and host ids from — `registry.rs`
HOSTS, `scanner.rs` AGENT_CONFIGS and `get_engine_key` — and fails when one
resolves to no mark (`brand-coverage.test.ts:72-79`), with a floor per
extraction source so a reformat of those Rust arrays cannot make the guard
silently under-collect (`:60-69`). An unmapped id draws the generic mark
(`BrandIcon.tsx:36`) and is reported once per session
(`engine_icon_unmapped`, via `reportUnmappedEngine`,
`src/utils/reportUnmappedEngine.ts:15-22`).

One brand ships a second mark for the dark page: Codex's colour file paints
a white plate that glares on `--page` dark, so `BrandMark` carries an
optional `darkSvg` — "absent means the one mark serves both themes"
(`brands.ts:38-41`) — and only `codex` sets it, to the vendor's own
monochrome `codex.svg` (`brands.ts:12`, wired at `:67`). The sprite then emits a second
symbol, `#brand-codex-dark` (`BrandSprite.tsx:5`, emitted at `:10`), and `BrandIcon`
renders two `<use>` elements whenever a brand has one (`BrandIcon.tsx:37`,
`:52-53`). The swap is CSS, not state, so it rides the `.dark` toggle with
no re-render and no flash (`BrandIcon.tsx:49-51`): three rules —
`.brand-dark-only { display: none }`, `.dark .brand-light-only { display:
none }`, `.dark .brand-dark-only { display: inline }`
(`src/styles/index.css:132-134`) — because this project's dark mode is a
`.dark` class on `<html>` (§1, Theming mechanism) and declares no
`@custom-variant dark` (the absence is recorded at `index.css:127-131`), under which a Tailwind
`dark:` utility would silently do nothing.

Reach tiles hold the same mark at 12px in a 16px slot
(`EngineReachTiles.tsx`). A reached engine is the mark alone — no ring, no
fill, no dimming, because a vendor logo carries itself and a ring around it
only competes; an unreached one is an empty slot, a `border-line` ring plus
`opacity-40`, so absence reads as absence rather than a fainter presence
(`EngineReachTiles.tsx:46-57` states the reasoning, `:77-81` the
conditional, `:83` the 12px mark). `--line` (`.09` light / `.12` dark,
`tokens.css:12`, `:149`) rather than `--line-2` (`.20`/`.22`, `tokens.css:13`,
`:150`) is the design system's subtle-outline weight for this slot.

The column draws at most four marks, and above four it draws three plus one
ellipsis chip (`EngineReachTiles.tsx:37-38`), ordered reached-first
(`:64`). The marks sit in a row's right slot, `shrink-0 whitespace-nowrap`
(`ListRow.tsx`, `list-row-trail`), which clips nothing, so the count is
arithmetic, not taste: a slot is 16px on a `gap-1`, making N
marks `20N − 4`. Four measure 76px; three plus the chip measure 84px; seven
measured 133px in the running window and painted 21px over the Beyond the
store column, hiding the project count there. The chip sits behind a
`border-line` ring — the unreached slot's ring, not dimmed, because it signals
"more" rather than absence — and has no click handler: the row's own click
already opens the inspector, which answers for every engine
(`AssetDetail.tsx`, the `reach-detail` section). Its three dots are drawn as
`w-0.5` spans (`EngineReachTiles.tsx:108-114`), not the `…` character: that
glyph sits on the baseline and renders low in a 16px slot however its line box
is centred, and correcting it would mean an offset tuned to one font's
metrics.
The inspector's Reach card groups by **route** rather than by engine
(`ReachCard.tsx`). `ROUTES` is the reading order — "Through a symlink",
"Read directly", "Not linked", "Another engine's format" —
each derived from fields `annotations.rs` already returns: reached with a
`via_root`, reached without one, a miss for any reason but `format`, a
`format` miss. A route nobody takes is dropped (`:64-66`), so the card never
heads an empty run, and four is the ceiling because the backend emits exactly
those shapes.

A route's reason is stated once, on its row, leaving the engines that take it
to carry identity alone. "Another engine's format" names a cause rather than a
failure: that reason fires when the asset belongs to a different engine, so
nothing is missing. The engines are 22px plates wrapping past `max-w-[236px]`
(`:123`), so nine sit on one line at a `gap-1` and the tenth wraps rather than
clipping — which leaves the label column 88px, where the longest label runs to
three lines. A reached plate is the mark on `bg-plane`; an unreached one is a
`border-line` ring at `opacity-40`, the same absence rule the Reach column's
tiles follow; the selected plate is `bg-tint`, and an unreached one comes up to
full strength with a `border-line-2` ring when selected so the tint reads
through the dimming (`plateClass`, `:42-47`). Hover never borrows the selected
colour, so pointing at a plate cannot impersonate pressing it.

One footer inside the card, on `bg-card`, answers for the selected plate
(`reach-answer`, `:156-170`): the engine's own root folded to `~` by
`abbreviateHome` (`prose.ts`), "in place" for a store engine with no link, or
"not linked" / "cannot read this format" for a miss (`answerFor`). At rest
it answers for the first plate in reading order and that
plate is genuinely selected — never empty, never an instruction. Selection is
per asset: `AssetDetail` keys the card by `asset.path` (`:698`), which is the
only thing that resets it, since `Flyout` renders the panel unkeyed. The store
is still named once, in the cap (`AssetDetail.tsx:692`), safe by construction —
`via_store` is keyed off the asset's own root, so every reached engine reports
the same value.

The first three route labels are Karthik's ruling of 2026-08-28, re-taken
after he read them in the running app: "symlink" is the mechanism's true
name and the reader knows it, while "root" was Hanger's own noun asking to
be learned before a row could be read. The middle row is worded positively
— "No symlink involved" was accurate but states an absence, directly above
another absence that means failure, so the words would have fought the
plates. "Another engine's format" keeps its August wording and its length:
it names a cause rather than a fault, and "Wrong format" would make a
non-problem read like an error. The `root_not_linked` footer value moved
with its label, to "not linked", so a row and its own answer cannot
disagree.

The plates are one composite widget, not one control each: the card is a
`role="radiogroup"` (`:111`), each plate a `role="radio"` with `aria-checked`
and a roving `tabIndex` (`:133-140`), so Tab reaches the group once and lands
on the selected plate while arrows move and select, Home and End jumping to the
ends. That is the model the kind tabs use (Base UI's Tabs, `ui/tabs.tsx`), with the role
changed because these plates are interleaved with the route labels that give
them meaning and a tablist should own only tabs. Deliberately not
`aria-pressed`, which is for a binary toggle, and which on thirteen exclusive plates would announce one "pressed" and twelve
"not pressed" without ever saying they are one choice.

A reached engine can sit behind the chip when more than three reach one asset;
`docs/findings.md` F50 records that and F49 the two marks that do not read as
logos at this size.

Design record (local-only, not tracked in this repo):
`docs/superpowers/specs/2026-08-15-brand-icons-design.md`.

---

## 5. Component inventory

66 non-test `.tsx` files flat in `src/components/`, one component per file,
and one subdirectory, `src/components/ui/`, which holds shadcn's components
(Tabs, Popover, Toggle, Tooltip, HoverCard, Collapsible, DropdownMenu and
Separator, below). Views are suffixed `Pane`.

The "all default-exported, with an `interface <Name>Props` declared directly
above" rule holds for most and has named exceptions, listed here so the rule
is not read as universal: `icons.tsx` is a mark library of 82 named exports
rather than a component, and `ScanStatusIndicator.tsx` exports a named
`React.FC` instead of a default. Five more carry no `interface <Name>Props`
— `BrandSprite`, `EngineReachTiles`, `MarkdownDoc`, `McpServerDetail`,
`ReachCard` — taking their props inline or from a shared type.
`McpEngineSummary` stood on this list until 2026-08-28; the file is deleted
and the rows it drew are the hero's band now (Panes, below).

### Shell

**`IconRail`** (`IconRail.tsx`, `interface IconRailProps`) — `active:
"machine" | "linkmap" | "review" | "recent" | "presets" | "plugins" | "settings" | "design"`,
`needsReviewCount: number`, `onSelectMachine`, `onSelectLinkMap`,
`onSelectReview`, `onSelectRecent`, `onSelectPresets`, `onSelectPlugins`,
`onOpenSearch`, `onSelectDesign?`, `onSelectSettings`. A Search button sits
beneath the mark's divider and above the places, followed by its own divider
(`MagnifyingGlassIcon`, 16, tooltip "Search  ⌘K"): an action over the whole
machine, so it fires `onOpenSearch` and never takes `aria-current`
(Karthik's ruling, 2026-08-28). It left with the Agent entry in 0.9.2, when the
Ask bar replaced both, and came back on 2026-12-02 alone; the Agent entry stays
gone, the Ask bar replacing its screen. Recent changes sits below Needs review in
the same group, with the clock mark (round 50, 2026-11-28): Needs review is
what is wrong, Recent changes is what Hanger changed. Discovery, which sat
beside the link map, was removed whole in the same round (its pane, sidebar,
directory list, icons and favourites), and a stored `selected_sidebar_item` of
`discovery` opens My machine, written back as `profile`. Engines had an entry
after the link map for one day; it left
the rail to become a tab in Global (D1 of
`docs/plans/2026-11-25-ia-engines-into-global.md`), and a stored
`selected_sidebar_item` of `engines` or `discovery` now lands on `profile` (My
machine) and is written back as such (the cold-start mapping in `App.tsx`'s
`initializeApp`).
Fixed 56px column (`w-14`). Buttons are
32×32 `rounded-soft`, neutral `bg-sidebar-sel` when current (`IconRail.tsx:21-24`).
The hanger mark at the top is the home button — it fires `onSelectMachine`,
same as the machine button (ruled 2026-08-15). `onSelectDesign` is optional
because the entry it renders — the Design system page, below the spacer
beside Settings (the rail's last entry, which keeps its place at the foot and takes `aria-current` like the others) — exists in dev builds only; the shell passes it under
`import.meta.env.DEV` (ruled 2026-08-16, see §9).
Every new high-level screen gets an entry here when it is built, not only a
palette item or a menu link; placement stays provisional until the IA is
reworked (Karthik, round 50, 2026-11-28).

**`SourceListShell`** (`SourceListShell.tsx:4-11`) — `testId`, `width`,
`setWidth`, `collapsed`, `setCollapsed`, `children`. Owns the second column's
width, drag handle, and Finder-style snap-shut below 160px
(`SourceListShell.tsx:12-21`). Width is clamped 200–320px
(`SourceListShell.tsx:51`, `:63`). One shell so two different lists cannot
drift apart on sizing (`:18-21`).

**`Sidebar`** (`Sidebar.tsx:12-27`) — `width`, `setWidth`, `collapsed`,
`setCollapsed`, `selectedItem`, `setSelectedItem`, `inventory`, `assetCounts`,
`detectedEngines`, `linkedRepos`, `loadLinkedRepos`, `onRefreshGlobalCounts?`,
`setError`. It carries no Search row: the palette opens from ⌘K and from the icon rail's
Search button (the row and its `onOpenSearch` prop were removed).

**`ReviewSidebar`** (`ReviewSidebar.tsx:4`) — the review view's second column.

**`DesignSystemSidebar`** (`DesignSystemSidebar.tsx`) — the Design system
page's table of contents: one row per `DESIGN_SECTIONS` entry
(`src/data/designSystemFixtures.ts`); choosing a row scrolls the one page
rather than swapping views.

### Panes

**`ProfilePane`** (`ProfilePane.tsx:53-131`) — `inventory`, `assetCounts?`,
`selectedCategory?`, `selectedAsset?`, `loading`, `stateFilter?`,
`onStateFilterChange?`, `scannedAt?`, `detectedEngines?`, `onRescan?`,
`sortField?`, `sortDirection?`, `onSortChange?`, `onSelectAsset`,
`onLinkAsset`; `issues?` / `onReview?` for the review pill's lines and its
route out; `keptOff?` / `onOpenKeptOff?` for the "Switched off" group; and,
since the engine lens (Phase 1 of
`docs/plans/2026-11-25-ia-global-by-engine.md`), `engines?` (App's
`get_engine_contexts` list), `selectedEngine?` (an MCP host id, `null` for All
engines) and `onSelectEngine?`. There is no Engines tab and no `GlobalTab`
type any more: `selectedCategory` / `onCategoryChange` carry a
`CategoryType`. App reads a tab from a `global:<tab>` route, and a tab chosen
on the pane hands the choice back by setting the route to `profile` —
without clearing the inspector.

*The engine lens.* With an engine picked the list keeps what that engine
reaches, on every tab: a skill, rule or subagent row when its
`get_asset_annotations` reach for the engine (`reachFor`, matched exactly
on the engine context's `engine_key`) is `reached`;
an MCP server row when one of its registrations is an item key of the
engine's `get_engine_context` (the T3 band's filter, unchanged: `filterKeys`,
`inEngineFilter`). Until that context lands no row shows under the
engine's name. A row the backend says the engine does not reach goes to
"Not loaded by ‹engine›" (`NotLoadedGroup`, below); a row with no verdict for
the engine is in neither. While filtered, every section head drops its store
figure ("Skills", not "Skills · 553"): the figure is `get_asset_counts`'
total, which the rows beneath would contradict, and no filtered figure
exists without a frontend count. An emptied tab reads "No ‹kind› matches
that filter" (`narrowed`), never that the store is empty. The tab track's
counts stay store totals.

**The "Switched off" group** (`ProfilePane.tsx`, the block before the Rules
group) — the servers Hanger is keeping while they are switched off for an
engine that switches by removing them (`get_kept_off_servers`, docs/ipc.md
entry 19). No config file declares them, so they are no row of the MCP
servers list and in no figure from `get_asset_counts`: the list's header
keeps its own figure, and the group follows the Tools rows as a
`CollapsibleGroup` (`data-testid="kept-tools-group"`, open by default,
below), its head named "Switched off · ‹keptOff.count›" — the backend's
figure, never the rows'. Each row is a `ListRow` (Task 3 of
`docs/plans/2026-11-26-global-list.md`): the server's icon, the name and
its transport chip, showing only the domain (`transportChipLabel`, below),
then "Off for ‹engine_name›" as the detail; no reach tiles and no figure,
because the server is in no file. A row calls `onOpenKeptOff(key)` with its
`stash:` key, and App opens the server in the inspector without a change of
screen (T4 of the IA plan); the row App names in `selectedKeptKey` reads as
selected, `ListRow`'s selected fill and `data-selected`. It shows on MCP servers and All; a link-state filter
hides it, since a kept server has no link state. With only kept servers,
neither the zero-servers state nor the whole-store empty plane wins: every
predicate that decides the plane reads `keptAny` (`keptOff.count > 0`, a
boolean) or `keptShown` (that, with no link-state filter). With an engine
picked it holds that engine's kept servers only (`keptRows`, by the
context's `stash:` keys) and its head reads "Switched off" with no figure,
since `count` is every engine's. Pinned by `ProfilePaneIntegration.test.tsx`,
`kept_inspector.test.tsx` and `engine_lens_pane.test.tsx`.

**The Skills "Switched off" group** (`KeptSkillsGroup.tsx`, drawn by
`ProfilePane.tsx` straight after the Skills group, or, with an engine picked
and no Skills rows on screen, just before "Not loaded by ‹engine›":
`keptSkillsLast`, round 13 q4 of `docs/plans/2026-11-26-decisions-round-13.md`)
— the skills Hanger is
keeping while they are switched off for every engine (`get_kept_skills`,
docs/ipc.md entry 24; `docs/plans/2026-11-26-skill-switch.md`). A kept
skill's folder is out of the global store, so it is no row of the Skills
group and in no figure from `get_asset_counts`: the Skills header keeps its
own figure, and this group carries the backend's. It is the servers' group's
shape: a `CollapsibleGroup` (open by default) whose head is named "Switched
off · ‹keptSkills.count›", then one `ListRow` per kept skill (Task 3 of
`docs/plans/2026-11-26-global-list.md`) holding the skill's folder name and,
as its detail, "Off for every engine" (`KEPT_SKILL_OFF_LINE`); no chip, no
reach and no link state. A row calls `onOpenKeptSkill(key)` with its
`kept-skill:` key; the row App names in `selectedKeptSkillKey` reads as
selected (`ListRow`'s selected fill, `data-selected`). It shows on Skills and All, and a link-state filter hides
it. A kept skill is off for every engine, so a picked engine keeps every row
and drops only the figure, "Switched off". With only kept skills, neither the
Skills empty state nor the whole-store plane wins: those predicates read
`keptSkillsAny` (`keptSkills.count > 0`, a boolean) and `keptSkillsShown`
(that, with no link-state filter). App reads the kept skills after every scan
and, at once, after every switch (`useMcpSwitch`'s `onChanged`). Pinned by
`ProfilePaneKeptSkills.test.tsx` and `kept_skills_inspector.test.tsx`; the
Design system page shows it with two sample kept skills, one selected.

**The engine selector is the overview card's Engines group** since Task 7
of `docs/plans/2026-11-26-overview-card.md`; `EngineChipRow`, the chip row
that sat under Global's kind tabs, is deleted. The selection is still App's
`selected_engine`, restored on open (Q2 of
`docs/plans/2026-11-25-decisions-round-2.md`) and written on every pick, All
engines as `""`; a stored id the list does not hold reads as All engines. The
crumb follows it: "My machine › Global" for All engines, "My machine ›
Global › ‹engine›" with one picked, its "Global" a button that clears back to
All engines on the same tab. Pinned by `engine_lens.test.tsx` and
`engine_lens_pane.test.tsx`.

**`NotLoadedGroup`** (`NotLoadedGroup.tsx`) — `engineName`, `rows`,
`defaultOpen?`. "Not loaded by ‹engine›", once, at the end of Global's list
while an engine is picked and the backend says it misses something there
(Q4). It is a `CollapsibleGroup` (below), folded by default. **It carries
no figure**: no backend command counts these, and a number made here would
be a frontend count. Each row is a `ListRow` (`data-testid="not-loaded-row"`;
Task 3 of `docs/plans/2026-11-26-global-list.md`): the kind's icon, the
name, an MCP server's `transportChipLabel` chip (the other kinds carry none:
the icon names the kind, where a `getSingularType` chip did until Task 3),
then the reason as the detail — `ReachCard.tsx` → `missTitle`, the Reach
card's own route title for a miss ("Not linked", "Another engine's
format"), so the list and the inspector name one miss one way. A row opens
its asset in the inspector; the header's Link to… is the way to act. Pinned by
`engine_lens_pane.test.tsx` and `global_groups.test.tsx`.

**`CollapsibleGroup`** (`CollapsibleGroup.tsx`) — `id`, `label`, `figure`,
`defaultOpen?` (open), `testId?`, `children`. A group on Global's list that
folds: both "Switched off" groups and "Not loaded by ‹engine›" (Task 3 of
`docs/plans/2026-11-26-global-list.md`). shadcn's Collapsible
(`ui/collapsible`, §5 shadcn) under T3 Code's quiet shelf head
(`collapsible-section-header.tsx`), which is `GroupHead`'s shape made one
`<button aria-expanded>`: `h-8 px-2.5 text-small font-medium text-ink-3`,
`hover:text-ink-1`, the label, a 1px `ui/separator` rule, the figure in
`font-normal tabular` (none where `figure` is null), and a 12px
`ChevronRightIcon` at the end that turns down (`rotate-90`) while open, on
Base UI's `data-panel-open`. T3 hides its rule when a count follows; here it
stays, as `GroupHead`'s does, so the folding heads and the static ones read
as one family. The `<h3>` carries `id`, which its tick jumps to, and an
`aria-label` in the tick's words (`groupHead`). It is the first child of a
`MessageScroller.Item` whose `messageId` matches that existing id, so the tick
jumps the item with `scrollToMessage({ align: "start" })` and the heading
starts at the viewport edge. The panel holds the rows `gap-px` apart and
leaves the page while folded. No animation. The root keeps
`mt-2.5 first:mt-0`; inside an Item, `first:mt-0` leaves the Item's top margin
as the one inter-group gap. Pinned by
`global_groups.test.tsx`; the Design system page shows it with two sample
rows.

**`GroupTicks`** (`GroupTicks.tsx`) — `groups` only. The provider owns scroll
state: `useMessageScrollerVisibility` supplies `visibleMessageIds` in document
order, and the first id also present in `groups` is current; if none matches,
the first rendered group is current. The group items keep the existing
`group-*` ids as `messageId`; `scrollToMessage(id, { align: "start" })` targets
the item whose first child is its existing heading. This replaces the
`IntersectionObserver` and `scrollIntoView` implementation.

The rail remains a `<nav aria-label="Jump to a group">` at
`group/rail absolute left-0 top-1/2 -translate-y-1/2 z-[3] w-12 py-2` inside the
pane's relative wrapper: the whole 48px margin is its hover target. It draws one
`w-12 h-2 pl-3` button per tick group (`group/tick`), holding a
`w-6 h-0.5 rounded-pill bg-ink-2 origin-left` bar that takes ChatGPT's turn
navigator's behaviour. At rest it is `scale-x-50 scale-y-75 opacity-40`, and the
current group's (`aria-current="true"`) `scale-x-75 opacity-90`. With the pointer
on the rail, or a tick holding keyboard focus (`has-[:focus-visible]`), every bar
grows to full size at `opacity-70` (the current one `opacity-100`), each starting
`--i * 12ms` after the last; the tick under the pointer or focus grows furthest
(`scale-x-125 scale-y-150 opacity-100`, written `!` so the rail's later `has()`
rule cannot flatten it). It animates `scale` and `opacity` only
(`transition-[scale,opacity] duration-hover ease-spring`; Tailwind v4 scales
through the `scale` property, so `transform` would not transition), and the
global reduced-motion rule leaves the grown state with no transition. The 24px
bars stay 12px in from the lane edge and disappear below the 48px wide-lane
margin (below 640px). A tick's `aria-label` remains `groupHead(label, count)`
(`{group} · {count}`, or just the label when there is no count). Its preview is
shadcn's `ui/hover-card`: the same title/count, after 100ms, on the right with
an 8px side offset. The card uses `bg-page`, `border-line`, `rounded-inner`
and `shadow-overlay`, with no arrow or animation. Not yet captured in the running app: size, motion and the card's placement.

The scroll content is a static `role="list"` with `aria-live="off"`; each
application-supplied group Item is a `role="listitem"`. MessageScroller adds
one internal spacer marked `hidden` and `aria-hidden`, which is not a list
item. `GroupTicks` renders inside its provider in both panes and in the
Design system's four-group specimen. Pinned by `GroupTicks.test.tsx`,
`ProfilePaneGroupTicks.test.tsx`, `ProfilePaneList.test.tsx`,
`RepoPaneList.test.tsx`, `global_groups.test.tsx` and
`design_system_pane.test.tsx`.

**`ListRow`** (`ListRow.tsx`) — `kind`, `name`, `chip?`, `chipTitle?`, `detail?`,
`figure?`, `figureTone?`, `action?`, `reach`, `switchFor?`, `leadEngine?`,
`muted?`, `selected?`, `onSelect?`, `testId?`. Every row of Global's list: skills, MCP
servers, rules and subagents (Task 1 of
`docs/plans/2026-11-26-global-list.md`), and since Task 3 the kept skills,
kept servers, Not loaded rows and config problems, after T3 Code's two-line
`PullRequestListRow`. A config problem (Appendix A.3/A.4,
`McpConfigProblemRow`) is kind `problem`, drawn with `ExclamationCircleIcon`:
the engine's name on line 1, the Appendix sentence as the detail, no marks,
and no `onSelect`, so it is no tab stop and takes no hover. `testId` keeps a
group's own test id on its rows (`not-loaded-row`,
`mcp-config-problem-row`). The kind's 16px icon
(`KIND_ICON`, shared with `InspectorCap`), then line 1 at `h-[22px]`: the
name, `text-base-app font-medium` (13px, round 18 q3), `truncate`; and on
the right, `shrink-0 whitespace-nowrap`, a server's transport chip
(`max-w-40 truncate`, mono `text-micro`) and `EngineReachTiles`. In Global's
Skills group, a skill whose name another global skill shares takes the chip
too: its folder below the folders the copies share (`skills`,
`skills/synced/73ef…be05`), a name over 12 characters cut to its first and
last four; when two copies share a folder, every copy's label runs to its own
folder (`x`, `x copy`, `synced/0123…cdef/x`; `listRowCopy.ts` →
`sameNameFolders`), with
`chipTitle`, the `~`-folded path, as its `title`; a folder chip is
`max-w-60`, since its end is what differs (Task 3 of
`docs/plans/2026-12-07-skills-hidden-folders.md`, option B, 2026-12-07). Line 2,
`mt-px`: the detail, `text-small text-ink-3 truncate`, and the figure,
`ml-auto shrink-0 whitespace-nowrap tabular text-small`, in `ink-3` or its
tone (`state-danger` / `state-warning`, medium), then `action`
(`list-row-action`, `shrink-0 whitespace-nowrap`, `ml-auto` only when there
is no figure), a row action beside the link state. Line 2 draws only what
exists, never a "—" (Review Focus 5). The row is `px-2.5 py-[7px]
rounded-[6px]`, 1px from the next (`gap-px`); hover is `bg-plane`, selected
is `bg-tint` (the token for selection on the page, which the lane sits on;
the same fill `SearchPalette` and Needs review use) with no ring or border,
Karthik's 2026-12-02 note that T3's page colour and inset `line-2` ring was
"harsh". A selected row takes no hover fill, so hovering it does not change
its colour, and its detail and figure step from `ink-3` to `ink-2`:
`ink-3` on `--tint` is 4.90:1 in light and 4.15:1 in dark, `ink-2` 6.90 and
6.44. A `figureTone` figure keeps its tone (`state-danger` on dark `--tint`
is 4.23:1, unfixed). It takes focus
(`tabIndex={0}`), shows it through the global `:focus-visible` ring, and
selects on Enter (only its own key, so Enter on a tile switch stays the
tile's) or a click; a selection made elsewhere scrolls it into view,
`nearest` for a click and `center` for a palette pick, read from
`SelectionOriginContext` (Karthik's ruling, 2026-08-29). `muted` (a file
that will not parse) takes the name to `ink-3`. Kind `agent`
(`CpuChipIcon`) draws Global's Agents group, reachable only from a saved
`global:Agents` preference (`known-debt.md`), off the retired `AssetRow`
since Task 4. **On a repository** (Task 4; round 18 q4) every row is a
`ListRow` too, with no marks (a repository has no backend annotation) and
line 2 the repository's own words, moved from the retired table's columns
unchanged: the Engine word as the detail (`repoRowDetail`,
`formatEngineLabel`: "Any agent" where no engine owns it) and the State
word as the figure (`repoRowFigure`, from `getRowState`: "Symlinked",
"Tracked copy", "Linked", "Local only", and in their tones "Won't parse"
and "Target missing" (danger), "Drifted · review" and "Foreign"
(warning)). The engine's brand mark the Engine column drew beside its name
did not move: a detail is a string. The words come from `listRowCopy.ts`: `listRowDetail` is a
skill's or subagent's description, or a server's status sentence;
`listRowFigure` is a server's token figure once an engine is picked or its
tool count with All engines (round 18 q1), and for everything else the
beyond-the-store words the table's column printed, with "Global only" where
it printed "—" (round 18 q2). Pinned by `ListRow.test.tsx`,
`listRowCopy.test.ts`, `ProfilePaneList.test.tsx` and
`RepoPaneList.test.tsx`.

Under the repository's own MCP servers, a **Global MCP servers** group (no
figure: the backend gives no total) lists the machine-wide servers that reach
the repository, one row per engine, from `useProjectContexts`
(`get_engine_contexts` with the root as `project`): the server's name, the
engine's name as the detail, and as `action` either "Turn off here", "Off
here" with "Turn on here", or the state word with the read-only reason as its
tooltip and `aria-description`. The action is a text button in `text-small
font-medium text-ink-1`, underlined on hover, so the row keeps its height. A
repository row gets the same action when a switchable item has its
registration key. The group hides under a link-state filter, off the MCP
servers and All tabs, until the contexts arrive, and when they hold no
machine-wide server. Otherwise it draws even when the repository lists nothing
of its own: below the empty or pending plane, which stays true of the
repository's own files (track W's ruling, 2026-11-28). RepoPane runs its own
`useMcpSwitch`, and its `SwitchNotice` is portalled to the body, at the same
spot as App's, so the two can be up at once with the repository's over App's,
each Undo taking back only its own receipt: a known limit until App hands the
pane its switch (Task 9 of `docs/plans/2026-11-28-slice2-per-project-plan.md`;
pinned by `RepoPaneProjectSwitch.test.tsx`). A server the repository's own
file declares, for an engine with a `Project` row
(`can_add_servers_in_project`) and no read-only reason, also gets a ⋮ menu
with **Remove**: the confirm line under the row, then `remove_mcp_server` with
the repository as `project`, and an Undo that sends it too
(`RepoPaneRemoveServer.test.tsx`). Not yet seen in the running app: the
menu's fit beside the state button and the confirm line's width under a row.

**The lane and group heads, on Global and on a repository**
(`utils/listLane.ts` → `laneClass`, `LANE_MIN_WIDTH`, `laneIsWide`;
`GroupHead.tsx`; `hooks/usePaneWidth.ts`). On Global the facet row and the
list each sit in a lane, `mx-auto w-full max-w-[736px] px-12` (T3's
`.chat-content-lane`), inside their own `px-[18px]`/`mx-[18px]` inset so
the two line up. On a repository the facet row sits in the same lane
(`RepoPane`'s `CategoryFilterCards` block, `px-[18px] pt-[18px] pb-3.5`
around `laneClass(laneWide)`), so the tabs share the rows' left edge. On
both panes the facet block and the list sit in `laneBoxClass`, so the lane
keeps 32px clear of a docked overview card; on a repository the macOS
access panel takes the same margin on itself, since a wrapper would void
its block's 45% height cap. Neither pane paints a ground of
its own: both roots are `relative flex-1 flex flex-col min-h-0
overflow-hidden font-sans`, so the sheet's corner shows and a docked card
anchors to the pane. Below 640px of lane
area (`LANE_MIN_WIDTH`, T3's `minChatWidth`) the padding drops to `px-3` and
the ticks go; one `ResizeObserver` on the pane decides (`usePaneWidth`,
shared by both panes), and a zero width (no layout yet) is no answer. Each
pane takes a test-only `forceLane`, and a test-only `forceDock`. A
repository draws `GroupTicks` the same way, for its four groups, and its
overview card docks or opens from the cap exactly as Global's does
(`OverviewHost`). The list is flat on the page: no border, no
column headers, no header-click sorting. A group head is T3's shelf header,
`h-8 px-2.5 text-small font-medium text-ink-3`: the label, a 1px rule
(`ui/separator`, `flex-1`, `--line`), the backend's figure in `font-normal
tabular` (none with an engine picked), and the View control at the end of
the first head on screen on Global; a repository draws no View control.
Heads after
the first take `mt-2.5`. **No head is sticky** (Task 3, Review Focus 3): the
MCP servers head (`data-testid="section-header-tools"`) was, and once the
list scrolled past its rows it sat over the Subagent rows with a stale
"MCP servers 33". T3's heads scroll with their rows, and so do these. The
folding groups draw the same head as `CollapsibleGroup`.

**Global's View control and its unused filter.** View sits on the first
group head drawn, of any kind (`ProfilePane`'s `viewHead`; a folding head is
a button and takes none). Its **Show** group (Everything, Unused in 30 days)
is always there; **Rows** and **Sort** only while MCP rows are on screen.
Unused can be chosen only when `get_unused_assets` (`docs/ipc.md` entry 79)
answers `ready`; otherwise it is disabled with a `captionClass` reason under
its label, and with none before the first reply or after a failed one
(`usageCopy.ts` → `unusedDisabledReason`). The filter is the pane's own
state, kept nowhere (the overview card's "Review unused assets" row turns it
on too, on the All tab), and strict: turning it on clears the link-state
filter, the picked engine and the review pill's filter, and choosing any of
those, or a reply that is no longer `ready`, turns it off. While on, the list holds
what the reply names (skills and subagents by stored path, MCP servers by
name, or by registration key in that view); rules, both Switched off groups
and config problem rows are not drawn; and each head's figure is the reply's.
The tabs' counts stay the store's. A `bg-tint` pill, "Unused in 30 days" with
a `miniIconBtnClass` close ("Remove filter"), ends the tabs' row
(`CategoryFilterCards`' `trailing`). Under it an `info` `DisclosureBanner`,
closed at first, takes the sentence naming which engines were counted as its
summary (`unusedLine` → `counted`) and folds the rest: what is left out
(`leftOut`), then, when a kind's `also` names engines that load listed rows
and that Hanger does not count for that kind, a note per kind naming them
and the kind (`usageUncountedLoaders`; All takes one from each of skills,
MCP servers and subagents, since Codex is counted for servers and not
skills), all from the reply's entries (`tabs`; Rules and Agents have none
and draw no line). With nothing to fold the sentence is a plain
`captionClass` line; with no row drawn under it only "Not shown: …" stays,
as that plain line and without the notes, and with nothing left out either
there is no line. With no row
to draw the pane says "Nothing to review." only when the reply's figure for
the shown tab is zero (All reads `total`, MCP servers `servers`); above zero,
a named asset has no row and no empty state is drawn at all. Either way the
pending plane stands while a scan runs or before the first one lands. The
Rules tab says "Hanger does not count rules." and drops the line. The foot's
"Showing N of M" keeps counting the rows drawn against the global store.
Unverified in the running app: the pill in the tabs' row, the line's wrap and
the two-line disabled choice.

**`RepoPane`** (`RepoPane.tsx` → `RepoPaneProps`) — the same shape plus
`repoPath`, `onRefresh`, `onLinkFromProfile`, `linkedRepos?`,
`onPromoteCandidates?` and `issues?` / `onReview?`, and Global's overview
props: `overviewSlots?`, `inspectorOpen?`, `overviewHidden?` /
`onToggleOverviewHidden?` (the one `overview_hidden` preference), with
test-only `forceLane` and `forceDock`. App keys it by the repository's root
(`key={repoPaneRoot}`), so another repository opens on All with the card's
popover closed; a tab change within one repository is not a remount.

**`NeedsReviewPane`** (`NeedsReviewPane.tsx:11-29`) — `issues`, `counts`,
`kind`, `place`, `selectedId`, `onSelectKind`, `onSelectPlace`,
`onSelectIssue`, `onRescan?`, `scanning?`, `scannedAt?`.

**Empty is a finding, pending is not.** All three panes gate their negative
copy on `scannedAt !== null` — App's `lastScanAt`, set only on
`scan://complete` — so an empty store before the first scan finishes renders
a pending plane instead: `Disc3Icon` at 40, spinning while `loading`
(`FolderSyncIcon` in `RepoPane`, the repo-scoped looping mark for the same
state — `icons.tsx:429-443`), or `FolderClockIcon` at 40 — the entering() mark
whose clock hands sweep once and hold — once no scan is running
(`icons.tsx:518-531`). Headline "Scanning your machine" with a subline that
names the place and is literal about timing ("Assets in the global store show
up here once the scan finishes." / "Assets in ‹repo› show up here once the
scan finishes." — App sets inventory on `scan://complete` and ignores
`scan://progress`, so nothing lands root by root), or "Not scanned yet /
Rescan when you're ready." when no scan is running; all under
`data-testid="scan-pending"` (`ProfilePane.tsx:1039-1054`, `:1105-1111`;
`RepoPane.tsx:624-640`, `:672-679`; `NeedsReviewPane.tsx:220-244`, where it is
the list plane's centred `<span>`: "Scanning your machine. Anything that
needs a decision shows up here once the scan finishes."). Only `empty &&
hasScanned` shows an empty state.

The empty copy itself, reviewed 2026-08-16 (Karthik: "review with
/humanizer") — plain copulas, the app's own nouns, no machine-speak:

- Global, engine folders present but nothing in them: "Nothing in the global
  store yet" / "‹Claude Code and Codex› are here, but their global folders
  hold no skills, rules, MCP servers or subagents yet." — the names come from
  `detectedEngines` (the `get_detected_engines` filesystem probe), joined by
  `joinNames`
  (`src/utils/prose.ts`), singular when there is one. Not
  `assetCounts.engines`, which is built from asset rows and is empty whenever
  the store is (`scanner.rs:34-46,76`) (`ProfilePane.tsx:548`, `:1072-1082`).
- Global, no engine folders: "No engine folders on this machine yet" /
  "Hanger looks in your home directory for the folders Claude Code, Codex and
  Gemini keep there, and found none. Run one of them once, then rescan."
  (`ProfilePane.tsx:1090-1092`). "Engine" throughout — the Engine column, the
  Engines eyebrow and the strip subtitle already say it; the sidebar's
  no-engines subtitle is "No engines yet" (`Sidebar.tsx`).
- Repository: "Nothing in ‹repo› yet" / "Hanger found no skills, rules, MCP
  servers or subagents in this repository. Link one from the global store, or
  add files here and rescan.", CTA "Link an asset from Global" — Global, not
  Profile, per the naming ruling (`RepoPane.tsx:644-663`).
- Category-empty, both panes: a filter that hides every row is told apart
  from a category with nothing in it — "No skill matches that filter" versus
  "No skills in the global store" / "No MCP servers in ‹repo›" with "Nothing
  under this category yet. Pick another, or All." The noun comes from
  `categoryNoun` (`prose.ts`) so an empty Tools view says "MCP servers", as
  the chip does (`ProfilePane.tsx:1113-1135`, `RepoPane.tsx:681-696`).
- Needs review: "Nothing needs a decision. Every link resolves and every file
  parses." and "No issue matches that filter." — unchanged, already plain.
- Both inspectors, nothing selected: "Nothing selected" / "Pick an issue to
  see where it lives and what else it affects." (`ReviewInspector.tsx`) and
  "Pick an asset or a repository to see its details." (`Flyout.tsx`).

Pinned by `ProfilePaneIntegration.test.tsx`, `RepoPaneIntegration.test.tsx`,
`needs_review_pane.test.tsx`, `inspector_avionics.test.tsx`, `prose.test.ts`.

**The Global pane's summary is the overview card** (`OverviewCard`,
Surfaces and controls, below) since Task 7 of
`docs/plans/2026-11-26-overview-card.md`: Global draws no summary strip.
With All engines the card's second section is the store, its total and the
link-state legend; with an engine picked it is that engine's budget, from
`switchCopy.ts` → `engineStripHeadline` and `engineBandFigures`, with MCP
servers measured and the other three kinds "No token figure" (`NO_TOKEN_FIGURE`,
with a tooltip: "{engine}'s skills are counted. Their token cost is not
measured.", T50), except the Skills row's value cell, which reads "Not measured"
until `get_skill_budgets` answers, and for the engine it answers for
(`OverviewCard.tsx`, `overviewCopy.ts` → `skillsFigure`): "≈ n", or "at most ≈ n",
with a `bg-state-warning` dot and a one-line note under the row when over the
listing cap; its bar stays bare. The
MCP mode the MCP servers tab had — "MCP servers · ‹n› tool descriptions
across ‹m› engines" — went with the engine lens
(`docs/plans/2026-11-25-ia-global-by-engine.md`); only its review pill
stays, in the card, listing disagreeing servers on MCP servers with grouped
rows (`mcpMode`). Nothing in the card is a sum made here.

The MCP mode had lost its meter on 2026-08-28 (§1): a `GelMeter` of
answered / not yet asked / can't be asked, which said whether Hanger had
asked each server rather than whether anything was up. The four coverage
counts went with `get_mcp_engine_summary` on 2026-11-25.

**A repository's summary is the overview card too**, since Task 6 of
`docs/plans/2026-11-27-repo-view-parity.md` (round 29, layout A), which
took the summary strip and the hero band off the screen (both retired in Task 7). The card's first
section is "By engine": one row per engine with its asset count ("96
assets", "1 asset"), not buttons and no All engines row, sorted `none` last
then count descending (`RepoPane.tsx` → `engineRows`). The store section is
headed by the folder's name, its caption the assets on All and the tab's own
noun on a kind tab ("48 skills", "9 MCP servers"). Then the nested
repositories, then Needs review and Rescan. No engine is picked, so the card
never shows an engine's budget, and a figure is withheld only while it is a
zero before a finished scan. Global's "By engine" band (T3 of
`docs/plans/2026-11-25-ia-engines-into-global.md`) went earlier: the engine
chips took its slot, then the overview card did (Task 7 of
`docs/plans/2026-11-26-overview-card.md`), and its row filter became the
engine lens (`ProfilePane`, above). No engine tail on the store caption — a
count of engine kinds beside a count of assets read as one figure.

**Three `DisclosureBanner` rows were retired on 2026-08-28.** Undeclared MCP
processes and the scan's own warnings became lines in the review pill's
popover; the nested-repo notice became the engine band's foot row, and
since Task 6 of `docs/plans/2026-11-27-repo-view-parity.md` the overview
card's own section.

- Undeclared processes, on every Global tab rather than only MCP servers:
  one line per group, "Running with no config behind it.", with the pid or
  pid count, the command line and the spawning host as its detail
  (`ProfilePane.tsx:669-673`). The popover is the whole disclosure — there
  is no registration to open, so there is nowhere to route, which is what
  the banner said too (`:660-668`); since the fix wave the action row is
  withheld outright when nothing behind the pill is a `ReviewIssue`.
- Scan warnings, on a project pane: one line per non-TCC warning, "The scan
  skipped something it could not read.", the warning itself as the detail
  (`RepoPane.tsx:287-291`). The macOS TCC panel is untouched and still
  stands above the list plane (`RepoPane.tsx` → the TCC panel).
- Nested repositories: the overview card's own section above its actions,
  "3 nested repos are counted in ‹folder›" / "1 nested repo is counted in
  ‹folder›", with the paths (scrolling inside the card past 120px; nothing
  folds), the depth-cap note and `Promote…` (`RepoPane.tsx` → `nestedFoot`).
  On a kind tab the engine rows above it are withheld, because the
  per-engine figures are root-wide and the tab's are not; the section stays,
  since it is about the folder. Narrowing the rows needs a per-category
  `engines` field on `get_asset_counts`, which does not exist. Karthik's
  ruling, 2026-08-29, kept by Review Focus 2 of the parity plan.

**The pill's figure is the lines it shows.** `StripReview.count` is counted
where the lines are built and allowlisted there — `reviewLineCount` and
`assetReviewLineCount` (`ProfilePane.tsx:700`, `:725`; `RepoPane.tsx:293`) —
never derived inside the strip, where it used to be `counts.drifted +
counts.broken`. Severity follows `issueSeverity` (`reviewIssues.ts:413-415`)
rather than a second rule, so a won't-parse asset is a danger dot here
exactly as it is in the inspector cap's chip, whose popover lines carry their
own severity one by one rather than the asset's aggregate
(`ProfilePane.tsx:680-684`, `RepoPane.tsx:282-286`, `InspectorCap.tsx:271`).

**The action row is `ReviewPillActions`** (`ReviewPillActions.tsx`) — one
component for both heroes, given the pill's `issues`. With none it renders
nothing at all (`:30`), because a pill can be showing lines no `ReviewIssue`
produced — undeclared processes, scan warnings — and those have no asset to
open; `Needs review →` used to route to a Needs review pane that answered
"Nothing needs a decision". `Show in list` is withheld whenever any issue is
a duplicate, because the `needs-review` filter is broken-or-drifted only and
would filter that line straight back out (`:40`).

**`DesignSystemPane`** (`DesignSystemPane.tsx`) — `section` only. The page
described in §9.

**`RecentChanges`** (`RecentChanges.tsx`, props at `interface
RecentChangesProps`) — `changes`, `onUndo`, `onRedo`, `onRestore`. Every write Hanger
made to an engine's configuration, with the servers and skills it keeps off,
newest first (`get_recent_changes`, docs/ipc.md entry 29). Its sheet,
`RecentChangesSheet`, reads and writes through `useRecentChanges` and is the
`selectedSidebarItem` value `recent`: no source list, the link map's
precedent, with a rail item below Needs review, so `<main>` leads with both sheet corners (App's
`noSourceList`), the crumb reads "My machine › Recent changes", and ⌘K's
"Go to" group is the way in, before the first scan too (Gate L1, Option C,
of `docs/plans/2026-11-28-slice4-recent-profiles-plan.md`; `goToActions`,
through the palette's `scanFreeActionsFor`). The sheet reads the list again
whenever App's `changedTick` moves, so a switch made elsewhere shows up. The heading carries
the backend's `count`; before the list arrives it carries no figure and
nothing else is drawn, and an empty list says "No changes on record." Once
the list has arrived, `RECENT_COVERAGE_LINE` sits under it. A row is a
two-column grid: its line (`recentChangeLine` in `utils/switchCopy.ts`, the
switch's own lines with the full stop dropped, the project after it in ink-2)
over a caption of `timeAgo` and the path, and a `miniSetClass` set of Undo
and, for file and key writes, Restore (a key write's is unavailable and its
tooltip says why). A vendor CLI write (`cmd:` id, `source: "vendor_cli"`) has no
Restore, and Undo only when the backend sends `undoable: true` (`vendor_cli::can_undo`:
a skill-switch receipt with its reverse; Claude and `gh` receipts stay unavailable
until 5c), which calls `undo_vendor_change`; its line is
`vendorLine`, "Changed {name} with {engine}'s own command" ("a vendor's" with no
engine), signed in the naming round's P4 addendum. An install Hanger made (`verb` `install`, an
`install:<record id>` reverse) is undone by moving its folder aside, and its row then says where
(`installUndoLine`: the folder's path under Hanger's data folder, or that the person's own changes
went with it). While the folder is still set aside the backend sends `redoable: true` and the same
`miniSetClass` holds a **Redo** (`RowButton`, no reason, beside the unavailable Undo): it calls
`redo_vendor_change` (docs/ipc.md entry 72), says "{name} is back in the global store." under the row
(`installRedoneLine`) and reads the list again, which draws Undo for it once more; a refusal puts
`installRedoFailureLine`'s line under the row and keeps the button. No other row has a Redo, and
`onRedo` is optional: a host that leaves it out draws none. Restore opens an inline warning on a `bg-plane` ground
(`restoreWarningLine`, "Restore this copy" filled, "Cancel" outlined) and
writes only from its own button, never a dialog. That tinted box is a
confirmation control, part of the row's Restore: it is not a notice, and
not a precedent for a banner beside `DisclosureBanner`. An
unavailable button is `aria-disabled`, not `disabled`, so its tooltip and its
description can say why; a refused write puts its failure line under the row
in `text-state-danger`. Pinned by `RecentChanges.test.tsx`.

**`ProfileControl`** (`ProfileControl.tsx`, props at `interface
ProfileControlProps`) — `profiles`, `focusSave`, `onSave`, `onDelete`,
`preview`. The Presets sheet's body (Gate L2 of
`docs/plans/2026-11-28-slice4-recent-profiles-plan.md`; the noun is Preset,
the code's stays `profile`): an h3 "Presets", an explainer under it (`PRESET_EXPLAINER`, one `quietLineClass` paragraph, then a `role="group"` named by `PRESET_STEPS_HEAD`, "How to use it", of four numbered `<p>` lines, not an `<ol>`, so the sheet's own `list` and `listitem` stay the preset rows; always drawn, with presets, with none and before the list answers, never dismissible, `max-w-[560px]`; the steps name the controls through `SAVE_AS_PRESET`, `SAVE_BUTTON`, `LOAD_BUTTON` and `EVERYTHING_ELSE_OFF`, the constants the controls draw), the save field ("Save as
preset", placeholder "Preset name", a filled mini "Save") over
`PRESET_SAVE_HINT`, then the saved presets, one row each, `presetRowLine`
(the backend's `server_count`, singular at one through `countNoun` in
`utils/prose.ts`, and `timeAgo`) beside an outlined Load and Delete. Delete is
one click with no Undo, as the plan gives it; its tooltip, also its
description, says what it does. A taken name says so inline with Replace
(filled) and Cancel, never a dialog; any other refusal is its
`profileErrorLine` in `text-state-danger`. Before `list_profiles` answers no
list is drawn; once it answers with none, `NO_PRESETS` stands in for it.
Load opens `ProfilePreview` under the row, and the preview stays open when
`loadProfile` resolves false (a planned change's key was busy, so nothing
was sent). The sheet,
`PresetsSheet` (the default export), is the `selectedSidebarItem` value
`presets`, Recent changes' mechanism: no source list, and a rail button
(`onSelectPresets`, `AdjustmentsHorizontalIcon`, below Recent changes), so
`<main>` leads with both sheet corners (App's `noSourceList`), the crumb
reads "My machine › Presets", and ⌘K's "Go to" group carries "Presets"
(`goToActions`). It hands a load to `useMcpSwitch.loadProfile`, so the notice
is `SwitchNotice`'s. **`PresetMenu`**, in the same file, is the overview
card's control: an outlined mini "Presets" with a 12px chevron, opening
`OverflowMenu` (on `ui/dropdown-menu`) from its right edge with Save preset…,
Load preset… and Recent changes. App's `openPresets` opens the sheet with
the field focused, on its list, or Recent changes. Pinned by
`ProfileControl.test.tsx` and `overview_window_bar.test.tsx`.

**`PluginsPane`** (`PluginsPane.tsx`) is Claude Code's plugins as their own
screen: `selectedSidebarItem` `plugins`, a rail item (`PuzzlePieceIcon`, directly
after Link map, above the divider), the same sheet mechanism as Presets
(`noSourceList`, both corners), crumb "My machine › Plugins", telemetry screen
name `plugins`. `PluginsList` is the host-agnostic body: Plugins and Marketplaces
headings whose figures are the backend's `count` and `marketplace_count`, a row
per plugin (Turn on or Turn off, Update, Uninstall; Update and Uninstall ask
inline in a `bg-plane` panel, never a dialog), and a Files group of Hooks file
and Plugin cache rows that exist only when the path does. The default export
reads `get_claude_plugins` when it mounts, never on a scan, and draws its notice
through `SwitchNotice`. Pinned by `PluginsPane.test.tsx`,
`useClaudePlugins.test.ts` and `plugins_rail_route.test.tsx`.

**Settings is a screen, not an overlay** (0.9.1, round 58 of
`docs/plans/2026-11-29-decisions-round-58.md`). The foot entry "Settings" opens
`selectedSidebarItem` `settings`, a sheet screen like Plugins (`SHEET_SCREENS`, both top
corners through `sheetClass`, telemetry screen name `settings`, ⌘K "Go to" entry through
`SETTINGS_HEADING`). It has no close button; the rail leaves it. The detected-editors
list is read while the screen is selected, whichever section shows. `SettingsPane` is the
shell: a vertical `Tabs` root holding the section list (`SettingsNav`) and, beside it, a
column that scrolls on its own (`max-w-[640px]`) with one `TabsContent` per section.
The sections are the `SETTINGS_SECTIONS` registry in `src/components/settings/sections.tsx`
(`{ id, label, icon, component }`: General, AI keys, Data, Permissions, About); a new section is
one entry, and the nav, the panels and the crumb all read it. Each `component` takes
`SettingsSectionProps` (`settings/types.ts`) and uses the props it needs: `GeneralSection`
(Theme and Editor in one group, Update checks in a group titled Engines, and Crash reports
and Usage analytics in a group titled Privacy: all three on/off rows are `Switch`es, each
named through its row's `htmlFor`; Privacy was a section of its own until 0.9.2, and
`resolveSettingsSection` maps a saved `privacy` to `general`), `DataSection`
(export and import, with the pending-import inline confirm in the Import row's `below`
slot, never a blocking dialog, both its buttons disabled while the import runs and the
confirm left up if it fails; under them an untitled second group with the "Count calls from
session files" `Switch` (`usageCounting`, its description in `utils/usageCopy.ts`, and in the same
row's `below` slot one `captionClass` line, from the same file, saying what counting keeps and that
none of it is sent, and under that line, only while `useUsageProgress` has a percent and `usageCounting`
is not `false`, `ReadingProgress` (below): `Reading session files`, the percent and the bar, the same for
a first read and a later one) and "Clear call history", whose Clear… opens the same kind of inline confirm
before `clear_usage_history`,
the result said in the section's notice or error box and never the backend's code. While
`usageCounting` is `null`, unread or failed, that switch is disabled, carries no `aria-checked`
and rests its bead mid-track (`--sw-p` 0.5), so it never reads as off; pinned by
`settings/DataSection.test.tsx`), `AboutSection` (the version, drawn only once
`getVersion()` resolves to a non-empty string), `AiKeysSection` and `PermissionsSection`
(below). `SettingsPane` hands every section its own `onSection` too. Only the chosen
section is mounted, so a section's own state, a pending import, is dropped when the
person moves to another one. The chosen section is `settingsSection` in `App`, restored
from the `settings_section` preference with the others and written when the nav changes
it; the stored string is resolved at render by `resolveSettingsSection`, so an unknown id
shows the first section, and the crumb's last segment is `settingsSectionLabel`: "My
machine › Settings › General". `settings_section` is a preference like
`selected_sidebar_item`: a person's choice, kept across launches. `EditorSetting` draws
the control only (the chips, or "Choose an app…"); its row supplies the label and
description. Pinned by `settings_route.test.tsx`, `settings_sections.test.tsx` and
`settings/sections.test.tsx`; `SettingsPane` has a specimen on the Design system page.

**Settings' screen system** (`docs/plans/2026-11-30-settings-ia.md`, "The screen system";
four flat components in `src/components/`, so the design-system coverage guard reaches
them, each with a specimen). `SettingsSection` is a level-3 heading in `sectionHeadClass`
over a column of groups. `SettingsGroup` is an optional title in `groupLabelClass` above a
flat card (`border-line`, `rounded-inner`, no fill) whose children are separated by
`Separator`, with an optional footer in `captionClass` under it; a titled card is a `group`
named by its title, an untitled one carries no role. `SettingsRow` is a label (body, `text-ink-1`;
a real `<label>` only when `htmlFor` is given) and an optional description in `captionClass`
on the left, the control in a `shrink-0` slot on the right, wrapping under the label when
narrow, and a `below` slot at full width. `SettingsNav` draws the section list as Base UI
tabs through `ui/tabs.tsx` inside a `Tabs` root its caller owns (vertical, controlled by
value): `TabsList` takes `variant="list"` (a bare column, no pill track; `default` is
unchanged), `activateOnFocus` and the name "Settings sections", and each `TabsTrigger` is a
14px icon and a label on the sidebar's own row (`h-8`, `rounded-pill`, `bg-sidebar-sel
text-sidebar-sel-ink font-medium` when `data-active`, `text-sidebar-ink` otherwise). `ui/tabs.tsx`
also gains `TabsContent`, the panel. Pinned by the `Settings*.test.tsx` files beside them;
`SettingsClassContract.test.tsx` pins class strings only, since happy-dom measures no layout.

**`Switch`** (`ui/switch.tsx`) — Base UI's Switch, hand-built over the primitive (`shadcn add
switch` was not run) and restyled to Hanger's tokens; every on/off setting uses it, never a pair
of pressed-state buttons or a checkbox (Karthik, 2026-11-30: the On and Off pills "look like a
toggle" without being one). Base UI owns the behaviour: a focusable root with `role="switch"`
and `aria-checked`, Space toggles, and a hidden checkbox takes the `id`, so a `<label htmlFor>`
names it and a click on the label toggles it. The state is position and glow, never words: a
36 by 20 pill track with a 1px edge, drawn as glass since 2026-12-02 (Karthik: "L5 · Inner light with L1
glass bleed on pressed etc, disabled gets goes grayscale"; the demo is
`docs/design-ref-prototypes/2026-12-02-liquid-glass-switch-variants.html`). Two utilities in `index.css`,
`glass-switch` (the track) and `glass-switch-thumb` (the bead), draw it, and `LayerSwitch` draws through the
same two, so the sizes cannot drift. The track is a translucent `--switch-glass-fill` with a top sheen and a
backdrop blur (`--switch-blur`); under it an aqua glow (`--switch-glow-*`, a `::before` radial gradient) sits
beneath the thumb and follows it. **One animated number drives it:** `--sw-p` (0 off, 1 on, 0.5 mixed) is a
registered `@property`, set by `data-checked:[--sw-p:1]` and transitioned once, on the track, with the one
spring and `--dur-hover`. The glow's centre (29% to 71% of the track) and strength (0.25 to 1; off keeps the
demo's faint glow), and the bead's `translate`, are all `calc()` of that one inherited value, so they move
together by construction and the bead carries no transition of its own. The bead is `--sw-thumb` (14px) and
travels `--sw-travel` (16px), both set on the track. **The press is on pointer-down:** `:active` on the track
(or on an enclosing enabled `button`, for `LayerSwitch`) sets `--sw-press: 1`, a second registered number on
`--dur-press`, which stretches the bead to 1.5x and shortens its travel by the extra width so it stays inside
the track; the bead's fill drops to `--switch-thumb-lens`, clear glass with a `--switch-lens-blur` backdrop blur
(the only moment the bead blurs). The bead is white glass in both themes, not the old `on-fill` and `ink-3`
thumbs: state is position and glow only. Disabled (Base UI's `disabled`, `data-disabled`) goes `grayscale`
and `opacity-50`, in both themes; it is not the pending state of a write
in flight, which no `Switch` has (a setting not yet known is disabled too: `DataSection`, above). Reduced transparency
drops the blurs and fills the track with `--plane-2` (the pressed bead keeps its rest fill); reduced motion is
the global rule at the foot of `index.css`, which sets every transition to none. The cost: every track is a
compositor layer with a backdrop blur that re-renders as the sheet scrolls under it, and the MCP lists hold
dozens. No focus-ring utility: the one global ring shows on keyboard focus. Base UI
calls `onCheckedChange(checked, details)`; a caller passes `(on) => handler(on)` when its handler
takes one argument. Pinned by `ui/switch.test.tsx`, whose class-contract and stylesheet halves read class
strings and the CSS as text, since happy-dom paints nothing, measures no layout and resolves no token; specimen on the Design system
page, off, on, labelled and disabled. `LayerSwitch` (§7) draws the same look at 26×16 inside the MCP, skill and link-map
buttons that keep `aria-pressed`.

**The AI keys section** (`AiKeysSection`, `src/components/settings/AiKeysSection.tsx`; copy in
`src/utils/aiKeysCopy.ts` from the 0.9.2 addendum of `docs/plans/2026-11-28-naming-round.md`;
commands in `src/utils/aiKeysClient.ts`, docs/ipc.md entries 60 to 64). `AiKeysSectionView`
takes an `AiKeysApi` and draws a lead in `captionClass` (two sentences, two `<p>`s in one block: where a
key goes, then `AI_KEYS_SENDS`, what the Agent sends to the provider, naming-round A10), then one titled `SettingsGroup` per
provider in the order Anthropic, OpenAI, Gemini, so each is a `group` named by the provider.
A group's first row is the key state in the row-label slot (`Saved in your Keychain.`, `Found in
your shell profile. A key saved here takes priority.`, `No key saved.`; nothing while
`get_ai_key_status` is pending, because pending is not a finding) and, in the control slot, a
`type="password"` field (`autoComplete="off"`, `spellCheck={false}`, no `name`, accessible name
`{Provider} API key`), a `miniBtnClass` Save and, only for a `keychain` key, Remove. The key is
never in React state: `ProviderGroup`'s `save` reads the field's own value, empties the field in
the same tick and passes the string to `setKey`, whether the call then succeeds or fails; Enter
in the field saves too. Focus returns to that group's key field when a save settles, either way, and
when a remove succeeds (a disabled Save and an unmounted Remove would otherwise drop it). The result line (`Saved.`, `Removed.` or the mapped failure from
`saveFailedLine`) sits in the row's `below` slot, `role="status"`, in `text-state-danger` when
it failed, and the next action replaces it. A provider with a key of any source gets a second row,
`Model`, holding a native `<select>` (the `LinkPanel` rule picker is the precedent) fed by
`list_ai_models` (asked again after every save and every remove, since a shell key may be all that is left) and written by `set_ai_model`; a failed write puts the old pick back. A `null`
pick draws an empty hidden option so the first model is not shown as chosen. `get_ai_key_status`
failing, or answering with a shape `parseKeyStatus` refuses, draws one line under the lead and
leaves every key field usable. `AiKeysSection` is the registry entry (the live api); the Design
system page's `AiKeysSection` specimen draws the View from `SAMPLE_AI_KEYS_API`. The coverage
guard reads only `src/components/*.tsx`, so it cannot see this file; the specimen is by hand.
Pinned by `AiKeysSection.test.tsx` and `aiKeysClient.test.ts`.

**The Permissions section** (`PermissionsSection`,
`src/components/settings/PermissionsSection.tsx`; strings signed 2026-12-03 in
`docs/plans/2026-12-03-usage-slice1-count.md`, "Strings") says what Hanger reads and what is
blocked. Two titled `SettingsGroup`s: "From your engines" (Session files, Engine folders) and
"Only if you use them" (Repositories in protected folders, Keychain), the second carrying the
footer "Hanger does not ask for Full Disk Access." Each `SettingsRow`'s control is the state as a
pill and at most one `miniBtnClass` action. The pill (`pillClass`, a local constant) is 22px tall,
`rounded-pill`, `text-micro font-medium` (the 11px badge size; `typeRoles.ts` has no badge role),
with a 12px icon before the word; its tone follows "Pill colours" in
`docs/plans/2026-12-03-usage-slice1-decisions-3.md`: Allowed (the label for both `reading` and
`allowed`) and Key saved are `bg-success-tint text-success-text-on-tint` with `CheckIcon`; Not
readable, Blocked and Blocked by macOS are `bg-warning-tint text-warning-text-on-tint` with
`ExclamationTriangleIcon`; Not checked yet is `bg-plane-2 text-ink-2` with `ClockIcon`; Turned off,
Nothing to read and No saved key found are `bg-plane-2 text-ink-2` with `MinusCircleIcon`. The
classes are pinned by `PermissionsSection.test.tsx`; how the pill looks is a screenshot's to show.
Actions: Turned off has Turn on (`usage_counting`,
written before App changes its own flag, so the refetch reads the stored value), either blocked
state has System Settings (`open_privacy_settings`, no argument), Not readable has Reveal when
the row names a path, and the rest have none. A row with a `null` state draws no pill. The
three report rows are `get_permission_report`'s, asked on mount, when counting changes, when
a scan finishes (`scannedAt`) and on window focus; while counting is on and a row's state is `null`, also every 2 s for at most 30 s
after any of those but focus. It is also asked once when a read's percent goes back to `null`
(`useUsageProgress`): a first read can outlast the 30 s and leave the Session files row blank.
The Keychain row asks `get_ai_key_status` once a mount (each call starts a login shell): a "Key
saved" pill when any provider's key is in the Keychain, else a "No saved key found" pill with
Open AI keys; a pending or failed reply draws no pill. When a row is blocked or not readable, one `warning`
`DisclosureBanner`, closed, sits above the groups and lists those rows' paths (no list when
they name none), which go to no analytics. Pinned by `PermissionsSection.test.tsx`. The Design system page has no specimen of
its own for it: it shows inside the `SettingsPane` specimen once chosen, and asks live commands
there.

**The Agent has no screen and no inspector tab.** Both went in 0.9.2 with the Ask
bar (plan R13): the rail has no Agent entry, `selectedSidebarItem` has no `agent`
value, and a stored one lands on Global and is written back as `profile`
(`isKnownItem` in `App.tsx`; pinned by `ask_bar_shell.test.tsx`). `AssetDetail` and
`McpServerDetail` carry two tabs, Content or Tools and Details, and `Flyout` holds no
agent state. The telemetry allowlist `SCREENS` lost `agent` the same day, so ten names
remain. The Ask bar (Surfaces and controls, below) is how the Agent is asked.

**`ProfilePreview`** (`ProfilePreview.tsx`, props at `interface
ProfilePreviewProps`) — `name`, `plan`, `error`, `everythingElseOff`,
`onToggleEverythingElseOff`, `stale`, `onLoad`, `onCancel`. What loading a
preset would change (`preview_profile`, docs/ipc.md entry 35), on a
`bg-plane rounded-soft` ground at lane width under the preset's row: an h4
"Load {name}", then "{change_count} will change" with a line per change,
"{already_count} already set that way", and "{skipped_count} Hanger will
leave alone" with a line per skip and its reason (`skippedLine`, which reuses
`readOnlyLine`), each figure the backend's and a group with none not drawn;
"Nothing to change." stands in for the first and disables Load. The "Turn
everything else off" checkbox, described by its hint, asks again; Load waits
(`stale`) until that answer is in. Pending draws nothing. The default
export, `ProfilePreviewSheet`, asks `preview_profile` and hands the
checkbox and the plan's changes to `onLoad`. Pinned by
`ProfilePreview.test.tsx`.

**`LinkMapPane`** (`LinkMapPane.tsx`, props at `interface LinkMapPaneProps`)
— `graph`, `loading`, `showProjects`, `onToggleProjects`, `onOpenProject`.
Selection is the pane's own state, not a prop. The map: SVG columns at a
fixed logical width of 880, viewed through an Apple-Maps camera — drag
pans, pinch and ⌘/ctrl-wheel zoom at the cursor, two-finger scroll pans,
`+`/`−`/Fit controls in the corner. Camera arithmetic is a pure module
(`src/utils/linkMapCamera.ts`): anchored zoom keeps the world point under
the cursor stationary; clamping allows half-a-window of overscroll; scale
is bounded `MIN_SCALE`–`MAX_SCALE`. Stroke carries mechanism (solid
symlink, dashed tracked copy), colour carries state (`text-ink-2`,
`text-state-warning`, `text-state-danger`). The legend maps the same
exhaustive enum lists the renderer matches on (`linkMapLayout.ts`,
`EDGE_MECHANISMS`/`EDGE_STATES`), so it cannot describe a style that is
never drawn. **The canvas is the whole sheet** (Karthik, 2026-12-01): the
viewport has no padding, border or ground of its own (`m-px` keeps the
sheet's hairline, `rounded-plane` clips the dot grid and the svg to the
sheet's corners), and takes no `--ask-clearance` — a canvas has no last row
to scroll clear, so the floating Ask bar draws over the map and stays
clickable. The legend is a passive `bg-plane` bar on the map's top edge
(`absolute top-3 left-3`, `border-line`, `rounded-inner`, `pointer-events-none`
so a drag that starts on it still pans), stepping to `left-[324px]` while the
docked card holds the left edge; it wraps rather than reaching the layers
control. `+`/`−`/Fit sit on the right edge at mid-height, not in a corner,
because no corner of the foot is clear of the idle pill at every width.
`fitCamera(content, viewport, insetTop, insetBottom)` takes `LEGEND_INSET`
(56px) and `ASK_CLEARANCE_PX` (`askClearance.ts`, pinned to `--ask-clearance`)
so the content centres in the band between the legend and the idle pill while
the canvas keeps the full height; the existing `ResizeObserver` on the viewport refits on every size
change. Projects are a layer, toggled inside a Maps-style layers
control in the canvas's top-right corner (default off, persisted as
`linkmap_show_projects`); hiding them takes their edges and re-spreads the
columns (`layoutLinkGraph` `kinds` option). Node text truncates in the
middle toward the tail (`middleTruncate`) so paths stay inside their boxes;
the detail card carries the full path. Clicking a box or an edge label
docks `LinkMapPlacecard` (below).

**The map states its own diagnostics in one place.** Directly under the
layers control sits an alert control that appears only when the map has
something to say — a warning triangle in `text-state-warning` when a
recorded link could not be drawn, an info circle otherwise. It opens the
same docked placecard, with the notices as its body.

Unread notices carry a **macOS-style dot** at the control's corner:
`w-2 h-2 rounded-pill bg-state-danger ring-2 ring-page`, the icon rail's
count-badge anatomy (`IconRail.tsx:105`) one size down and without a
numeral — how many notices there are is not the point, that you have not
read them is. It is red in both variants, badge convention over severity
semantics, so `--state-danger` here means unread rather than dangerous. The
control's `aria-label` gains ", unread" so the dot is not colour-only.
"Read" is the exact notice set — ids plus warning strings — recorded as a
signature and persisted by App under `linkmap_notices_seen`, mirroring
`linkmap_show_projects`. So opening the placecard clears the dot for good,
revisiting the view does not raise it, and a rescan that turns up a warning
nobody has read does. The map view carries **no
`DisclosureBanner` strip**: it is the one view whose whole content is a
canvas, and a permanently expanded notice above it costs the height the
canvas exists for. Both the control and the card body render from a single
`MapNotice[]` built where the graph is read, so no copy is stated twice.
This is a stated exception to the rule (`.claude/rules/known-debt.md`) that
non-blocking diagnostics use `DisclosureBanner`, not a new banner component. Geometry is
a pure function: stable sort on (label, id)
within columns, bézier paths from endpoint coordinates only. The graph
itself — nodes, counts, edge states, even which empty state the view is in
— arrives computed from the backend `link_graph` command
(`src-tauri/src/linkmap.rs`); the pane derives nothing.

**Hover focus.** Hovering a node sets `hoveredId` (`LinkMapPane.tsx:202`);
the focus set is that node, its edges, and their other endpoints —
`focusedEdge` / `focusedNode` (`:390-394`), set and cleared by each node
group's `onMouseEnter` / `onMouseLeave` (`:497-498`). Everything outside
the focus set dims to `opacity-35` under `duration-hover` (`dimClass`,
`:395-396`), applied to every edge group (`:456`) and every node group
(`:499`).

**The state dot.** A node that is the destination of a drifted or
dangling edge carries an 8px dot (`r={4}`), inset 10px from its top-right
corner and ringed in `--page` (`stroke-page`; `data-testid="map-state-dot"`,
`:549-565`). `worstStateInto` (`:400-405`) reads only edges into that
node and checks dangling before drifted, so the worse of the two wins
when a node has both; the store is every edge's source and never carries
the dot.

**The layers panel.** Three switch rows under "Show on map"
(`data-testid="map-layers-panel"`), each a `layerRowClass` button with
`aria-pressed` holding the shared `LayerSwitch` (§7): Projects
(`chip-projects`), whose state (`showProjects`) is a prop persisted by App
as `linkmap_show_projects`, default off, as above; Unlinked roots
(`chip-unlinked`, `showUnlinked`, pane-local, default on); and Only
drifted and dangling (`chip-faults`, `onlyFaults`, pane-local, default
off).

**`LinkMapPlacecard`'s node body.** A section-format `ListCard` with one
row per kind of count — Assets always, then Skills, Rules, Subagents and
MCP servers only when that count is above zero (`LinkMapPlacecard.tsx:332-370`).
A store node's card also carries a `Linked from` row, worded to how many
engine roots reach it (`:371-378`). A project node with rule assets gets
a second card headed "Rules here", one row per rule name (`:380-396`).
Exactly one mini action per node kind — `Show its assets` on an engine
root (`:397-404`), `Open project` on a project (`:405-412`) — each a
`miniBtnClass` button inside a `miniSetClass` row. A node with a finding
carries `FindingChip` in its head, beside the title (`:300-311`).

**Store→engine edges are always linked symlinks.** `build_link_graph`
inserts a store→engine edge only as `(EdgeMechanism::Symlink,
EdgeState::Linked)` — an entry reaches `engine_links` by having already
resolved into the store, so there is no other state to derive
(`linkmap.rs:434-436` states this, `:442` does it). The only edges that
can carry `drifted` or `dangling` are project edges from the `links`
table. So the state dot and the finding chip — both keyed to a node's
worst incoming state — can appear only on project nodes; an engine root's
incoming edge is always linked, and the store is never a destination at
all.

### Inspectors

Two inspectors exist with different payloads, mounted per view rather than one
generic panel: `AssetDetail` for assets (`AssetDetail.tsx:76-89`: `asset`,
`inventory`, `onDocumentPath?`, `annotation?` — `onLink` moved out this phase,
replaced by `onDocumentPath`, since the panel no longer opens the link flow
itself; see below) and `ReviewInspector` for issues (`ReviewInspector.tsx:6-13`:
`issue`, `position`,
`outOf`, `onClose`, `onSkip`). `ReviewInspector` documents that `position` and
`outOf` are not totals of anything, because the list is already filtered
(`:8-9`). `McpServerDetail` is a third, for MCP servers — props `server`,
`verified`, `onVerify`, `onAutoProbe`, `declined`, `verifying`
(`McpServerDetail.tsx`, Props). It asks for a tool list when it opens rather
than behind a button: `onVerify` is the user's own re-check and always reaches
the server, `onAutoProbe` is the panel's question on open and may be answered
from the store without starting anything. It asks about **one launch at a
time** — two launches probed at once start two third-party processes at once.
`declined` carries the launches the backend refused to spawn because they are
already running; it comes from the answer, never from the panel's own
`reg.running`, which can be minutes old. `verifying` is a list, not one key,
so the panel can see that a request of either kind is outstanding.

**Both inspectors open on their breakdown, not their identity.** `AssetDetail`
switches Content/Details, defaulting to Content (`AssetDetail.tsx:133`, tabs
`:351-358`); `McpServerDetail` switches Tools/Details, defaulting to Tools and
resetting to it on every new server so a stale Environment tab never survives
a selection change (`McpServerDetail.tsx:403-406`, tabs `:666-688`). Both
switches are the same `UnderlineTabs` (Surfaces and controls, below). Every
section beneath either tab strip takes the section format: an eyebrow label
(`sectionHeadClass`, `AssetDetail.tsx:435`; a plain `<h3>` on the MCP side,
`sectionHeadClass`, `McpServerDetail.tsx:891`) above a `ListCard`/`ListCardRow`
stack.

**The identity row moved out of the panel and into the cap; what survives
above the tabs is three pieces with nothing between them.** Selecting an
asset used to earn Flyout's eyebrow row a `kind · place` pair; `targetAsset`
now renders `null` there instead (`Flyout.tsx:689-697`), because that
identity lives in the cap and restating it a second time would be "the
'moved, never copied' rule's exact failure mode" (the panel's own comment,
`Flyout.tsx:619-624`). For a plain asset selection the eyebrow row now has
nothing left to say at all: `eyebrowShown` is `false` whenever nothing but a
bare `targetAsset` would have earned it (`Flyout.tsx:586-588`), so the row
simply does not render — and the step it would have opened up beneath the
title goes with it, because that step is the header column's own `gap-1`
(`:645`) rather than a margin either row carries and has to switch off. The
eyebrow still renders for what is not a plain asset selection — the link
flow's own "Back to ‹name›" nav (`:677-685`), a bubble scope with no asset
drilled into, or the empty-MCP category label — plus, independently, a
layered-rules flag that can sit beside any of them.

**The Tools filter's empty body is the generic one, since 2026-08-28.** With
Tools selected and nothing picked, the header still names the category and
the scope — "MCP servers · Global" — because the pane's own filter already
says what an empty result set would have held (`Flyout.tsx:576-577`, drawn
at `:690-703`). The body beneath is the same "Nothing selected" / "Pick an
asset or a repository to see its details." that every other empty selection
gets (`Flyout.tsx:880-888`). It was `McpEngineSummary` until this date — a
per-host table the panel fetched for itself, and only on the global pane,
since the read was machine-wide. That component is deleted and its rows are
the hero's band, where the figures sit beside the numeral they qualify
instead of in a panel that appears only while nothing is selected.

Below that, the header is exactly: the cap's identity row — kind glyph, a
sentence-case `kind · place` caption line, a finding chip
(`InspectorCap.tsx:199-242`; the caption itself is `captionClass`,
`typeRoles.ts:16`, rendered at `InspectorCap.tsx:250-258`; the cap itself,
Surfaces and controls below) — then Flyout's title block
(the `<h2>`, `Flyout.tsx:654`), then `AssetDetail`'s own `UnderlineTabs`
switch. Nothing else: `AssetDetail` used to open with a state line, a path
chip and a Link/Open action row, each behind its own `border-b border-line`,
all now gone — the render goes straight from the panel's outer div to a
comment recording the move and then the tab switch, with no hairline of its
own left in that gap (`AssetDetail.tsx:346-358`). One hairline still stands
in the assembled header: Flyout's own `border-b border-line`, beneath the
title and above the tabs (`Flyout.tsx:646`) — untouched by this phase, and it
falls between the title and the tabs, not between the cap and the title,
where nothing separates them at all.

**The inspector opens like every other screen, and its title sits on the
rhythm.** The header is `pt-[18px] pb-1.5` and the tab labels are `py-2`
(`Flyout.tsx:645`, `UnderlineTabs.tsx:62`): 18 from the sheet's rule to the
title block, the same 18 the block keeps from its sides, and 6 + 8 = 14 from
the title block to the tab labels — the gap every pane uses under its
opener. Ruled 2026-08-28 ("make it consistent") after a day at `py-2`, which
had put the title 8 under the rule while every pane had just moved to 18.
`ReviewInspector`'s title block opens at the same `pt-[18px]`
(`ReviewInspector.tsx:95`). The rest of that measurement stands as recorded —
measured on the running build at
1173×808 — and re-measured there unchanged after `bcc98a8` moved the
eyebrow below the title — that lands 28px of ink-to-ink air above the title
and 24px below: even enough to read as one rhythm, and closer below so the
title belongs to the tabs beneath it rather than floating between two
bands. It read `pt-2 pb-4` with the labels at `pt-2 pb-2.5` until 2026-08-28, when Karthik
called the stack inconsistent; the values are a rule now rather than four
independently chosen numbers. The body's own sections keep the same gutter
by a different route, and the raw class misreads: they carry `mx-[12px]`
(`AssetDetail.tsx:420` and its siblings), but they sit inside the scroller
that carries `scroll-overlay`, whose 6px of side padding on each edge is the
rest of the rhythm (`index.css`, its note) — 12 plus 6 is the header's 18.
The scrollbar takes none of that: the native bar is hidden and
`OverlayThumb.tsx` draws the thumb over the right-hand 6px, a sticky,
zero-height host with an absolute thumb, so it adds no layout and the content
never moves for it (Karthik, 2026-12-02). Measured on the running build,
`offsetWidth - clientWidth` was 6 with the old custom classic bar and 0 with
the native bar hidden. It takes no pointer, so it cannot be dragged. Measured on the same window: the card's border
lands 19px from the panel's edge against the title's and the tab's ink at
20px, the 1px being the border sitting outside the ink. Anything that
changes the side padding has to move that 12 with it.

**The cap sheds the finding chip when it does not fit, and none of it runs
under test.** After every render, one effect compares the row's own
`scrollWidth` against its `clientWidth` and climbs one rung when the row
overflows. The first rung is empty since round 61: it used to shed `Open`
into the ⋮, and both left the cap for the inspector header
(`AssetActions`, below), so it costs one extra pass and moves nothing. At
the second rung the chip goes and the kind glyph's state dot takes over as
the only mark on the surface saying a finding exists; it draws at no other
width. The chip's `Needs review · n` is now the header ⋮'s, which shows it
whenever the asset has findings. A second, separate effect holds a
`ResizeObserver` on the same row purely to catch it growing back, resetting
the climb to `0` the same width it left. Both are inert under
`happy-dom`, the environment every component test runs in, for two different
reasons: the render-time comparison never overflows because `scrollWidth`
and `clientWidth` both read `0` there — the same limitation the kind tabs'
capsule and `UnderlineTabs`' own geometry already carry (Surfaces and controls,
below) — while the `ResizeObserver` effect's own guard, `typeof
ResizeObserver === "undefined"` (`:181`), does not even trip: `happy-dom`
does define a `ResizeObserver` class, so `typeof` reads `"function"` and the
code proceeds to call `observe()` — which is a documented no-op there that
never invokes its callback
(`node_modules/happy-dom/lib/resize-observer/ResizeObserver.js:12-14`). A
test-only `forceShed` prop drives the collapsed states directly instead
(`InspectorCap.tsx:97-101`; every case in `InspectorCap.test.tsx`), so a
broken threshold, a flipped comparison, or a disconnected ref in either
effect would still pass every test in the suite.

**A kept server's cap never sheds**, derived from the absence of an actions
menu rather than a category check: `hasActions` is true only while an asset
is selected (App passes `Boolean(selectedAsset)`), and a kept server is not a
selected asset, so the effective shed is pinned to `0` regardless of
`forceShed` or the measured `autoShed`. Its finding chip stays on the surface
at every width, because there is no header ⋮ to take `Needs review`
(`InspectorCap.test.tsx`, "never sheds a cap with no header actions").
Karthik's ruling, 2026-08-24, restated for round 61 when the ⋮ moved.

**A server's findings are matched by identity, never by the config file it
shares.** `~/.claude.json` typically declares ten servers in one file, and a
server's own `path` is that file — matching it the way a skill, rule or
subagent is matched (there the path IS the asset) would hand one healthy
server every neighbour's findings from the same registration file. The cap's
`findings` prop is computed by `issuesForAsset`, called with a server's
registration key and name rather than its path
(`App.tsx:1198-1205`). `AssetIdentity` makes the mixed shape a compile error
rather than a convention a caller has to remember: `{ path }` and `{
registrationKeys, serverName }` each satisfy exactly one arm, and the two
together satisfy neither (`reviewIssues.ts:405-407`). `issuesForAsset` itself
matches on the asset's own path or a duplicate's `copies` for everything
else, and on a registration key or (for a server's own duplicate issue) its
name for a Tool (`:426-444`). Karthik's ruling, 2026-08-24.

**The path itself moved with the rest.** `AssetDetail`'s Details tab Identity
card gained a `Path` row, last in the ruled order, holding `documentPath ??
asset.path` (`shownPath`) inside a `<bdi>` so a home-relative segment cannot
skew a trailing filename (`AssetDetail.tsx:329-343`; pinned by
`asset_detail.test.tsx`'s "Identity is one list card in the ruled order"
case, which asserts `identity-row-path` last).

**`AssetDetail` (`AssetDetail.tsx`), Content tab.** The document sits behind
the same card shape as everything else: a filename row with a `View source`
toggle when there is a formatted view to fall back from, then the rendered
body — `MarkdownDoc` for a skill's markdown, formatted JSON for a config that
parses, or the raw source either way (`:388-429`, the toggle's gate `:222`).
The markdown parser (`skillDocument.ts:410`, `toBlocks` `:514`) covers what a
census of the 384 skill, rule and subagent files in the store found in use
(2026-08-29): nested and task lists, pipe tables, blockquotes, rules, hard
breaks, and inline code, `*`/`_` emphasis, strikethrough, escapes and links —
still plain data into React elements, never an HTML string, and only http(s)
survives as a destination (`:190-216`). A table is a `<table>` on `--line`
row rules with a `--line-2` head rule (`MarkdownDoc.tsx:121-148`); a quote is a
2px `--line-2` left rule in `--ink-2` (`:154`); a rule is a `--line` hairline
(`:160`); a task item's box is 14px, `--radius 6px`, reporting state with
`role="checkbox"` and taking no input — the file is the truth (`:54-66`).
For a skill specifically, a `Context` section sits above the document and
states what the skill costs to have around: name and description always
loaded, the whole file's size when it is opened, and an estimated token
figure the row itself labels as one (`:364-385`). This differs from the MCP
side's `Context per request` (below) by design — a skill's cost is paid
once, on open; a server's is paid on every request, hence the different
eyebrows.

**`AssetDetail` (`AssetDetail.tsx`), Details tab.**
- **Usage** is first, for a skill and a subagent only (`UsageSection`, below).
  A rule and an agent folder get none. The target is the annotation's stored
  path where there is one (`annotation.asset_path`), else the row's own: the
  backend matches the stored spelling.
- **Identity** is conditional throughout: **every row except Path appears only
  when the fact it reports exists**, so the card never pads itself with a
  constant (Karthik's audit and rulings, 2026-08-28).
  - **Engine** only when an engine owns the asset (`scopeAgent`, `:288`).
    `scanner.rs` empties the scope's agent for anything in the shared store,
    which is what made this row read "Any agent" for every skill on a
    store-convention machine. It stays for the assets an engine does own —
    both global rules on a real machine name one — because ownership is
    exclusive and no other row states it. Reach answers who can *read* the
    asset, a different question (`docs/harness.md`).
  - **Scope** only for a repo scope, carrying `Project` or `Local` rather than
    the repo's name (`scopeKind`, `scopeAccess.ts`; row `:311`). `AssetDetail`
    is reachable only from the Global pane and a repo pane, both scope-filtered,
    so the old `placeOf` value was constant wherever it appeared — and it folded
    away the one distinction the data holds: committed and shared with the team
    versus declared in a machine-level file and private to this user
    (`domain.rs`). Derived from the scope, not the viewing context, so it stays
    true if a surface ever lists mixed scopes.
  - **Version** only when the file declares one (`:354`). `scanner.rs` used to
    fill an absent version with the literal `v0.0.0-draft`, putting a value on
    screen that no file had written — 304 of 350 skills on a real machine. It
    now emits an empty string, which this row and the Flyout list's chip both
    already treat as absent.
  - **Modified** from `modified_ms`, dropped outright when the platform
    reported no mtime rather than rendering a fabricated date (`number | null`
    on the frontend, `Option<i64>` on the backend, `lib.rs:1447`).
  - **License** is the only spec field the card shows (`:262`). `SPEC_FIELDS`
    holds six keys; name and description are the title block, allowed-tools is
    Capabilities, and compatibility and metadata were dropped 2026-08-27 — so
    the filter chain that used to stand here resolved to one conditional row.
  - **Path** is last and unconditional — every other row says something about
    the asset, this one says where it is: `documentPath ?? asset.path` in a
    `<bdi>`.
  - A Size row was removed 2026-08-27; Contents and the Context ledger already
    carry the bytes. `asset_detail.test.tsx`'s "Identity is one list card in
    the ruled order" pins the order against a fixture owned *and* repo-scoped,
    which is the only shape where every conditional row renders at once.
- **Contents** lists a skill's folder, one row per top-level entry — but only
  from the second entry onward (`:627`). A folder holding nothing but
  `SKILL.md` draws no card: that entry is the document the Content tab is
  already showing, and the Path row above has already said where it is. On a
  real machine that is 66 of 128 store skills; the other 62 carry
  `references/` or `scripts/`, where this card is the only place the structure
  is visible (Karthik's ruling, 2026-08-28).
  A directory states how many files sit beneath it; a file
  states its size; a symlink states neither — `LinkIcon` and an em dash —
  because `list_asset_dir` classifies every entry with `symlink_metadata` and
  never follows the link, so nothing on the far side of it was ever read
  (`lib.rs:1569`, doc comment `:1547-1555`).
- **Capabilities** lists the skill's declared `allowed-tools`, one row each;
  a tool beginning `Bash` carries the value `Shell access`, every other tool
  carries none (`:500-516`, the rule `:512`).
- **Reach** groups every engine the backend holds a verdict for by the route
  it takes: through a symlink, read directly, not linked, another engine's
  format (`ReachCard.tsx`, `ROUTES`; rendered from
  `AssetDetail.tsx:698`). One `→ store` figure sits beside the eyebrow, keyed
  off the asset's own root so it cannot disagree with the rows beneath it
  (`:690-694`), and a footer inside the card answers for the selected plate.

**`McpServerDetail` (`McpServerDetail.tsx`), Tools tab.**
- **Context per request** appears only once a probe has
  answered with a `cost` (`:700-720`). One heading, not two: the card
  carried a second `Composition` eyebrow directly beneath the section's own
  until 2026-08-24, which is why every other section here has exactly one
  `h3` and this one had a pair. A `Descriptions` row states the bytes
  the store can account for (`formatBytes(descriptionBytesTotal) · M of N
  tools`) beside an `Input schemas` row whose value is the constant string
  "the remainder, not in the store" — schema bytes are never captured
  (`ToolCost`, `probe.rs:112-121`, no schema field at all). The eyebrow reads
  `Context per request`, not the skill's plain `Context`, because this cost
  recurs on every request rather than once on open.
- **The tool list** — no header, no schema column, no per-tool figure:
  one `ListCard` row per tool holding its name in `rowMonoClass` at medium
  weight — the anchor above prose of the same size — and, when the server
  sent one, its description as prose beneath (`ProbedToolList`, `:387-422`). The description is `rowProseClass` — body size and leading
  in `--ink-2`, one ink down from the name it explains — and goes through
  the Content tab's parser (`toBlocks` → `Blocks`, `MarkdownDoc.tsx:81`), so a
  server's paragraphs, bullet lists and backticked parameter names render
  rather than collapsing into one run. Until 2026-08-29 it was the caption
  role in a single `span`, which set a 2.7 kB description as thirty grey
  lines at 12px; Karthik's ruling that day, from a three-option study on
  descriptions in the store. The section's accounting lives in the
  Context-per-request ledger above, not in the rows.

**`McpServerDetail` (`McpServerDetail.tsx`), Details tab.**
- **Usage** is first (`UsageSection`, below), asked for by the server's name.
- **Identity & capabilities** is a `ListCard` of up to six rows: Server and
  Protocol only when the handshake returned them, Transport always,
  Tools/Resources/Prompts each `offered` or `not offered` from the server's
  advertised capability list (`:906-947`, heading `:891`).
- **The verdict card** appears only once there are two or more registrations
  to compare (`:961-1003`). Its headline states how many times the server is
  declared, and whether the same engine declares it twice (`:573`). Its
  detail sentence — "All N launches agree — the same command from …" — is
  drawn only when every launch agrees; a divergent launch is explained once,
  beside the aligned diff in Registered in, rather than being said in both
  places (`:587-589`, rendered `:977-979`). `Compare`, shown only when
  launches or endpoints diverge, scrolls to that diff; `Open config` always
  opens the first registration's file (`:982-1001`).
- **Registered in** lists one row per registration: host and tier, the config
  path with a reveal button, the launch itself only when hosts disagree about
  it, this registration's own probe result once one exists, and a running
  line only while a matching process is up (`:1005-1072`). After the tier,
  a row whose engine's context holds an item of the
  same key (`switches`, by registration key) carries that item's switch
  (§7): a `switchBtnClass` button, `aria-pressed` by state,
  disabled while busy, named `{engine}, {file}` from the engine's name and
  the row's config path — not by the server, which is the panel's title and
  can be declared twice by one engine. A read-only item shows `stateLabel`
  there instead, with its `readOnlyLine` in `captionClass` under the path
  line. A project row, a host with no engine id, and every row before its
  engine's first reply draw nothing new. The host name is a link that shows
  Global seen by that engine, on the tab already open (`onOpenEngine`, App's
  `openEngine`), when the row's `engineId` is one the overview card lists
  (`linkedEngines`, the ids of App's `get_engine_contexts` list, carried by
  `Flyout`): a text button, underlined on hover on the name inside the
  `EngineLabel`. Any other row names its host in plain text. `Flyout` reads
  App's one copy of the contexts (`engineContexts`, from `get_engine_contexts`
  once per scan) and asks no engine itself, matches item to row by key
  (never by tier: the panel calls `~/.claude.json` "global" where its engine
  says "user"), and a switch's reply replaces that engine's context in App's
  copy at once.
  A row with a switch and no read-only reason also carries a ⋮ menu
  (`OverflowMenu`, `menuActionClass` items) when `Flyout` passes
  `entryActions`: **Copy to…**, which hands App the registration's key
  (`onCopyServer`, App's `openAddPane`), and **Remove**, offered only where
  the row's engine context says `can_add_servers` (`RegistrationSwitch.canAdd`).
  Remove's confirm is inline in the row, in `captionClass` with Remove and
  Cancel buttons (`miniBtnClass`), no dialog; on a repository's list it takes
  `visibleBoxClass` (`listLane.ts`), capped to `--main-visible` less the lane's
  offset so an open inspector does not cover the line (T38); confirming sends
  `remove_mcp_server` through `useMcpSwitch.removeServer`, and the one switch
  notice carries its Undo. Unverified in the running app: the menu's
  placement in a 384px row.
  Pinned by `McpServerDetail.test.tsx`, `FlyoutMcpSwitch.test.tsx` and `FlyoutEntryActions.test.tsx`. Below the rows, a
  warning sentence per kind of disagreement — endpoints, launches — and the
  aligned launch diff for the latter (`:1073-1118`).

**`UsageSection`** (`UsageSection.tsx`, props `usage: AssetUsage | null`,
`noun`, `progress?`) — what `get_asset_usage` answered for one asset (docs/ipc.md entry
78), every string from `usageCopy.ts`. A `Usage` head in `sectionHeadClass`
with `since {date}` in `captionClass` when the reply dates it, over one
`ListCard`. With calls: Calls (under it the model and typed split, the
subagent line, or the server's tools called, with "· {n} listed" where the
reply has a tool count), Sessions, and Last call
(`Today`, `Yesterday`, else day and short month; the repository under it).
With none, one row, `No calls from {engines}`, naming the lines that read 0
over the whole of those dates, takes their place. Last call puts
its label and its value both in `ListCardRow`'s label slot (`LastCallRow`):
the label is `shrink-0 whitespace-nowrap`, and `in {repo}` is one truncated
line with its full text in a `title`. A loader Hanger does not
count for the kind is explained under that row, or alone where there is no
figure; beside calls only its line says `Not counted`. Then one row per
engine: `BrandIcon` at 14, the name, and its figure (`tabular`; its own date
when it starts later, `, may be incomplete` when unread) or, in `--ink-3`,
`No call data yet` (read and counted, never called), `No figure now` (counted
for the kind, not read now) or `Not counted`. A preloaded skill says so in a caption
under the card. Counting off, an unfinished first read and nothing held are
one row each, with no figure. A long read (`useUsageProgress`, or `progress`
given in its place, which the Design system page does) shows only while it has
a percent. Unfinished first read: the row is `ReadingProgress` with `row`, over
the caption `Figures appear when the first read finishes.` Later read: figures
or the nothing-held row stay, with `Catching up on session files · {p}%` in a
caption under the card, after the preload line. Counting off says nothing of a
read. A `not_read_yet` reply beside a progress that says the first read has
finished is older than that read's end and draws nothing until it is replaced. No reply, an error, or a reply with neither an
engine nor a figure draws nothing. The query is `useUsageQuery`
(`useUsage.ts`): `AssetDetail` and `McpServerDetail` ask only while Details
is up, again on window focus and `usage-changed`, and never show one asset's
reply under another. A skill or subagent is also asked again for each new
`inventory` (every scan), a server when its registration keys change, since a
switch or a Remove is followed by neither. Pinned by `UsageSection.test.tsx`,
`asset_detail.test.tsx` and `McpServerDetail.test.tsx`. Geometry and wrap at
the inspector's width are unverified in the running app.

**The Add server column** (`AddServerPane.tsx` over `AddServerScreen.tsx`; App's
`addPane`) — the paste design of `docs/plans/2026-12-01-add-server-redesign.md`
(round 63, `docs/design-ref-prototypes/2026-12-01-add-server-v2.html`). The
inspector column's body while it is open, one head only, which is the cap's
"Add server". The screen is a `div`, not a form: `RegistrySearch` is one, and a
form inside a form would send its Enter to Add. Top to bottom: `PasteBox` (a
text box for a command, a URL or JSON; three example chips and a caption while it
is empty; the parser's refusal line under it; "Search the MCP Registry" as a
link that opens `RegistrySearch` below it, and a listing it fills is written
into the box as text and the search closes); `ReadBackCard` once a paste reads
(the head "Hanger read a command server." or "…a remote server.", at most one
warning, **Name**, then **Runs** or **Connects to** with the whole line in `code`,
wrapped with `break-all`, never truncated and never a link; one **Variable**
field for a variable whose name and shell variable are the same, with "Use a
different shell variable" to split them, or **Headers** with a Bearer `Switch`
on Authorization only; a line for each thing the reading dropped; findings as
`DisclosureBanner`s); **Save in** (Global, This repository) only from a
repository, starting on the repository and never moving to Global by itself;
**Add to** (`EngineTickRows`: a checkbox per engine, ticked when the verdict
says it can take the server, with the add table's line for a limit on its row,
or, on a row it can take, its note lines (the verdict's `NOTE_LINES`, a variable
in the command or an argument that the engine replaces itself, and `addedNote`,
a Gemini row at Global listed as disabled in an untrusted folder), unless the
entry itself was refused; a note never turns the tick or Add off; either is tied to the box with `aria-describedby`); one caption ("Adds to Codex.",
"Checking what each engine takes.", "Hanger couldn't check the engines." after
five seconds, or "No engine can take this server in this repository." with a
"Save in Global" button); **Add** and **Cancel**. The ticks are checkboxes, not
`Switch`es: a choice submitted with a button, against the 2026-11-30 Switch ruling,
pending Karthik's word. "Add to" lists `get_mcp_add_targets` (App's `addTargets`:
each first-cut engine Hanger detects, with or without a server; read when the
column opens and once per scan); what each can take is `check_new_server`, asked
at once for a first reading and after a pause for an edit, again when the window
regains focus, with the previous answer stale (Add off) while one is in flight.
When the read fails and the list is empty the fieldset says "Hanger couldn't read
the engines." The draft lives in the screen's state only: never stored, and
Cancel or leaving discards it; the raw paste never crosses IPC, only the parsed
entry. Add writes each ticked engine in order (`useAddServer`); every engine
written closes the pane and sets the one switch notice with its Undo for the
group (`useMcpSwitch.announceEntries`). Any engine refused keeps the pane open
on `ResultRows`: **Result**, a row per engine with "Added" (and Undo),
"Not added" (the add table's line and Try again) or "Removed" (a Gemini row
at Global also says the server is listed as disabled in a folder Gemini doesn't
trust, `addedNote`), a caption, and
**Done**; Done closes with what is still added. Opened from a row's Copy to…, the
pane reads the entry (`get_mcp_server_entry`), the box becomes "Copying {server}",
the card starts from the entry, the judge and each write carry its key, the
button says Copy, and an unreadable source is worded for the server being copied.
**Closing the pane mid-add.** The pane closes when a row or another screen is
picked, and an add already sent is not stopped: it finishes in the background. When
it finishes with the screen gone, any engine written is announced through
`announceEntries` (the notice, its one Undo, the event, one rescan) and nothing
is shown on rows; an add that wrote nothing announces nothing. App opens each pane
with an id (`addPane.id`, also the pane's `key`, so opening Add server again
starts a fresh draft) and a late `onAdded` closes the column only while that id is
still the open one, so it never closes a pane the person opened since.
Not yet seen in the running app: the 384px fit, the sheet corner, the refused
rows' ink. The Design system page shows `PasteBox`, `ReadBackCard`,
`EngineTickRows`, `ResultRows`, `AddServerScreen` and `AddServerPane`.

**A kept server's view** (`Flyout.tsx`, `KeptServerDetail`, local to the
file: it has one caller). A server Hanger is keeping while it is switched
off has no inventory asset, so App holds it as a selection of its own,
`selectedKeptKey`, set from a "Switched off" row and cleared by any asset
selection or change of screen, and
hands `Flyout` the matching `KeptOffServer` as `keptServer`. The header is
the server's: its name and its transport chip; the cap reads `MCP server ·
Global` and offers nothing to open, copy, reveal or link. The body is one
`ListCard` row in `McpServerDetail`'s `SECTION`: "Off for" and the engine's
`EngineLabel`, a link that shows Global seen by that engine when the chips
list it (the "Registered in" idiom), then the switch — `aria-pressed="false"`,
named by the server, `LayerSwitch` off, disabled while busy — which sends
`switchRequestFor`'s request for the kept item through `useMcpSwitch`; under it,
in `captionClass`, when it was switched off — `switchedOffLine`, "Switched off
4 min ago", `at_ms` through `timeAgo` at render (approved 2026-11-25,
`docs/plans/2026-11-25-decisions-round-2.md`) — and the kept line
(`mechanismLine("claude_kept")`). When `also_declared`, a last caption says
"A config file still declares a server named ‹server›." (`alsoDeclaredLine`)
and ends in a text button, "Show it" (`font-medium text-ink-1`, underlined
on hover), that opens the declared server's own inspector: App finds it in
the inventory by name (`switchTargets.ts` → `declaredNamed`) and selects it
as its MCP row does. With no such server in the inventory the line stands
without the button. Once the switch succeeds App
reads the kept list again (`useMcpSwitch`'s `onChanged`), the server leaves
it, and nothing is selected. Pinned by `kept_inspector.test.tsx`.

**A kept skill's view** (`KeptSkillDetail.tsx`, drawn by `Flyout.tsx` for its
`keptSkill` prop) — `KeptServerDetail`'s sibling, with the same row shape.
App holds a kept skill by the same selection key as a kept server
(`selectedKeptKey`, a `kept-skill:` key; `selectedKeptSkill` resolves it
against the latest `keptSkills`), so every place that clears one clears the
other. It is set from a Skills "Switched off" row, or by `Flyout`'s
`onSkillKept` when a store skill is switched off from its own header, so the
kept panel takes the skill's place. The header is the skill's folder name and
the header switch reading "Off" (below); the cap reads `Skill · Global` and
offers nothing to open, copy, reveal or link. The header switch is the
panel's one control: the body holds none (Karthik, 2026-11-26, two switches
doing one thing). The body is one `ListCard` row in `McpServerDetail`'s
`SECTION`: "Off for every engine" in `text-ink-2`, then, in `captionClass`,
"Switched off ‹timeAgo›"
(`switchedOffLine`, from `at_ms` at render), the kept line ("Moved out of the
global store. Hanger keeps it and puts it back, with its links, when you
switch it on.", `KEPT_SKILL_MECHANISM`), and when they hold, "There's a skill
named ‹skill› in the global store again." (`back_in_store`, `backInStoreLine`)
and "Hanger stopped partway through switching this off. Switch it on to put
it back." (`interrupted`, `INTERRUPTED_LINE`). With `back_in_store` the header
switch still sends: the backend refuses with `already_there`, and the notice
says so. It sends `useMcpSwitch.switchSkill` with the `kept-skill:` key and
`enabled: true`, disabled only while that request runs. Once it succeeds App reads the kept list again, the skill
leaves it, and nothing is selected. Pinned by `FlyoutKeptSkill.test.tsx` and
`kept_skills_inspector.test.tsx`.

**The transport row** (`Flyout.tsx`, `data-testid="inspector-transport"`). An MCP server's transport chip has its own row under the name (Karthik, 2026-11-26): in the title row a remote server's full URL could not shrink, squeezed the name to nothing and pushed the header switch out of view. The chip is `truncate` within the column's width, and the whole transport shows on hover in the shared `Tooltip` (`placement="bottom"`). Pinned by `FlyoutAllEnginesSwitch.test.tsx`.

**The switch for every engine** (`Flyout.tsx`, the header row;
`AllEnginesSwitch.tsx`, which draws through `HeaderSwitch.tsx`, the header
switch a store skill's On/Off uses too). An MCP server's header — a declared server's or a
kept one's — ends in one switch that covers every engine
(`docs/plans/2026-11-25-decisions-round-5.md`, `-round-6.md`, approved
2026-11-25), pushed right by `ml-auto` after the name (`min-w-0`, so a long name truncates before the switch moves),
with its state word beside it in `captionClass`: "On" when every item it
covers is on, "Off" when all are off, "On in some" otherwise — a word, never
a count. It covers the items of exactly the server's name in App's one copy
of the contexts that Hanger can switch (`read_only === null`), kept ones
(`stash:` keys) included, one per engine that switches by name
(`switchTargets.ts` → `serverSwitchTargets`); with none, no switch and no
word. The button is the Registered in rows' (`switchBtnClass`, the shared
`LayerSwitch`), named and tipped "Switch ‹server› off in every engine"
(`allEnginesSwitchLabel`, through `Tooltip`), `aria-pressed` true, false, or
`"mixed"` for On in some, whose track draws lit with the thumb mid-track; disabled and `aria-busy`
while any item it covers is in `useMcpSwitch`'s `busyKeys`. A click sends
`allEnginesRequests`: every covered item that is on goes off, or, when all
are off, every one comes back on, each request `switchRequestFor`'s, through
`useMcpSwitch.switchAll`, one at a time in context order. Each reply's
context reaches App's copy as it lands (the hook's `onContext`, App's
`recordContext`), so the Registered in rows, the tiles and ⌘K follow; the
rescan and the kept list's re-read run once, after the group. The notice
names the engines switched — "‹server› is off for Codex, Claude Code and
Gemini." or, switching back on, "… is back on for …" (`groupSwitchedLine`) —
then, after an off, "Still on for Cursor and VS Code. Hanger can't switch
those yet." for engines that carry the server on and that Hanger can switch
none of its items for (`stillOnEngines`, `stillOnLine`), then each refused
engine's own failure line. Every request failing is the failure lines alone,
with no Undo. One Undo takes back every receipt of the group, last made
first, with `undo_mcp_switch`; the first that fails shows its failure line
and stops. Pinned by `allEnginesSwitch.test.ts`,
`useMcpSwitchGroup.test.ts` and `FlyoutAllEnginesSwitch.test.tsx`.

**A store skill's On/Off switch** (`Flyout.tsx`, the header row;
`HeaderSwitch.tsx`; `docs/plans/2026-11-26-skill-switch.md`). `HeaderSwitch`
is the switch above, extracted: `label`, `pressed` (`true`, `false` or
`"mixed"`), `on` (the track), `stateWord`, `pending`, `onToggle` and `testId`,
and `AllEnginesSwitch` is a wrapper that hands it the server's words, drawing
byte for byte what it drew before (pinned by `FlyoutSkillSwitch.test.tsx`
against the markup captured before the extraction). A selected skill asks
`get_skill_switch` for its path on selection and again after every switch or
Undo (the notice changes with each); no switch or state is drawn for a path
until its own answer lands, and until then the switch's room is held by
`HeaderSwitchSpace` (`data-testid="header-switch-space"`: the switch's own row,
track and "On" word, `invisible` and `aria-hidden`), so the actions beside it
do not move when the switch arrives (the 58px jump of 2026-12-02; the space goes
when the answer is no switch, and the actions then move right by its width). A skill in the global store, answered with `read_only:
null`, ends its title row in `HeaderSwitch` (`data-testid="skill-header-switch"`)
reading "On", pressed, named and tipped "Switch ‹skill› off for every engine"
(`skillSwitchLabel`, the folder name from the backend's `skill:` key),
disabled and `aria-busy` while `busyKeyOf("skills", key)` is in
`useMcpSwitch`'s `busyKeys`. A click sends `switchSkill` with the key and
`enabled: false`. A skill the backend shows with no switch says why under its
name in `captionClass` (`skillReadOnlyLine`, `data-testid="skill-read-only"`):
inside another folder, another disk from the keep, or a tracked copy. A path
outside the store gets neither. A kept skill's header carries the same switch
reading "Off", named "Switch ‹skill› on for every engine". The notice after
Off reads "‹skill› is off for every engine." and, when links were removed,
"Hanger removed ‹n› links to it and will put them back."; after On, or the
Undo of an Off, "‹skill› is back on for every engine.", followed by "Some
links weren't put back because their folders are gone: ‹places›." when some
were not (`skillSwitchedLine`, `linksNotRestoredLine`). Undo calls
`undo_skill_switch`, chosen by the last switch's `kind`. Every successful
skill switch, its Undo included, calls `onChanged`, App's rescan, which
rebuilds ⌘K's search index from what it finds, so a skill switched off stops
turning up in search (`useMcpSwitch.skill.test.ts`,
`kept_skills_inspector.test.tsx`, and in Rust
`a_rescan_after_off_drops_the_skill_from_search_and_on_brings_it_back`). The
Design system page shows `HeaderSwitch` on three sample skills: On, Off and
pending.

`Flyout` is the asset inspector's coordinator and owns its own `<aside>`
(@b383a08).

The link map is the exception: it has **no inspector column**. Selection
docks **`LinkMapPlacecard`** inside the canvas instead
(`LinkMapPlacecard.tsx`: `selection: LinkMapSelection`, `nodes`,
`notices`, `onClose`, `onOpenProject`). The name is Apple's own: the panel
Maps opens beside its sidebar for a selected place is a **place card**
(Apple Business Connect, "Configure a place card"; the Maps user guides use
it throughout). It fits what this surface is — every node on the link map
is a place on the machine. It keeps
`ReviewInspector`'s anatomy at card scale: eyebrow, title, state dot and
line, path chip with copy, facts grid. One dock, one shape (`cardClass`),
three bodies: an edge, a node, or the map's own notices
(`linkMapLayout.ts`, `LinkMapSelection`, whose `notices` variant carries no
payload — the list is built where the graph is read). Node bodies state
kind, asset count and — for engines — whether the root actually reaches the
store, and project nodes carry an Open project action into the repository
view. The notices body leads with the worst variant present: a warning dot
and "Not everything could be drawn", or a success dot and "Nothing is
wrong — context for what you see". It
deliberately carries no provenance on either body: nothing records who
created a link or when, and inventing that was a defect in the prototype.
Its edge count row is labelled by what actually travels the edge — assets
to a project, root-level symlinks to an engine. With the column gone, the
map view's toolbar slot holds Rescan instead of the inspector toggle
(`App.tsx`, toolbar).

### Surfaces and controls

**`LinkStateLegend`** and **`StripReview`** (`SummaryStrip.tsx`) — what is
left of the summary strip. `SummaryStrip` and `HeroBand` were retired in Task
7 of `docs/plans/2026-11-27-repo-view-parity.md` once the overview card drew
a repository's summary too; the file keeps the two exports that card, the
Global pane and the repository pane still import. `LinkStateLegend`
(`counts`, `active`, `onFilter`, `trailing?`) is the link-state meter and its
legend, each of linked, drifted, broken and local only a toggle that filters
the list. The overview card's store section draws it with nothing trailing
(round 14 q2), so every place that shows the store's link state shares one
set of labels and one look. `StripReview` is the Needs review pill's shape —
`count`, `lines`, `actions?` — where `count` is "counted where the lines are
built, and allowlisted there, never derived here", and every action is a
button the caller puts inside the popover. The legend's two filter cases are
pinned by `summary_strip.test.tsx`.

**`GelMeter`** (`GelMeter.tsx`) — the design system's one meter: a glassy
retro-Aqua gel on a recessed track (`--gel-gloss`, `--gel-aqua`,
`--bar-track`, `tokens.css:37-39`, `:178-180`), painted through the `gel-fill` and `gel-track`
utilities in `index.css`. The on `Switch` drew through them until 2026-12-02 and no longer does
(`glass-switch`, §5); the meter keeps the gel. Segments are
`{key, value, barClass?, aqua?}` — `value` is a backend-owned count that
sets the segment's flex share, zero-count segments are omitted, and `aqua`
may mark only a share that is actually true — the linked share, and nothing
else since the MCP extension was withdrawn on 2026-08-28 (§1). `GelMeter`'s
own comment has not caught up: it still names an answered share as a second
permitted use (`GelMeter.tsx:10-14`), and nothing passes it one. Both draw through it
(`SummaryStrip.tsx` → `LinkStateLegend`, `NeedsReviewPane.tsx`); a proportional bar styled by
hand is a divergence, not a variant. The glass is painted with stacked
gradients, not cast — `--overlay-shadow` belongs to the map's overlays and
`--capsule-shadow` (§3) to the segmented track's capsule; neither elevation
belongs to a bar.

Two props since 2026-11-26, for the overview card, and a third, `progress`, for
a long read of the session files. `tone?: "gel" | "line"`:
`gel` is the default above; `line` is T3 Code's usage meter
(`ThreadDetailsUsage.tsx`), drawn for the card's kind rows by Task 2 of
`docs/plans/2026-11-26-global-list.md`: a 3px `rounded-pill` track in
`bg-line-2`, one `bg-ink-1` fill with no gloss and no aqua whatever a segment
asks (`data-meter-fill`), and a 1px × 9px `bg-ink-1` tick centred on the
fill's end (`data-meter-tick`). It draws the first non-zero segment only: a
figure against a whole, not shares of one. It replaced the `rank` tone (round
14 q1), a flat ink bar at the gel's height, whose only caller was the card's
engine rows; those lost their bars in Task 2, matched to `approved-HI.png`.
`max?: number`: given, a segment is sized as `value / max` of the track
(`width`, capped at 100%) instead of sharing it by `flex`. That is a width
ratio, not a count. An empty `segments` list draws the bare track, with no
tick, which is how a figure Hanger has not measured reads (round 14 q1 chose
that over a dashed track).
`progress?: boolean`, the line tone only: the track is a `progressbar` in place
of an `img`, with `aria-valuemin` 0, `aria-valuemax` 100 and `aria-valuenow`
the first segment's value, 0 for none, so its caller passes a percent with
`max={100}`. Pinned by `GelMeter.test.tsx`.

**`ReadingProgress`** (`ReadingProgress.tsx`, props `percent`, `row?`) — a long
read of the session files: `Reading session files` and `{p}%` (`tabular`) over
a line-tone progress `GelMeter`, whose accessible name is the same words. The
label is `captionClass` under a setting (`DataSection`) and `rowValueClass`
with `row`, as the Usage section's card draws it. Neither is a live region. Its
look is unverified in the running app.

**`OverviewCard`** (`OverviewCard.tsx`) — Global's overview
(`docs/plans/2026-11-26-overview-card.md`, Task 3, after layout F of
`docs/plans/2026-11-26-global-top-prototypes.html`; at T3 Code's size and
anatomy since Task 2 of `docs/plans/2026-11-26-global-list.md`, after
`ThreadDetailsCard.tsx`, `ThreadDetailsSection.tsx` and
`threadDetailsPanelStyles.ts`): `engines`, `selectedEngineId`,
`onSelectEngine`, `storeTotal`, `linkLegend`, `engineFigures`, `review` and
`scan`; `unused`, which Global alone passes (the Actions bullet below); and
`presetMenu`, which Global alone passes: `PresetMenu`, drawn
right-aligned in a footer (`flex justify-end px-2.5 pt-2`) under the picked
engine's kinds, never on a repository's card (`engineCounts` mode), per the
card-layout round's item 6 and Gate L2 of
`docs/plans/2026-11-28-slice4-recent-profiles-plan.md`. It is purely presentational: it calls no command. ProfilePane and RepoPane
each decide whether it docks; `OverviewHost` draws it at the pane's top right when there
is room, or in `OverviewPopover` (both below). It draws its own frame, T3's: `w-[280px]
rounded-plane border border-line bg-page/86 backdrop-blur-frost`, the page
token at 86% over the 16px `--frost-blur` (tokens.css, registered as
`--blur-frost`), after T3's `dropdown-glass`. It casts no elevation; the
popover adds `shadow-overlay` around it. The pin, its `overview_pinned`
preference, the inspector slot and Flyout's `emptyState` went with Task 2
(round 16 q2: the app decides where the card goes, as T3 does). Three
sections, each T3's `px-2 pt-2 pb-2.5` and divided by `border-t
border-line`, each headed by a `SectionHead`: `min-h-8 px-2.5 text-micro
font-medium text-ink-3`, the name, and the caption at the right in the same
size at normal weight.

- **Engines** · "tokens every session". "All engines" with the store
  total, then every engine in `rankEngines` order (`overviewCopy.ts`):
  heaviest headline figure first (`headlineBudget`: `on_tokens_measured`, or
  `with_skills.tokens` where the backend added Claude Code's skills
  estimate), no-figure engines last, and ties by name. Each row is a 32px button, T3's row: `h-8 px-2.5 gap-2.5
  rounded-control text-base-app` on `grid-cols-[14px_minmax(0,1fr)_auto]`:
  the `BrandIcon` at 14 in a cell drawn even when the mark is not (any-agent
  has none; without the cell the name fell into the 14px column as "A.."),
  the name (`truncate`), and the value
  (`whitespace-nowrap`, right-aligned, `text-small tabular`):
  `engineRowValue`'s "≈ 13.6k", or "Not measured" in `text-ink-3`. No bar,
  as in `approved-HI.png`. The picked row is `bg-tint` with
  `aria-current="true"` and a `font-medium` name. Before the first
  scan has listed any engine the section is not drawn at all, so a head
  never sits over nothing (Review Focus 1).
- **The chosen engine**, when an engine is picked and `engineFigures` is
  given. The head is the engine's name, with `engineBandFigures`' caption
  ("11 of 17 servers measured", or the vendor-servers line). Under it,
  `engineStripHeadline`'s figure in `text-lg-app font-medium tabular`, then
  "tokens every session", or "Not measured" in its place. That figure is
  `headlineBudget`: the MCP servers plus Claude Code's skills estimate where
  the backend sent `with_skills`, and then the pair carries a `title`
  ("Includes an estimate of what your skills add to each session.", with a
  sentence on the upper bound when `at_most`), as does the engine's row. The
  MCP servers row below keeps the MCP figure alone. Then Measure all
  (`miniBtnClass`, its caption as its `title` and `aria-describedby`, drawn
  only with `onMeasure`). Then one button per kind, T3's 24px meter row:
  `h-6 px-2.5 gap-2 rounded-control text-small` on
  `grid-cols-[88px_minmax(48px,1fr)_88px]`, `aria-pressed` for its open
  tab, its bar a line-tone `GelMeter` (`aria-hidden`, since the row reads
  its value). Phase 1 measures MCP alone, so that kind's bar fills its
  track and ends in the tick, and the other three are bare, reading "No token
  figure" ("Not measured" for MCP servers with servers on and none measured,
  and for Skills before the budgets load).
- **The applies line** (Task 10 of
  `docs/plans/2026-11-28-slice6-spike-applies-plan.md`, item 4 of
  `docs/plans/2026-11-28-card-layout-round.md`): one line directly under the
  kinds rows and above the Status line, full width, in
  `quietLineClass` (`typeRoles.ts`: `font-sans text-small text-ink-2
  leading-caption`, the caption's size one ink up, since `captionClass` is
  ink-3) with `px-2.5 pt-1`, `data-testid="overview-applies"`. Its text is
  `appliesLine(ctx.applies)` (`switchCopy.ts`: "Switches take effect next
  session." or "…next turn.", short enough for one line), and its `title` is
  the full sentence from `appliesTitle(ctx.applies, ctx.engine_name)`; a context
  with no code, or a code with no line, draws nothing. It adds no figure. It
  lives in the picked engine's section, so a repository's card never draws it.
- **The Status line** (T19, item 5 of the picked engine's section in
  `docs/plans/2026-11-28-card-layout-round.md`), given `statuses`; `null`
  draws nothing, since pending is not a finding. One closed row under the
  kinds: a chevron and `statusLine`'s version with its update state. Opened
  (the block's own state, closed on mount, keyed by engine so a new pick
  closes it) it lists Version, Sign-in and Settings, and Refresh at the foot
  with `onRefreshStatus`, disabled while `statusRefreshing`. An update shows
  its command as code with a copy button; a settings file offers
  `onOpenSettings(path)`. The rows are local functions, not components. An
  engine row with an update carries a `bg-fill` dot after its name, outside
  the truncated name, and the closed Status line carries the same dot beside
  its text, both labelled "Update available" and drawn only when update
  checks are on (`showsUpdate`: the backend still reports a cached
  `update_available` with checks off). A repository draws none of it.
- **A repository's figures** (Task 5 of
  `docs/plans/2026-11-27-repo-view-parity.md`, layout A). Given
  `engineCounts`, the first section is headed "By engine" with no caption
  and `engines` is ignored: one non-button row per entry (`BrandIcon`, name,
  `storeAssetsLabel`'s "96 assets" or "1 asset"), no All engines row, and
  `onSelectEngine` may be absent. `storeHead` replaces "The global store"
  (the folder's name), `storeCaption` replaces the "{n} assets" caption, and
  `pending` prints no figure anywhere: head, legend and Rescan stay. `notice`
  is its own `border-t border-line` section between the store and the
  actions.
- **Its assets, called here** (Task 7 of
  `docs/plans/2026-12-03-usage-slice2-show.md`, frame repo-A2 of
  `docs/design-ref-prototypes/2026-12-03-usage-show.html`), given
  `calledHere`: `get_repo_usage`'s reply (`docs/ipc.md` entry 80), which
  RepoPane asks for its root through `useUsageQuery`, again after each scan
  (`scannedAt`), since a switch or a Remove ends in one and fires no
  `usage-changed`. A `null` reply, or none, draws no section. Drawn after By
  engine and before the store section, `border-t border-line` like the rest
  (the store section takes its border when either is drawn). The head is
  "Its assets, called here" with `usageSince`'s "since {date}". Rows are By
  engine's non-button rows with an empty mark cell, so the name stays in the
  second of three cells: the asset's name and `usageCallsHere`'s "31 calls",
  "1 call" or "No calls", the last in `text-ink-3`. At most four, ordered by
  the backend. Under them, each in `captionClass` with `px-2.5 pt-1`: one
  "Hanger holds {engine} calls only since {date}." per `later` engine, the
  "Hanger holds no calls from {engines} yet." line for `nothing_held`,
  `usageNotReadNow`'s "Calls from {engines} may be incomplete." for `unread`,
  `usageAlsoLoads` for `also` ("{engine} also loads {names}. Hanger does not
  count those calls.", "load" for several engines, and "some of these" past
  two names, or past one with several engines), then "Calls recorded with a working folder in this
  repository, on this Mac.", and with `nested` "Calls in a repository linked
  inside it are counted there." Every string is in `usageCopy.ts`. The
  section inside the 280px card and long names are unverified in the running
  app.
- **The global store** · "{n} assets", with All engines picked (round 14
  q2): `LinkStateLegend` from `SummaryStrip.tsx`, whose toggles filter the
  list.
- **Actions**: "Needs review" with its count, drawn only when `review` has
  lines. It opens the same `FindingPopover` the strip's pill opens, from
  the same `StripReview`, clamped to the card. Then, given `unused`, "Review
  unused assets · {n}" behind the View control's sliders mark, one string
  (`usageCopy.ts` → `usageReviewUnused`) whose `n` is `get_unused_assets`'
  `figures.total`: ProfilePane passes it only for a `ready` reply with a total
  above zero, and a press selects the All tab and turns Global's unused filter
  on, leaving the popover open. Then Rescan, or "Scanning" and disabled while
  a scan runs, with `useScanStampText`'s age at the right. All are 32px `rounded-control` rows that press to 0.97. The unused
  row in the docked card and in the popover is unverified in the running app.

Nothing in it opens or closes with an animation. No figure is counted:
`rankEngines` sorts, and a bar is a ratio. Names truncate and values never
wrap (Review Focus 5); the Engines headline figure is `whitespace-nowrap shrink-0`, so
"≈ 214" never breaks over two lines (T35). `happy-dom` lays nothing out, so
`OverviewCard.test.tsx` pins the sizes as a class contract and leaves the
geometry to a screenshot.

**The docked card** (`ProfilePane.tsx` decides, `OverviewHost.tsx` draws; Task 2 of
`docs/plans/2026-11-26-global-list.md`). One `ResizeObserver`, on the pane
itself (always mounted; the list is not, behind an empty state), gives the
pane's width. `shouldDockOverview(width, inspectorOpen)` in
`utils/overviewLayout.ts` docks the card at 884px and up with the inspector
closed: a column of at least 560px, T3's 32px clearance, the 12px gap and the
280px card (round 21, `docs/plans/2026-11-26-decisions-round-21.md`; it was
T3's 640px column and two 48px paddings, 1060px, until then). At Karthik's
1,024px window the list is 968px with nothing selected, so the card docks; a
row selected opens the inspector and sends it behind its button. Docked,
`OverviewHost` puts the card in `absolute right-3 top-3
z-10 w-[280px]`, scrolling past `calc(100% - 6.75rem)`: the 12px top inset and 96px kept
clear at the bottom for the floating Ask bar (its 40px lift over the foot line, its 44px
pill and a 12px gap), so the last row ends over 16px above the edge (T31; a class contract, the
geometry is a screenshot claim). Each lane (the kind
tabs' and the list's) is centred in a box (`laneBoxClass`, from
`utils/overviewLayout.ts`), and docked that
box takes `mr-[306px]`, so it ends where T3 ends its column
(`chatCanvasLayout.ts`), 32px short of the card: 324px
(`DOCKED_LANE_CLEARANCE`) from the pane's right edge, less the list's 18px
inset. The lane's area is then [0, cardLeft − 32], 644px at a 968px pane,
and the lane, `mx-auto` with its 736px cap, fills it. The padding rule reads
that area the way it reads the whole list undocked: from 640px the lane
keeps `px-12` and the ticks; below, `px-3` and no ticks, so nothing in the
list sits under them. Until Task 3's screenshots the lanes themselves took
`ml-auto mr-[max(258px,…)]`; at 968 that over-constrained the lane, which
lost its left padding, put the ticks on the row icons and clipped the first
head. App's `overview_hidden`
preference (shown by default, saved beside `inspector_open`) puts the docked
card away; it hides nothing else. `OverviewHost` owns the popover's open state and
closes a popover open when the card docks. `forceDock` is the test-only override; `overview_dock.test.tsx` pins
the contract, and where the card lands is a screenshot claim.

The card's Engines section is `get_engine_contexts`, primed from the cache on
App mount and refreshed once per scan on `scan://complete`. The mount read
fills an empty store only; a late response cannot overwrite contexts from a
scan or switch. The scan read runs beside `get_mcp_servers` and
`get_mcp_coverage`, which re-derive from disk, so a docked card shown mid-scan
has the Engines section from the mount cache.

**`OverviewPopover`** (`OverviewPopover.tsx`) — the overview card from the
window bar when it cannot dock (Task 5 of
`docs/plans/2026-11-26-overview-card.md`, as amended: portals, not a lifted
hook; on shadcn's Popover since Task 2 of
`docs/plans/2026-11-26-global-list.md`). App draws an empty `contents` span
in the content cap's trailing group, on Global and on a repository, ahead of
Toggle inspector, and hands it to ProfilePane or RepoPane as `overviewSlots.cap`, which passes
it to `OverviewHost` (`OverviewHost.tsx`, which owns everything below). It
portals the button there: `GaugeIcon` at 16 in shadcn's `Toggle`, inside a
`relative flex shrink-0` span that is the `Tooltip`'s trigger (as T3 wraps
its toggles, so the trigger's props stay off the button), named and
tooltipped by `overviewButtonLabel` ("Show overview  ⌘E", "Hide overview
⌘E") by whether it is on. Docked, on means the card shows and a press
toggles `overview_hidden`; otherwise on means the popover is open, and the
button carries `aria-haspopup="dialog"` and `aria-expanded`. The popover is
`ui/popover`'s `PopoverContent`, anchored to the button (`side="bottom"
align="end"`, 6px under it), `bg-transparent` around the card's own frost,
`rounded-plane shadow-overlay`, capped at `max-h-(--available-height)` with
`overflow-y-auto` so a tall card scrolls instead of running off the window (T31). Base UI portals it, names it a dialog
(`aria-label="Overview"`), and closes it on Esc or on the click that ends a
press outside. A press on the button itself is cancelled as an outside
press, so the button's own click toggles it. It renders only while open:
Base UI would otherwise keep a closed popup a frame, for exit animations it
does not have. ⌘E does what the button does, through a `window` keydown in
`OverviewHost`, so the shortcut exists only where a pane gives it a cap
slot, and a keystroke whose target is an input, a textarea or
contenteditable is left alone (Review Focus 3). With no cap slot, as in standalone ProfilePane tests, neither the
button nor the card is drawn. The pane keeps whether the card docks
(`shouldDockOverview`) and `laneBoxClass`, which both live in
`utils/overviewLayout.ts`.

**Who gets an Esc** (Task 6, Review Focus 4). Esc goes to the innermost thing
open, and a fixed listener phase decides that, not the order the listeners
were added in. `FindingPopover`, `InfoPopover`,
`SearchPalette` and `Tooltip` (only while a tip is up) take Escape in the
capture phase on `window` and call `preventDefault`. `OverviewPopover`'s
Esc is Base UI's, in the bubble phase on `document`: it marks the Esc it
uses, and `OverviewPopover` cancels one already marked, so Esc in its Needs
review popover closes only that. `OverflowMenu`'s is Base UI's too since
Task 3 of `docs/plans/2026-11-26-global-list.md` (`ui/dropdown-menu`), on
`document`, marked the same way. App's Esc is last, in the bubble phase on
`window`. On Global, with the inspector open and showing an asset, a bubble
or a kept item, an unmarked Esc clears that selection (round 14 q4). It does
nothing on other screens, and nothing to an Esc typed into an input, a
textarea or contenteditable: `isTextEntryTarget` (`utils/textEntry.ts`) is
the one check, shared with ⌘E. `escape_layering.test.tsx` and
`overview_pinned.test.tsx` pin the order; `overview_dock.test.tsx` pins that
Esc still clears the selection.

**`MechanismGlyph`** (`MechanismGlyph.tsx`) — the per-row attachment glyph:
one of five backend words (`symlink | copy | drift | broken | none`), drawn
as a 14px stroke icon with a signed one-line tooltip. The component renders
the word verbatim; deriving a mechanism from paths or link state in
TypeScript is forbidden (dispatch item 8).

**`EngineReachTiles`** (`EngineReachTiles.tsx`) — the Reach column: a 16px
tile per engine from the backend's reach list, filled when the engine reads
the asset through its linked root. Each tile carries the engine's own mark
(`BrandIcon`), the generic mark for one the map cannot draw. Capped at four,
or three plus an ellipsis chip above that, reached-first; every engine is
answered for in the inspector's `reach-detail` section (`AssetDetail.tsx`).
Switch mode (`switchFor`, T2 of
`docs/plans/2026-11-25-ia-engines-into-global.md`) is given only by Global's
MCP servers rows (`ProfilePane`, through `ListRow`'s `switchFor`); repo
rows, and `AssetDetail` never pass
it. A tile whose engine's context (App's per-engine copy) holds an item whose
key is one of the row's registrations becomes that engine's switch: a
`<button aria-pressed>`, named and tipped with
`paletteActionLabel` ("Switch ‹server› off for ‹engine›"), disabled while its
request is in `busyKeys`, and its click stops at the tile so the row is not
selected. On is the mark alone; off is an outline, a `border-ink-3` ring with
no fill and the tile unfaded, only the mark inside at `opacity-40` — so off
reads as a ring at a glance, apart from the two faded looks below and from
the unreached slot's faint `--line` ring (Q3 of
`docs/plans/2026-11-25-decisions-round-2.md`; it was a `--line-2` ring until
then, which read as one more faded tile). A read-only item keeps its state's
shape — the mark, or the ring — faded to `opacity-60`, is not a control, and
its tip is `‹engine› — ‹stateLabel›. ‹readOnlyLine›`. The design-system page
shows the three side by side (`EngineReachTiles · switches`). A grouped row matches every registration it stands for; an
engine that switches by name takes any of its items, preferring a switchable
one, and any other engine holding two of them draws no switch
(`switchTargets.ts` → `tileTarget`). No item, or no reply yet, draws the tile
as before. `leadEngine` (the picked engine context's `engine_key`, given by
every Global row while an engine is picked, through `ListRow`) draws that
engine's tile first,
matched exactly, ahead of the reached-first order so the cap never
hides it, and dims every other tile to `opacity-40` (`data-dimmed`); the
dimmed tiles keep their switches. On the same rows line 2's figure is
that engine's `costLabel` (`AssetItem.engineFigure`) and a read-only item's
`readOnlyLine` takes line 2's detail. Pinned by
`EngineReachTiles.test.tsx`, `mcp_tile_switch.test.tsx`,
`mcp_tile_switch_wiring.test.tsx` and `engine_lens_pane.test.tsx`.

**`ReachCard`** (`ReachCard.tsx`) — the inspector's Reach section: route rows
of pressable engine plates over one footer that answers for the selected one.
A `radiogroup` of `radio` plates with a roving `tabIndex`, so the whole set is
a single tab stop. Owns the selected engine; keyed by asset path by its one
caller, `AssetDetail`.

**`BrandSprite`** (`BrandSprite.tsx:25-35`) — the hidden `<svg>` of
`<symbol>`s, mounted once in `main.tsx:19` (import `:7`); `SPRITE` is built
at module load from `src/data/brands.ts` via `toSymbol`
(`src/utils/svgSymbol.ts:22-42`, `BrandSprite.tsx:6-14`).

**`BrandIcon`** (`BrandIcon.tsx:6-18` props, `:26-56` component) —
`engineKey`, `engineName?`, `size = 12`, `className?`, `x?`/`y?` (inside an
SVG canvas). Renders `<use href="#brand-…">`; nothing for any-agent;
`#brand-generic` for an unmapped id (`:36`). Decorative (`aria-hidden`,
`:44`).

**`EngineLabel`** (`EngineLabel.tsx:4-22`) — `BrandIcon` + children in an
`inline-flex items-center gap-1.5` (`:17`); the one icon-plus-name compound.

**shadcn, on Base UI, in Hanger's tokens** (round 19,
`docs/plans/2026-11-26-decisions-round-19.md`; set up by Task 1b of
`docs/plans/2026-11-26-global-list.md`). `components.json` is T3 Code's
setup (style `base-mira`, `iconLibrary: lucide`, `cssVariables`, no RSC)
with plain-path aliases (`src/components/ui`, `src/lib/utils`): the repo has
no `@/` path alias, and with an `@/` alias and none in `tsconfig.json`,
`shadcn add` writes into a literal `@/` directory. So a component comes in
with `bunx --bun shadcn@latest add <name>` from the repo root and lands in
`src/components/ui/`, and then three things are done by hand. The registry's
`import { cn } from "cn"` becomes `../../lib/utils`, and the `cn` package the
CLI installs is removed. Any import between two `ui/` files, which the CLI
writes as `src/components/ui/…`, becomes relative. And every class becomes a
Hanger token. `cn` is `clsx` + `tailwind-merge`, extended with Hanger's size,
leading and radius names (`src/lib/utils.ts`): unextended,
`cn("text-small", "text-ink-2")` returns `"text-ink-2"`, reading the size as
a colour (`src/lib/utils.test.ts`). shadcn's semantic variables are in
`index.css`, each set to a Hanger token, in one `:root, .dark` block, and
registered `@theme inline`; the block's declarations are the mapping. No new
colour values. `shadcn init` was not run: it rewrites `--sidebar` and
`--font-sans` and adds a global `@layer base`. `--accent` is not remapped:
Hanger already has it (`var(--fill)`, the strong fill), so a shadcn
component that uses `bg-accent` for a quiet hover is restyled to
`hover:bg-plane-2` when it comes in. `cn` and `cva` are for `ui/`; Hanger's
own components keep hoisted strings (Repeated variants, §6).

**`Tabs`** (`ui/tabs.tsx`) — shadcn's Tabs on Base UI, restyled: `Tabs`
(the root, `data-slot="tabs"`), `TabsList` (the plane track, `p-1
rounded-pill bg-plane border border-line`, scrolling sideways with its
scrollbar hidden as a last resort), `TabsTrigger` (`h-7 px-4 rounded-pill
font-flex text-small`, `text-ink-2`, and `data-active:text-ink-1
data-active:font-medium` on the active tab) and `TabsIndicator`, which is Base
UI's indicator drawn as the raised capsule: `capsule-raised` (§3), at
`top-(--active-tab-top) left-(--active-tab-left) w-(--active-tab-width)`,
sliding on `transition-[left,width] duration-nav ease-spring`. Base UI
measures the active tab and hands its box over as those variables, and it
keeps the capsule `hidden` until there is a box. Base UI owns the behaviour
`SegmentedTrack` wrote by hand until 2026-11-26. One tab stop on the active
tab, ←/→ moving focus with wraparound, Home and End, no selection on focus
alone (`activateOnFocus` is off), and Enter or Space selecting through the
native `<button>`. The vertical and `line` variants, `dark:` overrides,
focus-ring utilities and `TabsContent` were removed from the CLI's file.
There is no `dark:` variant here, the global focus ring outranks any utility
(§3, Focus), and nothing has a panel yet. Under `happy-dom` the
capsule's box reads 0 and the indicator stays hidden, so its position is a
screenshot claim. `CategoryFilterCards.test.tsx` pins its classes only. Base UI
moves focus a microtask after an arrow key, so a test awaits each landing.
`CategoryFilterCards` is the first caller (below).

**`Popover`** (`ui/popover.tsx`) — shadcn's Popover on Base UI, restyled:
`Popover` (Base UI's root), `PopoverTrigger` and `PopoverContent`, which
portals, positions (`side`, `align`, their offsets, and an `anchor` passed
through, so a popover can hang from a control that is not its trigger) and
draws the popup as Hanger's one overlay surface, `bg-page text-ink-1
rounded-plane shadow-overlay`, with no padding of its own. The CLI's ring,
padding, 12px type and enter and exit animations are gone, and
`PopoverHeader`, `PopoverTitle` and `PopoverDescription` were left out until
something has a heading. Base UI owns Esc and the outside press: with a
mouse, the click that ends a press outside closes it, not the pointerdown
that starts it. `OverviewPopover` is the first caller (above).

**`Toggle`** (`ui/toggle.tsx`) — shadcn's Toggle on Base UI, restyled to
the window bar's icon toggle, as T3 draws its panel toggles
(`PanelLayoutControls.tsx`): one size, `icon`, `h-7 w-7 rounded-control`,
`text-ink-2`, `hover:bg-plane-2 hover:text-ink-1`, and `data-pressed:bg-tint
data-pressed:text-ink-1` while on. Base UI gives a native `<button>` with
`aria-pressed`. The CLI's `bg-muted` would be `--plane` for hover and
pressed alike, so an open card would not read as on. The `outline` variant,
the other sizes, the `aria-invalid` and `dark:` rules and the focus-ring
utilities were removed. Its first caller is the overview card's button; the
other window-bar buttons keep `tbBtnClass` until each is swapped (round 19).

**`Tooltip` (shadcn)** (`ui/tooltip.tsx`) — shadcn's Tooltip on Base UI,
restyled to `Tooltip.tsx`'s look: `bg-fill text-on-fill font-flex
text-micro px-2 py-1 rounded-[6px]`, one line, no arrow, no animation, and
an 80ms open delay on `TooltipTrigger` in place of Base UI's 600ms.
`TooltipProvider` was left out until two tips need to share a delay. Its
first caller is the overview card's button, whose trigger is a wrapping
span so its props stay off the `Toggle`; Hanger's own `Tooltip` serves
every other control until each is swapped (round 19).

**`HoverCard` (shadcn)** (`ui/hover-card.tsx`) — shadcn's HoverCard on Base
UI's PreviewCard, restyled as Hanger's on-request overlay:
`bg-page text-ink-1 border border-line rounded-inner shadow-overlay`. No arrow
or animation. `HoverCardTrigger` opens after 100ms by default; placement and
padding belong to the caller. `GroupTicks` uses a right-side preview with the
group's existing title/count only; the Design system page has its own sample.

**`Collapsible`** (`ui/collapsible.tsx`) — shadcn's Collapsible on Base UI,
added for Task 3 of `docs/plans/2026-11-26-global-list.md`: `Collapsible`
(the root, `data-slot="collapsible"`), `CollapsibleTrigger` (a native
`<button>` with `aria-expanded` and `data-panel-open` while open, plus
`cursor-pointer`, as T3's has) and `CollapsibleContent` (Base UI's panel,
which leaves the page while closed). No height animation: Hanger's groups
open and close with nothing moving. Its caller is `CollapsibleGroup`.

**`DropdownMenu`** (`ui/dropdown-menu.tsx`) — shadcn's DropdownMenu on Base
UI, added for Task 3 of the same plan, restyled. `DropdownMenuContent`
portals and positions the panel and draws Hanger's overlay surface:
`bg-page text-ink-1 border border-line rounded-inner shadow-overlay`, with
width and padding left to the caller, no ring and no enter or exit
animation. `DropdownMenuItem` and `DropdownMenuRadioItem` are `h-7 px-1.5
rounded-soft font-flex text-small text-ink-1`, highlighted with
`data-highlighted:bg-tint`. shadcn's `focus:bg-accent` would be the strong
fill here, so it is not used. A radio item's check is Hanger's `CheckIcon`
at 12, in Base UI's indicator. `DropdownMenuLabel` (the 11px muted voice,
inside its `DropdownMenuGroup`, as Base UI requires),
`DropdownMenuRadioGroup` and `DropdownMenuSeparator` (`h-px mx-1.5 my-1
bg-line`) complete it. The submenu, checkbox item, shortcut and inset parts,
the `destructive` variant and the `dark:` rule were removed. Base UI owns
the behaviour: a click opens it, ↑/↓, Home and End move the highlight, Enter
or a click picks, and Esc (marked handled, on `document`) or a press
outside closes it. Its caller is `OverflowMenu`.

**`Separator`** (`ui/separator.tsx`) — shadcn's Separator on Base UI,
`role="separator"`, in `--line` (shadcn's `--border` is not used). The
CLI's `data-horizontal:` and `data-vertical:` variants come from shadcn's
own stylesheet, which Hanger does not load, so orientation is read from
Base UI's `data-orientation`. Global's group heads draw their 1px rule with
it (`GroupHead`, `CollapsibleGroup`), `aria-hidden` there, as the hand-drawn
`h-px bg-line` span was.

**`CategoryFilterCards`** (`CategoryFilterCards.tsx:5-15`) — per-category
counts, `selectedCategory`, `onSelectCategory`, `loading`. `allCount` is
labelled "Backend-owned total for the All chip". `enginesTab?` adds
Global's Engines segment straight after All (Karthik, 2026-11-25: All ·
Engines · Skills · MCP servers · Rules · Subagents), with `count: null`
and never hidden; a repository passes none. It no longer draws
its own chips: it builds five category chips, filters out empty ones by
the hide-at-zero rule stated in its own doc comment, with one exemption for
a zero-count Tools chip, and draws them as `Tabs` (above). The root is
rendered as the `<section>` that is its `@container` (`render={<section />}`),
so the panes' class contracts still walk tablist → section → lane. `trailing?`
draws a node after the track, outside the tablist; with one the section is
`flex items-center gap-2` and the track `min-w-0`, so the track gives way and
scrolls. Only Global passes it, for the unused filter's pill (below). Each
`TabsTrigger` tightens to `px-3 @[576px]:px-4`, and its count drops below
512px (`hidden @[512px]:inline`, `text-ink-2` on the selected tab, else
`text-ink-3`; a count still loading draws the 12px spinner). With the
inspector open at the default window, the tabs ran past the track's edge and
cut "Subagents 302" off (F1, 2026-11-25). A press on the selected tab clears
the filter. Base UI calls `onValueChange` only on a change, so the re-press is
caught by the tab's own `onClick`. A selection from elsewhere scrolls its tab
into view by setting the track's own `scrollLeft` (never `scrollIntoView`,
which also scrolls the sideways-scrolling main column; happy-dom cannot
measure either, so it goes to the screenshot steps). The track only
scrolls if the strip is narrower than its tabs: App's sideways-scrolling
column (floored at `MAIN_MIN_WIDTH`) publishes its visible width as
`--main-visible` (`usePublishVisibleWidth`, a callback ref, because the column mounts after the onboarding early-return), and both panes cap the
strip's padded wrapper at `max-w-[var(--main-visible,100%)]`, the visible
width, not the 520px column. Without it the strip was as wide as the column
and "Subagents" sat clipped under the inspector at 1024px with nothing to
scroll. The column is deliberately not an `@container`: that implies layout
containment, which would make it the containing block for the `fixed`
Tooltip. `stripFit.test.ts` pins the classes only. Two opt-in props make the
strip contextual (T4 of `docs/plans/2026-11-29-v091-nav-plan.md`); only
`ProfilePane` passes them, so a repository's strip keeps every rule above.
`mcpZeroExempt={false}` ends the MCP servers zero exemption: on Global with no
engine picked the tab hides at zero like the others, and stays when selected.
`kinds` (an engine's `get_engine_kinds` entry, passed with an engine picked)
replaces the five chips with that engine's listed kinds under `label ??
TAB_LABELS`, each at its backend count (a modelled kind at zero included),
`allCount` taking the backend's `all`. Until that reply lands the strip is the
machine-wide one. The class strings that used to draw
pressed/unpressed chips by hand, `chipBaseClass` / `chipPressedClass`, are
gone with them; `chipClasses.ts`'s `chipBaseClass` serves an unrelated,
non-tablist chip row (§6, Pane composition) — the two were never the same
constants.

**`GroupHead`** (`GroupHead.tsx`) — `id?`, `label`, `figure`,
`className?`, `trailing?`, `testId?`. A static group's head on Global's
list and a repository's: T3's shelf header, `h-8 px-2.5 text-small
font-medium text-ink-3 select-none`, the label, a 1px `ui/separator` rule,
the figure in `font-normal tabular` (none where `figure` is null), then
`trailing` outside the `<h3>`, whose `aria-label` is `groupHead(label,
figure)`. Not sticky. On Global's MCP servers group the trailing slot holds
an **Add server** button (`miniBtnClass`, `PlusIcon`; `ProfilePane`'s
`onAddServer`) beside the View control; the MCP servers empty state carries
the same button, so a machine with no servers can add one. Unverified in the
running app: how the two controls share the head's width. Moved out of `ProfilePane` in Task 4 of
`docs/plans/2026-11-26-global-list.md`, when a repository became its
second caller. `AssetRow` and `AssetHeaderRow`, the table rows and their
sortable column header, were retired in the same task; the Unlink confirm
modal they were meant to open on a repository, which no row ever rendered
a way into (`known-debt.md`), went with them.

**`Tooltip`** (`Tooltip.tsx:15-20`) — `label`, `placement?`, `children`. The
child carries the same string as its `aria-label`, so the tip is hidden from
assistive tech rather than repeating it (`:16-17`). It exists because native
`title` arrives after ~1s in the OS's own type; this one arrives in 80ms in the
app's type, positioned `fixed` so the shell's overflow-hidden columns cannot
clip it (`Tooltip.tsx:30-36`).

**`ListCard` / `ListCardRow`** (`ListCard.tsx`) — the section format
(Karthik, 2026-08-22): an eyebrow above one bordered card whose rows are
icon · label · right-aligned value, the divider drawn on "row after row"
rather than under a single-row card or its own last row (`:3-12`).
`ListCard` (props `:14-18`, component `:23-29`) is flat on the page:
`cardClass` is a `--line` border, `rounded-inner` and `bg-card`, which is the
page everywhere and the translucent `--card-shell` inside the inspector.
`ListCardRow` (props `:31-42`, `rowClass` `:44`, component `:46-67`) takes
an optional 14px `icon`, a `label`, and either a mono `value` or a sans
`wide` figure pushed to the right edge, plus a trailing control. First
callers: the link map's placecards (`LinkMapPlacecard.tsx:15` import,
`:239`, `:332`, `:385`); the doc comment states the inspector's sections
are meant to take the same card next (`ListCard.tsx:10-11`).

**`UnderlineTabs`** (`UnderlineTabs.tsx`, Karthik, 2026-08-22) — the
inspector's view switch: labels in `--ink-2` on a `--line` baseline, the
active one `--ink-1` at medium weight with a 2px rule beneath, sliding on the
nav beat (`:4-9`). Deliberately a second idiom from the pane's category
selector, which is a segmented track that filters a list — this switches
views inside one surface instead (`:6-8`). A tab is `{id, label, count?}`
(`:12-16`); props are `tabs`, `active`, `onChange`, `ariaLabel` (`:18-23`).
The rule is positioned from the active tab's own box in a `useLayoutEffect`;
a zero-width box, as under a test runner, draws no rule at all (`:31-38`,
the `<i data-testid="tab-indicator">` it moves, `:67-72`). First callers:
`AssetDetail`'s Content/Details switch (`AssetDetail.tsx:351-358`) and
`McpServerDetail`'s Tools/Details switch, where Tools alone carries an
optional count (`McpServerDetail.tsx:666-688`).

**`FindingChip`** (`FindingChip.tsx`) — a chip plus an edge-clamped popover
(Karthik, 2026-08-23): the chip names the state — how many findings are
behind it; opening it says what they are and names its own destination, once
(`:13-14`). Props `severity`, `lines`, `onReview`, `elevated`, `clampTo`
(`:5-11`) — `count?` was dropped when the chip stopped taking an externally
supplied count and started stating its own (`5cf0c70`). The chip itself
reads `{n} flagged` and the popover's `aria-label` carries the same string,
not "Needs a decision" (`:23`, `:33`). The dot's colour is `severity` —
`bg-state-danger` or `bg-state-warning` (`:18`, `:22`). `Needs review →`
(`:34-38`) fires `onReview`, which each caller wires to switch to the Needs
review pane: `LinkMapPlacecard`'s at `App.tsx:1834-1837`, and the inspector
cap's own chip (`InspectorCap`, below) at `App.tsx:1975`, which routes
through `routeToReview` (`App.tsx:1410-1419`) and selects the issue so the
pane opens on it. Its lines are not new copy: `LinkMapPlacecard` passes the
popover the same strings the map already draws on the edge labels
themselves, built by `edgeSummary` (`LinkMapPane.tsx:416-417`, drawn on the
map `:488`).

**The panel itself is `FindingPopover`, extracted 2026-08-28.** The chip is
42 lines now and is only the 26px trigger; everything below moved out when
the strip's 30px Needs review pill needed the same panel
(`FindingPopover.tsx:6-10`).

**`FindingPopover`** (`FindingPopover.tsx:17-32`) — `open`, `onClose`,
`lines`, `actions?`, `align`, `elevated`, `clampTo`, `anchorRef`,
`ariaLabel`, `top?`. A line is `FindingLine` — `severity`, `text`, `detail?`
(`:11-15`); the detail renders under the text as `text-micro font-mono
text-ink-3 break-all` (`:112`), which is where a pid, a command line or a
path goes. The panel is a 264px `role="dialog"` on `bg-page` with
`rounded-inner` and a rotated `::before` arrow, closing on Escape or an
outside pointerdown against `anchorRef` (`:42-56`, `:90-99`). `elevated`
decides whether it carries `shadow-overlay` (`:97-99`).

*It clamps to a surface rather than being hand-placed.* A `useLayoutEffect`
measures its own box against `clampTo.current` and, only if it would run past
that surface, shifts back inside and moves the arrow by the same amount so it
still points at the trigger (`:61-75`, the offsets applied at `:83-87`) —
`Tooltip.tsx`'s window correction, here against the caller's own container.
`align` picks which edge it hangs from and which edge it clamps against: a
`left` panel clamps its right edge against the host's right, a `right` panel
its left against the host's left (`:72`). **The right-aligned arithmetic is
unverified by test.** A zero-size rect means there is nothing to correct and
the effect returns early (`:70`) — and `happy-dom` returns a zero rect from
every `getBoundingClientRect` (`verification.md`), so the early-out is the
only branch a test here ever runs. The shift is settled by a screenshot at a
window narrow enough to force it, not by the suite.

*`top` is the gap under the trigger.* 30 by default, for the 26px chip; the
strip's 30px pill passed 34 for the same 4px gap (`:29-31`) before
the strip was retired.

*The 240px cap is on the list, not the panel* (`:101-106`), so the caller's
action row stays visible while a long list scrolls — one root can raise
dozens of scan warnings. `actions` is that row, whatever the caller decides:
`Needs review →` from the chip, `Show in list` / `Show disagreeing servers`
from a pane's review pill.

**`ScanStamp`** (`ScanStamp.tsx`) — how old the figure beside it is;
stays an age during a scan rather than restating that one is running
(`:28-38`). Two callers: the foot line's scan slot, where it fills in while
nothing is running (`ScanStatusIndicator`), and the map cap,
beside Rescan, since the map view's toolbar slot holds Rescan in place of an
inspector toggle (`App.tsx:1517`). It left the summary strip's headline on
2026-08-29 (Karthik's ruling). The wording and the 30s tick that keeps the
age current with no scan event are `useScanStampText` (`:12-26`), split out
that day so the strip can put the same string in Rescan's tooltip without
rendering a second stamp — a `title` read off a component that ticks is how
a tooltip goes stale unseen. The words themselves — "moments ago" under a
minute, then minutes, hours, days — are `timeAgo.ts` (`:2-11`).

**`OverflowMenu`** (`OverflowMenu.tsx`) — the menu behind two different
triggers: `ViewControl`'s "View" control and the inspector cap's ⋮. Drawn
with shadcn's DropdownMenu on Base UI since Task 3 of
`docs/plans/2026-11-26-global-list.md` (`ui/dropdown-menu`, §5 shadcn).
`trigger` is a render prop the caller uses to draw its own button, spreading
the props Base UI hands it (`OverflowMenuTriggerProps`: its ARIA, handlers
and ref); `ariaLabel` names the resulting `role="menu"`; `align` picks which
edge the panel hangs from — `ViewControl` opens from its left edge, the
cap's ⋮ from its right, inward, because the aside clips — as Base UI's
`start`/`end`, 6px below; `children` is a render prop taking a `close`
callback for a plain item, though `DropdownMenuItem`s close the menu
themselves. Base UI opens it on a click, moves a `--tint` highlight with
↑/↓, and closes it on Esc, a press outside or a picked item; the content
renders only while open, as `OverviewPopover`'s does, so a closed menu
leaves the page at once. `ViewControl` draws up to three
`DropdownMenuGroup`s (Rows and Sort when handed `rows`, then Show), each
a `DropdownMenuLabel` (`menuLabelClass`) over a `DropdownMenuRadioGroup` of
`DropdownMenuRadioItem`s (`menuItemClass`) that close on a pick, split by
`DropdownMenuSeparator`s; Show's second item grows (`h-auto min-h-7 py-1`) to
hold the reason it is disabled; the cap's items are `DropdownMenuItem`s
(`menuActionClass`) with one separator. The test ids, labels and item names
are the ones the hand-built menu had.

**`SearchPalette`** (`SearchPalette.tsx:205-272`) — the ⌘K search palette: a
full-screen wash (`:253-259`) behind a top-aligned, 560px panel (`:119-123`)
built on `cmdk`'s `Command` with `shouldFilter={false}` (`:124`), so the row
order on screen is always the backend's own rank, never a client-side
refilter. The input's accessible name is "Search assets" (`:267`); queries
are debounced 80ms (`DEBOUNCE_MS`, `:76`) before they reach `search_assets`.
The palette now speaks Hanger's own source-list voice rather than the
borrowed command-menu idiom (Karthik's ruling, 2026-08-29): the head is a
tonal pill field shaped like the sidebar's own rows, and the list beneath it
stacks 46px `rounded-pill` rows that tint on selection exactly as a sidebar
row does (`Sidebar.tsx:230-235`'s `h-[46px] rounded-pill … duration-nav
ease-spring`).
The head dropped the borderless 52px command-menu row for a `p-3` wrapper
around a `relative h-[30px]` field (`:125-126`): the magnifier sits
absolutely at `left-2.5`, vertically centred, at `size={12}` (`:127-131`),
and `Command.Input` itself carries `rounded-pill border border-transparent
bg-plane pl-[30px] … focus:border-line-2 focus:bg-page` (`:139-145`) — the
same tonal field the shell's cap carried before 2026-08-28. The input opts
out of the app's one global focus ring, because the pill's own focus
treatment (a `--line-2` border, a page ground) is the affordance now, not a second
ring. The opt-out is an unlayered rule, `[cmdk-input]:focus-visible`
(`index.css:530-532`), not a Tailwind class — a `focus-visible:outline-none`
utility is layered under `@layer utilities` and cannot outrank the unlayered
global ring (CSS Cascade 5), so the input's `className` carries no focus
utility at all (`:144`); a comment at the input row explains why
(`:132-137`; see §3 "Focus" for the same exception).
It opens from ⌘K, the second branch of the shell's keydown effect
(`App.tsx`), and from the icon rail's Search button, which sat beneath the mark
from 2026-08-28 until the Ask bar (0.9.2) and returned on 2026-12-02. The
sidebar's Search row that sat above the Scope group is still gone; the route
tests are `icon_rail.test.tsx`'s "⌘K opens the palette and Escape closes it"
and its Search-button test, and `sidebar_search_row.test.tsx` pins the row's
absence.
Rows sit under a heading per kind rather than leading with a glyph
(Karthik's ruling, 2026-08-28, superseding "glyph rows, no headings"):
`GROUP_ORDER` fixes both the five headings' text and their order — Skills,
MCP servers, Tools, Rules, Subagents — and each hit is placed into its
kind's group with the backend's rank order untouched within it, so a kind
with no hits contributes no group at all (`:38-44`, `:112-116`). Each group
is a `Command.Group`, given `aria-label` directly rather than cmdk's own
`heading` prop, so the heading is a plain `<div>` built from
`groupLabelClass` (`typeRoles.ts:9`) in the sidebar's own `grpClass` shape
(`Sidebar.tsx:111`) — `flex items-center px-3 pb-[5px]` plus the imported
`text-base-app text-ink-3`, `pt-1` for the first group and `pt-[11px]` for
the rest — sentence case and muted, and Tailwind tokens apply to it directly
instead of through cmdk's `aria-hidden` heading slot (`:164-169`). Each row
is now `h-[46px] px-3 rounded-pill flex flex-col justify-center gap-0.5
cursor-pointer hover:bg-plane data-[selected=true]:bg-tint …` in place of the
command-menu's `px-3.5 py-2.5 rounded-inner … data-[selected=true]:bg-plane`
(hoisted as `rowClass`, which the Switch rows share); a selected row wins over a hovered one not because of the order the
two classes are written in but because Tailwind's compiled output places the
`[data-selected=true]` rule after the `:hover` rule for these two utilities
(equal specificity otherwise) — confirmed by inspecting the built
`dist/assets/index-*.css`, where `.hover\:bg-plane:hover` precedes
`.data-\[selected\=true\]\:bg-tint[data-selected=true]`. The name and the
"· server" span stay `text-base-app`; the place chip and the snippet line
both moved onto `captionClass` (`typeRoles.ts:16`) in place of their own
`text-micro`/`text-small text-ink-2` pairs, and the place chip keeps its
`pl-4` so it never crowds a long name (`:178-187`). The list container
itself carries no `flex flex-col gap-px` of its own (inert there: cmdk
renders `<div cmdk-list>…</div>`, so a gap on `cmdk-list` separates nothing)
but reaches into each group's own items wrapper — cmdk renders a
`Command.Group`'s children inside a `[cmdk-group-items]` div, one per group,
so the gap that used to sit on the list's single sizer repeats itself once
per group instead, now `gap-px` to match the sidebar's own row stacking:
`[&_[cmdk-group-items]]:flex [&_[cmdk-group-items]]:flex-col [&_[cmdk-group-items]]:gap-px`
(`:148`).
A hit's snippet arrives with matched runs wrapped in private-use markers
(`search.rs:29-30`) that `renderSnippet` turns into `<mark>` (`SearchPalette.tsx:47-60`,
the tag at `:53`); the base stylesheet zeroes the browser's default yellow
highlight so only the palette's own styling shows through (`index.css:148`).
Ranking and counts are entirely backend-owned: `search::search` runs FTS5
with bm25 weighted 8/3/1 across name, description and body (`search.rs:241-250`)
and returns both the ranked `hits` and a separate `total` from a plain
`count(*)` (`:233-239`, `:275`), exposed as the `search_assets` command
(`lib.rs:1872-1875`) and kept current by two call sites: after a scan
completes (`lib.rs:1366`), and after an MCP probe answers, cached or fresh
(`:643-649`). Picking a hit calls `onPick`, wired to
`openSearchHit`, which switches screens and then calls
`handleSelectAsset(asset, screen)` with the target screen passed explicitly
rather than read from state, because a pick can change screens in the same
tick a stale read would miss (`App.tsx:1044-1052`, `:1122-1140`). A pick
always lands the inspector on the asset's primary tab — Content, or Tools
for an MCP server — and centres its row, overriding whatever tab the
inspector remembers and the plain `nearest` scroll a row click keeps
(Karthik's ruling, 2026-08-29): `openSearchHit` bumps a `landingNonce` before
calling `handleSelectAsset(asset, screen, "search")` (`App.tsx:1133, 1135,
1139`); `Flyout` owns the tab itself, as `inspectorTab` state passed to each
panel through a controlled `tab` prop that neither panel copies into local
state or reads only at mount, so an effect resetting `inspectorTab` to
"primary" whenever `landingNonce` changes is enough to move an
already-mounted panel, with no remount (`Flyout.tsx:143-157, 828, 839`); and
`ListRow` reads the selection's origin
from `SelectionOriginContext` to choose `scrollIntoView`'s `block`, `"center"`
for `"search"` and `"nearest"` otherwise (`ListRow.tsx`). As
committed, the list carries three copy states: "Results show up here once
the first scan finishes." before the first scan, "Type to search names and
what's inside." for an empty query, and "Nothing matches “{q}”." for a query
that answered empty (`SearchPalette.tsx:150-156`). **Switch actions** (Task
A8): `SearchPalette` takes an optional `actionsFor(query)`, asks it with the
trimmed query on every render once a scan has completed, and hands the
result to the panel as `actions` (`PaletteAction`: `id`, `label`, `detail?`,
`exact?`, `onRun`). The panel lists them as one more `Command.Group`,
"Switch", after the asset groups, in the same heading div and `rowClass`
row, the label in `text-base-app` and `detail` on the right in
`captionClass` as a hit's place is. When an action is `exact`, which App
sets on an item whose name is the query in any case (D7 of the IA plan), and
the hits hold an MCP server of that name, the first such server is drawn
first under its own "MCP servers" heading, the Switch group right after it,
then the asset groups without it (F2: on a name typed exactly, Enter opens
the server and one ↓ reaches the switch). Every row is drawn where it sits,
so cmdk's arrow keys, which walk the items in DOM order, follow. **An action
is never the default row**: the panel controls cmdk's `value`. The default
is that leading server, else the first asset row, else no row at all (a
`none:` value), which covers the moment before the search answers, when the
actions are the only rows. A row the user reaches with the keys, the pointer
or a click stays highlighted while the query stands; a row cmdk picks on its
own is overruled. While any action is listed, neither the hint nor "Nothing
matches" shows; before the first scan none are listed. App builds them from
its one copy of the contexts (`get_engine_contexts`, primed on mount,
refreshed once per scan and replaced by every switch's reply), for the engines
the overview card lists;
opening the palette reads nothing. A non-empty query yields the items with
`read_only === null` whose name contains it, any case, at most eight,
labelled `paletteActionLabel` with the engine name as `detail`. Picking one
closes the palette and calls `useMcpSwitch`'s `switchServer` with the
request a row's engine tile sends (`switchRequestFor`). Pinned by
`SearchPalette.test.tsx` and `palette_switch_actions.test.tsx`. The shell's cap no
longer carries a search field: its trailing-controls block runs straight
from the breadcrumb to Rescan or the view control, with no input between
them (`App.tsx:1619-1621`). The dialog panel itself is `SearchPalettePanel`
(`SearchPalette.tsx:100-196`), a presentational split with no `invoke`,
timers or window listeners of its own: the app renders it inside the wash
with live state, and the Design system page renders the same component with
`SAMPLE_SEARCH_HITS` (`designSystemFixtures.ts:184`) and a fixed query,
never the app's own "Search"/"Search assets" names
(`DesignSystemPane.tsx:202-216`, `:963-965`).

**`InspectorCap`** (`InspectorCap.tsx`, props `:44-70`) — the inspector
column's 40px cap, and since this phase the selected asset's identity as
well as the two panel-level controls it used to hold alone: a kind glyph —
dotted only at the width where the finding chip has shed into the menu, so
the two never state the same finding at once (`:214`) — a sentence-case
`kind · place` eyebrow (`captionClass`, `InspectorCap.tsx:253`), a finding
chip, then
Expand/Collapse plus Toggle inspector. The open CTA and the ⋮ overflow left for the
inspector header in round 61 (`AssetActions`, below); the shed order, its
measurement and the kept-server exception are under Inspectors, above. Renders
only the two trailing controls when nothing is selected (`asset: null`,
pinned by `InspectorCap.test.tsx`'s "renders only Expand and Hide" case).
With `asset: null` and a `title` it leads with that head in `sectionHeadClass`
(`data-testid="inspector-cap-title"`): App passes "Add server" while the add
column is open and draws no kind glyph, eyebrow or chip then.
`asset.scope` travels with the rest of `InspectorCapAsset` (`:37-42`) since
`50fe6b8`: a clicked asset used to reach the cap without its own `scope`,
so the eyebrow read `SKILL · GLOBAL` for a project-scoped asset too, and the
kind glyph's tooltip — which only renders when `place !== "Global"`
(`:163-169`) — silently never showed. `tbBtnClass`/`tbBtnActiveClass`
declare its own two trailing buttons, copied verbatim from `App.tsx` rather
than imported from a shared module (`:79-85`; the duplication itself, and
why, is recorded under Repeated variants are hoisted, not computed, §6,
below).

**`AssetActions`** (`AssetActions.tsx`) — the inspector header's actions
(Karthik, round 61; reworked on his page feedback of 2026-12-02), drawn by
`Flyout`'s title row through its `headerActions` slot at the row's right end,
before the On/Off switch (one `ml-auto` group holds both, so the switch's own
`ml-auto` has nothing left to split). Left to right: a compact split button, the
⋮, then the switch. The split button is one `--line-2` pill outline, 28px tall,
holding two halves: the remembered editor's mark (a 28px button, titled and
named `Open in {editor}`, `Open with…` until an editor is chosen) and a chevron
(20px, behind a `--line-2` hairline, named `Choose an editor`). The mark opens
in the remembered editor, asking first on first use; an Option-click reaches
the one-off picker instead. The chevron opens an `OverflowMenu` named "Open in"
that lists the detected editors (`detect_editors` runs when it opens), each with
its brand mark when `resolveBrand` knows the display name (Cursor, Visual Studio
Code, Zed, Windsurf) and the generic pencil when it does not, then Finder last
with its own mark, which reveals; the remembered editor's row carries `⌘O`
right-aligned in `captionClass`. Picking an editor opens with it and remembers
it. On open the highlighted row is the remembered editor's, else the first
editor (`focusRow`: Base UI highlights the row that takes focus). The ⋮ holds
the rest, each mark in one 14px `RowIcon` box so a mark drawn larger (Copy path's
is 14 x 1.2) cannot push its label, in this order: `Update` (only when gh lists an update
for the selected skill; held while a gh write runs), `Link to…`, `Needs review ·
n`, a separator, `Copy path`, `Reveal in Finder`. The pencil popover and the ⋮'s
"Open with" item are gone: the split button owns opening. A row whose callback
is absent is not drawn, and with nothing at all the group is not drawn, so a
kept server's header has no actions. The reason gh will not update a skill (a
pinned one, one with no source) stays as `GhSkillUpdate`'s caption line under
the title; when gh will, `GhSkillUpdate` draws nothing and the ⋮ carries the
action. `⌘O` opens in the default editor while this is mounted and focus is not
in a text field. Unverified against a real frame: the split button's fit beside
the title and the switch in the 384 column, the chevron's alignment inside the
outline, and the list's placement.

**`SwitchNotice`** (`SwitchNotice.tsx`) — `notice`, `onUndo`, `onDismiss`, `waiting?`:
the line after an MCP server is switched off or on, fed by `useMcpSwitch`
(`src/hooks/useMcpSwitch.ts`), which takes every word from `switchCopy`. It
is a toast pill (`bg-fill text-on-fill font-flex text-small rounded-pill
animate-rise`; it was Discovery's, until Discovery was removed) with two
controls in it: **Undo**, a text button in the fill's own ink, underlined on
hover and disabled while its request runs, shown only when the notice is
`undoable`; and a dismiss button (`XMarkIcon` 14, `aria-label="Dismiss"`, the
wording of App's editor-notice dismiss). `miniBtnClass` is not used: it is a
white button and would sit inside the black pill. The notice does not time
out, because it carries Undo; a new switch replaces it. The default export is
a `fixed` band at the foot (`bottom-[22px]`, `z-[110]` as App's editor notice; with `aboveAsk`, passed
by App wherever the Ask bar is drawn, `bottom-[calc(var(--ask-clearance)+0.5rem)]` so it rises above the idle pill — the
0.5rem is the transparent bottom border under `<main>`, which `--ask-clearance` is measured from)
carrying `role="status"` and `pointer-events-none`, always in the document and
empty when there is nothing to say, so a screen reader hears each new line;
only the pills take clicks (`pointer-events-auto`). The band is a centred
column (`flex flex-col items-center gap-2`): `waiting`, when App passes it,
stacks above the notice — the waiting variant `ProposalPill`, and under it
the approval band when Review found no inspector for the item. The pill alone is the
named export `SwitchNoticePill`, which takes its two labels as props, so the
Design system page shows it under Composites with "Sample undo" and "Sample
dismiss", never the app's own names (the `SearchPalettePanel` split).

A preset's load sets one notice too (`useMcpSwitch.loadProfile`, its line
from `profileLoadNotice` in `switchCopy`), its receipt the reply's
`load_id`, and Undo goes to `undo_profile_load`, whose own `load_id` becomes
the next Undo. A load whose record could not be written has no `load_id`, so
the line says to undo each change from Recent changes and the pill has no
Undo.

**`ProposalPill`** (`ProposalPill.tsx`) — `pending`, `onReview`,
`reviewLabel`: the notice's waiting variant (P1 Gate G3, option A), on every
screen while `list_mcp_proposals`' `count` is above 0, polled by
`useMcpProposals` every 3 s while the window is visible. The same black pill
with a **Review** text button in the fill's ink and no dismiss: it goes when
nothing waits. One waiting, it reads that proposal's line ("Claude Code asks
to switch context7 off for Claude Code"); more, the backend's figure ("4
changes are waiting for you"), never the list's length. Every word is
`proposalCopy`'s (Gate N, verbatim).

**`ProposalBand`** (`ProposalBand.tsx`) — `proposals`, `onDecide`, `isBusy`,
`approveLabel`, `declineLabel`: the waiting changes, oldest first and at most
`MAX_WAITING` (5), as a list of `ListCard`s. Each card is a `Confirmation`
(`ui/confirmation.tsx`, a plain group and not an alert), given `approval={{ id }}`
and the state `"approval-requested"`. Its `ConfirmationTitle` is the pill's line
(`sectionHeadClass`); its `ConfirmationRequest` is what Hanger would change
(`captionClass`), with a config's changed lines or the command's argv verbatim
in a mono block (`font-mono text-small leading-code`, `bg-plane rounded-inner`);
its `ConfirmationActions` hold **Approve** and **Decline** as two
`ConfirmationAction`s in the outlined mini (`miniBtnClass`), left-aligned:
equal weight, because neither is the default. An install
(`target.kind` `skill_install`) adds **`SkillInstallCard`** (`SkillInstallCard.tsx`, `preview` and a
`readFile` prop) under its line: a `dl` of Source, Commit, Found by, Goes in, Read by, Files and Size
(`captionClass` labels, `rowValueClass` values), the unchecked-skills warning and the "can run code"
count in `quietLineClass` (the count in `text-state-warning`), the flag lines, then a bordered list of
file rows (`border-line rounded-inner bg-card`). A text file or a script is a button row with a 12px
chevron, its path in `rowMonoClass`, and tags (type, "Runs code", "Executable", size); `SKILL.md` and
every script open at once, another text file when asked, each as a `pre` of text children (`font-mono
text-small leading-code`, `bg-plane rounded-inner`, at most `max-h-72`, scrolling) with "Showing N of M
lines" and **Show all** (`miniBtnClass`) when the backend says there is more; a binary file is a row with
no button and the line "Hanger doesn't show its contents." Every name and line is a text node (the
markup-sink guard names this file and the band). The person's own Update (the install flag `update`) draws the same card with a
mark after each file's size tag (New, Changed, Removed or Unchanged, each the backend's word for it; `text-ink-1`, and `text-ink-3`
for Unchanged), the files the new folder lost as rows of their own with the mark and no button, and a flag line in `quietLineClass`
when the folder in the store is not what the install wrote; its line above is "This replaces your copy of {name}. Hanger keeps the old
folder, so Undo can put it back." and its ask line "Update {name} from {repo}", with no asker (the proposal is recorded as the
person's). **`HangerSkillUpdate`** (`HangerSkillUpdate.tsx`, `source`, `pending`, `line` and `onUpdate` props) sits where gh's Update
sits, on the inspector of a skill Hanger installed: a `captionClass` provenance line (repository and the first twelve characters of the
commit, a text node, with "You've changed it since." when the folder has changed), **Update** in the outlined mini (`miniBtnClass`,
half opacity while a check runs), and a `role="status"` `captionClass` line for the last press. Both are shown under Composites. Both are
disabled, at half opacity, while that proposal's decision runs (`isBusy`, the
switch hook's `busyKeyOf("proposals", id)`). A preview with no direction (an
Undo whose earlier proposal Hanger can no longer read) is headed "Hanger can't
tell what this change was any more…", on the pill too. Review on the
pill or in ⌘K ("Review waiting changes", the Switch group) opens the oldest
proposal's item in its own inspector (`proposalPlace` in `switchTargets.ts`)
by the palette's own route (App's `landAsPick`: a global item moves to Global
from any screen, and the inspector lands on its primary tab) and App puts the band at the top of the inspector column while that subject
stays selected; when the inventory doesn't hold the item, the band opens
under the pill instead, on `bg-page` with the overlay elevation. An approval
goes down `useMcpSwitch.decideProposal`, so the same notice then carries Undo
(`undo_mcp_proposal`). Both components take their button labels as props so
the Design system page shows them under Composites with sample labels (the
`SwitchNoticePill` split).

**`AskBar`** (`AskBar.tsx`) and **`AskBarView`** (`AskBarView.tsx`) — the one way Hanger's
agent is asked (plan `docs/plans/2026-11-30-floating-ask-plan.md`, rulings R1 to R15).
`AskBarView` draws what it is given; `AskBar` wires it to `useAgentRun` and owns whether
the card is open, the keys and the press-outside collapse. The Design system page draws
the view once per state; `AskBar` itself is exempt there because it calls IPC.

*Where it is.* `AskBar` is the last child of `<main>` in `App.tsx`, which is `relative
overflow-hidden isolate`; the inspector's `<aside>` is a sibling after it. So the bar spans
the content column only and sits under every overlay drawn outside `<main>`. Its wrapper is
`pointer-events-none absolute inset-x-0 bottom-10 z-20 flex justify-center` (40px off the foot,
clear of the pane's 30px foot line, "Showing N of M" and the scan stamp, in every state);
the surface inside it is `pointer-events-auto`, `w-[min(100%-1rem,43rem)]`, `border-line
ask-glass shadow-overlay`, `rounded-pill` closed and `rounded-plane ask-glass-thick animate-materialize` open. It is mounted for
the life of the app, so the thread and a live run survive every navigation: `hidden` (Settings,
the Design system page, an expanded inspector, whose `<main>` is `display: none`) only stops it
drawing and answering keys. Placement, the 16px gap, `z-20` against the overview card and the
proposal and switch overlays, and focus returning after the palette closes are screenshot claims;
`happy-dom` lays nothing out, so `AskBarView.test.tsx` pins the class contract and says so.

*Glass and radii* (0.9.2, Karthik's page feedback "glassy, consistent border radius"; Apple's Materials
and Adopting Liquid Glass pages: glass is for the floating controls layer, not for content; the
regular variant where there is a lot of text; shapes concentric to their containers; reduced
transparency is honoured; the 0.9.2 second pass, Karthik: "this whole control needs to look like a glass",
applied from the apple-design skill's Materials and depth and Reduced motion and accessibility sections).
`ask-glass` (`index.css`, one `@utility`) is the bar's one material: `--glass-fill` (`tokens.css`, both
themes: white at 76%, `rgba(12,12,12)` at 78%) over `blur(var(--glass-blur-thin))` (20px)
and `saturate(var(--glass-saturate))` (1.8), the skill's starting point rather than the overview card's
frost, plus a `--glass-edge` layer that draws the bright 1px top line, "light catching the material",
inside the surface's `border-line`, which is the fainter full outline. The hierarchy is by size:
`ask-glass-thick` (a second `@utility` that only sets custom properties, so the two never fight
over a declaration) takes the 32px blur and a deeper bottom shade (`--glass-depth-thick`, a
background layer, no new shadow) and goes on the open card; the idle pill
keeps the thin material. No new shadow: the surface keeps `shadow-overlay`.
`ask-glass` sits on the surface (closed pill, open card) and only there. **Full screen has no glass** (Karthik's page
feedback, 2026-12-02, "remove the glass effect on expanded view"): the surface paints nothing, and the slim header and
the composer group are plain `bg-page`, the ground the shell's sheet already draws under the layer (`sheetClass`'s default
`ground`), with the same `--line` hairline under the header and `--line` border and `rounded-plane` on the group; nothing
under `ask-surface` carries `ask-glass`, `ask-glass-thick` or `animate-materialize`. The retired `--glass-fill-bar` token
and the header's inline `--glass-depth`/`--glass-fill` overrides went with it. The card's group inside the glass stays
`bg-plane`: glass is not stacked on glass, and message text, chips and menus are not glass. The fill
is the lowest alpha that keeps `--ink-2` at 4.5:1 or better over a white, mid-grey or black backdrop
in both themes (`AskBarView.material.test.tsx` computes it from the tokens). That floor, not taste,
is why it is 76 to 78% and not the 55 to 65% the skill starts from: at 60% light's `--ink-2` measures
2.97:1 over black and dark's 2.38:1 over white. The backdrops that set it are the opposite
extremes, which a blurred list never reaches, so lowering the fill is a ruling about them, made in one
token. Vibrancy is one rule: inside the glass `--color-ink-3` is re-pointed at `--ink-2`, so the
placeholder, the `⌘J` hint and the captions take the next step up instead of a flat grey (`--ink-3`
itself is 3.4:1 light and 3.0:1 dark over the worst backdrop at this fill). Worst-case ratios over
white, mid-grey and black, light then dark: `--ink-1` 11.76 and 10.13 at worst; `--ink-2` and the
placeholder 4.74 and 4.67 at worst, and 4.54 in dark with the sheen below laid over the fill. The
material also reads through its edges, because over this app's flat backgrounds the blur has nothing to
show (pixels under the pill vary 248 to 255 in light and 14 to 18 in dark): four more background
layers on `ask-glass`, never a shadow, each a token in both themes. The `--glass-edge` top line is
joined by `--glass-edge-side` (the same rim down both sides, fading out by 70% of the height),
`--glass-glow` (3 gradients, 4px deep, along the inside of the top and the two sides) and
`--glass-sheen` (a 135deg wash from the top left, clear by 60%). Light's are white at 1, 0.7, 0.5 and
0.3; dark's are 0.3, 0.16, 0.06 and 0.01. Dark's sheen is that small on purpose: it is the one layer
under the text, and white on the near-black fill spends `--ink-2`'s margin over a white backdrop
(4.67 down to 4.54 at 0.01; four times that fails, `AskBarView.material.test.tsx`), so dark's lighting
is the rim and the glow, and light's white layers only show over a backdrop darker than the fill. The
saturate was left at 1.8: more would tint a flat white no further. Under
`prefers-reduced-transparency: reduce` the utility is the
plain page with no blur and none of those layers; under `prefers-contrast: more` it is the plain page, no blur, none of them, with a 1px
`--ink-2` outline; the open card's arrival (`animate-materialize`: scale from 0.96 and a fill that
arrives from transparent, on the press beat and the shared spring, `transform` and `background-color`
only, from the foot of the bar; the blur and the element's opacity are not animated, because a
60%-opaque card with no blur let the list's sharp text through the chat for a frame or two) replaces the
card content's `animate-rise`, which moves content and cannot hold a blur, and is killed with every animation by the global reduced-motion rule at the foot of
`index.css`. Radii nest:
the outer surface is `rounded-plane` (16px) open and `rounded-pill` closed; the open card's
composer group is that minus the 1px border and the form's `px-1.25 pb-1.25` (5px), so 16 − 1 − 5
= 10, `rounded-soft`, and the field inside it follows (`rounded-soft`; `rounded-pill` in the pill).
In full screen the group is the outermost surface and takes `rounded-plane`. Icon buttons and the
`⌘J` key are `rounded-pill`; the menus (history, provider, All suggestions) are `rounded-plane`
(items are 10px, a 4px padding and the border away from 15). Left as they were on purpose: the
suggestion chips and the provider control (`rounded-control`, painted with nothing, so only their
focus outline has a corner; `AskBarView.test.tsx` and the composer test pin them) and the mini
buttons (`rounded-control`, the 2026-08-23 ruling above). Whether it reads as glass over busy
content, the brighter top edge and the nesting need light and dark captures: `happy-dom` renders
no blur or curve.

*States.* Closed it is the pill: the field and a `⌘J` hint (`ASK_OPEN_KEY`). Open it is a card
above the field row. Before a thread exists the card holds the chips row: the history icon
(only when there are earlier chats), up to five suggested questions in one row (what does not
fit is clipped), and **All suggestions**, a menu of every question for the context
(`askSuggestions` and `askAllSuggestions`, chosen by screen and selection, fixed strings, an
asset's name only ever interpolated as text). The history icon and **All suggestions** are the two bordered controls of the row: a 1px `border-line` hairline and the pill radius, 28px high (`size-7`, `h-7`), so they read as controls and the questions between them do not. A question chip is bare text, no border and no fill: a
`ChatBubbleOvalLeftIcon` at 14 and the question in `text-ink-2`, going to `text-ink-1` on hover;
**All suggestions** keeps the chip's icon-and-label look, with its chevron, inside that border. The list is `h-7` and wraps, so a chip
that does not fit drops to a second line and is clipped. With no key the card shows no chips. Once a
thread exists it shows a `h-10` header (the history menu with its chevron, "About {name}",
**New chat** with `⌘N`, **Expand** or **Collapse**), whose bottom border appears once the list has
scrolled, then the `Conversation`, `h-80`.
The list holds, per turn: the question as a `Message from="user"`; one `Tool` line per tool the
run called (`toolTitle`, Hanger's titles, never the raw id); the answer as a `Message
from="assistant"` (`data-testid="ask-answer"`) whose text blocks are, for a validated answer, `AskText`
(`AskText.tsx`: `toBlocks` once per text with `softBreaks`, so a single newline is a line break as in a chat and a blank line a paragraph break, never inside a fence, drawn by `MarkdownDoc`'s `Blocks` with `plainLinks` and a corner
button on each fence; paragraphs, lists, a table, a quote, a rule and fenced code, all React elements built from
data, a link drawn as its text and its address in `text-ink-3` with no `a`, no button and no handler, an image as
its alt text and address, anything the parser does not read left as the typed characters (an HTML comment, an unclosed fence and an unfinished `**` or link included; a fence's info string drawn as a label above it, text after a closing marker taken as the fence's own line, every table cell kept, and a link or image address that is not http(s) drawn after its label; `AskText.shown.test.tsx` holds the rule that no non-syntax character is hidden; quotes and lists read to six levels, inline marks to the first 4,000 characters of a paragraph; a render error falls back to the plain paragraph), and the control and
invisible format characters `answer.rs` `clean_text` removes removed again) and, for the reply still arriving,
`whitespace-pre-wrap` text nodes with the caret, never parsed (streaming is dark, so that path is not drawn in
the shipped app); a fence's **Copy code** (`Square2StackIcon` at `14 / 1.2`, its optical factor corrected on the
caller's side as the file card does) copies that fence's text only and turns into a check named "Copied" for two
seconds through `useCopy`, which `AskActions` shares; the Design system page draws it (`ask-text-specimen`); and whose asset, engine and proposal blocks are `Reference`s (`AgentReference.tsx`:
a name from the host's resolvers, a proposal drawn as its ask line only while it still waits,
"Not available now" otherwise); the shortened line when the answer was cut; and the outcome line
for an earlier turn that did not answer. Proposals the run filed draw the `ProposalBand` inside
the card. A new question is pinned near the top of the list with a spacer under it (`anchorKey`,
8px gap), and a scroll-to-bottom pill shows while more than 20px sit below the view and is hidden
while a run is live. One `role="status" aria-live="polite"` region is mounted whether or not the
card is open (a live region that appears with its text is not reliably announced) and carries,
in order: the no-key line, the length warning, the setup lines (pending, failed, settings
unreadable), a refused pick or chat, a refused start, "Working", the outcome line and the
provider's own words (untrusted, a clamped text node with the whole of it in the title). **Open
Settings**, **Check again** and **Try again** are `miniBtnClass` buttons after that region, drawn
only while the card is open. The region and those buttons start 25px in (`FIELD_INSET`: the form's `px-3`, the group's
1px border and the field's `p-3`), level with the field's text. The field is a `textarea` that grows to `max-h-36` (six lines at the 20px leading, then it scrolls): Enter sends,
Shift+Enter is a newline, and an IME's confirming Enter sends nothing. With no key it is `readOnly`
and `aria-disabled`, not `disabled`, because WKWebView sends no click to a disabled field and the
person could never open the card; the click and the Enter that follow open the card and send
nothing. Open, the field is `ui/prompt-input.tsx`'s `PromptInput`: one bordered group inset in the
card (`px-3 pb-3`, no rule above it, in every state), the field on top (`p-3`, `flex-none` so it sizes from the height the layout effect writes,
growing to `max-h-36`; the pill's field is `flex-1` in its row) and one `PromptInputFooter` toolbar row beneath, holding one `ml-auto` group at its right edge: the provider chip, then **Send**
(the round gel button, a submit button), **Stop** in its place while a run is
live. The provider is a chip (`h-8`, borderless, `rowProseClass`: the 13px body role in `text-ink-2`, a row taller than the suggestion chips for the hit target):
the provider's mark (the sprite's Claude and Gemini marks; OpenAI has none there, so a neutral
`CpuChipIcon`), then the stored model's name, or the provider's own name when none is stored, then a chevron. Before
the person picks (`AgentSetup.auto`) it reads "Auto" with no mark, and with no key saved "Select
model" with no mark. A
run can replace a stored model that is no longer listed, so the label is the stored one, not a
promise of what runs. It is the model picker's trigger (`ModelPicker.tsx`): a button named
"Run with {provider}" ("Run with Auto", or "Select model") with a chevron, disabled while live, for
one keyed provider as much as for several. It opens one popover upward from the bar (`ui/popover.tsx`'s
`PopoverContent`, `side="top"` and `align="end"`, hanging from the chip's right edge; variant A of
`docs/design-ref-prototypes/2026-12-02-model-picker-variants.html`), a dialog named "Run with", 420px wide
and at most 360px high or the room Base UI reports, whichever is less
(`max-h-[min(360px,var(--available-height))]`), stopping a gap short of the 36px title band. Focus goes to its search field and, on close, back
to the bar's field. It marks itself `data-model-picker`, which `AskBar.tsx` reads (`KEEP_OPEN`, `OWNS_ESC`) so a press
or an Esc inside it is not the bar's own: Esc closes the popover and the card stays. With no key it is a narrow
`w-72` panel holding the no-key line and an **Open Settings** button, with no search and no rail. Otherwise it is a
cmdk `Command` (`shouldFilter={false}`: the rows are filtered in `Panel`, in the order the lists came): a left
**rail** (44px, `bg-plane`, only with two or more keyed providers, since one would filter nothing) of an **All** slot and one
mark per keyed provider, each a pressed-state button that narrows the list to that provider; a **search field**
("Search models", 36px, the field keeps focus; a press on the rail does not take it) that keeps the rows whose id or
provider name contains the text, in any case; and one list, **Auto** first, with a second line naming the model Auto
runs (the first keyed provider's, once its list is in), then each keyed provider's models. In All the models are
grouped, each group headed by that provider's mark and name in the quiet label voice (no heading with a single keyed
provider, or once the rail has narrowed to one); a narrowed or searched list drops the headings it no longer needs.
The check is on the one row that runs: the stored model for the selected provider, or Auto while nothing is picked and
on no model row then. cmdk spends `aria-selected` on the highlighted row, so the check is `aria-checked`; the highlight
(`bg-tint`, `data-selected`) opens on the checked row, follows the pointer, moves with the arrow keys (wrapping from the last
row to the first and back, `loop`) and lands on the
first match as the text changes, and Enter picks it. A search nothing matches says the search palette's own line
(`noMatchesLine`, `agentCopy.ts`, shared with `SearchPalette`).
A row of another provider sets the provider, then the model (`AskBar.tsx`, `set_agent_provider`
then `set_ai_model`, each only when it changes; while Auto is chosen the provider is written even
when it did not change, since that write is the pick), then the setup is asked again, so the chip
follows. The Auto row writes `set_agent_provider("auto")`.
The lists come from `list_ai_models`, one call per keyed provider in parallel when the popover first
opens, kept for the session (a failed one is asked again on the next open). While a list loads its
group shows three `bg-tint` placeholder rows pulsing under `motion-safe`, aria-hidden and not options;
a failed list shows Settings' own failure line with the stored model as the group's one row;
an empty one shows Settings' empty line. Settings' model dropdown writes the same preference
(`agent_model_{provider}`) and reads it fresh each time that pane mounts. `happy-dom` lays nothing
out: `AskBarView.models.test.tsx` pins names, roles, checks, keys and calls, and says the upward opening, the 420px width,
the scroll past the popover's height, the rail's reach, the row tint and the pulse need a screenshot of the real bar.
**Send** and **Stop** are one material, the full gel (`gel-send`, `index.css`, `sendButtonClass` in `AskBarView.tsx`; Karthik,
2026-12-02, "G1 Accent gel" of the same prototype): 28px (`size-7`), the meter's gel (`--gel-gloss` over `--gel-aqua`) with the
Switch's lit edge, an inner rim in `--glass-edge-side`, a blurred underglow shape (no cast shade) and an arrow at 14 (the stop
square at 12) in the Switch bead's white. The fill, edge, arrow and underglow are four tokens, `--send-fill`, `--send-edge`,
`--send-arrow` and `--send-glow` (`tokens.css`, both themes), so the owner's fallback (G3, the ink gel: `var(--fill)`,
`var(--fill)`, `var(--on-fill)`, `transparent`) or a dark arrow is an edit there. Hover is `brightness(1.08)` with the
underglow at full strength, pressed `brightness(0.92)` with it dimmed, disabled (the attribute, or the `aria-disabled` Stop
carries when no run is live) grayscale at half strength and answering neither; the timings are the Switch's
(`--dur-hover`, `--dur-press`, `--spring`). **Known limit:** the white arrow on the aqua is 1.95:1 at the disc's centre in light and
2.28:1 in dark (1.39 and 1.66 at the worst point of the arrow's span), below the 3:1 a graphic needs; the owner chose it
knowing so (build report `docs/reviews/2026-12-02-ask-composer-gel-build-report.md`). At rest the same form, group borderless and unpadded, is the pill's one
line: the field and `⌘J`, no toolbar. The textarea keeps one place in the tree across both, so
focus survives opening. There is no attach button: the bar takes text only.

*Full screen.* **Expand** (in the thread header, beside **New chat**) is not a taller card: open and
expanded, `AskBarView` draws `absolute inset-x-0 bottom-0 top-9 z-20` over the whole content
column, under the 36px cap, and paints nothing of its own (the shell's sheet is the ground and
carries the corners; the layer takes the sheet's `rounded-plane` with `overflow-hidden` and a transparent 1px
border, so the header is clipped by the curve and the sheet's outline shows around it). `App.tsx` takes the inspector's column with it: `AskBar` reports
`onFullChange`, the shell sets `askFull`, the `<aside>` is `hidden` (not unmounted, so the
selection and its state are as they were), the panes' wrapper is `invisible`, and `<main>` trails
the sheet's corner. The icon rail and the window chrome stay, and the rail still works: a click on one of its buttons collapses the surface to the pill, on the screen the person is already on as much as on a new one (`AskBar`'s capture-phase click on `[data-testid="icon-rail"] button`; a change of `navKey` does the same), and a screen that draws no bar draws none. A run in flight and the draft are untouched. Whether the rail takes a real pointer in full screen is a real-click claim. The same thread, the same field element
and the same two-row composer are used: nothing is forked. The top row is History (clock and
chevron) at the left, **New chat** and **Collapse** at the right, with no subject line. While the left
sidebar is open the History control is not drawn there: the sidebar's body is the chat list instead
(`AskHistoryList` in `AskBarView.tsx`, drawn by `App.tsx` inside `SourceListShell` as `ask-history`, in
place of Scope and Repositories or whichever list the screen has). `AskBar` hands over `AskHistory`
(`onHistoryChange`: the same `threads`, the open thread's id, whether a run is live, and the same load
handler the menu calls, so `ask_history_opened` and the "couldn't open that chat" line are shared) only
while the bar is full screen and `historyInSidebar` is true; any other time it hands over `null` and the
sidebar is its own again, selection untouched, since only the rendered list swaps. Rows are the
repository rows' voice (`h-8`, `rounded-pill`, `bg-sidebar-sel` for the open chat, the title truncated,
`threadTimeLabel` in `text-ink-3`) under a "Recent chats" group label; an empty list says "No chats to
show". While a run is live the rows are disabled: the other chats take `aria-disabled`, the
dimmed `disabled:opacity-50` the bar's buttons carry and no hover fill, and the open chat stays
at full strength. With the sidebar closed the clock stays in the header, so the history is never unreachable. Row
truncation, the column's look and the swap itself are screenshot claims. One
centred column, `max-w-[44rem]` (`COLUMN_CLASS`, `mx-auto w-full`; at 1024px it is the width less
its gutters), holds the list's content, the status region, the action buttons, the approval band
and the composer (`pb-4`); the list is the scroll node and fills the rest, so its scrollbar sits
at the window edge and the scroll-to-bottom pill centres on the column's foot. The question is the
muted right-aligned bubble and the answer plain text, as in the card. Once a thread has a turn
there are no suggestion chips. An empty thread, which was a blank column with only the field, draws the
card's chips row (the same chips and "All suggestions", one row, in `COLUMN_CLASS`) above the field,
without a second History button (the header has it), and none with no key. **Collapse** and Esc step back to the card
with the thread intact (a second Esc collapses the card), and a press outside does not dismiss
it, because the window's drag region is outside the surface. Collapsing the card by any route
(⌘J from the field, a change of screen, a second Esc) also clears the size, so the next open is the
card. Settings and the Design system hide it as before. Which of this is geometry (the column's width and
centring, the pill's place, the composer at the foot, the corners) is a screenshot claim.

*The steps group and the answer's actions* (P1 of `docs/plans/2026-12-01-ask-streaming-and-ai-elements.md`).
Under each question, `AskSteps` (`AskSteps.tsx`, on the Base UI `Collapsible`) holds what the run did before it
answered. While the run is live its header is the shimmering "Working" line (`AGENT_RUNNING`), in the caption role,
open, with a `Tool` line for each tool step so far; before the first step it is the line alone, with no chevron
and nothing to open. When the answer begins it closes itself, and a run that is over reads "Worked for 12s" or
"Worked for 1m 5s" (`workedLine`, the time from the `started` event to the `finished` event, measured in
`useAgentRun` as `Turn.workedMs`), or, for a chat opened from disk, which keeps its steps and not its time,
"2 steps" (`stepsLine`, from the stored list's own length). A click on the header wins over the automatic state from
then on; the chevron turns from down to right as it closes. A finished turn with no tool step draws no group. A search's step reads its title and the words it went out with, "Search for skills · terraform" (`stepLine`; the words are `toolDetails`, by position beside `toolCalls`, drawn as text, and a chat opened from disk has titles only). The
header cannot say which step is running: the stream reports a call when it starts and when it ends, and the line has no
state of its own yet. The status line
still announces "Working" once, as a `sr-only` line, so a screen reader hears it without a second visible line.
Under the newest answered turn only, `AskActions` (`AskActions.tsx`) draws two icon buttons on `miniIconBtnClass`
(26px square, `rounded-control`, ink-3 until hovered; the icons at box 14, `strokeFor`), each named by `aria-label`
and its tip with today's words: **Copy answer** (`Square2StackIcon`), which
puts the answer's text blocks on the clipboard, joined by a blank line, with no reference name, and for
two seconds once the clipboard took the write turns into a check named "Copied" (also said once in a `sr-only`
`role="status"`; `ask_answer_copied`, no properties), and **Try again** (`ArrowPathRoundedSquareIcon`), which
asks the same question again (`ask_sent` with source `retry`, the path a failed turn's Try again takes). The last child
of the row, pushed right with `ml-auto` in `captionClass`, is a `<time>` with the answer's local clock ("2:14 pm",
`answerTimeLabel`), the ISO instant as its `dateTime` and the full local date and time as its `title`: from `Turn.answeredAt`, the moment
`answered` reached the webview, or for a chat opened from disk `get_agent_thread`'s `ended_ms` (the run's own end). A
turn with neither draws no `<time>`, not a dash. The Design
system page draws both on their own (`ask-steps-specimen`, `ask-actions-specimen`) and inside the bar's states.
Model text reaches none of this as markup: both files are in `no-markup-sinks-in-ask.test.ts`. Not yet built: a live
elapsed time on the Working line and a state per tool step (`tool_finished` is read and not drawn).

*The answer arriving* (P2b-1, webview half; dark until the backend's `streams()` gate opens, so a person sees it only on the
mock provider in a debug build). A reply's text streams into the answer's own slot as a **preview**, a state of the run
(`RunState.preview`), never the answer: `useAgentRun` applies it once per animation frame (the deltas wait in the ask, and any
other event applies them first so the text keeps its place among the tool calls), and the validated `answered` replaces it in
the same update, `finished` of any outcome drops it, and a stopped, failed or timed-out run shows only what was validated.
`AskBarView` draws the preview through the same `AnswerBlocks` as the answer, as one text block, so the paragraph with the same
words is the same DOM node when the answer lands: nothing is redrawn, a rephrased text changes in place, and the references
appear under it. A reply that ran tools was narration: at `turn_ended` with calls it leaves the slot and `AskSteps` draws it as
plain caption text among the tool lines, at the step it came before (`RunState.narration`; never persisted). While the preview
grows, a caret (`animate-caret`, an opacity blink in `index.css`, a hidden `Caret` mark that is no text) follows its last word and
the log is `aria-busy` so a screen reader waits instead of reading each word; "Working" is still said once by the status line
and the outcome once at the end. The Working shimmer stops at the first word (`answered` on `AskSteps` now means "the answer has
begun") and returns if that text turns out to be narration, and the group closes with the first word as it did with the answer.
Copy answer and Try again are drawn for the validated answer only. The scroll-to-bottom pill now shows during a live run, with a
small static dot (`Conversation`'s `live`), because the pill is the only sign of text growing below the fold; the question stays
pinned as before and nothing follows the foot. The Design system page draws the state (`ask-state-typing`) and a live group with
narration. What happy-dom cannot show and a real frame must: that the caret blinks and rests steady under reduced motion, that
the pinned question holds as text grows, that the pill and its dot appear, the render cost at about 20 updates a second, and
what VoiceOver reads while the log is busy.

*Keys.* ⌘J opens and focuses the field when closed, collapses and blurs it when it holds focus,
and focuses it when open but unfocused. ⌘N is a new chat, and while a run is live it only opens
the bar and focuses the field. On a Mac only Command counts, because Ctrl+J and Ctrl+N move the
caret in a field; elsewhere Control does (`isMac`, `utils/platform.ts`). Esc steps full screen back to the card, then collapses the card,
and is taken in the capture phase, `preventDefault`ed, so the inspector's own Esc, which skips a
handled event, does not also fire; an open menu (`[role="menu"]`), the model picker's popover (`[data-model-picker]`) or the palette (`[cmdk-root]`)
keeps its Esc. A press outside the surface collapses the card, except inside a menu's portal, the model picker's popover or the
approval band, and never while full screen. A change of screen collapses it and never stops a run. The palette's "Ask about
{name}" selects the asset by the existing route and then ticks `focusRequest`, which opens the bar
on its field; "Ask about my machine" closes the palette and ticks it with no navigation. The shell
builds the question's subject with `askSubject` (an annotated asset, else the engine picked on
Global, else the machine), read when a question is sent, so a row clicked while an answer streams
moves nothing.

*The setup.* `get_agent_setup` runs the login shell, so the bar mounts without asking it: the hook
never asks on mount, and `AskBar` asks when the card first opens (the field focused, a chip, Cmd+J
or a palette route). Nobody who never opens the bar pays for a shell. After that it asks when the
bar comes back from a hidden screen, on a change of screen only while the last answer was no key,
a failure or still pending, and after a provider pick, Check again or a `no_key` refusal. While
the first answer is pending the card shows the pending line and Send and the chips stay disabled.
`refreshSetup` shares an ask already in flight; a pick always asks afresh, because the answer in
flight predates it.

*Focus and motion.* The field opts out of the global focus ring by one unlayered rule,
`[data-ask-field]:focus-visible { outline: none; }` in `index.css`, beside the palette's
`[cmdk-input]` one and for the same reason (§3 "Focus"); the surface shows focus instead. Every border
on the bar is 1px `--line`: the surface, the composer group and the menus. Focus is one step to
`--line-2` on `focus-within`, on the composer group when the card is open and on the pill when it
is not, never `--ink-3` and never a ring. The card is `--page` and the composer group sits one
step off it on `--plane`, with the field itself transparent. Motion is two beats and nothing else: the card
and the scroll pill enter with `animate-rise` (the press beat on the shared spring), and
the surface, header border and buttons ease their colour on `duration-hover`. The list jumps
rather than scrolling smoothly. Both are removed under `prefers-reduced-motion`. Its strings are
`agentCopy.ts`'s; Approve, Decline and a proposal's ask line are `proposalCopy`'s. Pinned by
`AskBarView.test.tsx`, `AskBar.test.tsx`, `askSubject.test.ts`, `ask_bar_shell.test.tsx` and
`useAgentRun.test.ts`.

**`ui/prompt-input.tsx`, `ui/tool.tsx`, `ui/confirmation.tsx`, `ui/message.tsx`,
`ui/conversation.tsx`** — trimmed copies of five components from Vercel AI Elements
(`github.com/vercel/ai-elements`, `packages/elements/src/`, commit
`ca8be600bfd01b3131f9bf6134b51602a71f4374`), Apache-2.0, "Copyright 2023
Vercel, Inc.", copied 2026-11-29 (the first three) and 2026-11-30 (the last two). They
are not an install: no `ai` package, no registry dependency. Each keeps upstream's
component names and anatomy and heads its file with the origin and the list of what was
removed or changed (Apache-2.0 section 4); the licence text is in
`THIRD-PARTY-NOTICES.md`. They take their words as props, so every string stays
`agentCopy.ts`'s and `proposalCopy`'s, and they style with tokens only (`cn` from
`src/lib/utils`, the mini button strings from `miniButton.ts`, the mark from `icons.tsx`).
Where each is used, with the symbols to find them by: `Conversation`, `ConversationContent`,
`Message` and `MessageContent` in `AskBarView`, `Tool`/`ToolHeader` in `AskSteps`; `Confirmation` and its four
parts in `ProposalBand`, so the Ask bar and Global's shared approval band draw the same card.
`PromptInput`, with its textarea, footer and submit, is the Ask bar's composer (`AskBarView`;
`groupClassName` restyles its group); `ConversationEmptyState` is drawn by no screen now, and the Design
system page keeps its specimen. `Conversation` is the scroll node itself (no
separate scroller) and has two modes. By default it follows its foot with one layout effect while
the reader is within 8px of it, letting go when they scroll up (only the Design system specimen draws
this). With `follow={false}`, the Ask bar's mode, it pins the message named by `anchorKey`, keeps a
spacer under it and draws the scroll-to-bottom pill (with a small static dot while `live`). The spacer is sized by subtracting its own height from `scrollHeight`, not by
zeroing it first (the zeroing made the browser clamp `scrollTop`, so a status line that shortened the list slid the pinned question
down). It jumps and never animates, and a child that
grows with no host render (an image loading) is not followed. `Message`'s `from` sets the plate and the side; it parses
nothing, and `MessageContent` renders whatever `ReactNode` it is given, so the host passes
text. `Streamdown`, branches, actions and the rest of the package are not
copied; the scroll button is, drawn only in the Ask bar's mode. The Design system page shows one specimen of each (`Conversation` twice: the log that
follows its foot, and the Ask bar's mode).

A group from the header's switch for every engine sets one notice for all
its requests and one Undo for all its receipts (`useMcpSwitch.switchAll`;
the notice keeps the shape above, its receipt fields naming the receipt the
Undo starts with). **`AllEnginesSwitch`** (`AllEnginesSwitch.tsx`) —
`server`, `state` (`"on" | "off" | "some"`), `pending`, `onToggle` — draws
that switch and its word and nothing else; the Design system page shows it
under Composites in a sample inspector header, once per state.

**`DisclosureBanner`** (`DisclosureBanner.tsx:4-10`) — `variant: "warning" | "error" | "info"`,
`summary`, `count`, `children`, `defaultOpen?`. Every variant sits on the same
neutral plane; only the text colour changes, because "the state carries the
colour, not the ground" (`:21-32`). It pluralises its own summary from `count`
(`:46-60`) and caps its open body at 240px of scroll (`:88-89`).

**`LinkPanel`** (`LinkPanel.tsx:18-29`), **`DiffChooser`** (`DiffChooser.tsx:9`),
**`SidebarScanModal`** (`SidebarScanModal.tsx:5`), **`MarkdownDoc`**
(`MarkdownDoc.tsx:175`, takes `blocks: Block[]`), **`ScanStatusIndicator`**,
**`AssetDetail`**, **`HangerMark`**.

`SidebarScanModal` is rendered in `App.tsx` outside `<main>` (which is `isolate`,
so a modal inside it could not rank above the inspector column) and takes
`z-[100]`, the step `EditorPicker` and the search palette use, above the
overview popover and the Ask layer. Opening it puts the overview popover away
(`OverviewHost`'s `suspended`, set from `RepoPane`'s `promoting`).

---

## 6. Layout patterns

### Shell

Three fixed columns and a content area: icon rail (`w-14`, so 56px,
`IconRail.tsx:45`), an optional source list (216px default, `App.tsx:310`,
clamped 216–320, `App.tsx:777`), the pane, and an inspector (384px default,
`App.tsx:341`, persisted under `inspector_width` — read `App.tsx:802`,
written `App.tsx:1177`). The body is `flex-1 flex min-h-0` (`App.tsx:1336`).

The second column is view-dependent, and the branch order is the map first:
the **link map** renders none, `design` renders `DesignSystemSidebar` behind
a `Suspense`, review renders
`ReviewSidebar`, and everything else — Global on every tab, Engines
included — renders
`Sidebar`
(`App.tsx:1374-1432`).

Views are switched by a single string state, not a router — `App.tsx:307`
holds `selectedSidebarItem`, defaulting to `"profile"`, persisted under
`selected_sidebar_item` (read at `App.tsx:758`, written at `:1040`, `:1126`
and each rail handler).

**The band and the sheet (2026-08-28).** The three caps sit on one
material, and it is painted exactly once under each: the rail column keeps
its `bg-sidebar` (`App.tsx:1456`), and `<main>` and the inspector `<aside>`
now carry `bg-sidebar` too — with a *sheet* on top of it,
`absolute left-0 right-0 top-9 bottom-0 -z-10 bg-page border-t border-line`
(`sheetClass`, `App.tsx:1624-1625`; `data-testid` `content-sheet` at
`:1829`, `inspector-sheet` at `:2103`), so the page ground starts under the
36px cap rather than behind it, with the `--line` rule along its top. Each
column is `isolate`, so `-z-10` puts the sheet above the column's own tint and
below its content. Nothing paints the band across columns: a first version
had the shell root paint a full-width gradient under the columns, and the
rail column's own tint stacked on it — the cap over the sidebar came out a
step darker than the cap over the content, with a hard edge at the rail and
the corner sitting on the darker patch, worst in dark. One token, one paint
per column, no gradient (Karthik's rulings, 2026-08-28: flat, not option B).

**The inspector on the shell's ground (2026-11-30, a try).** Karthik: "lets
try the right inspector panel to be similar to the leftsidebar panel
background". The inspector's root already carries `bg-sidebar`, the token the
rail column and the source list sit on; its sheet is now `bg-transparent`
instead of `bg-page`, so that one ground shows through (a `bg-sidebar` sheet
would stack a second translucent tint on the column's, which is the seam
above). The sheet stays as the outline — `--line` border, rounded top-right
and bottom-right — the way the source list's card is. The white sheet is then
`<main>` alone, so its sheet takes the trailing edge and corners beside the
inspector too (`mainTrails`), and the gutter stays with the column that ends
the window (`endsWindow`). The switch is `INSPECTOR_ON_SHELL` at the top of
`App.tsx`: `false` restores the page-ground inspector and `<main>` squared at
its right. Its cards were first left as they were, and read as opaque slabs
on the grey; the same day Karthik asked for them "slightly transparent,
similar to the sidebar, or even more ligher". Every card now fills with
`bg-card`, and the inspector's `<aside>` carries `inspector-on-shell`
(`index.css`), which points `--card` at the translucent `--card-shell`
(`tokens.css`) for its subtree only; the `ListCard`, the review issue's boxes,
the Reach card's answer footer, the origin sub-rows, the link panel's summary
and the scan-warnings box all take it, each with the `--line` hairline that
now does the separating. Left opaque on purpose: the Ask bar and the overlays,
which are not under the aside, and inside it the Reach plates (their fill is
what tells reached from unreached), code wells, chips and controls. The switch
is `INSPECTOR_ON_SHELL`: false drops the scope class and the cards go back to
`--page`. Text sits on the card, so ink pairs are measured on the composite;
`inspector_card_fill.test.tsx` holds 4.5:1 for `--ink-1`, `--ink-2` and
`--ink-3` over backdrops from black to white. Text set directly on the
ground reads on `--sidebar` rather than `--page`: it took 3.1:1 (amber line, grey captions) in light and 4.15:1 (captions) in dark, so the same scope swaps in the `-shell` inks (`--ink-2-shell`, `--ink-3-shell`, `--state-warning-shell`), checked over a 64, 128 and 192 desktop in `inspector_text_contrast.test.ts`; over a pure black desktop light does not reach 4.5:1 and over pure white dark's captions read 4.28:1. Hover steps
(`bg-plane-2`) now step off a grey rather than a white ground. How a card reads
over the shell is a screenshot claim, owed in light and dark; `sheet_corners.test.tsx`
pins the tokens.

**The first-run screens sit on the shell's ground (2026-11-30).** The loading
splash and the onboarding flow (Welcome, then the consent step) are `App.tsx`'s
two early returns, and both take `FIRST_RUN_ROOT`: `bg-sidebar`, not `--page`,
so the splash hands over to Welcome with no colour change and the first-run
backdrop matches the rail and the inspector. Karthik's page feedback: "lets keep
this background the one like splash screen or the sidebars". The Welcome and
consent cards keep `bg-plane` and `border-line`. Measured from the tokens, over
a vibrancy backdrop from 200 to 255 (light) and 0 to 80 (dark): the splash icon
(`--ink-2`) reads 7.0 to 8.3:1 in light and 6.4 to 6.9:1 in dark; the card's own
text is unchanged (`--ink-1` 19.6 and 17.0, `--ink-3` 5.6 and 5.1 on `--plane`).
The card's fill against the shell is only 1.05 to 1.13:1 in light and 1.14 to
1.24:1 in dark, so the `--line` border is what draws the card's edge. How it
looks is a screenshot claim, owed in light and dark from a fresh-HOME first
launch; `first_run_ground.test.tsx` pins the class only.

**The toggle is instant (2026-08-29).** The rail column carried
`transition-[width] duration-nav` and eased its collapse over 240ms; the
sheet's corner changed owner at t=0, so it popped off the rail, travelled
with `<main>`'s edge and popped back — and every frame of the ease re-laid
out the content column: ~230ms of renderer CPU per toggle, measured on the
dev app. Karthik ruled the ease out ("lighter and performative"): state and
geometry now change in one frame, one layout, the corner never leaves the
rail, and the renderer's cost per toggle measured ~51ms. The drag mark
(`body[data-resizing-sidebar]`) and the index.css rule that suppressed the
ease during a drag went with it; `src/__tests__/sidebar_resize_motion.test.tsx`
pins that no width transition exists to fight.

The first column after the icon rail draws the sheet's left edge and its
16px top-left corner (`border-l rounded-tl-plane`): `<main>` (`mainLeads`,
`App.tsx`), whether the source list is open or collapsed, and the inspector
only when it is expanded over a hidden `<main>`. The sheet is the white
`--page` surface and the source list is a card on the shell's material with
no ground of its own (`SourceListShell`: `border-t border-l
rounded-tl-plane`, no fill), so with it open the first white column is
`<main>`. Until 2026-11-30 the corner was handed to the source list when
open: its outline curved on the grey while the white began square at
`<main>`'s edge — Karthik circled it on a Global frame. The source list keeps
that outline, and since 2026-12-03 its top line also runs one corner radius
past its right edge (`list-top-join` in `SourceListShell`), into `<main>`'s
top-left corner, or the expanded inspector's. Karthik: "whatever you did for
the inspector panel edge, do it for the top-right of the sidebar menu as
well". It sits at `z-10` because the column it reaches into comes later in the
DOM. The source list has no bottom line, so there is none to extend.
`src/__tests__/window_chrome_sheet.test.tsx` and
`sheet_corners.test.tsx` pin the class contract (one leading column, one
trailing at the window, no pane or host layer painting a ground over them)
and that no column tints twice; that the corner meets the source list is a
screenshot claim, `happy-dom` lays nothing out.

**The inspector's lines run into `<main>`'s corner (2026-12-03).** Beside
`<main>` the inspector's sheet has no left border and no left corners. It
starts one corner radius left of its column (`-left-(--radius-plane)`, the
`joins` flag of `sheetClass`), so its top and bottom hairlines begin where
`<main>`'s right corners start to curve: one line, with `<main>`'s edge
branching off it. Karthik, circling the inspector's corners: "i dont wnat it
circled on the left sides or have the left border. Rather what I want it o
extend the line to the corner radius of the content panel". It replaces the
2026-12-02 ruling ("fix A for the lines", both sheets rounding their facing
corners) and the one-pixel seam of 2026-08-29. The column still draws no
border, so nothing but `<main>`'s right edge runs upright between the two,
and nothing crosses the cap band. The reach back is tied to
`INSPECTOR_ON_SHELL`: a transparent sheet lets `<main>`'s corner show
through, an opaque one would cover it. The joined sheet is
`pointer-events-none`: without it, it took the clicks and scrolling over
`<main>`'s last 16px (found by the `--dev` review the same day). Expanded, the sheet starts at the
column's own edge and leads. The resize handle starts under the band too
(`top-9`), as the source list's already does by sitting inside its card, so
its hover and press paint never cross the cap. The guard's "The inspector's
lines" cases pin the classes; that the lines meet is a screenshot claim.

**The right corner, the same way (2026-08-29).** Whichever column ends the
window draws the sheet's right edge and its 16px top-right corner
(`border-r rounded-tr-plane`, the second flag of `sheetClass`): the
inspector whenever it renders, beside `<main>` or expanded over it, and
otherwise `<main>` (`mainTrails`, `App.tsx:1457`; the inspector's call site
passes `true`, `:1933`) — never the source list, which a content column
always follows. Karthik's ruling of 2026-08-29: "rather than re-engineer it,
follow the same aspect of how we did it before" — no new mechanism. It
stood flush against the window's last pixel column, where `index.html`'s
`#win-border` paints the 1px window line, until 2026-11-30.

**The gutter (2026-11-30).** Karthik, on a Global frame: "a slight padding
from the edges to show the bg in there". The sheet now floats 8px in from the
window's right and bottom edges (the top stays under the 36px band; the left
stays against the rail or source list), the shell's `--sidebar` showing around
it, and all four corners take the 16px plane radius: `sheetClass` adds
`border-b` always, `rounded-bl-plane` with the leading flag and
`rounded-br-plane` with the trailing one. The inset is a transparent 8px
border on the column that ends the window (right) and on every sheet column
(bottom) — `gutterClass` in `App.tsx`, the one place — because an absolutely
positioned child sits inside its parent's padding box: the sheet, the Ask
layer (so the 40px offset and the full-screen chat follow the sheet) and the
inspector's resize handle inset with it, and the column's own ground paints
under the border. 8px is spacing step 2; it is spelled `border-*-8` because a
border is what moves the containing block. The cap is the column's first child
and keeps the window's edge: it bleeds back over the gutter with `-mr-2`
(`capBleed`). `sheet_corners.test.tsx` pins the classes; the gutter and the
curves are screenshot claims (`happy-dom` lays nothing out), owed in dark and
light. The guard's
right-corner cases: `<main>` trails on all six screens with the inspector
closed; the inspector's sheet takes the corner, and `<main>`'s takes it too
(the inspector paints the shell's ground), when the inspector renders; expanded over a collapsed source list its sheet
carries both. What the curve looks like against the window edge is a
screenshot claim.

**Every screen carries the corner.** My machine, the link map,
Needs review and the Design system page all open on the same sheet, and the
corner is part of the shell, not of any pane: a pane must not paint its own
full-bleed `--page` ground, because that squares the curve off from inside
(`NeedsReviewPane`, the removed Discovery pane, `LinkMapPane` and `DesignSystemPane`
did until 2026-08-28; the sheet is the ground now). The same holds for the
inspector column when it leads — expanded over a collapsed source list —
so `Flyout` and `ReviewInspector` paint no ground either (they did, and the
corner Karthik asked for was square there until the same day). Karthik's standing
instruction, 2026-08-28: **a new screen gets the corner by default, and it
comes off only when explicitly asked** — `window_chrome_sheet.test.tsx`
walks all six screens and fails a pane root that carries `bg-page`.
Since 2026-08-29 "the corner" is both top corners: the right one is the
shell's in the same way, drawn by whichever column ends the window, and the
same guard asserts it on all six screens with the inspector closed.

### Window chrome — one vertical baseline

Every cap — the sidebar cap (`App.tsx:1325`), the content header (`App.tsx:1440`),
the inspector cap (`App.tsx:1781`) — is `h-9 flex items-center`: a 36px band
with its contents optically centered on the same line, 18px from the cap's
top (40px and 20 until 2026-08-28, when Karthik read the band as "too
thick" and ruled 36 — the native compact-toolbar class). The native traffic lights are tuned to sit on that identical line:
`trafficLightPosition.y` in `tauri.conf.json:26` — 22 for the 40px band,
20.25 for the 36px one (measured 2026-08-28: disc centre 18.0pt, the band's
exact middle), the disc centre moving 1:1 with `y` (tao sizes the titlebar
container to `button height + y`) — was set by measuring the
rendered dot centre against the sidebar toggle button's centre in a live
screenshot (dot centre landed ~8.5pt above the toggle before the first fix) and is
not derived from any documented Apple/Tauri formula — the OS does not expose
one, so this value is empirical and window-height-dependent. If the cap
height (`h-9`) ever changes, `trafficLightPosition.y` must be re-measured
against it, not recomputed by formula.

**The inspector cap's content changed this phase; its height did not.** The
identity row, the finding chip and the overflow menu were added ahead of the
same Expand/Collapse and Toggle inspector pair the cap always carried
(`InspectorCap`, §5); the wrapping `<div onMouseDown={onCapMouseDown}
onMouseUp={onCapMouseUp} className="relative h-9 shrink-0">` around it kept the cap's height exactly as it was
before the cap grew a component of its own (`App.tsx:1781`, and the removed
cap it replaced carried the same height — Both inspectors open on their
breakdown, §5, above). Because the baseline this section states is keyed off
that class, not off what fills the row, `trafficLightPosition.y` needed no
re-measurement for this phase and none was done.

Any future cap, toolbar, or menubar row must keep this same `h-9
flex items-center` shape so its contents land on this baseline by
construction, rather than each screen re-deriving its own vertical rhythm.

**The dev window did not sit on that line, and the config was not why
(2026-08-28).** Measured at 2×: the dev build's discs centred 15.75pt from
the window's top — the OS default — against the toggle's 20.25, while the
installed release v0.5.0, built from the same `y: 22`, measured 19.75
against 20.1. The setup hook renames the window to `Hanger AI (dev)`
(`dev_icon::window_title`), and a title change makes AppKit re-lay out the
titlebar, dropping tao's inset back to the default (tauri-apps/tauri#13044;
tao re-applies it only from its view's `drawRect`, which nothing triggers
until a resize). The release build renames itself to the string the config
already set and is untouched. `lib.rs`'s setup now sets the title
synchronously through AppKit and marks tao's view dirty so the re-apply
follows the re-layout (`lib.rs:1961-1997`); a redraw requested after Tauri's
own `set_title` ran first, because that call dispatches asynchronously, and
re-applied nothing. After the fix the dev window measures 19.75 — the
release figure. **So `y: 22` stays, and a `y` retuned from a dev screenshot
is wrong for release:** 26.5 aligned nothing in dev and would have put the
release lights 4.5pt low. No automated test reaches any of this — it is a
window-server layout — so the number and the fix are pinned by the
measurements above and by nothing else.

One tooling fact behind the measurements: `tauri dev` relaunches the
*previous* binary on a file change and rebuilds without relaunching (four
times that day the process's start time preceded the binary's mtime by
4–30s). A dev process is evidence for a build only if `ps -o lstart=` is
younger than `stat -f %Sm target/debug/tauri-app`.

**The sheet's inset is uniform: 18px from its top rule, the same 18px the
content keeps from its left edge.** The cap is 36px around `h-[27px]`
controls, so 4.5px of the band is unpainted — but since 2026-08-28 the
band's lower edge is painted (the sheet's `border-t`), so the gap the eye
measures is rule → first painted edge, and it is read against the left
inset beside it. Needs review always opened at `mx-[18px] mt-[18px]`
(`NeedsReviewPane.tsx:95`) and read as consistent; Global at 14 top / 18
left and the map at ~8 / 18 did not (Karthik, 2026-08-28, annotated
frames). So every screen now opens at 18: `ProfilePane` and `RepoPane` at
`pt-[18px]` (`ProfilePane.tsx:987`, `RepoPane.tsx:529`), the
Design system page's prose headers at `pt-[18px]` (were `pt-5`), and the
link map's canvas at `px-[18px] pt-[18px]` (was `pt-2.5`; the map has since gone edge to edge on 2026-12-01, see `LinkMapPane` above). `src/__tests__/shell_first_gap.test.tsx`
and the `trackBox.className` strings in both pane integration tests pin the
two panes.

This supersedes two earlier values the same class carried: 12.5
(`pt-1.5`, 2026-08-27, chosen to level the track pill with the rail mark
against a cap that sat on white) and 14 (`pt-3.5`, earlier on 2026-08-28,
the rhythm below, chosen before it was seen beside the left inset). The
mark keeps `mt-[6px]` (its own 12px rhythm, `IconRail.tsx:58`), so the two
columns do not open on one line: the pill's top sits at 36 + 18 = 54 and the
mark's at 36 + 6 = 42 — a follow-up ruling if it reads wrong, not an
oversight.

**Toolbar buttons must carry `shrink-0`, or a squeezed cap silently shrinks
the icon inside them.** `tbBtnClass` / `tbBtnPlaneClass` (`App.tsx:1148-1153`)
both declare it, and so does `tbBtnActiveClass` — which, since this phase,
lives only in `InspectorCap.tsx:116-117` (Repeated variants are hoisted, not
computed, below). This was found the hard way: the sidebar cap leads with a
spacer (`w-[76px] shrink-0`, `App.tsx:1327`) so the toggle button stays
reachable when the source list is collapsed and the cap's content overflows
its 56px rail on purpose (`App.tsx:1320-1324`). Without `shrink-0` on the
button, that overflow's negative free space fell through to the button —
clamped there by `min-w-[27px]` — and then into the icon inside it,
rendering the same `size={15}` icon at ~10pt instead of ~13pt with no change
to its props at all; `react-dom/server` output for the two icons was
byte-identical, so the bug was purely this missing shrink guard, confirmed by
pixel-measuring the live window before and after. Any button meant to
overflow a shrinking container needs this same guard, or its icon silently
shrinks instead of the button just overflowing as intended.

**The leading gap after the traffic lights is tuned to match the gap between
the lights themselves — not derived, measured.** The three native dots keep
~9.5pt between each other, and the sidebar cap's spacer (`w-[76px]`) lands
the toggle icon's own ink ~11.5pt after the dot cluster ends.

**The breadcrumb lives in the band, after the toggle (2026-08-28).** It used
to render inside `<main>`'s header, so it started wherever `<main>` started
— beside the toggle only while the source list was collapsed (`pl-[51px]`),
18px in from the source list's edge otherwise, and it moved every time the
list opened. Karthik: "the menubar is a separate entity. I don't want it to
move." It now renders in the sidebar cap directly after the toggle
(`App.tsx`, the sidebar cap; `src/__tests__/crumb_in_band.test.tsx`), with no
inset of its own: the toggle's 32px box ends at 108 and the crumb's ink
starts at 109.5 (measured 2026-08-28 at 2×: x=219), ~9.5pt after the icon's
ink — within 2pt of the ~11.5 the icon gets after the lights and the ~10.5
the old collapsed inset gave, so the cluster still reads as one rhythm. Open or
closed, it does not move. While the inspector is expanded it is not
rendered at all: `<main>` is hidden and the inspector's cap carries the
selected asset's identity at that same spot (`leadingColumn`, `InspectorCap`).

The link map is the one view with no toggle (it hides the source list and
gates the toggle out), so the crumb must clear the dots itself: `pl-2`
after the 76px spacer puts its ink at 84 — ~11.5pt past the green dot,
exactly where `pl-[28px]` from `<main>`'s edge landed it before the move
(that fix dates from 2026-08-26, when `pl-[18px]` had left 1.5pt and read
as an overlap). `src/__tests__/linkmap_cap.test.tsx` pins the inset as a
class contract; it cannot see the gap. None of these values can be derived
from the others by formula (native traffic lights aren't in the DOM, and
glyph ink extent isn't box width), so every one was set by measuring a live
window pixel-by-pixel. If the spacer, the button padding, the icon size, or
`trafficLightPosition.x` ever change, re-measure the live window and retune
the spacer and the link-map inset together.

### Pane composition

The panes no longer share one vertical order — `ProfilePane` and `RepoPane`
gained a track above their strip (`2de751a`) that the other two never had.

**`ProfilePane` and `RepoPane`: track, list plane, foot.** The
category track (`CategoryFilterCards`, above) opens the pane in
`px-[18px] pt-[18px] pb-3.5`, inside a centred lane (`laneClass`) on both
panes (`ProfilePane`'s facet block; `RepoPane`'s, the same classes).
Neither draws a strip: Global's became the overview card in Task 7 of
`docs/plans/2026-11-26-overview-card.md`, a repository's in Task 6 of
`docs/plans/2026-11-27-repo-view-parity.md`, so the track's block spaces it
from the list, with `RepoPane`'s macOS access panel between them when it is
drawn. Then the
list plane, flat per §3 — no `bg-plane`, and since Tasks 1 and 4 of
`docs/plans/2026-11-26-global-list.md` no border or corners either, in both
panes: `@container flex-1 min-h-0 overflow-y-auto mx-[18px] pb-1.5`,
holding a centred lane (the lane and group heads, above).
Then the
foot, `h-[30px] shrink-0 px-[18px] flex items-center gap-4 font-flex
text-small text-ink-3` with the scan status pushed right by `ml-auto`
(`ProfilePane` and `RepoPane`'s last child). That right-hand slot holds one
fact at a time: `ScanStatusIndicator` draws live progress while a scan runs
(scanning, then resolving), with none running a long read of the session files
while `useUsageProgress` has a percent (`Reading session files · {p}%`, later
reads `Catching up on session files · {p}%`; same dot, not a live region; pinned
by `ScanStatusIndicator.progress.test.tsx`), and since 2026-08-29 falls back to the `ScanStamp` both panes now pass it —
how old the figure in the hero above is, which is where that stamp moved
from (`ScanStatusIndicator`). `NeedsReviewPane` passes no
`scannedAt` and its slot stays empty while idle and no read shows, the shape it already had:
`undefined` is "this caller keeps no stamp", distinct from `null`, "nothing
has been scanned yet", which has its own wording to print.

*No column header sits inside the plane*, on either pane: Global's went
with Task 1 of `docs/plans/2026-11-26-global-list.md` and a repository's
(`AssetHeaderRow`, Name / Kind / Engine / State, and the MCP section's
Registered in / Tools) with Task 4. Each group is headed by a `GroupHead`
and nothing else. A server's transport chip names the domain a remote
server lives on, plus its port, never the address (`transportChipLabel` in
`serverRows.ts`: "zohomcp.in", "localhost:3845"): a hosted server's path
can carry an account id, and the full address squeezed the name off its row
(F4, 2026-11-25). The inspector still shows the backend's sanitised address
in full. `ListRow`'s chip is `max-w-40 truncate`.

**`NeedsReviewPane` keeps the pre-track order: strip, chip row, list plane,
foot.** It was not touched by the reorder — it has no category to put on a
track. Its own inline strip, `mx-[18px] mt-[18px] px-4 py-3.5 border
border-line rounded-plane shrink-0`, sits first (`:90`); then a chip row,
`flex items-center gap-[7px] px-[18px] pt-3 pb-2.5 overflow-x-auto
shrink-0` with `role="group"` and an `aria-label` (`:171-175`); then the
list plane (`:202`); then the foot (`:289`). The chip row is a plain button
group, not a tablist — it filters by place (All / Repo-level / Cross-repo),
not by asset category — styled by `chipBaseClass` /
`chipPressedCheckClass` from `chipClasses.ts` (Global's engine chips shared
it until Task 7 deleted them), unrelated to the class strings
`CategoryFilterCards` dropped (above); the kind tabs were never a
candidate for this row.

The uppercase eyebrow is gone from the migrated surfaces — `ProfilePane`'s
group headers now render `groupLabelClass`, sentence case, body size
(`typeRoles.ts:9`, imported at `ProfilePane.tsx:25`, used at `:1203`). It
survives only in panes still pending their pass, e.g. `font-flex text-micro
font-medium uppercase tracking-[.06em] text-ink-3` (`LinkPanel.tsx:34`);
`src/__tests__/type-roles.test.ts`'s `ROLE_FILES` list is the migrated set,
its case check now reaches every file rather than only those, and its
`ALLOW` entries are the authoritative to-do for all three checks it
enforces — size, leading and case, not case alone (the guard's own header
comment, `type-roles.test.ts:5-18`) — across the rest.

### Repeated variants are hoisted, not computed

The house idiom is a module-level `const` class string above the component,
selected by ternary — never `clsx`, never `cva`. `railBtnClass` /
`railBtnActiveClass` (`IconRail.tsx:21-24`), `tbBtnClass` /
`tbBtnPlaneClass` (`App.tsx:1148-1153`). `CategoryFilterCards` no longer
belongs on this list — its `chipBaseClass` / `chipPressedClass` were deleted
when it moved onto a shared track, which is shadcn's `Tabs` since 2026-11-26
(§5). The components in `src/components/ui/` are the exception to the idiom
by convention: shadcn composes them with `cn()` and `cva`, and a later
`shadcn add --diff` stays readable only if their shape stays shadcn's. `chipClasses.ts` holds an
unrelated pair (`chipBaseClass`, `chipPressedCheckClass`), for Needs
review's non-tablist chip row (Pane composition, above), each declared once
there; its `chipPressedClass` went with Global's engine chips.

**`tbBtnClass` is a real, deliberate exception to "declared once": it exists
verbatim in two files.** `App.tsx:1148-1149` still declares it for the
toolbar's own buttons; `InspectorCap.tsx:114-115` declares the identical
string again (checked byte-for-byte) for the cap's Expand/Collapse button,
with a comment recording the ruling: `App`'s copy is local to the component
body and not exported, and `App` keeps needing its own regardless, so
extracting a shared module would have staled the citations already written
against both files' bodies rather than removed a duplicate
(`InspectorCap.tsx:111-113`). `tbBtnActiveClass` is not the same story: it used
to live in `App.tsx` too, painting the same "Toggle inspector" button this
cap now paints, but when that button moved into `InspectorCap` (`af1c305`)
`App`'s own copy was deleted rather than left unused — so today
`tbBtnActiveClass` exists in exactly one file, `InspectorCap.tsx:116-117`, and
only `tbBtnClass` is the actual two-file duplicate.

### Scroll caps

Three independent surfaces cap a scrolling body at exactly 240px —
`DisclosureBanner.tsx:88-89`, the MCP tool list (@b383a08), and, since
2026-08-28, `FindingPopover`'s line list, which took the cap from the banner
bodies that moved into it (`FindingPopover.tsx:101-106`). The popover caps
the `<ul>` rather than the panel, so the caller's action row stays visible
while the lines scroll. Modal bodies cap differently: `max-h-[85vh]` for the
shell and `max-h-[350px]` for its inner list (`SidebarScanModal.tsx:94`,
`:160`). The repo pane's notice stack — TCC only now that the scan warnings
have left for the hero and the nested repositories for the overview card —
caps at `max-h-[45%]` (`RepoPane.tsx` → the notice stack). The card's nested
paths cap at 120px and scroll inside the card (`RepoPane.tsx` → `nestedFoot`).

---

## 7. Rules the code enforces

These are not conventions — each is a test that fails the build.

**No frontend counting.** `src/__tests__/no-frontend-counting.test.ts` scans for
counting implementations and fails on any match not on an explicit allowlist;
an allowlist entry that no longer matches also fails (`:14-16`). Counts come
from the backend and are rendered as received.

**No off-token styles.** `src/__tests__/no-off-token-styles.test.ts` holds an
allowlist keyed by file and exact line text, each entry carrying a stated
reason (`:18-21`). Raw hex or a non-semantic colour utility fails.

**Type roles.** `src/__tests__/type-roles.test.ts` scans every non-test
`.tsx` under `src/` for Tailwind's default size names, arbitrary or default
leading, and `uppercase` (`:5-18`); `ALLOW` is keyed by file and exact line
text with a reason, an entry that stops matching fails, and a hit inside a
`ROLE_FILES` file fails even when an entry matches it (§2).

**Icon stroke and box.** `src/__tests__/icon_weight.test.ts` pins
`strokeFor`'s values (12 → 2, 13 → 1.85, 14 → 1.71, ≥16 → 1.5; `:20`) and
the box of every shell mark changed on 2026-08-28 — each rail mark's width
as 16 × its optical factor, Sidebar's and InspectorCap's at 16 (`:42`). It
reads those sites only: a new call site at another size passes it (§4).

**No unregistered spacing.** `src/__tests__/spacing-scale.test.ts:22-29`, above.

**No blocking dialogs.** `src/__tests__/no-blocking-dialogs.test.ts` bans
`window.confirm/alert/prompt` and bare `confirm(` across all of `src/`
(`:24`, `:48-61`). The rationale is recorded: six webview dialogs shipped
unseen because the previous detector scanned one function in one file and only
matched `window.`-prefixed calls (`:6-10`). Native
`@tauri-apps/plugin-dialog` surfaces are permitted but must be imported under
an alias, so a bare `confirm(` is always unambiguous (`:12-17`, enforced
`:63-85`). The detector also asserts it scanned a non-trivial file set, so it
cannot silently pass by scanning nothing (`:43-46`).

**Contrast.** `src/__tests__/tokens_contrast.test.ts` parses `tokens.css`
directly and computes WCAG 2.1 relative luminance and contrast ratios
(`:6-25`), resolving each token separately in the light and dark sections
(`:38-40`, `:47-60`).

**Accessibility conventions**, consistent enough to be rules: every
interactive control has an `aria-label`; toggles use `aria-pressed`; nav items
use `aria-current="true"`; decorative icons take `aria-hidden="true"`
(`IconRail.tsx:43-48` is representative).

**A switch is a `<button aria-pressed>` named for its subject, holding a
decorative `LayerSwitch`.** `LayerSwitch.tsx` draws only the track, in the
shared `Switch`'s look (§5), through the same two utilities (`glass-switch`, `glass-switch-thumb`): a 26×16
`<span>` with a 1px edge, so a 24×14 content box holding a 10px bead 2px in from either end (the `Switch`'s
insets at its 36×20 scale) that travels 10px (`[--sw-thumb:10px] [--sw-travel:10px]`). The state is the one
number `--sw-p`: on sets `[--sw-p:1]`, off sets none (the registered initial 0), and a `mixed` button (`mixed`
prop, from `HeaderSwitch`'s `pressed === "mixed"`) sets `[--sw-p:0.5]`, so the glow and the bead rest mid-track.
The press is the enclosing enabled button's `:active`, in the utility. Hovering that button lifts all three
states from existing tokens: the on and mixed glass by `brightness-110`, the off track's rim to `border-ink-3`
(an arbitrary `[button:hover:not(:disabled)_&]` variant, `:not(:disabled)` so a disabled button neither lifts nor presses,
written whole because Tailwind scans for literals). **`disabled` and pending are different.** The `disabled`
prop means "cannot be toggled" and adds `grayscale` (the button's own `disabled:opacity-50` supplies the dim);
no production caller passes it today, only the Design system specimen. A request in flight is the button's
`disabled` and `aria-busy` (`HeaderSwitch`'s `pending`, `McpServerDetail`'s `busy`, `Flyout`'s `busy`),
which dims and does not gray, so a toggle never flashes gray. It is `aria-hidden` and takes no handler;
the button's text or `aria-label` names what is switched and its
`aria-pressed` carries the state. There is no `role="switch"` in `src/`, and
none is introduced. Callers: the link map's layers panel (`LinkMapPane`);
the kept server's view (`Flyout`), named by the server; the MCP
server inspector's "Registered in" rows (`McpServerDetail`), named
`{engine}, {file}` because the server is the panel's title; the Design
system page shows it under Controls as "Sample switch".

---

## 8. Not implemented

Findings, not specification. Each is something the code implies is intended
but does not do.

**The two type voices are one.** `--font-sans` and `--font-flex` are declared
as separate roles but hold byte-identical stacks (`tokens.css:27-28`). The
`font-flex` utility is registered (`index.css:94`) and used widely, so the
distinction exists in the markup and resolves to nothing on screen. How I know:
string comparison of the two declarations.

**A large legacy token layer is still live.** `tokens.css:51-118` declares
about sixty aliases — `--brand-lime`, `--brand-pink`, `--brand-violet`,
`--n-0…--n-950`, `--warning-bg`, `--fs-row`, `--duration-rail`, `--hairline` —
under a comment saying they are "revalued onto the mono palette so unmigrated
components render coherently mid-migration; retired as tasks land"
(`:85-86`). They are all still exported into the Tailwind namespace
(`index.css:19-91`). The brand hues are revalued to `--ink-2`
(`tokens.css:95-97`), so the names survive while their meaning has gone.

**The dark neutral ramp is partial.** Light declares `--n-0` through `--n-950`,
thirteen stops (`tokens.css:111-123`); `.dark` redefines only four, `--n-0`
through `--n-100` (`tokens.css:216-219`). Any component using `--n-200` or
darker gets the light value in dark mode. How I know: direct comparison of the
two blocks.

**"Semantic colour in exactly one place" is not literally true.** The palette
comment claims state is the only saturated colour (`tokens.css:3-4`), but the
legacy layer declares tinted grounds — `--warning-bg`, `--error-bg`,
`--success-bg` and their borders and texts (`tokens.css:66-74`, dark
`:155-163`) — plus `--success-tint` / `--warning-tint` / `--danger-tint`
(`:96-103`). `DisclosureBanner` follows the stated rule and uses a neutral
plane in every variant (`DisclosureBanner.tsx:21-32`); the tint tokens remain
available to anything that does not.

**The DisclosureBanner rule has no detector.** `.claude/rules/known-debt.md`
(carried from the archived `AGENTS.md`) requires that non-blocking
diagnostics use `DisclosureBanner` and that no new banner, alert
or modal be built for warnings, parse errors or status notices. No test
enforces it: `no-blocking-dialogs.test.ts` bans only `confirm`/`alert`/`prompt`
(`:24`), and the files referencing `DisclosureBanner` under test are its own
unit test plus four feature tests, none of which asserts exclusivity. How I
know: `rg -ln "DisclosureBanner" src/__tests__/ src/components/*.test.tsx`
returns `TccRelocation.test.tsx`, `DisclosureBanner.test.tsx`,
`no-frontend-counting.test.ts`, `a6_r2_defects.test.tsx`,
`nested_repo_banner.test.tsx`. The rule is real and honoured, but by
convention only. One view states an exception rather than a violation: the
link map has no banner strip and puts the same notices behind an alert
control in the canvas, docked in `LinkMapPlacecard` (see `LinkMapPane`
above). Nothing detects that either.

**On 2026-08-28 the pane diagnostics left the banner.**
`ProfilePane` lost its undeclared-processes banner and `RepoPane` its
scan-warnings and nested-repos pair; those diagnostics are the review pill's
popover lines and the overview card's own sections now (§5, Panes). Production
callers today are `PermissionsSection`, `ReadBackCard` and the editor
notice in `App.tsx`. What follows for the rule is not settled here: whether the pill's
popover is a second stated exception or an instance of the rule is
`docs/findings.md`'s question and Karthik's answer.

**There is no panel-height rule to point at.** `McpServerDetail` carries a
comment saying two-line rows mean 17–20 tools exceed a panel and that
"DESIGN.md fixes" it (@b383a08). No such rule exists in any design source: the
component caps its own list at `max-h-[240px]` locally, `DisclosureBanner`
independently caps at 240px (`:88-89`), and the modal and repo pane cap at other
values entirely (`SidebarScanModal.tsx:94`, `:160`, `RepoPane.tsx` → the notice stack, and the overview card's 120px
nested-paths list in `nestedFoot`). The
240px agreement between three files is emergent, not specified. That comment is
a forward reference to a document that did not define it.

**The vertical rhythm is not tokenised.** `--gutter: 18px` and `--step: 8px`
exist (`tokens.css:42-43`) but are not registered in the `@theme` block, so
every use is an arbitrary value at the call site (`px-[18px]`, `mx-[18px]`).
The token and the literal have to be kept in agreement by hand.

**The `--step: 8px` token has no consumer.** Declared at `tokens.css:43`, not
registered as a utility, and the spacing comment states the system is
deliberately on Tailwind's 4px grid (`index.css:96-103`). An 8px step token
sits alongside a 4px grid with nothing reading it.

**Per-theme brand-mark files, for ten of the eleven brands.** `BrandMark`'s
`darkSvg` field is optional and, by its own doc comment, "absent means the
one mark serves both themes" (`src/data/brands.ts:38-41`). Only `codex` sets
it, to the vendor's monochrome `codex.svg` (`brands.ts:12`, wired at `:67`); the other ten —
`claude_code`, `gemini`, `claude_desktop`, `claude_ai`, `vscode`, `cursor`,
`windsurf`, `zed`, `copilot`, `opencode` (`BRANDS`, `brands.ts:47-65`) —
have no per-theme variant, and none is needed.

**The MCP Context section states no request-wide total.** `Context per
request` shows only what the store can account for — a `Descriptions` row
with a real bytes figure, and an `Input schemas` row whose value is the fixed
string "the remainder, not in the store" (`McpServerDetail.tsx:707-713`).
There is no combined headline beside the section's own `<h3>` (`:702-704`)
the way the skill's `Context` section states one (`AssetDetail.tsx:411-433`),
because the backend's `ToolCost` carries no schema-bytes field to add in —
the schema half of a tool definition is dropped before it ever reaches the
store (`probe.rs:100-121`; the panel's own comment says the same,
`:326-331`). The section understates the true per-request cost until schema
bytes are kept somewhere.

**`Runs from` — an Identity row naming a server's install path — is not
built.** Its value would be the launch target, and only `args` carries that;
`args` is deliberately never serialised across IPC — `Tool.args` is marked
`#[serde(skip_serializing, default)]`, with a doc comment explaining why: a
config can put a bearer token in `--header` or `--api-key`, and only
`launch_display`, the backend's own redacted rendering, is meant to reach
the frontend (`domain.rs:44-62`, the attribute `:61`). No row of that shape
exists in `McpServerDetail.tsx`'s Identity & capabilities card (`:906-947`)
or anywhere else in the panel.

**A tool pick from the palette opens the server but not the tool.** `openSearchHit`
resolves an `mcp_tool` hit to its server and calls `handleSelectAsset` with
that server's identity (`App.tsx:1113-1116`); nothing in that path or in
`McpServerDetail.tsx` scrolls the Tools tab to, or highlights, the row the
query actually matched.

**The palette searches asset content and stops there.** `index_inventory`
writes only `skill`/`rule`/`subagent`/`server` rows (`search.rs:89-117`) and
`index_probe_tools` only `mcp_tool` rows (`:149-198`) into `asset_search`;
Needs review's issues have no writer into that
table and no `SearchKind` of their own, so they do not surface in a palette
query.

**Matching is prefix and stem, not fuzzy.** `fts_query` quotes each term and
appends FTS5's prefix operator (`search.rs:200-215`) against a `porter
unicode61` tokenizer (`preferences.rs:664`); a misspelled term simply misses,
the way `"depl"*` finds "deploy" but a transposed "deploly" would not.

**What the Ask bar does not do.** It takes text only: no attachment, no voice input. A chat in the
history menu can be opened but not renamed, pinned or deleted (`ThreadSummary` carries a title the
backend derives and nothing to edit it with). The card has one height, `h-80`, and no
resize handle; Expand goes full screen instead. The field has no typed-slash menu and no mention
picker: a subject comes from the selection, never from something typed. The thread history lists
the newest chats only, and nothing searches it. A refused or failed question can be tried again and
a cancelled one can be sent again, but there is no editing of a question already sent. These are
recorded so nobody expects them of the bar.

---

## 9. The Design system page (dev builds)

This document has a runtime counterpart: `DesignSystemPane`
(`src/components/DesignSystemPane.tsx`), reached from the rail's Swatch entry
beside Settings, crumb "Design system", with `DesignSystemSidebar` as its
table of contents. Karthik's rulings, 2026-08-16: name "Design system"
(industry consensus, matches this file), Heroicons `Swatch` (distinct from
the Settings cog; a palette would read as appearance, which Settings owns),
**dev builds only**, TOC in the source-list column.

**What it is.** The system, rendered by the app that uses it. Seven sections
cover §§1–5, layered in the TOC under three eyebrows (`DESIGN_GROUPS` and
the `group` field of `DESIGN_SECTIONS`, `designSystemFixtures.ts`;
`DesignSystemSidebar` draws one eyebrow per group on the machine sidebar's
`groupLabelClass`): **Foundations** — Colour, Geometry, Motion;
**Styles** — Typography, Iconography; **Components** — Controls,
Composites. The layering is Karthik's ruling of 2026-08-28 after reading
atomic design: Frost calls tokens subatomic and fonts, icons and buttons
the first atoms; Material's navigation says Foundations, Styles,
Components for the same three tiers, and those are the words chosen —
tokens the theme returns, then the first things you can see, then what is
built from them. The page's sections run in the same order, so the TOC and
the scroll agree. The last section is "Composites" rather than
"Components" because a group cannot name one of its own members; the
alternatives were Frost's "Organisms" (accurate, but a word nobody says
in this app) and "Patterns" (Polaris's word for UX solutions, which these
are not). Two more of the names are Karthik's ruling of the same day:
"Type" became "Typography",
the label every system uses (Apple HIG, Material, Carbon, Polaris, Primer)
and this file's own §2 title; the icon system gained a section, and
"Iconography" over "Icons" follows Carbon, Primer and Atlassian and
parallels "Typography" — HIG, Material and Polaris say "Icons", and either
would have done. Typography opens with a Families block: the three stacks
of `tokens.css:65-67`, each read from the running theme, a specimen line
in each, and a stated fact that `--font-sans` and `--font-flex` are one
stack today, so the two names mark two roles rather than two faces; the
scale rows carry the role §2's table gives each size. Iconography renders
`icons.tsx` from the module — every export ending in `Icon`, by name — so
a new mark appears without anyone listing it; shows the stroke ladder by
calling `strokeFor` (exported for this, `bc1c3c8`); lines up the rail's
marks to show the optical factors at work; and draws every `BrandId` from
the sprite, Codex's dark twin included. Every
component on the page is the real one, imported and rendered with sample
props from `src/data/designSystemFixtures.ts`: `GelMeter`, `MechanismGlyph`,
`EngineReachTiles`, `EngineLabel`/`BrandIcon`, `CategoryFilterCards`,
`DisclosureBanner`, `Tooltip`, `ui/hover-card`, `LinkStateLegend`,
`ScanStatusIndicator`, `ReadingProgress`, `HangerMark`, `EmptyState`; and, since 2026-08-28,
the twelve that had landed after the page without a specimen —
`SegmentedTrack` (its specimen became `ui/tabs`'s on 2026-11-26), `UnderlineTabs`, `ViewControl`, `OverflowMenu`,
`InfoPopover`, `FindingChip` under Controls, with the mini button tier
(`miniButton.ts`: fill, tonal, outlined — the fill was the cap's open CTA until round 61 moved it)
beside them; `InspectorCap`, `ListCard`, `ReachCard`, `OriginValue`,
`ScanStamp`, `SearchPalette` under Components; plus the two that landed the
same day, `FindingPopover` under Controls (`DesignSystemPane.tsx:748-771`)
and, until Task 7 retired it, `HeroBand` under Components. `OverviewCard` joined
Components on 2026-11-26 with three specimens: an engine picked, All
engines, and before the first scan. Task 3 of
`docs/plans/2026-11-26-global-list.md` added `CollapsibleGroup` under
Composites and `ui/collapsible` with `ui/separator` under Controls; the
OverflowMenu specimen draws its items with `ui/dropdown-menu`.
`McpEngineSummary`'s specimen left with the component it drew. The Ask bar
(`docs/plans/2026-11-30-floating-ask-plan.md`) took the place of the Agent panel's
specimen under Composites on 2026-11-30: `AskBarView` once per state
(`SAMPLE_ASK_STATES`, eleven: at rest; focused before a thread with its chips, All
suggestions and the history icon; two providers, which draws the picker; no key;
streaming, with Stop where Send was; expanded, with tool lines, an answer and its
references; a change waiting in the approval band; an answer cut for length; a refusal;
a busy provider with its own words under the line; and a thread with no earlier chats),
each the real bar in a fixed-height box that stands in for the main column, because the bar
is `absolute` at the foot of its parent and needs one (`AskBarSpecimen`; `design_system_pane.test.tsx`
asks each box for its own `data-testid` and the copy constants the bar draws from, so a
state that stopped drawing what it names fails there); `AgentReference` with an asset, an
engine, a proposal and an unknown asset; and `ui/conversation` shown a second time in the
bar's mode (`follow={false}`), with a list tall enough to overflow. The history menu opens
on a click, so its empty state is a thread with no earlier chats and a note to click the
clock; the scroll-to-bottom pill is measured, so it draws only in the app. Composites holds
58 specimens, counted from the page. Nothing on it is a picture, so nothing on it can drift from the
app; after a pull, one page shows every component in the current theme.

**Every component is on the page, or says why not — enforced.** From
2026-08-16 to 2026-08-28 the inventory was a hand-picked list and the
sentence above was false: twelve components shipped without a specimen,
`InspectorCap`'s `Link to…` and `FindingChip`'s `1 flagged` among them, and
nothing went red. `design_system_pane.test.tsx` pins that the page renders
its own list, which cannot see a component the list never named.
`src/__tests__/design-system-coverage.test.ts` reads the other side: every
`src/components/*.tsx`, and every `src/components/ui/*.tsx` under its path
(`ui/tabs`), must be imported by `DesignSystemPane.tsx` by its own
module, or sit on the test's allowlist with a reason — and an allowlisted
component the page now imports, or whose file is gone, fails too. Rendering
inside another specimen does not count (`ScanStamp` inside
`ScanStatusIndicator`, `ui/tabs` inside `CategoryFilterCards`): the caption names the file,
so a reader looking for a file finds it under its name.

**Values are read, not written.** Token swatches read the running theme via
`getComputedStyle` on the root, re-read through a `MutationObserver` on the
root's `dark` class — the page carries no hex in source, and a swatch shows
what the app is actually painting.

**Sample, visibly.** Every fixture-fed specimen wears a "sample" mark and the
foot says so; a 142 on that page is never the store. Sample controls never
borrow a real control's accessible name (`design_system_pane.test.tsx`).

**Gating.** `App.tsx` passes `IconRail`'s `onSelectDesign` only under
`import.meta.env.DEV`; a persisted `selected_sidebar_item` of `design` in a
release build falls back to `profile` on load (`icon_rail.test.tsx`). The
page, its sidebar and its fixtures are dynamic imports behind the same
build-time constant, so a production `vite build` emits no chunk for them —
verified 2026-08-16: zero occurrences of the page's strings in the built
bundle. Only `IconRail`'s own label string survives, because the rail
cannot know at build time whether it will be handed the handler; it never
is.

**Known gaps, recorded rather than fixed here.** The pill pair and the cap
button are class strings kept on the page and in `App.tsx`, not
shared exports (the pill pair's other copy went with Discovery); the page repeats them with a caption saying so. The cap no
longer carries a search field — it moved to `SearchPalette`, which now has
its own specimen. Panes, modals, the map canvas and the inspector *panels*
(`AssetDetail`, `McpServerDetail`, `ReviewInspector`) are not on the page —
they need real inventory or graph data; `AskBar`, the wired bar, is exempt for the same
reason (it calls IPC through `useAgentRun`) and its view, `AskBarView`, is the specimen; the inspector *cap* is, because it
takes a category, a place string and callbacks and nothing else. `IconRail` itself is not rendered as a specimen: it would put a second navigation
landmark, with duplicate control names, on the page. `LinkMapPane`,
`LinkMapPlacecard` and `DiffChooser` take only props and remain off the page
for lack of graph or deploy fixtures. The allowlist in
`src/__tests__/design-system-coverage.test.ts` is the full, reasoned list.

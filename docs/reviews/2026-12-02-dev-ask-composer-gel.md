# --dev gate: k97/ask-composer-gel @ c9e4ec2c (merge-base b598ace7; independent reviewer, did not write it)

**Verdict: Ship, with five non-blocking findings.** No blocker. The worker's build report is mostly accurate: I confirmed the gate numbers, the contrast figures and the red-first order. The one claim that does not hold is the picker's scroll-to-middle test (F1).

## Evidence I ran (detached worktree, since removed; nothing edited in the repo)
- Guards: `npx vitest run no-off-token-styles type-roles design-system-coverage gel_send_contract AskBarView.models AskBar` -> exit 0, 6 files, 128 tests. Full `npx vitest run` -> exit 0, 324 files, 3691 tests. `bunx tsc --noEmit` -> exit 0. `vite build` -> exit 0 and `.gel-send` with all its states is in the built CSS (the nested `@utility` compiles).
- Red first: `git log` puts 5d3d3c47 (tests only, no `src/` production files) before 84bb2ad5/b3172d9b. At 5d3d3c47 the five touched test files give 70 failed tests, most of them "no dialog/option" queries.
- Not run: gitleaks, `cargo test` (no `src-tauri` change: `git diff --stat` confirms).

## Findings
1. **should-fix (Verification)** `src/components/AskBarView.models.test.tsx:549-562`. The "scrolls the checked row into view" test cannot fail for the behaviour it names. cmdk calls `scrollIntoView({block:"nearest"})` on the highlighted row on mount, and the highlight opens on the checked row, so it passes with `ModelPicker.tsx`'s `ref={... reveal ...}` removed. Mutation M11: green, 51/51. It also never asserts `block: "center"`, which is the spec's "scrolled to the middle". Suggested action: assert the call came from `reveal` (`block: "center"`).
2. **should-fix (Verification)** The visible check mark has no test. Removing both `<CheckIcon>` elements (model rows M2, Auto row M3) leaves `AskBarView.models` and `AskBar` green (112/112). The tests read only `aria-checked`. Suggested action: assert `svg` inside the checked option only.
3. **should-fix (Spec / ui-copy.md)** `/humanizer` was not run on "Search models" and "All". The spec required it and ui-copy.md says every string goes through it. The report says it skipped the pass on purpose. The coordinator should run it. The new Design-page prose and labels also had no pass: the specimen note, "Rest", "Empty field: disabled", "Running: Stop" (`DesignSystemPane.tsx:~2085-2100`).
4. **should-fix (behaviour regress, spec said "do not regress")** Arrow keys no longer wrap. The old Base UI menu had `loopFocus = true` (`node_modules/@base-ui/react/menu/root/MenuRoot.js:47`). The new `<Command>` sets no `loop`, and cmdk defaults to no wrap (`ModelPicker.tsx`, `Panel` return). The keys test at `models.test.tsx:359` covers only the middle of the list. Suggested action: add `loop`, or report it as a decision.
5. **nit (Surgical, orphan created by this diff)** `OverflowMenu`'s `collisionPadding` and `finalFocus` props (`OverflowMenu.tsx:36,40,60,62,82-83`) and `DropdownMenuContent`'s `collisionPadding` (`ui/dropdown-menu.tsx:43-55`) were added by c9add67c for ModelPicker. Now no caller passes them. Remove them or note them as known debt.
6. **nit** `ALL_VENDORS_LABEL` ("All", a copy string) doubles as the rail's state sentinel (`useState<AiProvider | typeof ALL_VENDORS_LABEL>`). Renaming the label changes program state. Also: 84bb2ad5's doc comment says "chip at the right of the toolbar beside Send", but the chip only moves in b3172d9b (present tense for a later commit; fine once merged as a unit).

## 1. Hunk-to-spec trace
Every hunk traces to the spec except the four files you named, which I judge as follows.
- `AskBar.tsx` (KEEP_OPEN, OWNS_ESC +`[data-model-picker]`): **justified.** The popover is a dialog, so the bar's `role="menu"` selectors would treat a press or Esc inside it as outside. Proved by mutation: M12 (dropping it from KEEP_OPEN) fails `AskBar.test.tsx`. Not in the spec's file list; the worker disclosed it (report item 8).
- `ui/popover.tsx` (+`collisionPadding` passthrough): **justified**, since "same collision padding" needs it. M16 fails `models.test:527`.
- `agentCopy.ts` (`SEARCH_MODELS_LABEL`, `ALL_VENDORS_LABEL`, `noMatchesLine`): required for the two new strings.
- `SearchPalette.tsx` (one line, uses `noMatchesLine`): **a judgement call.** The spec said reuse verbatim; the worker extracted one shared function, which beats a copied string. Output is identical (the palette's `q` is `query.trim()` at line 169, as the picker passes trimmed). M19 (altering the shared string) fails both the palette and picker tests. Acceptable; flagging only because the spec named no edit to this file.
- `README.md` test count 323->324 for the one new test file: required (readme.md rule).
- Nothing else beyond spec: no attach slot, mic or reasoning panel. No change under `src-tauri/`.

## 2. Old ModelPicker behaviour: kept / changed / dropped
- Loading skeleton rows: kept (aria-hidden, M13 fails a test).
- Failed-list line, stored model kept as the one row: kept.
- Empty-list line: kept.
- No-key menu (NO_KEY_LINE + Settings): kept. Changed from a `DropdownMenuItem` to a plain `rowClass` button; M14 fails.
- `onOpen` on every open: kept (M10 fails the second-open test).
- `onPick` / `onAuto`: kept; pick closes the popover (`done`).
- Checked row scrolled to middle: **code kept, test vacuous** (F1).
- `finalFocus` to the field: kept (M8 fails).
- Stored model beats the list's selection: kept (M9 fails one test, `models.test:198`).
- Chip labels (Select model / Auto / mark + model): kept.
- Changed: Menu -> Popover dialog; roles `menuitemradio` -> `option` with `aria-checked`.
- **Dropped:** arrow-key wrap-around (F4). Base UI typeahead is replaced by the search field.
- Small gap, not a regression: the highlight's starting row is computed once on mount (`useState(() => checked ?? ...)`). If there is no stored model and the list arrives after open, the highlight stays on Auto rather than moving to the list's selection.

## 3. Mutation results (planted by inverse edit in the throwaway tree; tree verified clean after)
Went red: aria-checked off (M1), chip back on the left (M4), `gel-send` removed from `sendButtonClass` (M5), `@utility` renamed (M6), rail `narrow()` no-op (M7), `finalFocus` removed (M8), stored-model precedence (M9), `onOpen` first-open-only (M10), KEEP_OPEN (M12), skeleton (M13), no-key line (M14), Auto "Uses" caption (M15), `collisionPadding` passthrough (M16), chip `h-8`->`h-7` (M17), dark `--send-arrow` dropped (M18), no-match string (M19).
**Could not be made to fail:** M11 (`reveal` removed), M2 and M3 (visible CheckIcon removed). That is F1 and F2. The report's "not mutation-checked" list (rail, search, keys, placement) did fail under my plants.

## 5. Contrast (recomputed independently, own script, premultiplied-sRGB gradient interpolation, WCAG 2.x)
Pixels: arrow span y = 25%-75% of the 28px disc, `--gel-gloss` over `--gel-aqua` (light stops `#6fe3e0/#00c3bf/#00a19e`; dark `#3ee6e2/#12b3af/#0b8a87`), arrow `--switch-thumb` rgba(255,255,255,.94) composited over it.
- Light: centre 1.95, worst 1.39 (at the arrow tip, y=.25). **Holds.**
- Dark: centre 2.28, worst 1.66. **Holds.**
- Caveats the numbers omit: hover applies `brightness(1.08)` to the whole button, which lowers the contrast a little further; the worst case is the bounding box's top edge, not the glyph's pixels.

## 6. Strings added (non-test, non-comment)
"Search models" (placeholder and accessible name), "All" (rail slot), `noMatchesLine` (the palette's line, moved, unchanged). Beyond what the spec listed: the Design-page specimen labels "Rest", "Empty field: disabled", "Running: Stop", the name `SendButton · gel-send`, and a long specimen note (F3). Everything else is an existing constant.

## 7. DESIGN.md, specimens, tense
DESIGN.md: the Ask-bar paragraph, the Esc/press-outside sentence and the token table were rewritten, and I found no leftover "menuitemradio", "arrow pill" or `OverflowMenu`-for-picker text. Spot-checked facts: rail 44px (`w-11`), search 36px (`h-9`), highlight follows the pointer and arrows, headings drop when narrowed. The Design page has the new `SendButton · gel-send` specimen and a rewritten ModelPicker note (`design-system-coverage` green). The ModelPicker specimens draw the closed chips only, as before, so the popover itself has no specimen. Pre-existing stale `tokens.css:5-25` line cites in DESIGN.md were not touched. Present-tense-for-later-commit: F6 only.

## 8. Unverified: geometry and paint (no screenshot; happy-dom reads classes and props only)
- The popover's 420px width, 360px or `--available-height` cap, upward opening, `align="end"` against the chip's right edge, and `collisionPadding.top` 44 against the title band (only the prop value is asserted).
- The rail's 44px layout and its scrolling; the search field's focus treatment; rows clipped by `overflow-hidden`; the highlight tint and the skeleton pulse.
- The chip's `h-8` hit target, `max-w-[14rem]` truncation, and the 4px chip-to-Send gap.
- All gel paint: colour in both themes, hover/pressed/disabled looks, the underglow. The glow is `z-index:-1` inside `isolation:isolate`, so it paints over the disc's bottom 5px and below the arrow. That matches the prototype's `.ug`, and whether the footer clips its 5px overhang is unseen.
- Reduced motion; whether `reveal`'s centring beats cmdk's "nearest" scroll in a real frame (the rAF ordering suggests it does, but it is unproven); whether Tab and focus order across rail, field and list feel right.

## Could not check
Real keyboard feel in WKWebView, gitleaks (not run), the dev app, and Karthik's sign-off on the two labels.

*Skipped: the one-keyed-vendor and no-key popover shapes beyond what the tests pin, and Windows/Linux focus behaviour. Risk: F1 and F2 mean the "scrolled to middle" and "check on the current model" claims rest on reading code, not on a failing test.*

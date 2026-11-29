# Settings redesign: ledger

Branch `feat/settings-redesign`. Design: `docs/plans/2026-11-30-settings-ia.md`.
Plan: `docs/plans/2026-11-30-settings-plan.md`. One entry per decision, each
`Ruling: what, why, cost if wrong`, plus the evidence for each task.

## Plan gate (2026-11-30)

A fresh Sonnet reviewer gated the IA and plan: verdict "Needs answers" on five
points, all resolved in the plan before any code:

- Ruling: section heading is `<h3>`, not `<h2>`. `design_system_pane.test.tsx`
  asserts the page's level-2 headings equal its sections. Cost if wrong: none,
  one tag.
- Ruling: every commit that adds a test file regenerates the README figures,
  because `readme-sync` pins the frontend test-file count. Cost if wrong: a red
  `readme-sync` that the next commit fixes.
- Ruling: Privacy copy narrowed to what `docs/telemetry.md` backs; the blanket
  "nothing carries paths or credentials" is gone. Cost if wrong: the rows say
  less than a reader might want.
- Ruling: the humanizer pass and the naming addendum came before code (T0),
  appended to the main checkout's `docs/plans/2026-11-28-naming-round.md`
  under "0.9.2 Settings", by explicit path, uncommitted there.
- Ruling: `getVersion()` is wrapped in `.catch` and tested; `settings_route`
  and `editor_notice_visibility` are repointed by cause (listed in T2).
- Ruling: the section list is built on Base UI `Tabs` (vertical,
  `activateOnFocus`) through `ui/tabs.tsx`, the reviewer's simpler path, with a
  hand-written roving list as the fallback. Cost if wrong: a small rewrite of
  `SettingsNav`.
- Ruling: the Agent-providers track mounts `AiKeysSection` from
  `SettingsPane.tsx` in its own plan; that file is a shell here, so the second
  merge conflicts in that one file. Resolution is in the plan's Assumptions.
  Cost if wrong: one conflict resolved by hand.

## Tasks

- T1 (`8fe75b21`, `e6ae5aa3`, review follow-ups `953d67f3`): four primitives,
  `ui/tabs.tsx` gained a `list` variant and `TabsContent`. Red first: the five
  new test files failed to collect (missing modules), then the keyboard and
  group-name tests failed for their stated reasons; mutation checks (removing
  `activateOnFocus`, renaming a specimen import) went red. Task review
  (fresh Sonnet, 15 planted mutations, 12 caught) approved; its three
  survivors (wrap, full-width below slot, focus ring) were pinned in
  `SettingsClassContract.test.tsx`. Ruling: Base UI keys work under happy-dom,
  so the roving-list fallback was not needed. Ruling: the row centres its
  control against the whole label block, not the first line; the IA text was
  amended, geometry goes to the screenshot.
- T2 (`9382552c`, `ef7b5c2d`, `bdaed413`): registry, five sections, shell,
  App wiring, `settings_section`. Red first: `settings_sections.test.tsx`
  14 failed, `AboutSection` and `sections` tests could not collect. Seven
  mutations by the implementer and twenty by the reviewer; three survivors
  (dialog options, editor chip, tabpanel) were pinned in `bdaed413`. Existing
  tests edited, both forced by the removed heading and reported in commit
  `9382552c`: `settings_route.test.tsx` (heading now a role query, crumb has
  three parts, `beforeEach` clears `settings_section`) and
  `editor_notice_visibility.test.tsx` (two absence assertions now target the
  tablist, which exists whenever Settings is open). No guard or allowlist
  edited.
- Ruling: a pending import and the export notice live in the Data section, so
  switching section drops them as leaving the screen always did. Cost if
  wrong: a notice vanishes on a section change.
- Ruling: the About group is drawn only when `getVersion()` resolves, so a
  failed read leaves the heading alone rather than an empty card. Cost if
  wrong: About looks bare in a build where the call fails.
- Ruling: the consent checkboxes' label covers its text and box, not the whole
  row. Cost if wrong: a smaller click target than before.
- Note: `window_chrome_sheet.test.tsx` "design: the sheet leads with the
  corner" is load-sensitive and failed at the base commit as well (reviewer: 1
  of 6 runs at base, 0 of 6 at HEAD, load average 100 to 380).
- Not done, by design: search (five sections), a Switch control, a Rescan,
  reaping or Hanger-MCP row, deep links into a section (the Agent track adds
  its own after both merge).

## Gates (tree at `bdaed413`, before the one-line `SettingsRow` tidy)

- `npx vitest run`: 238 files, 2314 tests, all pass.
- `cargo test` from `src-tauri/`: every result line `ok`; nothing under
  `src-tauri/` changed.
- `~/.bun/bin/bunx tsc --noEmit`: exit 0.
- `gitleaks detect --source .`: no leaks (2169 commits).
- `gitleaks detect --source . --no-git -c .gitleaks.toml`: no leaks.
- `stage-gate --plan`: Needs answers, all resolved (above). `stage-gate --dev`:
  Ship, report `docs/reviews/2026-11-30-dev-feat-settings-redesign.md`
  (`5c276398`).

## Merge notes

- Conflicts with `feat/agent-providers` are expected in `SettingsPane.tsx` and
  possibly `DesignSystemPane.tsx` and `designSystemFixtures.ts`. Keep this
  branch's shell; make `AiKeysSection` the `component` of the `ai-keys` entry
  in `src/components/settings/sections.tsx`; delete `AiKeysPlaceholder.tsx`
  and its test.
- README test-file figure: regenerate after merging
  (`~/.bun/bin/bun run src/__tests__/readmeCounts.ts`).
- The naming addendum "0.9.2 Settings" is in the main checkout's
  `docs/plans/2026-11-28-naming-round.md`, uncommitted there.

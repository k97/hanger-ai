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

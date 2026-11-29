# Settings redesign: plan

Design is `docs/plans/2026-11-30-settings-ia.md`; read it first. Worktree
`v092-settings`, branch `feat/settings-redesign`. Out of scope: any behaviour
change to a control, any new preference but `settings_section`, a store
migration, `AgentPanel.tsx`, `src-tauri/src/agent/`, `OverviewCard`,
Reach/`annotations.rs`, `mcp::switch`, building key entry, merging, pushing,
launching the app. Standing order of 2026-11-28 applies; rulings go in
`docs/plans/2026-11-30-settings-ledger.md`.

Each task goes red first (a test that fails for the stated reason, run and
pasted), then green. Gates are the four in `CLAUDE.md`, each in its own call
from the worktree root (`src-tauri/` for cargo). Commits are by explicit path,
each in a call of its own with no `-n` in the call; new files are `git add`ed
first. Tasks run one at a time. `happy-dom` lays nothing out, so geometry
tests are class-contract tests whose comment says so; geometry itself goes
to the screenshot steps.

## Assumptions (checked 2026-11-30)

- `SettingsPane.tsx` is 241 lines; `App.tsx` mounts it under
  `selectedSidebarItem === "settings"`, builds the crumb in one ternary
  (`["My machine", "Settings"]`), and reads preferences in one startup effect.
- The design-system coverage guard reads `src/components/*.tsx` and
  `src/components/ui/*.tsx` only. The four new primitives sit flat in
  `src/components/` so it reaches them; the registry and the section bodies sit
  in `src/components/settings/`, which the guard does not read and
  `DesignSystemPane.tsx` reaches through `SettingsPane`.
- The Agent-providers track's own plan (Task 9, worktree `v092-agent`) puts
  `AiKeysSection` flat at `src/components/AiKeysSection.tsx` and edits
  `SettingsPane.tsx` to mount it. This branch rewrites `SettingsPane.tsx` into
  a shell, so that merge conflicts in that one file. Resolution, recorded for
  whoever merges second: keep this branch's `SettingsPane.tsx`, and make
  `AiKeysSection` the `component` of the `ai-keys` registry entry (delete
  `AiKeysPlaceholder.tsx`). Our placeholder file name differs from theirs on
  purpose. Whether `AiKeysSection` takes props is theirs to say; the registry
  passes every section the screen's props, which a prop-less component ignores.
- Safety net, to stay green: `settings_route`, `settings_editor_row`,
  `theme_auto`, `toolbar_avionics`, `engine_status_wiring`,
  `design_system_pane`, `design-system-coverage`, `type-roles`,
  `no-off-token-styles`, `no-blocking-dialogs`, `no-frontend-counting`.
  Their default section is General, which holds Theme, Editor and Update
  checks, so none of them needs to click a section first.

## T0. Strings first (done before any code)

`ui-copy.md`: every string passes `/humanizer` before it lands. The pass is
done in `docs/plans/2026-11-30-settings-ia.md` ("New and changed strings"),
each claim checked against `docs/telemetry.md`; the naming-round addendum
(rulings and costs) is appended to the main checkout's file before T2 starts.
First-time labels (General, AI keys, Privacy, Data, About, Engines) take their
brief from macOS System Settings, Linear and VS Code, from common knowledge of
those apps and not fetched; Karthik's sign-off is the standing order of
2026-11-28.

## T1. The four primitives

Files: `src/components/SettingsSection.tsx`, `SettingsGroup.tsx`,
`SettingsRow.tsx`, `SettingsNav.tsx`, tests beside them, and a specimen for
each in `DesignSystemPane.tsx` (imported by its own module).

- `SettingsSection({ title, children })`: an `<h3>` in `sectionHeadClass`
  (not `<h2>`: `design_system_pane.test.tsx` asserts the page's level-2
  headings are exactly its sections, and the old pane used `<h3>`) over a
  column of groups, with the gap spelled as a literal class (never imported
  from `__tests__/spacingContract.ts`, which the dev watcher ignores).
- `SettingsGroup({ title?, footer?, children })`: group title in
  `groupLabelClass`, card `border border-line rounded-inner`, children
  separated by `Separator`, footer in `captionClass`. The title is the card's
  accessible name (`role="group"`, `aria-labelledby`).
- `SettingsRow({ label, description?, htmlFor?, children, below? })`: label
  `text-base-app text-ink-1`, description `captionClass`, control slot on
  the right (`shrink-0`), `below` renders full width under the row.
- `SettingsNav({ sections })`: the tab list, drawn inside a Base UI `Tabs`
  root that `SettingsPane` owns (`orientation="vertical"`, controlled
  `value`), via `ui/tabs.tsx` with a new `list` variant on `TabsList` and
  `TabsContent` added to that file (its header comment says it was left out
  until something had a panel). `TabsList` takes `activateOnFocus` and
  `aria-label="Settings sections"`. Selected tab
  `bg-sidebar-sel text-sidebar-sel-ink font-medium`, others
  `text-sidebar-ink hover:bg-sidebar-sel`, icons 14. Wrap arithmetic, if any
  is hand-written, uses `(i - 1 + xs.length) % xs.length` so
  `no-frontend-counting` does not read a count. If Base UI's keys cannot be
  driven under happy-dom, fall back to a hand-written roving list with the same
  roles and say so in the ledger.

Red: render tests for each (roles, names, the `htmlFor` pairing, arrow-key
selection and wrap, Home and End, only the selected tab is a tab stop, the
group is named by its title, a row with no description renders none), plus a
class-contract test (comment says happy-dom measures nothing) that pins the
token classes and that no raw colour or `uppercase` appears. Green: the files.
Run `type-roles`, `no-off-token-styles`, `design-system-coverage`
(red until the specimens land, then green). Comments in new `.tsx` files say
"radius" and "elevation", never the guard's trigger words (`uppercase`,
`shadow`, bare `rounded`, `text-xs`, `hairline`; `invariants.md`). The commit
that adds a test file also regenerates the README figures
(`~/.bun/bin/bun run src/__tests__/readmeCounts.ts`), since `readme-sync`
pins the frontend test-file count; a peer's commit can move it again.

DESIGN.md: one paragraph under `### Panes`, directly after the "Settings is a
screen" paragraph (about line 1203), citing the four files by symbol.

## T2. The screen: registry, sections, the pane

Files: `src/components/settings/types.ts`, `sections.tsx` (registry),
`GeneralSection.tsx`, `PrivacySection.tsx`, `DataSection.tsx`,
`AboutSection.tsx`, `AiKeysPlaceholder.tsx`; `SettingsPane.tsx` rewritten to
the shell; `EditorSetting.tsx` reduced to the control; `App.tsx`;
`utils/switchCopy.ts` unchanged.

- Registry: `SETTINGS_SECTIONS: { id, label, icon, component }[]` in the order
  General, AI keys, Privacy, Data, About, with ids `general`, `ai-keys`,
  `privacy`, `data`, `about`; `DEFAULT_SETTINGS_SECTION`;
  `resolveSettingsSection(id)` (unknown or null falls back to the default);
  `settingsSectionLabel(id)`.
- `SettingsPane` props gain `section: string` and `onSection(id)` (controlled
  by App) and keep every existing prop. It renders the nav and, in a
  `role="tabpanel"` labelled by the selected tab, the selected entry's
  `component` with the pane's props. The export and import state moves into
  `DataSection`.
- `App.tsx`: `settingsSection` state, restored from `settings_section` in the
  startup preference effect, written by `onSection` with `set_preference`; the
  crumb becomes `["My machine", "Settings", settingsSectionLabel(...)]`.
- `AboutSection` reads `getVersion()` from `@tauri-apps/api/app` with a
  `.catch` and draws the row only when it resolves to a string. A reviewer's
  probe found `getVersion()` rejects under the repo's usual `vi.mock` of
  `@tauri-apps/api/core` (the mock does not reach the package's internal
  import), so the catch is load-bearing; tests mock `@tauri-apps/api/app`.
- General holds two groups (Theme and Editor untitled; Update checks under the
  title Engines); Privacy and Data are one group each with a footer note;
  About is one group. `EditorSetting` keeps its `aria-label="Editor"` group
  and "Choose an app…" button and loses its own border, label and
  margins; its comment about Appearance and Telemetry siblings is rewritten.
- Every handler, preference key and invoke call is moved verbatim.

Red first: (0) About shows the version row when the mocked `getVersion`
resolves and draws no row, and no unhandled rejection, when it rejects; the
placeholder says `AI provider keys can't be added in this build.`; (a) registry tests: unique ids, each entry has label, icon and
component, `resolveSettingsSection` fallback; (b) route tests: crumb reads
"My machine›Settings›General", choosing Privacy shows its rows and writes
`settings_section=privacy`, a saved `data` restores on a cold start with the
crumb ending "Data", a saved unknown id lands on General, the old heading
"Hanger Settings & Maintenance" is gone; (c) behaviour carried over: Export
calls `export_preferences` with the picked path, Import shows the confirm and
only Confirm calls `import_preferences`, Cancel drops it, switching section
drops a pending import, the consent checkboxes call `set_preference` with the
same keys and values, the Update checks pills still do. Green: the files.

Existing tests are repointed only for markup, each edit reported:
`settings_route` (crumb text, heading; its `beforeEach` deletes
`settings_section` because its module-level preference object leaks between
tests; queries become role-based because "General" now appears as a tab, a
crumb segment and a heading) and `editor_notice_visibility.test.tsx` (its two
absence assertions on the old heading would pass forever; they move to
`queryByRole("tablist", { name: "Settings sections" })`). Nothing else should
move; any other red is reported, not edited around.

## T3. Docs

- Move the DESIGN.md "Settings is a screen" paragraph to describe the section
  list and registry; add the telemetry line check (`settings` stays one
  screen name; the section is not a screen).
- Update the `SettingsPane` specimen's fixture props for `section` and
  `onSection`, and the `EditorSetting` specimen's note (it now draws the
  control only).

## Finish

Four gates; one task review per part (T1, T2); `stage-gate --dev` by a fresh
reviewer; the isolated-HOME screenshot steps for Karthik (every section,
selected and keyboard states, both themes, 1024px, cold start on a saved
section). The app is never launched.

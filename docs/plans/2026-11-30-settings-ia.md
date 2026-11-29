# Settings: information architecture and screen system

Branch `feat/settings-redesign`, from main at 79a171b0. Karthik, 2026-11-30:
"make the settings screen like every app, not a ragtag bunch of controls put
together". He asked for no questions; every ruling below is a call under the
standing order of 2026-11-28, each with its cost if wrong, and is repeated in
`docs/plans/2026-11-30-settings-ledger.md`.

Method: the `ui-ux-pro-max` skill (product type: a desktop preferences screen;
macOS System Settings and Linear's Preferences as the reference shapes; one
list of sections on the left, one column of grouped rows on the right), the
`information-architecture` and `macos-hig-designer` guidance on grouping and
order, and Hanger's own tokens and type roles. The skill's colour, font and
chart databases were not used: Hanger's palette and type are fixed by
`.claude/DESIGN.md`, so only its interaction and layout rules apply (visible
focus, 4.5:1 text, cursor and hover feedback, no layout shift on hover, 150 to
300 ms transitions, reduced motion, no emoji icons).

## What there is to configure today

Read from `SettingsPane.tsx`, `EditorSetting.tsx` and the preferences App
reads. Nothing here is invented; a control that does not exist is not drawn.

| Control | Preference or command | Today |
|---|---|---|
| Theme: Light, Dark, Auto | `theme` | "Appearance" label and three pills |
| Editor for "Open in editor" | `editor_app` | `EditorSetting`, chips or "Choose an app…" |
| Engine update checks, On or Off | `engine_update_checks` | "Update checks", two pills and a paragraph |
| Crash reporting | `consent_crash` | "Enable Crash Reporting" checkbox |
| Usage analytics | `consent_usage` | "Enable Usage Analytics" checkbox |
| Export settings | `export_preferences` | full-width fill button |
| Import settings, with inline confirm | `import_preferences` | full-width outline button and a confirm panel |
| App version | none yet | not shown anywhere in the app |

Things the brief listed that have no control: a reaping switch (reaping is the
`HANGER_ENABLE_REAP` environment variable only, `invariants.md`), a store
maintenance panel (the only maintenance verb is Rescan, which lives on the
overview card and the window bar), and Hanger MCP server instructions (no screen carries them).
They get no row. A Rescan row in Settings would be a second route to a
button that already has a home, and a reaping row would expose a switch the
project deliberately keeps off.

## The sections

Five sections, in the order a person looks for them. Under the threshold of
about eight, so no search field.

1. **General** (cog). Theme and Editor in one card, then Update checks in a
   card titled Engines (it is about the engine CLIs).
2. **AI keys** (key). A placeholder until the `feat/agent-providers` track
   merges its `AiKeysSection` (flat in `src/components/`, per that track's
   plan); then that component replaces the placeholder as the registry
   entry's `component`.
3. **Privacy** (shield). Crash reports, Usage analytics.
4. **Data** (archive box). Export, Import. Import is last because it
   overwrites; its confirm opens inline under its own row.
5. **About** (information circle). The version.

Why this order: General is what everyone opens Settings for and what the
other screens point at (the editor, the theme). AI keys is next because the
Agent screen will send people there and it is the only section that needs
something from the person before a feature works. Privacy is a consent
screen and gets its own section, as macOS and Linear both give it, rather
than sitting as two unlabelled checkboxes at the foot of a long page. Data
holds the one destructive verb. About closes the list, as in every app.

"Update checks" is the engine CLIs' check against the npm registry, not
Hanger's own updater (`UPDATE_CHECKS_DESCRIPTION`), so it sits under General
as a group named Engines, not under About.

## Wireframe

Window content width 1024. The rail is at the far left and the sheet takes
both top corners (`sheetClass`); this is the sheet's inside.

```
 My machine > Settings > General                              (crumb in the cap)
+------------------+---------------------------------------------------------+
| (tablist)        |  General                                                 |
|  [cog]  General  |  +--------------------------------------------------+  |
|   key   AI keys  |  | Theme                  [Light] [Dark] [Auto]     |  |
|   shield Privacy |  |  Light, dark, or follow your Mac.                |  |
|   box   Data     |  |--------------------------------------------------|  |
|   info  About    |  | Editor                 [Cursor] [Zed] [VS Code]  |  |
|                  |  |  The app that opens your files from Hanger.      |  |
|   200px          |  +--------------------------------------------------+  |
|                  |                                                          |
|                  |  Engines                                                |
|                  |  +--------------------------------------------------+  |
|                  |  | Update checks                       [On] [Off]   |  |
|                  |  |  Once a day, Hanger asks the npm registry ...    |  |
|                  |  +--------------------------------------------------+  |
|                  |                                      max 640px column   |
+------------------+---------------------------------------------------------+
```

Data, for the destructive-at-the-bottom shape:

```
  Data
  +--------------------------------------------------------------+
  | Export settings                                  [Export…]   |
  |  Save a JSON backup of Hanger's local data.                  |
  |--------------------------------------------------------------|
  | Import settings                                  [Import…]   |
  |  Restore from a JSON backup. Nothing is overwritten until    |
  |  you confirm.                                                |
  |   +--------------------------------------------------------+ |
  |   | Importing x.json overwrites ... [Confirm Import] [Cancel]| |
  |   +--------------------------------------------------------+ |
  +--------------------------------------------------------------+
  Export Hanger's local configurations, classifications, ... (footer note)
```

## What moved from where

| Was | Now |
|---|---|
| Page title "Hanger Settings & Maintenance" with a globe icon | The section's own heading ("General", "Data", …). The screen's name is in the crumb and the rail; a second title restated it. |
| Intro paragraph about export and import (always on top) | The footer note of Data's Backup group |
| Export and Import, two stacked full-width buttons at the top | Data section, one row each, right-aligned outline buttons |
| Appearance label and pills | General, Theme row |
| `EditorSetting` block with its own border and label | General, Editor row; `EditorSetting` now draws only the control |
| Update checks label, pills, paragraph | General, Update checks row; the paragraph is the row's description |
| "Telemetry & Analytics Consent" with two checkboxes | Privacy section, two rows |
| Error and notice banners at the top of the page | Top of the Data section, where the verbs that raise them live |
| nothing | About: version |

Behaviour is unchanged: every handler, preference key and telemetry event is
the one the old screen called. Two layout-driven consequences, recorded as
rulings in the ledger: a pending import, and the export notice or error, live
in the Data section, so switching section drops them the way leaving the
screen always did; and the editor list is still refreshed while the Settings
screen is selected, whichever section is showing.

## The screen system

A section list on the left, a content column on the right.

- **Section list** (`SettingsNav`). Built on Base UI's `Tabs` set to
  `orientation="vertical"` with `activateOnFocus` on its list, through
  `src/components/ui/tabs.tsx`, which gains a `list` variant for the bare
  vertical column (its horizontal pill track stays the default). Base UI gives
  `tablist`, `tab`, `tabpanel`, `aria-selected`, `aria-controls`, one tab stop,
  Up and Down with wrap, and Home and End; `activateOnFocus` makes the arrows
  select as well as move, the way a settings list behaves in every app. Each
  tab is the icon at 14px (the row size) and the label in body type; selected
  is the sidebar's own pair (`bg-sidebar-sel text-sidebar-sel-ink`, medium),
  hover the same fill. The global focus ring shows on keyboard focus. If Base
  UI's keyboard handling cannot be driven under happy-dom, the fallback is a
  hand-written roving-tabindex list with the same roles, recorded in the
  ledger.
- **Content column.** Scrolls on its own, left-aligned, `max-w-[640px]`.
  Section heading in `sectionHeadClass`, then groups.
- **Group** (`SettingsGroup`). An optional group title in `groupLabelClass`
  above a card with no fill: `border border-line` and the inner radius draw the
  edge alone (DESIGN.md, "Flat cards on the page"), rows separated by the 1px
  `Separator`. An optional footer
  note under the card in `captionClass`.
- **Row** (`SettingsRow`). Label (body type, `text-ink-1`) with an optional
  description under it (`captionClass`), control right-aligned, vertically
  centred against the label block. A native field (the consent checkboxes) takes the
  label through `htmlFor`; a group of pills keeps the `aria-label` it has
  today. Rows stack: a long control (the editor chips) wraps under the
  label at narrow widths rather than clipping. A row can carry extra
  content below itself (the import confirm).
- **Destructive.** At the bottom of its section, never styled red-filled;
  the existing inline confirm panel (`bg-plane`, danger text, Confirm and
  Cancel) stays, because `no-blocking-dialogs` bans the alternative.
- **Section registry.** `src/components/settings/sections.tsx` exports
  `SETTINGS_SECTIONS: { id, label, icon, component }[]`. The screen renders
  from it; a new section is one entry. Each component receives the screen's
  props and uses the ones it needs.
- **State.** The chosen section is `settingsSection` in App, restored from the
  `settings_section` preference with the other preferences, written by the
  nav, passed to the pane controlled, and read by the crumb. An unknown saved
  id falls back to the first section.
- **Footer note style** is `captionClass` with `mt-2`, under the card, left
  aligned with the card edge.

Tokens only: `border-line`, `text-ink-1/2/3`, `rounded-inner`,
`bg-sidebar-sel`, `text-sidebar-sel-ink`, and the type roles in
`typeRoles.ts`. Nothing arbitrary but the nav's width and the column's
max-width, which are sizes, not colours.

## New and changed strings

All of these go to the naming-round addendum in the main checkout, each with
a humanizer pass and a ruling. Existing strings kept where they still fit:
"Update checks" and its paragraph, the import confirm sentence, "Confirm
Import", "Cancel", "Choose an app…", "Light", "Dark", "Auto", "On", "Off",
"Theme colour" (group name).

| Where | String |
|---|---|
| Nav accessible name | `Settings sections` |
| Sections | `General`, `AI keys`, `Privacy`, `Data`, `About` |
| General's second group title | `Engines` |
| Theme row | `Theme` / `Light, dark, or follow your Mac.` |
| Editor row | `Editor` / `The app that opens your files from Hanger.` |
| Crash row | `Crash reports` / `Sends a report when Hanger crashes or hits an unhandled error.` |
| Usage row | `Usage analytics` / `Sends counts, categories and screen names. Never paths, names or file content.` |
| Privacy footer | `Changes take effect at once.` |
| Export row | `Export settings` / `Save a JSON backup of Hanger's local data.` / button `Export…` |
| Import row | `Import settings` / `Restore from a JSON backup. Nothing is overwritten until you confirm.` / button `Import…` |
| Data footer | the old intro paragraph, unchanged |
| About row | `Version` |
| AI keys placeholder | `AI provider keys can't be added in this build.` |

Each claim was checked against `docs/telemetry.md`: the Usage row is its
"counts, categories, durations and fixed screen names only, never paths,
names, or file content" (GA4) and "no path, asset name, server name or URL"
(PostHog); crash reports are Sentry plus PostHog `$exception`, both gated on
`consent_crash`; "at once" is the dynamic revocation in section 1 and the
ordering in section 3. A blanket "nothing carries file paths or credentials"
was dropped: the npm update check and the Agent's provider calls are other
requests, and PostHog exceptions are not documented as path-scrubbed.

## What was skipped

Search (five sections). A Switch control: the on/off pills and checkboxes
stay as they were, because swapping a control is behaviour, not layout; a
shared switch is a candidate for a later pass. A Rescan row, a reaping row, a
Hanger-MCP row (see above). Deep links into a section from other screens: the
Agent track adds its "Add a key in Settings" button after both merge.

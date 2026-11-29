# Gate 2 (--dev) review: feat/settings-redesign

Artifact: `git diff 79a171b0..HEAD` on `feat/settings-redesign`, excluding `docs/reviews/`
Pinned ref: `bdaed4133be0d1d5a87f2804e2db28be617d80cd`
Reviewer path: independent (fresh reviewer, did not write the code)
Tree at review: clean (`git status --porcelain --untracked-files=all` empty)

## Verdict: Ship

No blocking findings. Four non-blocking findings, one of which (screenshots) is a
human gate the plan already names and must close before the iteration is called done.

## What was checked

- Every hunk outside the Settings area. `src/App.tsx` changes only the section state,
  its restore, its write and the crumb (4 hunks, 12 lines). `src/components/ui/tabs.tsx`
  is additive: `TabsContent`, a `list` variant, a comment; `default` is untouched.
  `README.md` is the generated test-file figure (230 to 238). `EditorSetting.tsx` drops
  its label, border and margin and keeps every prop, handler and `aria` attribute.
- Behaviour against `git show 79a171b0:src/components/SettingsPane.tsx`. Every handler
  is carried over verbatim: export (`save` options, `export_preferences`, notice and
  error strings), import (`open` options, `import_preferences`, two-step inline confirm,
  `onImported`), theme (`aria-pressed` on the preference, `onTheme`), update checks
  (`onUpdateChecks`), the two consent checkboxes (`onConsentCrash`, `onConsentUsage`,
  hence the same `set_preference` calls and `consent_changed` events in `lib.rs`).
  No `src-tauri` file changed. No new telemetry event; `settings` stays one screen name.
- Pending-import state now lives in `DataSection`, and only the chosen section mounts,
  so leaving Data drops it, as leaving the screen did. Pinned by "switching section
  drops a pending import".
- Guards and tests. The only pre-existing tests touched are the two the plan authorises,
  `settings_route.test.tsx` and `editor_notice_visibility.test.tsx`. Both repoints are
  forced by the removed heading and assert at least as much as before (a role-based
  heading query; absence of the `Settings sections` tablist). No guard, detector or
  allowlist file changed. `type-roles`, `no-off-token-styles`, `no-frontend-counting`
  and `design-system-coverage` pass with the new files unlisted.
- Copy claims against `docs/telemetry.md` and `lib.rs`: "Changes take effect at once"
  matches the live `CRASH_CONSENT_ENABLED` / `USAGE_CONSENT_ENABLED` stores in
  `set_preference`; the Usage row matches telemetry.md's "counts, categories, durations
  and fixed screen names only, never paths, names, or file content"; the Update checks
  text is the existing constant.
- `.claude/DESIGN.md` against the code: the section list, the registry shape, the
  `settings_section` preference, `resolveSettingsSection`, `settingsSectionLabel`, the
  About row's "non-empty string" condition, the `below` slot, `variant="list"`,
  `activateOnFocus`, the 14px icon, the `h-8` row and the named tests all match. The
  four new specimens and the updated `SettingsPane` and `EditorSetting` specimens match
  the component props.
- Orphans: `GlobeAltIcon` is still used by five other files, so the removed heading did
  not orphan it. The five new icons already existed in `icons.tsx`.

## Gates (this tree, this ref)

| Gate | Result |
|---|---|
| `npx vitest run` (re-run by the reviewer, worktree root) | 238 files passed, 2314 tests passed |
| `bunx tsc --noEmit` | exit 0 (reported by the author; not re-run) |
| `gitleaks detect --source .` and `--no-git -c .gitleaks.toml` | no leaks (reported by the author; not re-run) |
| `cargo test` | all ok (reported by the author; not re-run; no file under `src-tauri` changed) |

## Findings

File: `docs/plans/2026-11-30-settings-plan.md:168-171`, `docs/plans/2026-11-30-settings-ledger.md` (`## Tasks`)
Lens: Verification
Guideline: `verification.md`, "A screenshot from a running build" and "A green test in happy-dom is not evidence about geometry"
Why: Everything that is layout (the 192px nav beside a 640px column that scrolls on its own, control wrap under the label, the nav's selected and focus ring, both themes, 1024px) is covered only by a class-contract test that says it measures nothing; no running-build frame exists, and the ledger's `## Tasks` section is empty, so no red-first run is recorded either.
Suggested action: Karthik's isolated-HOME screenshot pass, as the plan already says, before this is called done; record per-task red and green runs in the ledger. Not a push blocker because the plan names it as a human gate and no UI claim is made as verified.

File: `src/components/settings/AboutSection.tsx:7-19`
Lens: Surgical (scope)
Guideline: every changed line traces to the request
Why: The Version row adds a new `getVersion()` call to the Tauri app API, which no existing control did; the restated request names groups, rows, the registry, the AI keys placeholder and persistence, not an About section. It is in the approved IA, test-covered (resolves, empty, rejects), and degrades to no row; `core:default` carries the version permission.
Suggested action: Keep, but say in the push note that About and its one IPC read are an IA addition, so Karthik can strike it if he did not want it.

File: `src/components/settings/PrivacySection.tsx:19-40` (and `SettingsRow.tsx:33-37`)
Lens: Surgical (behaviour)
Guideline: no behaviour change to an existing control
Why: The old checkbox sat inside a `<label>` wrapping the whole line, so the entire row toggled it; now only the label text and the box are the label and the description is not a click target. The control, handler and consent events are unchanged, so this is hit area only, and it is what makes the accessible name "Crash reports" rather than the name plus the description.
Suggested action: Accept as a layout consequence; mention it beside the screenshots so it is not read as a regression.

File: `src/components/SettingsRow.tsx:26`, `src/components/settings/GeneralSection.tsx:15-18`, `src/components/EditorSetting.tsx:8-13`
Lens: Simplicity
Guideline: no needless indirection; reuse before redefining
Why: `const labelClass = rowValueClass;` is a one-use alias; `choiceOn`/`choiceOff` in `GeneralSection` repeat `EditorSetting`'s `chosenClass`/`unchosenClass` character for character (the first pair moved intact from the old `SettingsPane`, so this is carried duplication, not new).
Suggested action: Inline the alias. Leave the duplicated chip classes for a later pass; a shared chip belongs to a change that is allowed to touch `EditorSetting`'s look.

## Mentioned, not a finding

`docs/roadmap.md:192` still names the old "Hanger Settings & Maintenance" overlay; it describes history and predates this diff.

Repeat offenders for the hygiene pass: none new this cycle.

## Summary

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | No running-build frames; ledger has no red/green record | Verification | No (human gate named in the plan) |
| 2 | About section and `getVersion()` are an IA addition beyond the restated request | Surgical | No |
| 3 | Consent label hit area shrank to the label text | Surgical | No |
| 4 | One-use `labelClass` alias; chip classes duplicated | Simplicity | No |

**Ship.**

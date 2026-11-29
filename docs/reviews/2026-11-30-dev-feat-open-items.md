# --dev review: feat/open-items

Artifact: `git diff 79a171b0...74cfb1d37da06bdcc32bb10488543fda092e4622`, excluding `docs/reviews`, 65 files.
Pinned ref: `74cfb1d37da06bdcc32bb10488543fda092e4622`. Reviewer path: independent (fresh subagent, read-only).

Findings 1 to 3, 4, 6 and 7 were fixed after this report (`cfe78194`, `0551d33d`, `13494c37`, the README regeneration and the naming-round addendum `11c5d531` on main); 5 and 8 are noted only.

---

# Gate 2 (`--dev`) diff review: `feat/open-items`

**Pinned ref:** `74cfb1d37da06bdcc32bb10488543fda092e4622`. Range: `79a171b0...74cfb1d3`, excluding `docs/reviews`, 65 files. Every hunk read.

**What came out clean:** no fenced path touched (`AgentPanel.tsx`, `SettingsPane.tsx`, `src-tauri/src/agent/`, claude readiness code); all 35 SHAs cited in the TODO additions resolve; production changes under `src-tauri/src/` each carry red/green evidence in their commit bodies; edits to existing tests (T24 fixture `projects.json`, T33 `switching_codex_off_and_on_round_trips_a_real_file`, T42 `mcp_entry_tests.rs` argument, T50 expectations) are named in commit bodies and none weakens a control; T32's fake-`claude` test clears `CLAUDE*` variables; T42's project pass passes the engine id instead of the display name, which only feeds the host argument, so counts and dedup are unaffected.

## Findings

**1.** File: `README.md:165` (the `hanger:tests` region). Lens: Verification. The branch adds `RepoPaneRemoveServer.test.tsx` and `mcp_bare_ref_tests.rs`; the README says 230 and 79 test files, the tree has 231 and 80, so `readme-sync.test.ts` fails. Suggested action: run `~/.bun/bin/bun run src/__tests__/readmeCounts.ts`, commit the README, rerun the full vitest gate.

**2.** File: `docs/ipc.md:1152`. Lens: Verification. The doc says that for an unlinked repository path "every target with `can_add_in_project` reads as tracked"; the code does the opposite (`add_targets_unresolved` leaves every `repo_file_tracked` false). Suggested action: rewrite to "every target reads as not tracked, and the write refuses with its own reason".

**3.** File: `docs/plans/2026-11-30-open-items-plan.md`, last two sections, plus `src/` strings. Lens: Verification. The branch adds user-facing strings and has no naming-round addendum; the plan's Rulings and Results sections are placeholders. Strings: "Nested repository paths", "Declared in <file>", "No token figure" and its tooltip, "Includes an estimate of what your skills add...", "Remove ... in this repository", and the reused disabled "This repository" tooltip. Suggested action: write the addendum before the push; fill in or delete the placeholder sections.

**4.** File: `src/utils/overviewCopy.ts` (`noTokenFigureTitle`), shown in `OverviewCard.tsx`. Lens: Verification. The tooltip reads "{Engine}'s {kind} are counted. Their token cost is not measured." for every engine and kind pair, but Hanger has no directory for some pairs (Gemini CLI has no subagents, Claude.ai has no skills or rules), so it claims a count that does not exist. Suggested action: show only where `AGENT_CONFIGS` has the kind, or reword.

**5.** File: commit `6d732580`, follow-up `0b2db921`, `src-tauri/tests/recent_changes_tests.rs`. Lens: Surgical. The `0b2db921` edit was forced by `6d732580`, whose body does not mention it, and `6d732580` leaves `restore_from_recent_changes_puts_back_an_older_copy` red. Suggested action: mention the cause in the T33 report; optionally squash before merge.

**6.** File: `.claude/DESIGN.md:927-932`. Lens: Surgical. The T38 text, ending "Not yet seen in the running app...", sits mid-paragraph, before the unrelated sentence "The group hides under a link-state filter...". Suggested action: move it to the end of the paragraph.

**7.** File: `src-tauri/tests/mcp_bare_ref_tests.rs:93-105` (`machine()`). Lens: Verification. `machine()` calls `env::remove_var` with no lock while `repo_scan_findings` sets `HANGER_TEST_HOME` under its own mutex; the two do not exclude each other (the shape T30 chases). Nit. Suggested action: take one lock in both.

**8.** File: `src-tauri/tests/mcp_server_protocol_tests.rs:44-47`. Lens: Simplicity. `fs::copy` replaces the hard link, so every protocol test copies the whole debug binary; the T30 proof is "the log line plus 39 clean runs", not a before/after comparison. Nit. No action needed.

## Summary

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | README test-file figures stale, `readme-sync` fails | Verification | Yes |
| 2 | `docs/ipc.md` says unresolved targets read as tracked, code says the opposite | Verification | Yes |
| 3 | No naming-round addendum for the new strings, plan placeholders left | Verification | Yes |
| 4 | "No token figure" tooltip claims a count for pairs Hanger doesn't have | Verification | No |
| 5 | T33 commit leaves `recent_changes_tests` red, later fix not mentioned | Surgical | No |
| 6 | DESIGN.md T38 sentences wedged mid-paragraph | Surgical | No |
| 7 | `machine()` env mutation unlocked in `mcp_bare_ref_tests.rs` | Verification | No |
| 8 | Protocol tests copy the full binary per test | Simplicity | No |

**Verdict: Trim first.** Fix 1, 2 and 3 in that order, then rerun the pinned gates on the new tree.

Not checked by the reviewer: the Codex, Claude Code and Antigravity doc URLs cited in `registry.rs`; the full gates; the macOS window-drag wiring and the UI claims (focus ring, tooltips, motion, popover scroll). Repeat offender for the Gate 3 pass: figures-in-README staleness whenever a test file is added.

# --dev review: k97/release-prep-todos (2)

- Artifact: `git diff main...375a15dfcc765fb057065b279c49c38f4bf2602a -- . ':!docs/reviews'`
- Pinned ref: `375a15dfcc765fb057065b279c49c38f4bf2602a`
- Reviewer: independent (fresh subagent)

---

## Stage-Gate Diff Review (`--dev`)

- **Branch:** `k97/release-prep-todos`
- **Pinned commit:** `375a15dfcc765fb057065b279c49c38f4bf2602a`
- **Base:** `main` (`2f8c22ac`), excluding `docs/reviews/`

## Scope Reviewed

- `src-tauri/src/agent/run.rs`, `src-tauri/src/lib.rs`, `src-tauri/tests/agent_run_tests.rs`, `docs/TODO.md` (T46): startup sweep `agent::run::sweep_interrupted` removing leftover `scope.json` / legacy `mcp-config.json` and marking orphaned `record.json` (`outcome: None`) as `Outcome::Failed { code: "interrupted", detail: None }` without entering symlinks or touching live runs.
- `src-tauri/src/skill_source/records.rs`, `install.rs`, `swap.rs`, `undo.rs`, `recover.rs`, `src-tauri/tests/skill_install_proposal_tests.rs`, `src-tauri/tests/skill_install_undo_tests.rs`, `docs/TODO.md` (T52): `moved_fingerprint` recorded at Undo (`undo_install_with`, `recover::finish_move` → `mark_undone`), cleared at Redo (`redo_install_with`, `recover::mark_installed`, `recover::redone_unrecorded`), and used with an `entry_gone && !another_live` short-circuit in `recover::redone_unrecorded`.
- `src-tauri/tests/mcp_switch_tests.rs`, `docs/TODO.md` (T38): Gemini CLI project-remove coverage (`a_project_remove_works_on_an_untracked_file`, `a_project_remove_by_key_refuses_a_tracked_file`, `a_project_remove_is_refused_where_the_engine_does_not_trust_the_repo`).
- `src-tauri/tests/skill_swap_recovery_tests.rs`, `docs/TODO.md` (T53): concurrent/two-skill killed swap recovery test (`two_killed_swaps_at_once_both_recover_without_interfering`).

## Findings

None.

- **Simplicity:** No speculative abstractions or unrequested configurability; `SweptRuns`, `Runs::live_run_id`, `sweep_interrupted`, `moved_fingerprint`, and the inline second-child `Command` setup in `two_killed_swaps_at_once_both_recover_without_interfering` are minimal for their single call sites.
- **Surgical:** Every changed hunk traces directly to closing/advancing queued release-prep items (`T38`, `T46`, `T52`, `T53`) and updating `docs/TODO.md` to match. No unrelated refactors, orphans, or deleted dead code.
- **Verification:**
  - `npx vitest run` (repo root): exit 0 (`324 passed (324)` test files, `3700 passed (3700)` tests).
  - `cargo test` (`src-tauri/`): exit 0 (`122 binaries: 2523 passed, 0 failed, 52 ignored`).
  - `bunx tsc --noEmit`: exit 0.
  - `gitleaks detect --source .`: exit 0 (`3112 commits scanned`, `~39.35 MB` in `10.9s`, `no leaks found`); `gitleaks detect --source . --no-git -c .gitleaks.toml`: exit 0 (`~204.03 MB` in `12.4s`, `no leaks found`).
  - `git cat-file -t` for SHAs cited in `docs/TODO.md`: `846526ff`, `500fa739`, `8cc36e2d`, `7527b71b` all resolve to `commit`.
  - All new production paths in `agent::run::sweep_interrupted`, `skill_source::recover`, and `skill_source::undo` are exercised by new or updated tests in the diff.

| # | Finding | Lens | Blocks push? |
|---|---------|------|--------------|
| — | None | — | No |

Verdict: Ship

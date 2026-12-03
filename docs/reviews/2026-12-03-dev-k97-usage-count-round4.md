# `--dev` review, k97/usage-count, round 4 (wait for onboarding, line under the switch)

- Artifact: `git diff 9164988c..8d3095ae`
- Pinned ref: `8d3095ae2b0e005bd455e736bfc25c651a7bec99`
- Reviewer: a fresh Code Reviewer subagent, read-only

The report below is the reviewer's, unedited.

---

# Stage-gate --dev: `9164988c..8d3095ae` (k97/usage-count)

Pinned at `8d3095ae2b0e005bd455e736bfc25c651a7bec99`: 4 commits, 17 files.

**Verdict: Ship.** No blocking findings. This depends on your `cargo test` run passing, because I did not run it.

## Spec compliance

| Owner's answer | Result |
| --- | --- |
| "Wait until onboarding is finished" | Met. `reading_allowed` in `src-tauri/src/usage/store.rs` now needs `onboarding_complete` to be exactly `"true"`, and counting not off. |
| One line under the switch, exact string | Met. The string matches your quote and is drawn in the switch row's `below` slot. A test pins it. |

## The hard checks

**No read before onboarding is finished: holds, by reading the code.**
- `tail::sweep` asks the gate before anything else, before listing each root, before opening each file, and every 1 MB within a file. `commit_batch` asks again inside the write lock.
- `worker::tick` is the only production caller of `sweep`. The watcher is added only after an open sweep. A search of `src-tauri/src` found no `jsonl` or session-root reference outside `usage/`.
- The `scan://complete` handler in `src/App.tsx` also writes `"true"` when onboarding is incomplete. It cannot fire during onboarding. Only `start_scan` emits that event, and only the webview calls it. The startup scan is gated on `"true"`, Continue writes `"true"` before scanning, and the other triggers sit in the main shell.

**An updating install is not silently left uncounted: holds.**
- v0.0.1, v0.0.2, v0.3.0, v0.9.4 and v0.10.0 all write the same key with `"true"`.
- The app skips onboarding only on that exact value.
- I found no `DELETE FROM preferences` in `src-tauri/src`, and import rewrites only its own three tables.

**The new line is true at this commit.**

| Clause | Evidence |
| --- | --- |
| "name and time of each call" | `name` (plus `tool` for MCP) and `ts`, for the calls that are counted. |
| "the session's folder" | `folder`, from the line's `cwd` (Claude Code) or the first line's `cwd` (Codex). Paths over 4096 characters are dropped. |
| "not what was said" | Only a skill name or subagent type is taken from call input. Typed commands keep only a name from a restricted character set. A skill name is model-written text up to 200 characters, which `docs/telemetry.md` covers as a name. |
| "None of it is sent anywhere" | Only `usage/` and the migration reference `usage_event` or `usage_source`. `get_usage_state` returns a boolean, export leaves the tables out, `usage/` has no production print or log call that I saw, and the crash hook strips the counting thread's panic message. |

The line does not claim to be a complete list: ids, kind, the subagent flag and hashes are also stored. No guard enforces "not sent". Any later reader that reaches the Ask bar, the MCP server, analytics or export would make it false, so check this in slice 2.

**Nothing found that would now read nothing and look like a pass.**
- Every perf test that sweeps goes through `timed_sweep`, which asserts `Written`. `sweep_usage_perf_dir` now also requires new rows.
- The two `USAGE_PERF_DIR` tests still return early when it is unset, and print that they did. This predates the diff.
- The store, sweep, worker and mid-file test setups all store onboarding as finished. One sleep-based case is finding 2.
- The probe is a standalone Swift app that never touches Hanger's store, so this diff does not affect it. I read its sources only.

**Red before green.**
- Frontend: reproduced. The new `DataSection` test run against `98f78281` code gave 1 failed, 13 passed (`expected undefined to be 'Hanger keeps…'`).
- Rust: not run. By reading, the claims are consistent, since the old gate ignored onboarding, so the store, sweep and worker tests would each fail.
- `636643f7` changes `tail.rs` only inside its test module.

## Gates

I ran these in my own detached worktree at the pin.

| Command | Result |
| --- | --- |
| `npx vitest run` | 326 files, 3784 tests passed, exit 0 (load average about 24) |
| `~/.bun/bin/bunx tsc --noEmit` | exit 0 |
| `gitleaks detect --source .` | 3035 commits, no leaks, exit 0 |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | no leaks, exit 0. This did not cover untracked or ignored files in your tree. |
| `cargo test` | not run, as instructed |

## Findings

**1. The new onboarding wake is extra and untested**
File: `src-tauri/src/lib.rs`, `set_preference` (about line 2838)
Lens: Simplicity, Verification
Guideline: nothing beyond what was asked; new behaviour needs a check.
Why: The answer asked reading to wait, not to start at once. `start_scan` already wakes the thread after the scan, with the idle minute as a fallback. The extra wake starts a new install's full backfill alongside the first scan, which the comment near `finish_scan` says the hold is there to avoid. No test covers it.
Suggested action: drop `|| key == usage::store::ONBOARDING_KEY`, make the constant private, and update the related comments, `docs/telemetry.md`, `docs/ipc.md` entry 74, decisions round 4 and the worker test comment. An idle tick could still overlap a long first scan. If you keep the wake, use the constant in place of the `"onboarding_complete"` literal just below it.

**2. Half of the new worker test can pass without a sweep**
File: `src-tauri/tests/usage_worker_tests.rs`, `the_thread_counts_nothing_until_onboarding_is_finished_and_it_is_woken`
Lens: Verification
Guideline: a green control must be able to fail.
Why: It sleeps 2 s and asserts zero rows, which also holds if a loaded machine has not swept yet. The store and sweep tests still pin the gate deterministically.
Suggested action: assert the shut case with a direct `assert!(!tick(...))`, and keep the thread for the wake half.

**3. No screenshot of the new line**
File: `src/components/settings/DataSection.tsx`
Lens: Verification
Guideline: a UI outcome needs a frame from a running build.
Why: The commit itself says appearance is a screenshot's to show.
Suggested action: capture it before merge.

**4. Nit: one docs sentence is slightly too broad**
File: `docs/telemetry.md`, "When it reads"
Lens: Verification
Guideline: copy must be literally true.
Why: An older install that quit during onboarding has not "finished onboarding already". It is asked again, so nothing is lost.
Suggested action: add "if it had finished onboarding".

| # | Finding | Lens | Blocks push? |
| --- | --- | --- | --- |
| 1 | Extra, untested onboarding wake; backfill overlaps the first scan | Simplicity, Verification | No |
| 2 | Sleep-based negative assertion in the worker test | Verification | No |
| 3 | Screenshot of the new line owed | Verification | No (owed before merge) |
| 4 | Overbroad sentence in telemetry doc | Verification | No |

**Verdict: Ship**, subject to `cargo test`. Merging still waits on your recorded preconditions: checks, review, screenshots, speed tests and the probe.

## Cleanup refused

A permission check denied my cleanup command, which removed the two `node_modules` symlinks, ran `git worktree remove`, deleted the copy and then checked status. I did not retry or reshape it. Both of these should still exist:
- `/private/tmp/claude-501/-Users-karthik-Work-Labs-hanger-ai/cc187d36-824a-4450-bb7f-e8fdfaeb1d21/scratchpad/gate-8d3095ae`: my registered detached worktree. Its `node_modules` is a symlink into your worktree's `node_modules`.
- `/private/tmp/claude-501/-Users-karthik-Work-Labs-hanger-ai/cc187d36-824a-4450-bb7f-e8fdfaeb1d21/scratchpad/red-proof`: a plain copy used for the red proof, with the same kind of symlink.

Skipped or not checked: `cargo test`, ignored tests, the app, the probe and any session files. I did not save the report under `docs/reviews/` because this review was read-only.

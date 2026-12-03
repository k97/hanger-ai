# `--dev` scoped re-review, k97/usage-count, round 4 fixes

- Artifact: `git diff 8d3095ae..3e0d655b`
- Pinned ref: `3e0d655b`
- Reviewer: a fresh Code Reviewer subagent, read-only

The report below is the reviewer's, unedited.

---

## Scoped re-review: `8d3095ae..3e0d655b` (k97/usage-count)

**Verdict: Ship**, subject to `cargo test`, which I did not run. No blocking findings.

### (a) Earlier findings

1. **Extra onboarding wake: resolved.** `set_preference` in `src-tauri/src/lib.rs` now wakes only on `COUNTING_KEY`. `ONBOARDING_KEY` is private again, and its only users are in `usage/store.rs`. The `start_scan` comment is back to its text at `9164988c`, and `docs/telemetry.md`, `docs/ipc.md` entry 74, and the decisions round 4 file no longer say the wake exists.
2. **Sleep-based negative assertion: resolved.** `a_tick_counts_nothing_until_onboarding_is_finished` calls `tick` directly, with no thread or sleep.
3. **Screenshot:** outside this check, still owed.
4. **Overbroad updating-install sentence: resolved.** Both `docs/telemetry.md` and the decisions file now limit it to installs that had finished onboarding.

### (b) Anything broken or weakened

I found no doc sentence that these commits made false. The new timing claims match `worker::run`:
- A new install is read when the first scan finishes or within a minute. The 5 s spacing adds nothing after a 60 s idle timeout.
- A first scan longer than a minute always overlaps the read.

I found no reference to the old test name outside `docs/reviews`. By reading, the changed test's imports are still used and nothing outside `store.rs` needs the now-private constant.

Dropping the thread half of the old test loses no remaining behaviour, since onboarding no longer signals the thread. `a_woken_thread_with_counting_unset_counts_and_follows_appends` still covers a wake that reads.

### (c) Can the changed test still fail?

Yes, by reading (`src-tauri/tests/usage_worker_tests.rs`):

| Broken behaviour | Assertion that fails |
| --- | --- |
| `reading_allowed` ignores onboarding | the first `assert!(!tick(..))` |
| A shut gate keeps what an earlier sweep saw | `observed == []` |
| The gate never opens | the second `assert!(tick(..))` and the count of 1 |

This is not a red run. A planted mutation in a detached worktree would prove it once the build directory is free.

### New issues (none blocking)

- **Nit, older wording restored:** the comment above `wake_usage` in `start_scan` (`src-tauri/src/lib.rs`) says the hold exists "so the backfill does not compete with the startup scan". `docs/plans/2026-12-03-usage-slice1-decisions-4.md` now says correctly that the two do overlap when the idle minute runs out during a scan. The comment should claim less, for example that a wake or the idle minute starts the first sweep.
- **Housekeeping:** the round 4 gate worktree is still registered at `/private/tmp/claude-501/-Users-karthik-Work-Labs-hanger-ai/cc187d36-824a-4450-bb7f-e8fdfaeb1d21/scratchpad/gate-8d3095ae`. The committed round 4 report also includes local scratchpad paths. Some review docs already on `origin/main` match a search for local paths too, so check that before any push if it matters to you.

Skipped: `cargo test`, mutation runs, the app, the screenshot and any session files; I wrote nothing. The risk until `cargo test` passes is that "it compiles and the changed test passes" rests on reading alone.

# `--dev` re-review: k97/usage-unused-opencode

- Artifact: `git diff 38f55fd4 8edc847a -- . ':!docs/reviews'` (4 files, +128/−2)
- Pinned ref: `8edc847af1b5ec99fb2f48f640c0f70708cab49f`
- Prior review: `docs/reviews/2026-12-07-dev-k97-usage-unused-opencode.md` (**Trim first**, findings 1–5)
- Reviewer: independent (fresh `general-purpose` subagent, read-only in the shared checkout; tests and plants run in a detached worktree)

---

# `--dev` re-review of `k97/usage-unused-opencode`: Ship

**Pinned SHA:** `8edc847af1b5ec99fb2f48f640c0f70708cab49f`. The branch tip was still `8edc847a` when I finished.

**Artifact:** `git diff 38f55fd4 8edc847a -- . ':!docs/reviews'`, 4 files, +128/−2. I read every hunk.

The code passes, and both earlier blockers now meet the criteria the first review set for them. The merge still waits on Karthik's written sign-off on Task 9 Step 2. The plan itself says that step is open.

## What I ran

Everything ran in a detached worktree at `/tmp/gate-dev2-8edc847a`, which is now removed. Only the gitleaks git-mode rerun ran in the shared checkout, read-only.

| Check | Result |
|---|---|
| `cargo test --test usage_sweep_tests` | 46 passed, exit 0 |
| `cargo test --lib usage` | 10 passed, exit 0. Includes `opencodes_folder_is_watched_at_its_top_level_only` and the `-shm` test. |
| `npx vitest run` | 329 files, 3859 tests passed, exit 0 |
| `bunx tsc --noEmit` | exit 0 |
| `gitleaks detect --source .` | no leaks, exit 0 (rerun from the checkout with `${pipestatus[1]}`) |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | no leaks, exit 0 |
| Plant: `CALL_PARTS` back to plain `json_extract(...) IN` | `a_truncated_opencode_part_is_passed_over_and_the_rest_are_read` went red: left `(Written, NotReadable, Some(".../opencode.db"))`, right `(Written, Readable, None)`. Reverted by inverse edit; `git status` clean. |
| Plant: `json_valid(p.data) AND json_extract(...)` | All 8 OpenCode sweep tests green, so this form also works on bundled SQLite 3.45.0 today. |
| FSEvents probe, run from my scratchpad with notify's flags (`FileEvents \| NoDefer`) | See question 2 below. |

## Your two questions

**1. Is `CASE WHEN json_valid(..) THEN json_extract(..) END` safer than a plain `AND`?** Yes. My answer comes from the SQLite 3.45.0 source that `libsqlite3-sys` 0.28.0 bundles, not from a documented guarantee.
- **The `CASE` form:** its codegen (`case TK_CASE` in `sqlite3.c`) tests the WHEN and jumps past the THEN when it is false. So `json_extract` never runs on a row that fails `json_valid`.
- **The `AND` form:** SQLite splits the WHERE on `AND` into separate terms. The term loop in `codeOneLoopStart` codes index-covered terms first (`iLoop==1`), so the order is not fixed. If OpenCode, which owns that schema, ever added an expression index on `json_extract(data,'$.name')`, the order could flip.
- **In practice:** the `AND` form passes today, both in my plant and in a `sqlite3` CLI probe. The plain form raises "malformed JSON".
- **Side effect:** `json_valid` with one argument accepts strict JSON only, so a JSON5-only row would be skipped. OpenCode writes plain JSON, so this costs nothing.

**2. Does notify 6.1.1 honour `NonRecursive` on macOS?** Yes, by filtering in its own code rather than in the OS stream.
- **The source:** `RecommendedWatcher` is `FsEventWatcher` on macOS (`macos_fsevent` is a default feature). An FSEvents stream always covers the whole tree. `callback_impl` (`fsevent.rs:518-528`) then keeps an event only when the watch is recursive, the path is the root itself, or the path's parent is the root. Anything deeper never reaches `wakes()`.
- **The probe:** appending to `root/sub/f`, creating `root/sub/newN` and `mkdir root/sub/d2` each reported only the depth-2 path. None produced an event on `root/sub` itself. `root/top.db-wal` reported at depth 1. So `log/` and `snapshot/` churn is dropped, and `opencode.db-wal` still wakes Hanger, as it should.

## The five earlier findings

| # | Earlier finding | Status | Evidence |
|---|---|---|---|
| 1 | Task 9 exit evidence missing | **Answered**, but the merge waits on Karthik | The Results section pastes both store queries with their commands, before (14:49) and after (15:50). Asset counts are identical. `opencode\|skill 117`, `opencode\|agent 127` and Codex `mcp 6→65` are there. The screenshot exists locally (mtime 15:51) and I viewed it: "Skills 138", "Showing 146 of 949", and the note matches the Results text word for word. Step 2 is left open for Karthik, and the Results say so. Still missing: Step 1's third capture (`get_unused_assets` figures). Step 2 also ran at `38f55fd4`, not after the last commit (N3). |
| 2 | Wake rate never measured | **Answered**, by the plan's other branch | `37d73ad7` watches the OpenCode root non-recursively, which is the remedy Step 3b names, so its "before merging" condition no longer applies. Source and probe confirm it works (above). What remains: with OpenCode active, every `-wal` write still wakes a whole sweep, capped by `SETTLE` (1 s) and `SPACING` (5 s) at roughly 10–12 a minute. That is the same cap an active Claude Code session already hits. No real-machine cost per wake is recorded; `usage_perf.rs` holds only synthetic budgets (unchanged sweep of 1,600 files ≤ 50 ms). The 1.76 s CPU over 180 s sample was taken on the `38f55fd4` build with OpenCode idle (N2). |
| 3 | A malformed row makes OpenCode read as refused | **Answered** | `829b34c8` adds the `CASE` guard and a sweep test. My plant turned that test red with exactly the failure the first review described. |
| 4 | Plants not recorded | **Partly** | The plan now has a 14-row plant table. Every SHA resolves and all 14 test names exist at `8edc847a`. But it is copied from implementer reports that are not in the tree, and none of the bodies of `566f3ef0`, `02953c29`, `734f05a2` or `fd0d5c30` mentions a plant. `fd0d5c30` is a merge commit, which is an odd place to credit a plant. "The rest … went red on behaviour against stubs" is also unbacked. `verification.md` counts a description of a red as not evidence. Non-blocking, as before. |
| 5 | No multi-block zst fixture | **Answered**, by the live check the first review allowed | Codex `mcp 6→65` and `usage_source` `38\|0` (no archive skipped). No fixture was added. I cannot check the live figures from here. |

## New findings

**N1. A test comment now sits over the wrong test.**
- **File:** `src-tauri/src/usage/worker.rs`, test module, around lines 303-313.
- **Lens:** Surgical.
- **Guideline:** Touch only what the request needs, in the file's existing pattern (`coding-guardrails.md` §3).
- **Why:** The new test went in between the `-shm` comment ("Every read of a WAL database rewrites its `-shm` …") and the `-shm` test. That comment now heads `opencodes_folder_is_watched_at_its_top_level_only`, and `a_change_to_a_shm_file_alone_wakes_no_sweep` has lost it.
- **Suggested action:** Move the new test and its comment above the `-shm` comment, or below the `-shm` test.

**N2. Four claims in the Results section are wrong or misleading.**
- **File:** `docs/plans/2026-12-07-usage-unused-loosen-opencode.md`, Results.
- **Lens:** Verification.
- **Guideline:** `verification.md`: copy and claims must be literally true; a count you did not grep is a claim.
- **Why:**
  - "The window title was 'Hanger'": "Hanger" is the `<title>` in `index.html`. The dev window's title is "Hanger AI (dev)" (`dev_icon::window_title`). "Hanger" cannot tell dev from release; what actually shows the build is that the bridge exists only in dev.
  - "Counts both plan reviews read": both reviews give 117 skill calls, but only review 2 gives 127 subagent calls.
  - The 1.76 s / 180 s CPU sample overlaps the 15:51 captures, so it measured the `38f55fd4` build with the recursive watch, before `37d73ad7` (16:08). It sits under Step 3b without saying that.
  - "MCP servers 8" is below the fold in the capture, so it is a DOM read only.
- **Suggested action:** Correct the four sentences.

**N3. The Step 2 live proof ran before the last two production commits.**
- **File:** the same Results section, Step 2.
- **Lens:** Verification.
- **Guideline:** Plan Task 9 Step 2: "After the last commit".
- **Why:** It ran at `38f55fd4`, before `829b34c8` and `37d73ad7`. The Results disclose this, and it is harmless:
  - The sweep at `38f55fd4` succeeded, so every row in the read window was valid JSON. The `CASE` guard therefore drops none of them.
  - The watch change does not affect counts.
- **Suggested action:** Say this in one line. Optionally rerun `sweep_the_real_opencode_db` at the tip against the `VACUUM INTO` copy and expect 244 rows.

**N4. Step 4's gates are not recorded for the final tree.**
- **File:** the same Results section.
- **Lens:** Verification.
- **Why:** Nothing in the tree shows the four pinned gates run on `8edc847a`.
- **Suggested action:** My runs above are at `8edc847a` and can serve as that record, except the full `cargo test`, which I did not run.

## Outside the pinned diff

These do not block this gate. The controller already lists the first two for Karthik:
- On the All tab, Codex appears both as counted (servers) and as "can't see calls there" (skills).
- `writing-great-skills` is drawn as two rows. My view of the screenshot confirms it.

## Not checked

- The live store figures, the 14:49 and 15:50 times, the CPU sample and the release app running alongside. I can only check that they are consistent with the tree.
- The full `cargo test`.
- A real-machine cost per wake with OpenCode active.
- Whether the plants table matches the implementers' reports, which are not in the tree.
- A plant on `watch_mode`. The author recorded one in `37d73ad7`; I did not repeat it.
- `json_valid`'s behaviour on BLOB input in 3.45.0. OpenCode stores this column as text.

## Summary

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| E1 | Task 9 evidence now attached; Step 2 sign-off still Karthik's | Verification | No for push. The merge waits on his written close. |
| E2 | Watch narrowed instead of measured; works by source and probe; active-OpenCode cost per wake unmeasured but capped by `SPACING` | Verification | No |
| E3 | Malformed row fixed; my plant confirms the test | — | No |
| E4 | Plants table copied from reports not in the tree; no commit body records them | Verification | No |
| E5 | Multi-block decoding shown live, not by a fixture | Verification | No |
| N1 | `-shm` test comment now heads the new watch test | Surgical | No |
| N2 | Four Results claims wrong or misleading (window title, 127, CPU sample's build, off-frame figure) | Verification | No |
| N3 | Step 2 proof predates two production commits; harmless, should say so | Verification | No |
| N4 | Step 4 gates not recorded; my runs above are at `8edc847a` | Verification | No |

**Verdict: Ship.** Nothing blocks the push. Before merging, Karthik closes Task 9 Step 2 in writing, including the two UI observations. N1 and N2 are small fixes and can go in the same pass.

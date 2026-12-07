# `--dev` review: k97/usage-unused-opencode

- Artifact: `git diff main...38f55fd4 -- . ':!docs/reviews'` (31 files, 15 commits)
- Pinned ref: `38f55fd48c2a5d649a397e9c47b04d7d90ed6ccd`
- Reviewer: independent (fresh `general-purpose` subagent, read-only in the shared checkout; gates and plants run in a detached worktree)

---

# Stage gate `--dev` on `k97/usage-unused-opencode`: Trim first

**Pinned SHA:** `38f55fd48c2a5d649a397e9c47b04d7d90ed6ccd`. The branch tip is still that SHA. The diff is `git diff main...38f55fd4 -- . ':!docs/reviews'`: 31 files and 15 commits, all from this cycle. I read every hunk.

The code is sound and stays close to the plan. Two things block the push: the plan's Task 9 exit evidence isn't in the tree, and the OpenCode wake cost was never measured. There's also one non-blocking defect I confirmed with a plant: a single malformed OpenCode row stops all OpenCode counting.

## Gates I ran

I ran them in a detached worktree at the pinned SHA, with `node_modules` symlinked. Nothing ran in the shared checkout. The worktree and log are removed.

| Gate | Result |
|---|---|
| `npx vitest run` | 329 files, 3859 tests passed, exit 0 |
| `bunx tsc --noEmit` | exit 0 |
| `gitleaks detect --source .` | no leaks, exit 0 |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | no leaks, exit 0 |
| `cargo test --test usage_show_tests --test usage_sweep_tests --test usage_parse_tests` | 71, 45 and 21 passed, exit 0 |
| `cargo test --lib usage` | 9 passed, including `opencode::tests` and the `-shm` test |
| `cargo test --test usage_perf --no-run` | compiles, exit 0 |

I did not run the full `cargo test`. No integration test outside these files matches on `Engine::Codex`/`ClaudeCode` arms (`git grep` returned nothing).

## Plants I ran (worktree only, reverted)

| Plant | Result |
|---|---|
| `LOOKBACK_MS = 0` | Only `a_part_committed_late_with_an_older_stamp_is_read` went red (`left: ["toolu_a"]`, `right: ["toolu_a", "toolu_b"]`). |
| `Frames` stops after the first frame (`… \|\| self.dec.blocks_decoded() > 0`) | Only `a_multi_frame_codex_archive_is_read_whole` went red. |
| One tool row with truncated JSON `data`, inside the read window | `state=NotReadable`, `blocked=Some`, **0 events**: the valid row beside it was not stored either. |

## Findings

**1. Task 9's exit evidence is not in the tree.**
- **File:** `docs/plans/2026-12-07-usage-unused-loosen-opencode.md`, Task 9, Steps 1, 2 and 3b.
- **Lens:** Verification.
- **Guideline:** `verification.md` → Exit ("every exit criterion has evidence attached") and Human-gated steps. For a UI claim, only a screenshot from a running build counts.
- **Why:** Only the Step 3 timing is recorded, in the body of `38f55fd4`. These are missing from every commit and tracked file:
  - the before/after per-kind asset counts;
  - `usage_event` showing `opencode | skill` and `opencode | agent` rows, and Codex `mcp` above 6;
  - the Global › Unused screenshot with skill rows and the signed note.

  That live run is the only evidence the user's complaint (only MCP servers listed, no skills) is fixed. Every test is synthetic, and the note is only checked in happy-dom. I can't produce or check it from a read-only seat.
- **Suggested action:** The controller attaches the Step 1/2 captures and the screenshot, or Karthik accepts the gap in writing.

**2. The wake rate was never measured, and the 6.7 ms timing doesn't stand in for it.**
- **File:** `src-tauri/src/usage/tail.rs` → `roots` (the new OpenCode root) and `src-tauri/src/usage/worker.rs` → `add_watches` (recursive).
- **Lens:** Verification.
- **Guideline:** The plan's Task 9 Step 3b: "If that is over 5 % of a core, watch the OpenCode root non-recursively before merging."
- **Why:**
  - The OpenCode root holds `log/`, `snapshot/`, `worktree/`, `tool-output/`, `shell/` and `repos/` (a names-only `ls` on this Mac), and all of them are watched recursively.
  - `wakes()` drops `-shm`-only events. That stops Hanger waking itself, but not OpenCode's own writes to those folders.
  - Each wake runs a whole sweep: the Claude Code and Codex walks plus the OpenCode query.
  - The 6.7 ms "unchanged sweep" in `usage_perf.rs` sweeps the OpenCode root alone, so it doesn't measure a wake. Neither branch of the plan's 5 % rule has any evidence.
- **Suggested action:** Run Step 3b. If it is over budget, watch `opencode.db*` (or the root non-recursively) before merging.

**3. One malformed tool row makes OpenCode read as refused and stops all OpenCode counting.**
- **File:** `src-tauri/src/usage/opencode.rs` → `CALL_PARTS` (`json_extract` in the `WHERE`), and the `Err(_) =>` arm of `read_db`.
- **Lens:** Verification (an untested edge case).
- **Guideline:** Review Focus 2's principle: a problem with content or shape is never `NotReadable`, which Permissions shows as a refusal.
- **Why:**
  - SQLite's `json_extract` raises "malformed JSON" on bad input, so the whole query fails at `rows.next()?`.
  - `read_db` then reports `NotReadable` with `blocked` set, so Permissions shows a refusal.
  - The cursor never moves past the bad row, so every later sweep fails the same way.
  - The per-row `Err(BadLine)` skip in `read_parts` never sees this case.

  The plant above confirmed it. It is unlikely, since OpenCode writes the column itself.
- **Suggested action:** Add `json_valid(p.data) AND` before the `json_extract`, so a bad row is passed over. Add one sweep test with a truncated row.
- **Blocks push:** No (recommend fixing before merge).

**4. Most new tests have no recorded planted mutation.**
- **File:** commits `566f3ef0` (Task 3), `02953c29` (Task 4) and `734f05a2` (Task 5).
- **Lens:** Verification.
- **Guideline:** The plan's Global Constraints, "Commits": a test whose only red is a compile failure also gets one planted mutation.
- **Why:**
  - Recorded plants: `58aaf012` (two verdict tests), `3aa80080` (the empty-row note test) and `9b52c268` (the `-shm` test).
  - Not recorded: the seven parse tests, the twelve OpenCode sweep tests, the five OpenCode show tests and the eight zst tests. That includes the LOOKBACK plant Task 4 names explicitly.
  - My two plants above now cover `a_part_committed_late_with_an_older_stamp_is_read` and `a_multi_frame_codex_archive_is_read_whole`. The rest are unproven.
- **Suggested action:** Record a plant for the load-bearing ones, or accept the gap.

**5. No test fixture is a zstd frame with more than one block.**
- **File:** `src-tauri/tests/fixtures/usage/*.jsonl.zst` (231–298 B each).
- **Lens:** Verification.
- **Guideline:** `verification.md` warns against a fixture built from the type rather than the producer.
- **Why:**
  - Every fixture frame is one block, so `Frames`' block loop is never driven past one block.
  - Real archives here are one frame each, up to 9.01 MiB decompressed. That means many blocks.
  - Their windows are at most 2 MiB, far under ruzstd's 128 MiB `DEFAULT_MAX_WINDOW_SIZE`, so the window cap is not a risk (`zstd -lv` frame headers only).

  The Task 9 Step 2 check ("Codex mcp above 6") is the real-archive proof, and it is missing (finding 1).
- **Suggested action:** Add one fixture compressed with a small block size, or let the Step 2 live check cover it.

## Checked, no finding

- **The verdict in `show.rs`:** it matches the plan's five rules in order. `also` is built only for listed rows with an uncounted loader, engine names are deduplicated, and `total` gathers across kinds. The server loop calls `count_not_shown` earlier only because `name` is moved afterwards, which is a necessary change.
- **`opencode.rs`:**
  - Only the id, time, kind, name, session (hashed), folder and the parent flag leave a row; a test checks that `SECRET` does not leak.
  - The read transaction closes before any commit.
  - Every commit but the last writes the old cursor.
  - A lock leaves `Readable` with nothing committed, and the gate is asked before each commit.
  - Error classification is correct apart from finding 3.
- **`Frames`:** the ruzstd 0.9.1 source agrees with how it is used. `reset` reads the header before touching state, so a skippable frame leaves the decoder intact. `is_finished()` is true before the first frame. `read` drains everything once a frame is finished.
- **zst bookkeeping:** a batch mid-archive stores offset 0 and size −1, a finished archive stores the compressed size, a decode failure counts one skipped line and Codex stays `Readable`, and the plain twin wins.
- **`worker.rs` `wakes`:** the plan said `worker.rs` would not change, but this fixes a self-wake loop the change would otherwise cause. It is disclosed, and a mutation was recorded.
- **Copy:** `usageUncountedLoaders` (one, two and three-or-more engines) and the switch text match the signed strings exactly. No figure is drawn, and the no-frontend-counting guard passes.
- **Docs:** `docs/ipc.md` entry 79, `docs/scanning.md`, `docs/telemetry.md`, `README.md`, `THIRD-PARTY-NOTICES.md` and `.claude/DESIGN.md` agree with the code. A grep found no other engine-list claim that OpenCode makes false. README and `telemetry.md` also correct two sentences that had been false since slice 2; both files are on Task 6's list and the commit says so.
- **Simplicity and surgical:** no speculative abstraction, and no orphaned imports or functions. `collect_at` is the plan's own interface. The `unreachable!` arms are the plan's accepted shape.

## Not checked

- the claim in `docs/telemetry.md` that a read-only open creates the `-wal`/`-shm` sidecars (my probe was denied);
- the full `cargo test`;
- any live dev-app behaviour or screenshot;
- the real store's per-kind counts;
- the README tests region beyond `readme-sync.test.ts` passing (it did).

## Summary

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | Task 9 exit evidence missing: asset counts, OpenCode/Codex `usage_event` rows, Unused screenshot | Verification | **Yes** (until attached or Karthik accepts the gap in writing) |
| 2 | Wake rate (Step 3b) never measured; recursive watch over OpenCode's busy subfolders; 6.7 ms isn't a wake's cost | Verification | **Yes** (by the plan's own "before merging" rule) |
| 3 | A malformed `data` row → `NotReadable`, cursor stuck, zero OpenCode calls stored (confirmed by plant) | Verification | No (recommend `json_valid` guard and a test before merge) |
| 4 | Planted mutations not recorded for the Task 3–5 tests (two now covered by my plants) | Verification | No |
| 5 | No multi-block zst fixture; real archives are multi-block, window cap is safe | Verification | No |

**Verdict: Trim first.** In order: attach Task 9's live proof (finding 1), then measure the wake rate and narrow the watch if it is over budget (finding 2). Fix finding 3 in the same pass if possible.

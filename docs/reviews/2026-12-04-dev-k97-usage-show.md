# --dev review: k97/usage-show

- Artifact: `git diff 9f8972e2...346d0ccf -- . ':!docs/reviews'` (usage counting slice 2)
- Pinned ref: `346d0ccf`
- Reviewer: independent (fresh subagent)
- One MCP server name from the review machine is redacted below; the rest is as returned.

---

The verdict is **Trim first**. I found no code defect that blocks this branch. What blocks is evidence the owner made a merge condition (decisions rounds 6 and 7): screenshots of the tip, and two runs only he can do.

**Ref reviewed:** `9f8972e2...346d0ccf` (k97/usage-show), leaving out `docs/reviews/`. HEAD is still `346d0ccf`, the tree is clean, and nothing changed while I worked. The base `9f8972e2` is the tip of k97/usage-count, so the diff holds slice 2 only: 57 files, +8706/−187. The report was not saved under `docs/reviews/` because this run is read-only.

### Checks I ran on 346d0ccf

| Check | Exit | Result |
|---|---|---|
| `npx vitest run` (repo root) | 0 | 329 files, 3855 tests passed (load 7.1 to 16.8) |
| `bunx tsc --noEmit` | 0 | clean |
| `gitleaks detect --source .` | 0 | no leaks, 3094 commits |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | 0 | no leaks |
| `cargo test`, pinned run 1 (env guard and CARGO_TARGET_DIR as briefed) | 101 | red in `agent_runner_tests::a_body_that_stalls_after_its_headers_is_cut_at_the_request_bound_on_the_stream_path` ("waited 3.06s"), load 2.0 to 2.4 |
| `cargo test`, pinned run 2 | 101 | the same test red again, load about 2.8 |
| `cargo test`, pinned run 3 | 101 | red in `agent_dev_mock_tests::a_question_that_says_refuse_is_refused_on_every_provider` ("unreachable"), load 7.9, with syspolicyd at 89% CPU |
| `cargo test --no-fail-fast` (not the pinned form) | 101 | 2712 passed, 1 failed (`agent_run_tests::a_cancel_between_the_prose_and_the_call…`), 61 ignored, 131 binaries, load 2.7 to 5.2 |
| The three red files rerun alone | 0, 0, 0 | 11, 118 and 81 passed |
| `cargo test --release --test usage_perf -- --ignored --test-threads=1 over_200k_calls` (temp home; it excludes the two forbidden tests) | 0 | unused list 63.5 ms, server details 44.6 ms, repository card 105.6 ms; whole command path 66.6 / 60.4 / 105.3 ms; budget 300 ms |

The pinned `cargo test` never exited 0 on 346d0ccf. It stops at the first failing binary, so only the `--no-fail-fast` run covered every test. In that run every usage test passed, and the one red was in an agent test. The release speed binary was dated 11:26, after the last edit to `show.rs` at 11:08, and cargo did not rebuild it. So the figures should be of this source.

### Findings

```
File: docs/evidence/2026-12-04-usage-slice2/index.md (gitignored), Tasks 9 Step 5 and 11 Step 6
Lens: Verification
Guideline: verification.md - a UI outcome needs a frame from a running build of that tree; happy-dom cannot speak to geometry
Why: 7 frames exist, all dark, taken at 9e9f242a. Frames 01, 03 and 04 show the "Last call" row that 9cd06c74 later changed, and 08 shows the chip line that 476f769f rewrote, so no frame shows the tip. Both of those fixes rest on happy-dom tests only. Missing entirely: every light frame, the disabled View menu, MCP one row per registration, the Rules tab, the card row docked and in the popover, the repository card, the first launch before the first read, and all the progress frames.
Suggested action: once Karthik frees the screen (round 7), retake the full frame list from 346d0ccf, or from whatever tree merges.
```

```
File: docs/plans/2026-12-03-usage-slice2-show.md (Task 8 Steps 3-5); .superpowers/.../final-fix-speed-refused-command.sh
Lens: Verification
Guideline: owner's merge conditions (decisions, rounds 6 and 7)
Why: two runs are still open. The name probe has not run, so the strings Claude Code records for skill, plugin and MCP calls are unproven (the plan says matching is unproven until Task 8). The USAGE_PERF_DIR half of the speed run was refused by a permission check and is owed by Karthik.
Suggested action: Karthik runs both. Nothing to change in code.
```

```
File: src-tauri/tests/agent_runner_tests.rs, agent_run_tests.rs, agent_dev_mock_tests.rs (not in this diff)
Lens: Verification
Guideline: verification.md - a gate that goes red only under load is a finding, not a pass
Why: three pinned runs went red, in three different agent tests. Each passed alone, and `--stat` shows no agent_* file in the diff. agent_dev_mock_tests was not on the known-intermittent list I was given.
Suggested action: report it with the loads above; add agent_dev_mock_tests to the load-flaky list. Not caused by this branch.
```

```
File: src-tauri/src/usage/names.rs:21-24 (namespace)
Lens: Simplicity (correctness)
Guideline: global constraint - a doubtful match counts as used
Why: a character outside the BMP (an emoji) becomes one "_" here but two in Claude Code's server namespace, so a used server can be listed as unused. Recorded in findings.md as open.
Suggested action: before slice 3 deletes, emit `c.len_utf16()` underscores for such a character. It is a one-line change plus one test. It does not block slice 2, which deletes nothing.
```

```
File: src-tauri/src/usage/names.rs:53-60 (frontmatter)
Lens: Simplicity (correctness)
Guideline: Review Focus 1 - a skill a subagent preloads is never listed unused
Why: the file is split on the text "---", not on a "---" line, so a value holding "---" or bad YAML loses `skills:` and the current `name`. It follows the plan's own wording ("split on ---"), so this is a plan defect, not drift by the implementer. Recorded in findings.md.
Suggested action: split on lines before slice 3. It does not block slice 2.
```

```
File: docs/plans/2026-12-03-usage-prune-design.md:34
Lens: Surgical
Guideline: copy and docs must stay true of the rulings
Why: the slice 2 amendment still says an engine Hanger cannot read shows "not counted". Round 5 changed that to "No figure now" for an engine Hanger counts.
Suggested action: reword the clause.
```

```
File: src-tauri/src/usage/show.rs:64-66; src-tauri/src/lib.rs (get_asset_usage)
Lens: Simplicity
Guideline: no handling for cases that cannot occur; no duplicated plumbing
Why: `server_registrations` handles an unknown host that its own comment says discovery never yields. `get_asset_usage` repeats the Observed lookup that `usage_query` already does.
Suggested action: nit. Leave it, or route get_asset_usage through usage_query.
```

```
File: src-tauri/src/usage/worker.rs (snapshot)
Lens: Simplicity
Guideline: minimum work per tick
Why: every tick opens the store twice and runs `count(*)` over usage_event twice, even while the gate is shut. That is cheap today but grows with the table.
Suggested action: nit. Accept it, or compare MAX(rowid) instead.
```

```
File: src-tauri/tests/usage_show_tests.rs
Lens: Verification
Guideline: new behaviour gets a test
Why: no test makes a server "newer" through `first_seen`. I checked the units: scanner.rs:1328 writes first_seen in milliseconds, matching `since`, so the age comparison is right; the gap is only in coverage.
Suggested action: add one case: a server first seen 5 days ago lands in not_shown.newer.
```

```
File: src/components/McpServerDetail.test.tsx; docs/plans/2026-12-03-usage-slice2-decisions.md
Lens: Surgical (privacy)
Guideline: brief - flag private names and personal details in a public repo
Why: the test uses an MCP server name (redacted here) from this machine. It is already in 29 tracked files at the base, so this adds no new kind of exposure. The decisions file quotes Karthik's chat messages word for word and names Plannotator, which is already named in tracked docs.
Suggested action: nit, Karthik's call. No home paths or other personal details were found in the added lines.
```

### Other things checked
- **Existing tests were not weakened.** No `expect`, `assert`, `it(`, `#[test]` or `Duration` line was removed from any test file that existed before the slice.
- **Slice 1's sweep speeds still apply.** `tail.rs` and `worker.rs` are unchanged between 9e9f242a and 346d0ccf, so the sweep figures in the verify report were measured on this code. I did not rerun them myself.
- **The other asset kinds are untouched.** No scanner code is in the diff. The verify report's per-kind counts (a fixture scanned with the base and with 9e9f242a) are identical.
- **Strings match the signed tables.** I compared `usageCopy.ts` with the plan's "Strings" table plus the round 5 changes and found no mismatch.
- **Every figure comes from the backend.** No frontend code counts anything.

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | Screenshots of the tip missing or stale (7 dark frames from 9e9f242a; no light, progress or repository-card frames) | Verification | Yes (owner merge condition) |
| 2 | Name probe (Task 8) and USAGE_PERF_DIR speed run still owed by Karthik | Verification | Yes (owner merge condition) |
| 3 | Pinned `cargo test` red 3 of 3 under load, all in agent tests outside the diff; green alone | Verification | No (report it) |
| 4 | Server name with an emoji can be missed, so a used server can read as unused | Simplicity | No (fix before slice 3) |
| 5 | Frontmatter split on the text "---" can drop `skills:` preloads | Simplicity | No (fix before slice 3) |
| 6 | Design doc amendment still says "not counted" | Surgical | No |
| 7 | Unreachable fallback, and a repeated Observed lookup in `get_asset_usage` | Simplicity | No |
| 8 | Two `count(*)` queries on every worker tick | Simplicity | No |
| 9 | No test makes a server "newer" (units confirmed correct) | Verification | No |
| 10 | Owner's MCP server name in a test, already in the repo; quoted chat lines | Surgical | No |

**Verdict: Trim first.** Blocking, in order: findings 1 and 2. Both are evidence the owner made a merge condition; the code itself has no blocker. Karthik's word also stands that nothing is pushed.

**Not checked:** the new test files line by line (`usage_show_tests.rs`, `ProfilePane.unused.test.tsx`, `UsageSection.test.tsx`, `usage_name_probe.rs`), the bodies of `docs/ipc.md` entries 78–81, the full text of `.claude/DESIGN.md`, `docs/plans/2026-12-03-usage-slice2-naming.md`, and the design prototypes beyond their names and URLs. I did not run the app, and I did not run `generate_into_usage_perf_dir` or `sweep_usage_perf_dir`.

One thing to know: while I was looking for private names, one large search result was saved by the harness under `~/.claude/projects/…/tool-results/`. I did not open it.

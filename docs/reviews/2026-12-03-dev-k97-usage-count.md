# stage-gate --dev: usage slice 1 (branch k97/usage-count)

- **Artifact:** `git diff efc73d08...9c7b2619 -- . ':!docs/reviews'` in `/Users/karthik/Work/Labs/hanger-ai/.worktrees/usage-count`
- **Pinned ref:** `9c7b26193e79345fbf396a4a5e811fbaabdbaa94`. HEAD was re-checked after reading and had not moved; the worktree was clean.
- **Reviewer:** independent reviewer. I did not write this code. I made no edits, commits or checkouts.
- **Scope measured against:** the user's three requests, `docs/plans/2026-12-03-usage-slice1-count.md`, and the repo rules under `.claude/rules/`.
- **Range note (shared-checkout.md):** the range has 35 commits, including `2d03d20b Merge branch 'k97/usage-ui'`. It may hold more than one session's work. I inferred no authorship and review the diff as a whole.

## Summary

The code is sound and close to the plan. I found no code that needs trimming before push.

The parts that carry the risk are done carefully:

- **The read gate** (`usage/store.rs`). It is checked again inside `BEGIN IMMEDIATE`, before each root, before each file, and every 1 MB inside a file.
- **Clear.** It keeps a cutoff that never moves back, and it deletes with `secure_delete`.
- **Offsets** (`tail.rs`). An offset moves only past a newline. A line over 32 MB is not buffered. A file is opened with `O_NOFOLLOW | O_NONBLOCK` and read only when it is a regular file.
- **Crash reports.** A panic on the counting thread reaches Sentry without its message.

The tests aim at the plan's five review focuses. Several of them would visibly fail under mutation:

- The canary test asserts that rows exist, that `skipped >= 3`, and that at least one store file was scanned.
- The import test fails on the old copy-and-rename code in two ways: the other writer's commit is lost, and the import does not wait.

**Request 3, "fix the import", is answered directly** by `0c8691cb`, `5455b7a0` and `74c403d8`:

- `import_store` rewrites its three tables on the live store, in one `BEGIN IMMEDIATE` transaction with a 30 s busy timeout.
- It no longer copies the file without a lock and renames the copy over the store. That rename lost any write that landed in between, such as a Turn off, a Clear or a counting batch.
- The command runs `(async)`, and a text guard pins that.
- Confirm Import cannot be pressed twice.
- `docs/ipc.md` and `docs/roadmap.md` describe the new behaviour accurately.

What stops a plain Ship is evidence, not code:

- `cargo test` on 9c7b2619 had not finished when this gate ran.
- The plan's performance budget figures (Task 4 Step 5) could not be found anywhere.

## Findings

### 1

```
File: (gate) cargo test on 9c7b2619
Lens: Verification
Guideline: CLAUDE.md → Verification: the four gates. A gate result is valid only for the tree it ran on.
Why: The caller reports tsc, vitest and both gitleaks runs green on 9c7b2619. cargo test was still running, so this gate has not seen the gate that covers every Rust change here: the migration, the import, the scanner and the whole usage module.
Suggested action: Paste the cargo test exit code and summary for 9c7b2619, run from src-tauri/ with CLAUDE_CONFIG_DIR and CODEX_HOME unset. A red result, including a compile error in an #[ignore] test, reverses this verdict.
```

### 2

```
File: src-tauri/tests/usage_perf.rs (5 #[ignore] tests); plan Task 4 Step 5
Lens: Verification
Guideline: Plan Global Constraints "Budgets", and Task 4 Step 5: "Report all figures verbatim; a miss is reported, never loosened". verification.md → Exit.
Why: The budgets are exit criteria: backfill ≤30 s and ≤150 MB RSS, tail batch ≤25 ms, sweep ≤50 ms. I found no figure in any of the places I searched: the commit bodies, the tree at 9c7b2619, the main checkout's docs/evidence/2026-12-03-usage-slice1/, and the main checkout's .superpowers/ ledgers (grepped for usage_perf, RSS and --ignored; the one hit is an unrelated archive file). The worktree has no .superpowers/. The perf tests are #[ignore], so the cargo gate does not run them.
Suggested action: Run `cargo test --release --test usage_perf -- --ignored --nocapture --test-threads=1` and the `/usr/bin/time -l` RSS run on 9c7b2619. Paste the figures. If the coordinator already holds them for an earlier commit, say which one: the read loop changed after that (472e9a2f added the 1 MB gate check).
```

### 3 (non-blocking)

```
File: docs/evidence/2026-12-03-usage-slice1/ (main checkout, gitignored)
Lens: Verification
Guideline: shared-checkout.md: an evidence result is valid only for the tree it ran on. verifying-ui.md.
Why: The coordinator's live evidence exists and looks real. It was taken from a synthetic home under /private/tmp: the notice in light and dark, Data, Clear, Permissions in its off, unreadable, unscanned and blocked states, and per-kind counts that match for base, branch and final. But the folder does not say which commit each frame came from. The Permissions and Data frames are timestamped 19:51. That is before 472e9a2f, 091eb2c1 and 9c7b2619 (20:00 to 20:13), and 091eb2c1 changed which path the Session files row names and reveals. The notice frames (20:25) come after 91ec2271. I found no recorded check that the real store's mtime did not change (Task 10 Step 2), and no record of the planted `log::warn!` proof (Task 4 Step 4).
Suggested action: Note the commit for each frame. Recapture the Session files "Not readable" row on 9c7b2619, or name it as pinned by the backend tests only. Record the before and after mtime of the real store.
```

### 4 (non-blocking; owner-only, merge preconditions)

```
File: plan Task 1 (docs/spikes/2026-12-03-session-folder-permissions.md); Task 10 Step 5; .claude/rules/invariants.md
Lens: Verification
Guideline: verification.md → Human-gated steps.
Why: The spike's human run is absent. Its Step 6 says that if a prompt appears for ~/.claude or ~/.codex, the notice copy must be revisited, and the notice ships here without that answer. These owner steps are also open: the first real run, the TCC-denied state, and sign-off. invariants.md still says "version 8"; the plan keeps that edit for the owner. None of this is the coordinator's to close, and nothing claims it is closed.
Suggested action: Name these as merge preconditions in the handoff. Do not count them as done.
```

### 5 (non-blocking)

```
File: src-tauri/src/usage/tail.rs (Source.gate); src-tauri/src/usage/worker.rs (spawn_with)
Lens: Simplicity
Guideline: no indirection with one live value
Why: Both are seams that exist only for in-crate tests. Production passes only store::reading_allowed and tick. Each costs a few lines and is commented as a test seam.
Suggested action: Leave as is, or note them as test seams if a later pass trims.
```

### 6 (non-blocking)

```
File: src-tauri/src/usage/permissions.rs (refusal, blocks_repo, named_path) and src-tauri/src/scanner.rs (note_unread)
Lens: Simplicity
Guideline: minimum code
Why: The scan writes refusals as sentences (denial_warning), and permissions.rs parses those sentences back, including byte-sliced path extraction. The plan mandated sentence matching for the existing warnings. But `unread` and `unread_repos` are new fields that this diff writes, and they could carry (Denial, PathBuf) directly.
Suggested action: A follow-up could store structured refusals for the lines this diff produces. Not for this push.
```

### 7 (non-blocking)

```
File: src-tauri/src/usage/permissions.rs → repositories(); the evidence frame usage-11-permissions-blocked-light.png
Lens: Verification (copy truth, ui-copy.md)
Guideline: copy must be literally true of the code
Why: The repositories row does not tell a Unix EACCES apart from a macOS EPERM. A chmod-000 repo reads "Blocked" and offers System Settings, which cannot fix it. The engines row, from the same kind of denial, reads "Not readable" with Reveal. This follows the plan's table, and the plan names the action gap ("Spec coverage and gaps").
Suggested action: Raise it with the owner for slice 2. No change in this push.
```

### 8 (non-blocking, nit)

```
File: src-tauri/src/usage/store.rs → usage_state; src-tauri/tests/scanner_tests.rs → test_import_keeps_a_write_in_flight
Lens: Simplicity / Verification
Why: usage_state reads through open_writer: the name says writer, but it only sets the 30 s timeout. In the import test, the `waited` assertion would pass if the import thread had not been scheduled within 200 ms. The assertion that the preference survives is the one that carries the test, and it does carry it.
Suggested action: Optionally rename to open_store. No action needed on the test.
```

## Surgical lens: what was checked

- **The scanner and discover.rs instrumentation** (`4bce9a79`, `82d020ae`) touches shared asset machinery. Each replacement is the same syscall with its error kept: `exists() && is_dir()` became `fs::metadata().is_ok_and(is_dir)`, and `Path::is_file` became `fs::metadata` with the error kept. `nearest_that_answers` runs only after a refusal (`9c7b2619`). Per-kind counts and on-screen warnings are pinned by `usage_permission_tests.rs → a_refused_file_changes_no_warning_and_no_count`. The coordinator's evidence has base, branch and final per-kind counts that match on a synthetic home. That replaces the real-store capture shared-asset-machinery.md asks for, because the plan forbids running this branch under the real HOME. The substitution is justified.
- **`provenance.rs`.** `padded[..3]` became `padded.get(..3)?`, which is panic hardening on a function now fed untrusted session text. The plan asks for this.
- **`DataSection`.** The class constants are extracted because Clear became a second caller. The import confirm now stays up on failure, which is within request 3.
- **`DESIGN.md`.** The DisclosureBanner paragraph had to change, since "no production caller" stopped being true. `AI_KEYS_SECTION` moved to avoid an import cycle. `SettingsPane.onSection` moved into the shared props.
- No orphans were created, and no pre-existing dead code was deleted.

## Lens 3: plan verification steps as success criteria

| Step | State |
|---|---|
| T1 spike (owner human step) | Absent: owner precondition (finding 4) |
| T2–T6 red/green per task | Tests present and strong. Red-first is stated in some bodies (5455b7a0). 9c7b2619 says it has no red (refactor, disclosed) |
| T4 S4 planted log::warn! proof | Not recorded (finding 3) |
| T4 S5 perf budgets | Not found (**finding 2, blocking**) |
| T7–T9 S5 coordinator captures and store reads | Present in docs/evidence; commit not recorded per frame; partly before late commits (finding 3) |
| T10 S2 synthetic-home run, real store mtime unchanged | Run happened (frames show /private/tmp home); mtime record not found (finding 3) |
| T10 S3 per-kind counts, base vs branch | Present, identical (counts-base/branch/final.txt) |
| T10 S4 four gates | tsc, vitest, gitleaks green per caller; cargo test pending (**finding 1, blocking**) |
| Owner: first real run, TCC state, sign-off | Open, owner-only (finding 4) |

Public-repo hygiene: the fixtures hold only synthetic names (`demo-skill`, `demo`, `explorer`, `/work/demo`), and no token-shaped literals.

## Closing table

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | cargo test result on 9c7b2619 not seen | Verification | Yes |
| 2 | Perf budget figures (T4 S5) not found in commit bodies, the tree, docs/evidence or the .superpowers ledgers | Verification | Yes |
| 3 | Live evidence lacks a commit per frame; Permissions frames predate 091eb2c1; mtime and planted-guard proofs unrecorded | Verification | No |
| 4 | Spike, first real run, TCC state, invariants.md "version 8": owner preconditions | Verification | No (merge precondition) |
| 5 | `Source.gate` / `spawn_with` test seams with one live value | Simplicity | No |
| 6 | Refusals written as sentences, then parsed back | Simplicity | No |
| 7 | Repositories row reads "Blocked" plus System Settings for a Unix denial | Verification (copy) | No |
| 8 | `usage_state` via `open_writer`; weak `waited` assert | Simplicity / Verification | No |

## Verdict: **Trim first**

There is no code to trim. Two blocking items, both evidence:

1. Paste a green `cargo test` for 9c7b2619.
2. Paste the T4 S5 perf figures, run on this tree.

With both green and within budget, this is **Ship**. Findings 3 to 8 can travel as notes, and finding 4 stays a merge precondition for the owner.

## What I did not check

- I ran no cargo, vitest, tsc, gitleaks, build or app, as instructed. Verification was judged by reading.
- I did not run the perf tests, and I did not mutation-test any test. Red-ness is reasoned from the code, not observed.
- The test files were skimmed by test name and key assertions, not read hunk by hunk: `usage_parse_tests.rs`, `usage_store_tests.rs`, `usage_worker_tests.rs`, most of `usage_sweep_tests.rs` and `usage_permission_tests.rs`, and the four frontend test files. Production code, the migration, the import, the scanner and discover changes, lib.rs, and the docs were read in full.
- I viewed two of the evidence frames (usage-13, usage-11), not all of them.
- I did not verify the CodeBurn port against the clone, or the openai/codex shapes against their source.
- I did not check whether Sentry's panic integration calls `before_send` on the panicking thread in the installed sentry version. The test emulates that, and the hook depends on it.
- I read no real session file and no store.

# `--dev` review: k97/usage-unused-opencode, reword and rules delta

- Artifact: `git diff 8edc847a 88d6c6c6 -- . ':!docs/reviews'` (10 files, +88/−27)
- Pinned ref: `88d6c6c626dc9fe5e6a549d8494967bde47a9624`
- Prior review: `docs/reviews/2026-12-07-dev-k97-usage-unused-opencode-2.md` (**Ship**, N1–N4)
- Reviewer: independent (fresh `general-purpose` subagent, read-only in the shared checkout; tests and plants run in a detached worktree)

---

# `--dev` gate: `k97/usage-unused-opencode`, `8edc847a..88d6c6c6`. Verdict: Trim first

**Pinned SHA:** `88d6c6c626dc9fe5e6a549d8494967bde47a9624`. When I finished, `HEAD`, `main` and `k97/usage-unused-opencode` were all still at `88d6c6c6`, and the working tree was clean.

**Artifact:** `git diff 8edc847a 88d6c6c6 -- . ':!docs/reviews'`, 10 files, +88/−27. I read every hunk.

The N1 and N2 fixes are correct. The Codex rewording is true of what the backend sends. Two things should be fixed before the push:
- **Test gap:** the new per-kind logic has two branches that no test covers. I planted a defect in each and the tests stayed green.
- **False rule:** the new rules file says something the tree's own evidence contradicts.

## What I ran

Tests and plants ran in a detached worktree at `88d6c6c6`, which I have since removed.

| Check | Result |
|---|---|
| `npx vitest run` | 329 files, 3860 tests passed, exit 0 |
| `bunx tsc --noEmit` | exit 0 |
| `gitleaks detect --source .` (worktree) | no leaks, exit 0 |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | no leaks, exit 0, in the worktree and again read-only from the checkout root |
| `cargo test` | Skipped. The only Rust change moves a comment in `worker.rs`. |
| Plant P1: remove `.filter(([key]) => unusedKey === "total" \|\| unusedKey === key)` | **Survived**, 21/21 green |
| Plant P2: remove the `unusedEmpty \|\|` guard | Red: "leaves the uncounted engines out with no row under the line" |
| Plant P3: `unusedKindTabs` reduced to `[["skills","Skills"]]` | **Survived**, 21/21 green |

All plants were reverted by inverse edit, and `git status` was clean before I removed the worktree.

## The previous review's findings

- **N1 (`fb92865b`): fixed.** The `-shm` comment now sits over `a_change_to_a_shm_file_alone_wakes_no_sweep`, and the watch test keeps its own comment.
- **N2 (`54ac613e`): fixed.** All four claims are corrected: the window title, review 2's 127, the build the CPU sample measured, and the off-frame figure. The commit also covers N3 (Step 2 ran at `38f55fd4`) and N4 (gates recorded on `8edc847a`), and it relabels the plant table as a description rather than evidence (E4).

## The Codex note (`6bb25568`, `20bd2d36`): the copy is true

- **Is the new sentence true?** "Hanger doesn't count <kind> calls there" holds for every engine the backend puts in `also`. The `verdict` closure puts an engine there when `counts(e, of)` is false or when the engine is not one Hanger reads. `counts` (`show.rs:171-177`) has Codex counting servers only and OpenCode counting everything except servers.
- **Does per-kind `also` on All cover what `total.also` held?** Yes. `count_not_shown` pushes every listed verdict into both `tabs.total` and its own kind's tab. That includes servers (`show.rs` ~782, `Of::Server`). So `total.also` was exactly the union of the three per-kind entries.

## Findings

**1. Two branches of the new per-kind logic have no test**
- **File:** `src/components/ProfilePane.tsx:1348-1356`, `src/components/ProfilePane.unused.test.tsx:354-374`
- **Lens:** Verification
- **Guideline:** New behaviour with no test is a finding. "If the answer to 'what would make this fail?' is 'nothing', it is decoration" (`verification.md`).
- **Why:**
  - P1 survived, so nothing stops the Skills tab from also drawing the MCP-server or subagent note.
  - P3 survived, so nothing shows that All draws the servers and subagents notes, which DESIGN.md and the commit body both promise.
  - Every render fixture puts `also` on `skills` only. The commit's "Red first: three tests failed" covers the wording and the skills path, not the filter.
- **Suggested action:** add one test that sets `also` on `servers` only (for example OpenCode). Assert that the MCP-server note appears on All and is absent on the Skills tab. That one test kills both plants. Record the plant in the commit body, as the new `verification.md` clause asks.

**2. The new rule's zstd claim is false against the tree**
- **File:** `.claude/rules/engine-session-readers.md:14-15`, `CLAUDE.md:52-53`
- **Lens:** Verification
- **Guideline:** Claims in rules must be literally true. A count or claim you did not check is a claim, not a citation.
- **Why:** The rule says "Codex's `.jsonl.zst` files hold several" frames, and the CLAUDE.md index line says "zstd has many frames". Three sources in the tree say otherwise:
  - The plan's Results: "Real archives are single-frame and multi-block".
  - The first `--dev` review, finding 5: "Real archives here are one frame each".
  - `tail.rs`'s own comment: "Codex may append a frame".
- **Suggested action:** reword to "may hold several (Codex may append; `cat a.zst b.zst` is a valid archive)". In CLAUDE.md, say "a zstd archive can hold several frames".

**3. Smaller accuracy issues in the `--release` rules commit (`88d6c6c6`)**
- **File:** `.claude/rules/engine-session-readers.md:3-12`, `.claude/rules/verification.md:51-54`
- **Lens:** Verification
- **Guideline:** Claims in rules must be literally true.
- **Why:**
  - **"Each of these cost a fix round":** the frame loop was not a fix round. It went into the feature commit `734f05a2`, after plan review 2's N9.
  - **The `-shm` bullet:** it gives the non-recursive watch (`watch_mode`) as part of the `-shm` remedy. The `-shm` file sits at the root, so a non-recursive watch still sees it. Non-recursion was the remedy for `log/` and `snapshot/` churn (`worker.rs` test comment, first review finding 2).
  - **"Raises 'malformed JSON' for every row":** one bad row aborts the whole statement, which is what the bullet's own heading says.
  - **`verification.md`'s "flagged by both `--dev` reviews":** at `38f55fd4` there was no plants table (`grep -c` gives 0). The first review flagged that plants were missing; only the re-review flagged the copied table.
- **Suggested action:** fix the four phrases.

**4. The diff leaves `tabs.total.also` unread**
- **File:** `src-tauri/src/usage/show.rs:704-711`, `src/types/usage.ts:102`, `docs/ipc.md:1553`
- **Lens:** Surgical
- **Guideline:** Orphans created by the diff are findings.
- **Why:** After this diff, nothing in `src/` or `src-tauri/src` reads `total.also`. The backend still builds it, ipc.md still documents it ("`total` gathers both over all three kinds"), and the type still carries it.
- **Suggested action:** either note in ipc.md that the pane reads the per-kind entries and keeps `total.also` for the contract, or stop building it for `total`. Not blocking.

**5. A commit landed with the full suite red**
- **File:** `6bb25568` (`src/components/ProfilePane.tsx` comment)
- **Lens:** Verification
- **Guideline:** Run the pinned gates before committing; a figure from any other invocation is not a gate result (`CLAUDE.md` → Verification).
- **Why:** `6bb25568` put "Codex" in a `src/components` comment, which fails `no-hardcoded-engine-copy`. Its body reports "21/21", which is that one file only. `20bd2d36` fixed it, and `88d6c6c6` turned it into a rule. The tip is green.
- **Suggested action:** none for the tree. Say it in the report.

**6. The new string has not been checked in the app or signed off**
- **File:** `src/utils/usageCopy.ts:121-131`, plan Task 9 Step 2
- **Lens:** Verification
- **Guideline:** `ui-copy.md`: his wording is direction, not the string; every string gets a `/humanizer` pass. `verification.md`: happy-dom says nothing about the screen.
- **Why:**
  - **Capture:** the only capture shows the old wording. The new line has been seen only in happy-dom.
  - **Sign-off:** "Reworded on Karthik's word" approves a reword, not this exact string. I found no trace of a `/humanizer` pass.
  - **Repetition:** on All, an engine Hanger counts for no kind (such as Gemini CLI) can now produce two or three near-identical sentences.
- **Suggested action:** fold all three into Karthik's still-open Step 2 close.

**7. DESIGN.md wrap**
- **File:** `.claude/DESIGN.md:1052`
- **Lens:** Surgical
- **Guideline:** No style drift.
- **Why:** The hunk leaves one line far past the file's wrap width.
- **Suggested action:** rewrap.

## Not checked

- `cargo test`: skipped, because the only Rust change is a comment move.
- The plan's Step 4 figures (`cargo test` 2757 passed; vitest run 1's failure under load). I did not rerun them.
- Whether `/humanizer` was run on the new string.
- The live-store figures quoted in the plan.

## Summary

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | Per-tab filter and All's servers/subagents notes untested (plants P1 and P3 survived) | Verification | **Yes**: one test |
| 2 | Rule and CLAUDE.md say Codex archives hold several frames; the tree says single-frame | Verification | **Yes**: a two-line fix |
| 3 | Rules commit: "fix round", `-shm` remedy, "every row", "both reviews" | Verification | No |
| 4 | `tabs.total.also` is now unread but still built and documented | Surgical | No |
| 5 | `6bb25568` committed with the full suite red; fixed in `20bd2d36` | Verification | No |
| 6 | New wording not captured in the app, not shown to Karthik, no `/humanizer` trace | Verification | No for push; part of Step 2's close |
| 7 | DESIGN.md over-long line | Surgical | No |

**Verdict: Trim first.** Findings 1 and 2 are a few minutes each. The rest can go in the same pass or be recorded. Karthik's written close of Task 9 Step 2 still gates the merge.

I did not run the full `cargo test` or check any figure in the running app. The branch is already on local `main`, so these fixes land on `main` before the push.

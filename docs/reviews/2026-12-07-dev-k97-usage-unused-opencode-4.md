# `--dev` re-check: k97/usage-unused-opencode, fixes for review 3

- Artifact: `git diff 88d6c6c6 175dd6ce -- . ':!docs/reviews'` (commits `496e8cfd` test, `175dd6ce` docs)
- Pinned ref: `175dd6cedb7533f137af9f760f92f26a781849c1`
- Prior review: `docs/reviews/2026-12-07-dev-k97-usage-unused-opencode-3.md` (**Trim first**, findings 1–7)
- Reviewer: independent (the same `general-purpose` subagent as review 3, resumed; read-only in the shared checkout; plants run in a detached worktree)

---

# `--dev` re-check: `88d6c6c6..175dd6ce`. Verdict: Ship

**Pinned SHA:** `175dd6cedb7533f137af9f760f92f26a781849c1`. When I finished, `HEAD` and `k97/usage-unused-opencode` were both still at `175dd6ce` and the tree was clean. **Local `main` is at `88d6c6c6`, not `175dd6ce` as your message said**, so it has not taken these two commits yet.

I read both commits in the delta: `496e8cfd` (test) and `175dd6ce` (docs).

## (1) The new test kills P1 and P3: confirmed

I planted each defect alone in a detached worktree at `175dd6ce`, reverted each by inverse edit, then removed the worktree.

| Plant | Result |
|---|---|
| None (baseline) | 22/22 pass |
| P1: per-tab `.filter(...)` replaced by `() => true` | Red: "draws a kind's note on All and on that kind's tab only" |
| P3: `unusedKindTabs` cut to skills only | Red: same test |
| Extra: only the servers entry removed | Red: same test |

The full suite passes: `npx vitest run` gives 329 files and 3861 tests, exit 0, and `bunx tsc --noEmit` exits 0. I skipped `cargo test` and gitleaks because the delta is one test file plus docs.

## (2) The earlier findings

| # | Status | Evidence |
|---|---|---|
| 2 | Fixed, and true | The rule now says "The archives here were one frame each, but a `.zst` may hold several (Codex may append one…)". That matches the plan's Results, the first review's finding 5 and `tail.rs`'s comment. The CLAUDE.md line now reads "can hold several frames". |
| 3 | Fixed, and true | "Came up building" replaces "cost a fix round". The `-shm` remedy and the non-recursive watch are now separate sentences, with `log/` and `snapshot/` named as the watch's reason. "Aborts the statement on the first bad row" is correct. `verification.md` now credits the copied table to the re-review and says the first review found no plants recorded. |
| 4 | Fixed, and true | ipc.md now says the pane reads the three kinds' entries and `total.also` "stays in the reply unread". That is accurate: nothing in `src/` or `src-tauri/src` reads it. |
| 7 | **Not fixed** | The over-long line moved instead of being rewrapped. `.claude/DESIGN.md:1053` is still 136 characters in a paragraph wrapped at about 76. |

The test's comment, "OpenCode counts skills and subagents, not MCP servers", matches `show.rs` → `counts`.

## Summary

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | P1 and P3 now each go red | Verification | No (fixed) |
| 2 | zstd claim corrected | Verification | No (fixed) |
| 3 | Rules wording corrected | Verification | No (fixed) |
| 4 | `total.also` documented as unread | Surgical | No (fixed) |
| 7 | DESIGN.md line still over-long (1053, 136 characters) | Surgical | No |
| new | On All, the subagents entry alone is still untested: dropping only `["subagents", "Subagents"]` would likely stay green | Verification | No |

**Verdict: Ship.** Fast-forward local `main` to `175dd6ce` before pushing; it is still at `88d6c6c6`. Karthik's written close of Task 9 Step 2 still gates the merge, including the new wording being seen in the running app.

I did not plant the subagents-only case, so "likely stays green" is reasoning, not a run.

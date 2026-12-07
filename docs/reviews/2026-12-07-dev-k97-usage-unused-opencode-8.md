# `--dev` second re-check: k97/usage-unused-opencode, middle cut and folder-chip width

- Artifact: `git diff 4f592e42 a741f82c` (commit `a741f82c` fix(global); `fbf8698a` adds only review 7's report)
- Pinned ref: `a741f82cd715b1d2774777ab271b51e575c37525`
- Prior review: `docs/reviews/2026-12-07-dev-k97-usage-unused-opencode-7.md` (**Trim first**, findings A and B)
- Reviewer: independent (the same `general-purpose` subagent as reviews 6 and 7, resumed; read-only in the shared checkout; plants run in a detached worktree)

---

# `--dev` second re-check: `git diff 4f592e42 a741f82c` on `k97/usage-unused-opencode`, pinned at `a741f82cd715b1d2774777ab271b51e575c37525`

**Verdict: Ship.** Finding A is fixed, B's wording is true, server chips are unchanged, and both gates pass.

The next commit, `fbf8698a7526905a24a19dfe42cdaccc5983308d`, only adds `docs/reviews/…-7.md`. I read the a741f82c commit body and every hunk of the delta. I ran everything in a detached worktree under the scratchpad and removed it afterwards: `git worktree list` shows none left, and `git status` in the checkout is clean.

## What I ran
| Command | Result |
|---|---|
| `npx vitest run` (worktree root) | exit 0, 329 files, 3873 tests passed |
| `bunx tsc --noEmit` | exit 0 |
| `cargo test` | not run; nothing under `src-tauri/` changed |
| gitleaks | not run; not asked for |

I called `sameNameFolders` directly on the pinned tree with these inputs:

| Copies | Labels |
|---|---|
| `writing-great-skills`, `writing-great-skills copy` (same folder) | `writ…ills`, `writ…copy` (different: A is fixed) |
| `x`, `synced/73ef0845-aaaa/x`, `synced/73ef0845-bbbb/x` | `skills`, `skills/synced/73ef…aaaa`, `skills/synced/73ef…bbbb` (different; the old finding 4 case is fixed too) |
| `… copy`, `… copy 2` | `writ…copy`, `writ…py 2` (different) |
| `writing-great-skills`, `writing-good-skills` (same folder) | `writ…ills`, `writ…ills` (same; a residual case, already recorded in known-debt) |

I also checked the chip width and the capture:
- `ProfilePane.tsx:1496` is the only place that passes `chipTitle`, and only for a folder chip.
- The other `ListRow` users (`NotLoadedGroup`, `RepoPane`, `KeptSkillsGroup`, `DesignSystemPane`, `AgentReference`) pass none, so their chips, servers included, keep `max-w-40`.
- I viewed `docs/evidence/2026-12-07-same-name-labels/built-B2.png`: `skills/synced/73ef…be05` is drawn whole, and the `writing-great-skills` name is not squeezed.

## Plants
Each was reverted by inverse edit, and the worktree was clean before I removed it.

| # | Mutation | Result |
|---|---|---|
| P11 | Keep the last three characters instead of four (`seg.slice(-3)`) | Red: 4 tests, including "keeps the end of a long name…" and Global's "tells two skills of one name apart…" |
| P12 | Every chip widens to 240px (`chipTitle ? "max-w-60" : "max-w-60"`) | Red: ListRow "lets a folder chip widen to 240px…", through its transport half |

So the new label test can fail, and the width test catches a server chip widening.

## Findings

**A.** Fixed. A long name is now cut to its first and last four characters, so a copy beside its original keeps its own suffix.

**B.** Fixed. DESIGN.md now says "when two copies share a folder, every copy's label runs to its own folder". The code does exactly that: a shared folder always makes the folder labels tie, which triggers the fallback. The paragraph also names the first-and-last-four cut and `max-w-60`, and its examples (`73ef…be05`, `synced/0123…cdef/x`) match the code and the tests. The known-debt sentence ("two long folder names that differ only in the middle share a chip") is true; my `writing-good-skills` probe is that case.

**C.**
File: `src/components/ListRow.test.tsx` (the width test)
Lens: Verification
Guideline: happy-dom lays nothing out, so it can't prove geometry.
Why: the test checks a class name only. It says so in its own title, and the commit body carries dev-app measurements of the real widths.
Suggested action: none. Nit.

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| A | Long-named same-folder copies tied | Verification | No, fixed |
| B | DESIGN.md understated when the longer label applies | Verification | No, fixed |
| C | Width test is a class check only; geometry comes from the dev app | Verification | No (nit) |

**Verdict: Ship.**

Not checked: I did not drive the live app (pid 19438), so I have only the one capture and none at narrower window widths. cargo and gitleaks were not rerun on this delta. One known case remains: two same-name folders whose long names differ only in the middle still share a chip. It is recorded in known-debt and was not part of A.

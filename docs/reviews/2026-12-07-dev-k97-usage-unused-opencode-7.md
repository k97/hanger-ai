# `--dev` re-check: k97/usage-unused-opencode, the fix for review 6 finding 1

- Artifact: `git diff 8c9023d1 4f592e42` (commit `4f592e42` fix(global); `8c9023d1` is review 6's report)
- Pinned ref: `4f592e42fd8498a5b0a88e5cb03972964514dc00`
- Prior review: `docs/reviews/2026-12-07-dev-k97-usage-unused-opencode-6.md` (**Trim first**, finding 1)
- Reviewer: independent (the same `general-purpose` subagent as review 6, resumed; read-only in the shared checkout; plants run in a detached worktree)

---

# `--dev` re-check of the delta 8c9023d1..4f592e42 on `k97/usage-unused-opencode`, pinned at `4f592e42fd8498a5b0a88e5cb03972964514dc00`

**Verdict: Trim first.** Finding 1 is only half fixed. Two copies in one folder now get different labels when their folder names are 12 characters or shorter. A longer name is cut to its first four characters, so a copy and its duplicate still get the same chip. The skill from the original report is one of those names.

I ran everything in a detached worktree under the scratchpad, then removed it. `git worktree list` shows none left, and `git status` in the checkout is clean. The stray `src-tauri/target-review-unused/` is gone. I read the 4f592e42 commit body and every hunk of the delta, leaving out `docs/reviews/`.

## What I ran
| Command | Result |
|---|---|
| `npx vitest run` (worktree root) | exit 0, 329 files, 3871 tests passed |
| `bunx tsc --noEmit` | exit 0 |
| `cargo test` | not run: nothing under `src-tauri/` changed in the delta |
| gitleaks | not rerun, not asked for |

I also called `sameNameFolders` directly on the pinned tree with a few inputs:

| Copies | Labels |
|---|---|
| `/S/skills/a`, `/S/skills/b` (my original probe) | `a`, `b` |
| `/S/skills/foo`, `/S/skills/foo copy`, `/S/skills/foo copy 2` | `foo`, `foo copy`, `foo copy 2` |
| `/S/skills/a/x`, `/S/skills/a/y`, `/S/other/z` | `skills/a/x`, `skills/a/y`, `other/z` |
| `/S/skills/writing-great-skills`, `/S/skills/writing-great-skills copy` | `writ…`, `writ…` (the same) |
| `/S/skills/x`, `…/synced/73ef0845-aaaa/x`, `…/synced/73ef0845-bbbb/x` | `x`, `synced/73ef…/x`, `synced/73ef…/x` (the last two the same) |

In the real store, read-only: 432 of the 595 global skill folder names are longer than 12 characters. That shows long names exist here; it says nothing about how common they are on other machines.

## Plants
Each was reverted by inverse edit, and the worktree was clean before I removed it.

| # | Mutation | Result |
|---|---|---|
| P7 | Off-by-one in the tie check: `new Set(byParent).size < paths.length - 1` | Red: "labels copies that share a parent by their own folder names" (1 failed, 23 passed) |
| P8 | Fallback paths without the trailing `/`: `belowShared(paths.map((p) => p))` | Red: the same test (1 failed, 23 passed) |

The new test can fail, both for the tie check and for the fallback's path shape. Nothing tests a long-named copy in the same folder.

## Status of the review 6 findings
1. **Finding 1 is fixed only for names of 12 characters or fewer.** For those, the code matches the new DESIGN.md wording ("the copy's own folder (`x`, `x copy`)"). For longer names the fallback still cuts the copy's own folder to four characters, which gives the result in finding A below.
2. **Finding 3 is handled.** The `kind === "skill"` guard is gone. The map's keys are only global skill paths, and no other row kind has a matching path.
3. **Finding 4 is handled as recorded debt.** known-debt.md now says folders whose long names start with the same four characters share a chip and are told apart only by the hover path. That sentence is literally true, and it also covers finding A. The commit body, though, presents finding 4 as the unlikely random-ID-bucket case.

## Findings

**A.**
File: `src/utils/listRowCopy.ts`, `belowShared` (the 12-character cut, now also applied on the same-folder fallback)
Lens: Verification
Guideline: The fix has to remove the defect it was raised for: same-folder copies drawing identical rows.
Why: The fallback cuts the copy's own folder name the same way as a random ID. A Finder duplicate or a renamed copy keeps the original's opening characters, so any name over 12 characters still ties (`writ…`, `writ…`). The reported skill `writing-great-skills` is 20 characters. The tests and the commit body only use short names (`x`, `x copy`), so the most likely real case is not covered.
Suggested action: never cut the last part of the label (the copy's own folder) and let the chip's existing `max-w-40 truncate` handle width, or cut from the middle. Add a long-name test in the same folder. Check in the app that a suffix like " copy" still shows inside 160px; if it doesn't, the cut has to keep the end of the name. How the label looks is Karthik's call.

**B.**
File: `.claude/DESIGN.md:930`
Lens: Verification
Guideline: The docs must be literally true of the code.
Why: When any two copies in a group share a folder, every copy in the group switches to the longer label, including copies in other folders. In the new test, the synced copy reads `synced/0123…/x` where it would otherwise read `skills/synced/0123…`. DESIGN.md says only the copies in one folder change. It also doesn't mention the 12-character cut on the copy's own folder.
Suggested action: one clause in DESIGN.md: "when two copies share a folder, every copy's label runs to its own folder".

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| A | Same-folder copies with names over 12 characters still get identical chips (`writ…`), which is finding 1 again | Verification | **Yes** |
| B | DESIGN.md understates when the longer label applies | Verification | No |

**Verdict: Trim first.** Fix A, or get Karthik's explicit acceptance that long-named copies in one folder stay tied, since known-debt already records it. Then push. B can go in with that fix.

Not checked: the live app, and whether a long label plus the " copy" suffix fits within `max-w-40`. cargo and gitleaks were not rerun.

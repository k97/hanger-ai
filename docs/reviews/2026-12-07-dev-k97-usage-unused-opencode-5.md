# `--dev` review: k97/usage-unused-opencode, the Unused line folded into a banner

- Artifact: `git diff 56f47cb0 bcffe004 -- . ':!docs/reviews'` (commits `0965cc17` docs(plan), `bcffe004` feat)
- Pinned ref: `bcffe004c2046b41b4a8ad3b68f746423fa08560`
- Reviewer: independent (fresh `general-purpose` subagent, read-only in the shared checkout; gates and plants run in a detached worktree)

---

# `--dev` gate: `56f47cb0..bcffe004`, excluding `docs/reviews`

**Verdict: Ship.** All four findings are small and none blocks the push. All four gates passed and the new tests fail when the code is broken.

- **Pinned SHA:** `bcffe004c2046b41b4a8ad3b68f746423fa08560`. The branch tip `k97/usage-unused-opencode` was still that SHA when I finished.
- **Base:** `56f47cb0`, which matches `origin/main`.
- **Where I ran things:** a detached worktree in my scratch dir, now removed. Nothing in the shared checkout was edited, staged or built.

## Trace to the requests
- **"step 2 closed, note reads fine"**: the plan's Step 2 box is ticked and a dated close paragraph quotes him word for word. It keeps the untraced `writing-great-skills` duplicate out of the close. It is in its own `docs(plan)` commit.
- **"lets move this to a collapsible banner of sorts if needed"**: `ProfilePane.tsx` now uses the existing `DisclosureBanner`. The counted-engines sentence is the header; what was left out and the per-kind notes fold under it. It is a plain `captionClass` line when there is nothing to fold, and it starts closed.
- **`unusedLine`** now returns `{ counted, leftOut }`. `ProfilePane.tsx` is its only production caller.
- **Nothing extra:** no new component, no new prop and no new strings. `wrap` already existed (`ad994210`). No hunk is unrelated to the requests.

## Verification
All gates ran in the worktree at `bcffe004`:

| Command | Exit | Result |
|---|---|---|
| `npx vitest run` | 0 | 329 files, 3863 tests passed |
| `bunx tsc --noEmit` | 0 | clean |
| `gitleaks detect --source .` | 0 | no leaks found |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | 0 | no leaks found |

**Skipped: `cargo test`.** The diff touches nothing under `src-tauri/`.

**Planted mutations** (run against `ProfilePane.unused.test.tsx`, each reverted by inverse edit, worktree clean afterwards):

| Plant | Result |
|---|---|
| Add `defaultOpen` to the banner | 1 fails: "folds what was left out … closed at first" |
| Never fold (`{false ? (`) | 6 fail: the five rewritten line/note tests plus the closed-at-first test |
| Fold even with nothing to fold (`unusedLines?.counted ? (`) | 1 fails: "draws the counted sentence as a plain line with nothing to fold under it" |

- **No row drawn:** the case where only "Not shown: …" shows as a plain line stays pinned by the existing "claims no absence…" test (`getByText(leftOut)` would miss text inside a closed banner).
- **Red first:** the tests landed in the same commit as the code, so there is no red run. The plants above are the recovery `verification.md` allows.
- **DESIGN.md:** the new paragraph (lines 1046–1058) is literally true of the code. That covers the `info` variant, closed at first, `counted` as the header, the fold order (`leftOut`, then the per-kind notes), the plain line, the no-row case and no line on Rules/Agents.

## Findings

```
File: src/components/ProfilePane.tsx:1561-1563
Lens: Simplicity
Guideline: minimum code; a reader should get it at a glance
Why: `unusedLines?.counted || unusedMore` is written twice, once as the guard and once as the content, in a nested ternary.
Suggested action: hoist `const unusedPlain = unusedLines?.counted || unusedMore;` and render `unusedPlain && <p …>{unusedPlain}</p>`.
```

```
File: src/components/ProfilePane.tsx:1345-1346
Lens: Surgical
Guideline: comments move with the code they describe (coding-guardrails §3)
Why: "The uncounted engines follow only with a row drawn" now sits above `unusedLines`, whose `!unusedEmpty` controls the counted sentence. The uncounted-engines check is the `unusedEmpty ||` branch inside `unusedMore` (line 1352).
Suggested action: move the comment onto the `unusedEmpty ||` line, or reword it to cover what `!unusedEmpty` controls here.
```

```
File: docs/plans/2026-12-07-usage-unused-loosen-opencode.md:371
Lens: Verification
Guideline: a human-gated close records only what his message holds (verification.md, Human-gated steps)
Why: "He looked at the dev app built from `56f47cb0`" is not in his quoted words and nothing in the tree backs it. (`56f47cb0` does contain the kind note from `496e8cfd`, so it is plausible.)
Suggested action: drop the build claim, or say where it comes from.
```

```
File: src/components/ProfilePane.tsx:1554-1558
Lens: Verification
Guideline: happy-dom proves nothing about geometry; UI outcomes need a screenshot from the running build (verification.md, verifying-ui.md)
Why: the line was a 12px caption; it is now a bordered banner with p-3 padding, a medium-weight text-small header, two icons and a wrapping summary under the chip row. How that sits beside the chip row (padding inside the `px-2.5 pt-2` wrapper, wrap width, both themes) cannot be proven here.
Suggested action: one dev-app capture of Global › Unused in 30 days, closed and open, filtered by the dev pid with the theme named, before Karthik closes the change.
```

Seen but not filed: the banner stays at the same place in the tree when you switch tabs, so if it is open on All it stays open on Skills. The user did not specify this and no test covers it. It seems reasonable.

Also not part of this diff: the `DisclosureBanner` entry in DESIGN.md (line 3470) does not list the `wrap` prop. That gap dates from `ad994210`.

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | The plain-line expression is written twice in a nested ternary | Simplicity | No |
| 2 | The uncounted-engines comment now sits on the wrong line | Surgical | No |
| 3 | The plan's close names a build that is not in Karthik's quoted words | Verification | No |
| 4 | The banner's layout next to the chip row is not shown in any screenshot | Verification | No (owed before Karthik closes it) |

I did not run `cargo test` or take any screenshot. The one thing still open is #4: only a dev-app capture shows how the banner looks under the chip row.

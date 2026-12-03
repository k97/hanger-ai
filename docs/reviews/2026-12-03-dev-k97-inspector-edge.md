# `--dev` review, k97/inspector-edge

- Artifact: `git diff efc73d08..5812920a`, excluding `docs/reviews`
- Pinned ref: `5812920a`
- Reviewer: a fresh Code Reviewer subagent, read-only, given the request, the diff, the verification section and the gate reference

The report below is the reviewer's, unedited.

---

## Gate 2: diff review of `efc73d08..5812920a`

**Pinned ref:** `5812920acd1f3997fb8e1a547ec4e98a59d28793` (k97/inspector-edge), excluding `docs/reviews`. I read every hunk. Your follow-up edits that appeared during the review are not covered.

The diff matches the request as worded, though I did not have the screenshots. The inspector loses its left border and corners beside `<main>`, and in WebKit its sheet starts exactly 16px before `<main>`'s right edge. It is small, `asideLeads` leaves no orphan, and DESIGN.md and the comments moved with it. One interaction regression needs fixing first.

### Gates

I ran these on the clean tree at 5812920a. They finished before the first follow-up edit (22:18:39), so I did not need a scratch worktree.

| Check | Result |
|---|---|
| `npx vitest run` | 324 files, 3700 tests passed, exit 0 |
| `bunx tsc --noEmit` | exit 0 |
| `gitleaks detect --source .` | no leaks, exit 0 |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | no leaks, exit 0 |
| `cargo test` | not rerun; author reports exit 0, 2519 passed |

The test edits share the commit with the code, and the commit body names why. It also records a failing run against the old code (5 failed, 31 passed), which I did not rerun.

### Findings

**1. The inspector sheet blocks the rightmost 16px of `<main>`**

File: `/Users/karthik/Work/Labs/hanger-ai/.worktrees/inspector-edge/src/App.tsx:2265-2266`, `:2844-2848`
Lens: Surgical
Guideline: a visual change must not alter behaviour in a neighbouring column.
Why: the sheet now overlaps `<main>`, and the `<aside>` stacks above it. Although transparent and `-z-10` inside the aside, the sheet takes clicks, hover and wheel events from below the cap to the bottom.

I compiled the repo's real `index.css` for these class strings and hit-tested a minimal two-column page in WKWebView. This was not the running app.

```
mainRight 500, sheetLeft 484, sheetWidth 308
main.right-1, -4, -8, -12, -15 -> isheet
main.right-17, -30             -> row
with pointer-events:none on the sheet:
main.right-1 -> scroller;  -8, -15 -> row
```

What it affects, from reading the code:
- **Repository pane:** the blocks at `src/components/RepoPane.tsx:884` and `:1170` scroll with padding rather than margin, so their scrollbars sit under the strip (`:1170` only when the overview card is not docked).
- **Narrow `<main>`:** below 520px the content scrolls sideways, so clipped rows and the end of the horizontal scrollbar fall under the strip. With a 216px source list and a 384px inspector, `<main>` is about 368px at the default 1024px window and 204px at the 860px minimum.
- **Not affected:** the main list scrollers in Global, the repository pane and Needs review are inset by `mx-[18px]`, which clears the strip.

Suggested action: make the joined branch `"-left-(--radius-plane) pointer-events-none"`. Add `expect(classes(sheet)).toContain("pointer-events-none")` to "The inspector's lines". That assertion only pins the class; the hit-test or the running app proves the behaviour.

**2. No screenshot from a running build**

File: `/Users/karthik/Work/Labs/hanger-ai/.worktrees/inspector-edge/.claude/DESIGN.md`, "The inspector's lines run into `<main>`'s corner"
Lens: Verification
Guideline: `verification.md` does not accept a described UI outcome without a screenshot, and `happy-dom` lays nothing out.
Why: the whole request is about how two lines meet, and DESIGN.md itself calls that a screenshot claim.
Suggested action: capture the final tree, after the fix and the follow-up edit, and have Karthik look. The frames should show:
- the top and bottom joins, in light and dark;
- the first few pixels of each join, where two translucent `--line` strokes overlap and will probably look darker (my inference from the geometry);
- the source list open and collapsed;
- the expanded inspector, unchanged.

**3. Nit: turning `INSPECTOR_ON_SHELL` off now leaves no divider**

File: `/Users/karthik/Work/Labs/hanger-ai/.worktrees/inspector-edge/src/App.tsx:2265-2266`, `:2847`
Lens: Simplicity
Guideline: a fallback switch should still give a usable layout.
Why: with the constant `false`, two white sheets would sit flush, with no left border, no right border on `<main>` and no longer the 1px seam. The constant is `true`, so nothing shows today.
Suggested action: none required. If the switch is meant to stay usable, note this beside it, or remove the switch in a separate change.

### Summary

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | Inspector sheet intercepts pointer events over `<main>`'s right 16px | Surgical | Yes |
| 2 | No running-build screenshot of the joins | Verification | Yes, until seen or the gap is accepted in writing |
| 3 | `INSPECTOR_ON_SHELL = false` loses the divider | Simplicity | No |

**Verdict: Trim first.** Fix 1, then capture 2.

My repro files are in the scratchpad:
- `/private/tmp/claude-501/-Users-karthik-Work-Labs-hanger-ai/cc187d36-824a-4450-bb7f-e8fdfaeb1d21/scratchpad/gate2/build.mjs`
- `/private/tmp/claude-501/-Users-karthik-Work-Labs-hanger-ai/cc187d36-824a-4450-bb7f-e8fdfaeb1d21/scratchpad/gate2/hit.swift`
- `/private/tmp/claude-501/-Users-karthik-Work-Labs-hanger-ai/cc187d36-824a-4450-bb7f-e8fdfaeb1d21/scratchpad/gate2/page.html`

Not checked: the running app, `cargo test` and the uncommitted follow-up edits. I did not save the report under `docs/reviews` because this run was read-only.

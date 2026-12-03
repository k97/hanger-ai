# `--dev` review, k97/inspector-edge, the sidebar's top line

- Artifact: `git diff 5812920a..183e1a15`, excluding `docs/reviews`
- Pinned ref: `183e1a15`
- Reviewer: a fresh Code Reviewer subagent, read-only, given the two requests, the diff, the verification section and the gate reference

The report below is the reviewer's, unedited.

---

## Gate 2 (diff review): `5812920a..183e1a15`, branch k97/inspector-edge

**Verdict: Ship.** Nothing blocks a push. The visual result has not been seen in a running app, so it should not be reported as done yet.

The change does what was asked with very little code: one inert 1px element in the shared shell, so every source list gets it. Only the top line is extended, which is right because the source list has no bottom line, right border or right corner. `.claude/DESIGN.md` was updated in the same commit.

I reviewed three files: `.claude/DESIGN.md`, `src/__tests__/sheet_corners.test.tsx` and `src/components/SourceListShell.tsx`.

### Stacking claim: holds on code reading
All paths are under `/Users/karthik/Work/Labs/hanger-ai/.worktrees/inspector-edge/`, read at 183e1a15.

- **Paint order:** `SourceListShell` is `relative` with no z-index, and none of its ancestors in `src/App.tsx` creates a stacking context. The join's `z-10` therefore competes at the root. `<main>` and `<aside>` are `relative isolate` with z auto, so it paints above both.
- **Height:** the shell starts below the 36px cap. `-top-px` puts the join on the same pixel row (y 36–37) as the shell's own `border-t`. Neither column has a top border, so each sheet's `top-9` line is on that row too.
- **Horizontal position:** the shell has no right border, and 56px (`w-14` rail) plus `sidebarWidth` is the rail column's width. `left-full` therefore starts at the next column's left edge and runs 16px.

| State | Result by code reading |
|---|---|
| `sidebar`, `review-sidebar`, `design-sidebar` | Reaches into `<main>`'s corner |
| `ask-history` (Ask at full screen) | Reaches into `<main>`; the full Ask surface starts at `top-9` with a transparent border, so the sheet line remains |
| Inspector expanded | `<main>` is hidden; reaches into `<aside>`, whose sheet leads at `left-0 top-9` |
| Sidebar collapsed, or a screen with no source list | Shell not mounted, so no join |

The full-window overlays (z-100 and above) stay over the join. It doesn't overlap the rail cap, and `<main>`'s error banner starts at x 16, where the join ends. When the inspector is expanded the join crosses its resize handle, but `pointer-events-none` leaves the handle usable.

A build of the pinned commit generates the new utilities (`top:-1px`, `left:100%`, `width:var(--radius-plane)`, `z-index:10`), and `--radius-plane` is 16px.

### Checks run
All figures come from a detached scratch worktree at 183e1a15. My first runs were in the live worktree and overlapped the newer edits, so I discarded them. I removed the scratch worktree afterwards.

| Check | Result |
|---|---|
| `npx vitest run` | exit 0; 324 files, 3701 tests passed |
| `bunx tsc --noEmit` | exit 0 |
| `gitleaks detect --source .` | exit 0, no leaks |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | exit 0, no leaks (clean checkout of the commit only) |
| New test against 5812920a's `SourceListShell.tsx` (swapped in the scratch tree, then restored) | exit 1; 1 failed, 12 passed, `list-top-join` not found. This matches the commit message. |
| `cargo test` | not run; the diff touches nothing under `src-tauri` |

### Findings

```
File: src/components/SourceListShell.tsx:104-110
Lens: Verification
Guideline: verification.md, a UI outcome needs a screenshot from a running build; happy-dom is no evidence about geometry or paint order
Why: The new test pins class names only, so nothing yet shows that the lines meet or that the join looks clean on the curve; the commit message says so.
Suggested action: Capture the dev app (per verifying-ui.md) before calling this done or merging, and leave the sign-off to Karthik.
```

What that capture should show:
- **Views:** a 2x zoom of the junction, in light and dark, with the source list beside `<main>` and beside the expanded inspector.
- **Alignment:** both lines on one pixel row, with no step.
- **Overlap on the curve:** `--line` is translucent, and roughly the last 6px of the join lies over the top of the 16px arc. Look for a darker or brighter run there. This is a risk from the geometry, not an observed defect. The inspector's reach-back uses the same construction.

```
File: src/components/SourceListShell.tsx:80
Lens: Surgical
Guideline: no comment changes the request doesn't need
Why: The "parent column's border-r closes the third side" wording was already wrong before this commit (the rail column has no border-r).
Suggested action: Keep it. It is one line, next to the change, and it removes a false statement.
```

Simplicity: no findings.

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | No running-app capture of the junction | Verification | No; owed before "done" or merge |
| 2 | Stale comment corrected alongside the change | Surgical | No |

**Verdict: Ship.**

I did not run the app or `cargo test`, did not review 5812920a or anything after 183e1a15, and saved no report file because this was read-only. The main risk is how the two translucent strokes look where they overlap on the corner.

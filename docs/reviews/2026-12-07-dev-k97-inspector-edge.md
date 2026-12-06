# `--dev` review: k97/inspector-edge

- Artifact: `git diff 13ff4e61...7b2c459f -- . ':!docs/reviews'`
- Pinned ref: `7b2c459fe991e53477eb2e3504ec466686a2df65`
- Reviewer: independent (fresh `Code Reviewer` subagent, read-only)

---

## Gate 2: `--dev` diff review of `13ff4e61...7b2c459f`

**Pinned ref:** `7b2c459fe991e53477eb2e3504ec466686a2df65` (`k97/inspector-edge`), `git diff 13ff4e61...7b2c459f -- . ':!docs/reviews'`, working tree clean.

Every hunk across the 5 changed files (`.claude/DESIGN.md`, `src/App.tsx`, `src/components/SourceListShell.tsx`, `src/__tests__/sheet_corners.test.tsx`, `src/__tests__/window_chrome_sheet.test.tsx`) traces directly to the three requested items:
1. **Inspector left edge (`src/App.tsx:2266-2267`, `:2848`):** Beside `<main>` (when `INSPECTOR_ON_SHELL && !inspectorExpanded`), `inspector-sheet` drops `border-l`, `rounded-tl-plane`, and `rounded-bl-plane`, removes `asideLeads` cleanly with no orphan, and reaches back by `-left-(--radius-plane)` (`joins = true`) so its top and bottom hairlines run into `<main>`'s right corners. When expanded (`inspectorExpanded = true`), it restores `leads = true` (`left-0`, `border-l`, `rounded-tl-plane`, `rounded-bl-plane`) and drops `joins`.
2. **Sidebar top-right join (`src/components/SourceListShell.tsx:104-110`):** Adds `list-top-join` (`absolute -top-px left-full w-(--radius-plane) border-t border-line pointer-events-none z-10`), aligning its `border-t` to `SourceListShell`'s top border (`-top-px` offsets the 1px border box inside the padding box) and extending 16px across to `<main>`'s or the expanded inspector's top-left corner curve. Unmounts automatically when `collapsed` or `noSourceList` is true.
3. **Prior Finding 1 fix (`src/App.tsx:2267`):** Joined sheets carry `pointer-events-none`, so `inspector-sheet` (`-z-10`, `aria-hidden="true"`, no children) no longer intercepts clicks, hover, or wheel events over `<main>`'s rightmost 16px, while `inspector-resize-handle` (`z-10`) remains interactive.
4. **Tests & docs (`src/__tests__/sheet_corners.test.tsx`, `src/__tests__/window_chrome_sheet.test.tsx`, `.claude/DESIGN.md`):** Pin the updated class contracts (`-left-(--radius-plane)`, `pointer-events-none`, absence of `border-l`/`rounded-tl-plane`/`rounded-bl-plane` beside `<main>`, presence when expanded, and `list-top-join` classes/parent) and update `DESIGN.md` accurately.

---

### Verification & Visual Inspection

**Directly inspected in this review (read-only; no shell tool in subagent environment):**
- **All 5 diff files + surrounding code:** Read every hunk of `git diff 13ff4e61...7b2c459f -- . ':!docs/reviews'` plus full surrounding context in `src/App.tsx`, `src/components/SourceListShell.tsx`, `src/__tests__/sheet_corners.test.tsx`, `src/__tests__/window_chrome_sheet.test.tsx`, and `.claude/DESIGN.md`.
- **All 14 running-app screenshots (`docs/evidence/2026-12-06-inspector-edge/`):**
  - `01-joins-open-dark.png`, `04-joins-open-light.png`: Source list open, inspector open in dark and light. No left border or left corners on the inspector; top-right sidebar join and top/bottom-right inspector joins align cleanly.
  - `02-joins-sidebar-collapsed-dark.png`, `05-joins-sidebar-collapsed-light.png`: Source list collapsed in dark and light; `list-top-join` is absent and `<main>` leads cleanly with `rounded-tl-plane`.
  - `03-inspector-expanded-dark.png`, `06-inspector-expanded-light.png`: Inspector expanded over hidden `<main>` in dark and light; `list-top-join` bridges into the expanded inspector's `rounded-tl-plane` and the inspector keeps its left edge and bottom-left corner.
  - All 8 `zoom-*` 2× crops (`zoom-01-joins-open-dark-insp-top.png`, `zoom-01-joins-open-dark-insp-bot.png`, `zoom-01-joins-open-dark-sidebar-top.png`, `zoom-03-inspector-expanded-dark-sidebar-top.png`, `zoom-04-joins-open-light-insp-top.png`, `zoom-04-joins-open-light-insp-bot.png`, `zoom-04-joins-open-light-sidebar-top.png`, `zoom-06-inspector-expanded-light-sidebar-top.png`): Pixel-exact vertical alignment at every join (no 1px step). At 2× zoom, the expected ~3–4px double-composited `--line` segment is faintly visible right at each horizontal curve tangent (slightly brighter in dark, slightly darker in light) where the two translucent borders overlap; barely perceptible at 1×.

**Reported by caller on `7b2c459f` (not re-executed by this read-only reviewer):**
| Check | Reported result |
|---|---|
| `npx vitest run` | exit 0 (`324` files, `3701` tests passed) |
| `bunx tsc --noEmit` | exit 0 |
| `gitleaks detect --source .` | exit 0 (`3114` commits, no leaks) |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | exit 0 (no leaks) |
| `cargo test` | exit 0 (`122` binaries: `2523 passed, 0 failed, 52 ignored` at load 11.50 -> 9.62; earlier load-14.56 flake in `agent_dev_mock_tests` passed 11/11 isolated) |
| Live WKWebView hit-test | `-1..-15px` along `<main>`'s right edge hits `<main>` (`inAside: false`) |

---

### Findings

File: `/Users/karthik/Work/Labs/hanger-ai/.worktrees/inspector-edge/src/App.tsx:2266-2267`, `:2848`
Lens: Simplicity
Guideline: a fallback switch should still leave a usable layout.
Why: With `INSPECTOR_ON_SHELL = false` beside `<main>`, `leads` and `joins` are both `false`, so two `bg-page` sheets would sit flush with neither a `border-l` nor a 1px `--sidebar` seam.
Suggested action: None required while `INSPECTOR_ON_SHELL` stays `true` (if kept long-term, restore `seam` when `!INSPECTOR_ON_SHELL` or retire the constant in a separate cleanup).

---

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | `INSPECTOR_ON_SHELL = false` fallback leaves no divider between flush `bg-page` sheets (non-blocking nit; constant is `true`) | Simplicity | No |

**Verdict: Ship** (no blocking findings; final visual closure remains human-gated on Karthik's sign-off on the `7b2c459f` captures per `.claude/rules/verification.md`).

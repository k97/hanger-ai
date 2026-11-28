# --dev review: feat/w1-slice5 (P5c, Claude plugins)

- Artifact: `git diff main...HEAD -- . ':!docs/reviews'`, main `7870e79d`, merge-base `2da76f43`, HEAD pinned at `6fd3da89`.
- Reviewer: independent (fresh subagent), given the request verbatim, the diff, the repo's Verification section and the gate's reference.

**Gate 2 (`--dev`) diff review, pinned at HEAD `6fd3da89` against main `7870e79d`, three-dot, `docs/reviews` excluded.** I read all 50 files, including the 761-line Rust test file and the fixtures. I skimmed the design-ref HTML options page rather than reading it line by line.

**Verification run**
- `bunx tsc --noEmit`: exit 0.
- `npx vitest run` from the repo root: 204 files and 1986 tests passed. The working tree was clean (no `git status` output) before and after.
- Skipped: `cargo test`, because a cold build is heavy and relaunches the dev app (`verifying-ui.md`). I also skipped both `gitleaks` runs. So the Rust side is unproven by me: the 761-line `claude_plugin_tests.rs` and the `recent_changes_tests.rs` / `gh_skill_tests.rs` edits are reviewed by reading only.
- The diff has no `docs/reviews` content to exclude. The coordinator's live checks are not in scope.

**Request trace.** Every hunk traces to the request.
- `can_undo` and `undo` open the Claude arm together, and the test that walks every shape (`can_undo_agrees_with_undo_for_every_claude_shape`) pins both.
- `unparseable` is wired in.
- The layout-gate options page is added, with Option A ruled and recorded in DESIGN.md.
- The rail gets Presets (its own commit) and Plugins entries.
- Recent changes now says which verb a vendor row carries.
- The inline confirm scrolls into view, with a test.

The mutation-resistant tests are strong: exact-argv checks, a banned-flag scan, a reverse-shape table, and fixtures built from the producer's captures.

**Findings**

```
File: src/App.tsx:1234 (context line in the diff)
Lens: Surgical
Guideline: Orphans created by this diff, and comments that go false with it
Why: The comment still reads "Recent changes has a rail item (round 50, 2026-11-28); Presets has none", but this diff gives Presets its rail entry.
Suggested action: Change it to "Recent changes and Presets have rail items" in the same hunk.
```

```
File: src/data/designSystemFixtures.ts:444
Lens: Surgical
Guideline: A comment that describes the code wrongly is a defect this diff made
Why: The `SAMPLE_RECENT_CHANGES` doc says "Claude receipts have no Undo until 5c". The same diff edits that block (adding `verb`) and makes Claude plugin receipts undoable.
Suggested action: Reword it to "Claude MCP receipts have no Undo until P3".
```

```
File: src-tauri/src/vendor_cli/claude_plugin.rs (change_plugin, ~lines 360-375 of the new file)
Lens: Simplicity
Guideline: Extra work and extra state with no second need
Why: The no-op and already-installed pre-check runs its own `claude plugin list` outside the `WRITES` lock. `claude plugin list` rewrites `~/.claude.json`, and `apply` lists again for the scope check. So an install makes at least two list spawns before the write. The pre-check can also go stale against a concurrent write, and it needs the extra `id_of` helper and the `unchanged` helper.
Suggested action: Not blocking. If the pre-check stays, move it inside the `WRITES` lock and reuse `apply`'s one `listed_ids` read.
```

```
File: src/App.tsx (PluginsSheet JSX, around line 2506 of the new file)
Lens: Surgical
Guideline: Style drift from the file's idiom
Why: `{selectedSidebarItem === "plugins" && <PluginsSheet ...` is opened inline with off-indent props. Its siblings (`presets`, `review`) use the `&& (` block form.
Suggested action: Reformat to the block form.
```

```
File: src-tauri/src/recent.rs (doc comment on `from_command`)
Lens: Surgical
Guideline: Style drift
Why: The edited doc comment is one over-long unwrapped line.
Suggested action: Rewrap it.
```

```
File: src-tauri/tests/claude_plugin_tests.rs; src-tauri/tests/recent_changes_tests.rs
Lens: Verification
Guideline: Run the repo's checks
Why: I could not confirm the Rust gate. The vitest and tsc greens above do not cover the backend, which holds the undo and receipt logic.
Suggested action: Run `cargo test` from `src-tauri/` and both `gitleaks` commands on this exact tree before push, and report the results.
```

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | Stale "Presets has none" comment in `App.tsx` | Surgical | No (fix with the commit) |
| 2 | Stale "no Undo until 5c" comment in `designSystemFixtures.ts` | Surgical | No (fix with the commit) |
| 3 | `change_plugin` pre-check: extra `claude plugin list` spawn, outside the lock | Simplicity | No |
| 4 | `PluginsSheet` JSX formatting drift | Surgical | No |
| 5 | Unwrapped doc comment in `recent.rs` | Surgical | No |
| 6 | `cargo test` and `gitleaks` not run in this review | Verification | Yes, until the coordinator's own gate run is green |

**Verdict: Trim first.** The only blocker is item 6: the Rust gate and gitleaks must run green on this tree, because nothing in the diff is wrong that the frontend gates could have caught. Fix items 1 and 2 in the same pass, since both comments become false because of this diff. Items 3 to 5 are optional trims. I found no scope creep, no weakened tests or guards, and no abstraction with a single caller. Repeat offender for the Gate 3 hygiene pass: a comment about "no rail item" or "until 5c" left behind when the change it describes lands.

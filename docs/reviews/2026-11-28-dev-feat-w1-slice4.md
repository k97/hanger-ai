# --dev review: feat/w1-slice4

Artifact: the branch diff `main...HEAD` (merge-base 8ea0236), excluding `docs/reviews/`. Pinned ref: 2a0813223cb63aea46cbc75b52823dddd4f17c97.
Reviewer: independent (a fresh subagent; not the author).

Pass 1: apply.rs and its tests.
Pinned ref: `2a0813223cb63aea46cbc75b52823dddd4f17c97` on `feat/w1-slice4`. Diff `main...HEAD`, merge-base `8ea0236`, `docs/reviews/` excluded. I read the whole diff file (9,063 lines) in six passes:
1. `apply.rs` with `apply_history_tests.rs`, `command_receipt_tests.rs` and the eviction edits in `mcp_switch_tests.rs`.
2. `recent.rs`, `profiles.rs` and the `skill_switch` visibility change, with `recent_changes_tests.rs` and `profiles_tests.rs`.
3. `mcp_server/*` (`approve.rs`, `mod.rs`, `places.rs`, `proposals.rs`, `strings.rs`, `tools.rs`), with `mcp_proposal_tests.rs` and `mcp_server_protocol_tests.rs`.
4. `lib.rs`, `ops.rs` and `mod.rs`, with the `SwitchPlaces` fixture edits in `ipc_boundary_tests.rs` and `mcp_project_switch_tests.rs`.
5. The frontend: types, both hooks, `ProfileControl`, `ProfilePreview`, `RecentChanges`, `ProfilePane`, `OverviewCard`, `SearchPalette`, `App.tsx`, `DesignSystemPane`, the fixtures and the copy modules, with their tests.
6. Guards and docs: `window_chrome_sheet`, `overview_window_bar`, `palette_switch_actions`, `.claude/DESIGN.md`, the README figures, `docs/ipc.md` entries 29–37, `docs/mcp-server.md`, the plan's gate and Known-limits lines, and the options HTML.
I also read the signed strings in the main checkout's `naming-round.md`, the evidence ledger, `progress.md` and `palette-fix-report.md`.
---
```
File: src-tauri/src/mcp_server/strings.rs:67-72 (PROPOSE_PROFILE_LOAD), :91 (Refusal::NotFound)
Lens: Verification
Guideline: ui-copy.md, "a first-time label gets a researched naming brief and sign-off", "every string goes through /humanizer"; naming round Gate N: "the noun is Preset … only the strings say preset"
Why: The new tool's name, title and description, and the rewritten P1 `NotFound` refusal, are signed nowhere I can find. The title, "Ask to load a profile", uses the noun the ruling retired, and the plan calls `propose_profile_load` a "working name until P1's Gate N" (plan :609). The file header still claims every proposal tool text comes from P1's Gate N.
Suggested action: Add one naming-round addendum line, decided under the standing order with a humanizer pass, that signs the tool name, title, description, argument line and amended NotFound text. Make the title say "preset".
```
```
File: src-tauri/src/mcp_server/proposals.rs:246
Lens: Verification
Guideline: ui-copy.md, "copy must be literally true of the code"; the signed none_switchable line is for "a preset none of whose servers can be switched"
Why: `change_count == 0 && skipped_count > 0` returns `NoneSwitchable` even when `already_count > 0`. A preset with one server already set and one undeclared then tells the model "None of that preset's servers can be switched here", which is false. No test covers the mixed case.
Suggested action: Return `NoneSwitchable` only when `already_count == 0`; otherwise `AlreadySo`. Add a red-first test with one already-set entry and one ghost entry.
```
```
File: src/components/SearchPalette.tsx (commits 85a78aa3, 2a081322)
Lens: Verification
Guideline: verification.md, "a described UI outcome with no screenshot from a running build" is not evidence; a gate result holds only for the tree it ran on
Why: V1 and V2 ran at ffc167fd. V1 found the defect live ("recent changes" plus Enter opened "simplify"). The fix and its follow-up landed after that run and are proven only in happy-dom, and the fix report says "Not seen in the running app".
Suggested action: Re-run V1 step 3 on the pinned HEAD's dev app: "recent changes" ⏎ and "presets" ⏎. Keep a frame plus a store read of `selected_sidebar_item`, with the theme named.
```
```
File: docs/evidence/2026-11-28-slice4/counts-*.txt; progress.md:185, :200
Lens: Verification
Guideline: shared-asset-machinery.md, "a move in [an untouched category] is a blocker to report"; verification.md, a gap is not merged until Karthik accepts it in writing
Why: skill|global went 574 → 573 → 576 during the work. The move was reported and not reconciled, which is correct. The caveat that this branch's dev app ran scans in V1 and V2 leaves it open, and the diff touches no scanner code.
Suggested action: Get Karthik's written acceptance of the move before pushing. Changing code is not the fix.
```
```
File: src-tauri/src/profiles.rs:134-150 (write_private), :433-442 (read_load)
Lens: Simplicity
Guideline: no second implementation of a helper the codebase already has
Why: This diff adds `record_command` on top of `apply.rs`'s `write_atomic` (0600 temp file and rename) and `command_uuid` (the canonical `prefix:<uuid>` gate). In the same diff, `profiles.rs` hand-rolls both again, with different behaviour: it chmods an existing folder, it does no umask handling, and its uuid parse is duplicated.
Suggested action: Expose `write_atomic` and a prefix-taking canonical-uuid helper as `pub(crate)` in `apply.rs`, and call them from `profiles.rs`. REPEAT OFFENDER (duplicated helpers; see the next finding).
```
```
File: src/components/ProfileControl.tsx:31, src/components/RecentChanges.tsx:25, ProfilePreview.tsx (inline), src/utils/proposalCopy.ts:35-41, src-tauri/src/lib.rs:1017-1018, :1066 (with switch_places :720 and server_places :1072)
Lens: Simplicity
Guideline: reuse what the codebase already has
Why: `codeOf` exists in `useMcpSwitch.ts`, and this diff adds two more copies plus an inline one. `serversOf` and `changesOf` re-derive the `countNoun` this same diff adds to `prose.ts`. The new `app_data_dir()` sits beside two functions that keep their inline copy of the same expression. The current time in milliseconds is computed inline twice, while `apply` already has `now_ms`.
Suggested action: Export one `codeOf` and use `countNoun` in `proposalCopy.ts`. Have `switch_places` and `server_places` call `app_data_dir`. REPEAT OFFENDER.
```
```
File: src/hooks/useMcpSwitch.ts:99 (ProfileLoadRequest.profileLabel), src-tauri/src/mcp/switch/ops.rs:161 (SwitchPlaces::data_dir()), src-tauri/src/profiles.rs:41 (ProfileError: Serialize)
Lens: Simplicity
Guideline: no option or indirection with one live value
Why: The only caller passes `profileLabel: name`. `data_dir()` returns a field that is already `pub`, and it got a test of its own. `ProfileError` derives `Serialize` but crosses the boundary only through `code()`.
Suggested action: Drop `profileLabel` and use `name`. Drop the accessor and read `places.data_dir`. Drop the derive.
```
```
File: src/App.tsx:399-400, :2298
Lens: Simplicity
Guideline: one source for one fact
Why: `noSourceList` names the sheet screens, yet `inspectorRenders` and the inspector-toggle condition list "recent" and "presets" by hand. The next sheet would need four edits.
Suggested action: Use `noSourceList` in both places, or add a `SHEET_SCREENS` set. REPEAT OFFENDER (screen lists).
```
```
File: src/hooks/useRecentChanges.ts:35-44, App.tsx (changedTick → refreshKey)
Lens: Simplicity
Guideline: no redundant work or fields
Why: After every write the hook sets the list from `RecentReply.changes` or refreshes it. Then `onChanged` bumps `changedTick`, which is the sheet's `refreshKey`, so the list is read a second time. The reply's `changes` buys nothing.
Suggested action: Rely on the tick alone, or skip `onChanged`'s re-read for the sheet's own writes.
```
```
File: src-tauri/tests/recent_changes_tests.rs:321
Lens: Verification
Guideline: verification.md, "a live, green control can still assert nothing"
Why: `a_command_receipt_with_no_reverse_is_not_undoable` cannot fail, because `from_command` hardcodes `undoable: false` for every row. Its name claims a rule (no `reverse_args` means no Undo) that nothing implements yet.
Suggested action: Rename it to say what it pins today, or fold it into the P5 task, where `undoable = !reverse_args.is_empty()` makes it meaningful. Do not count it as coverage.
```
```
File: src/components/SearchPalette.tsx:118, :264-269; src/hooks/useMcpSwitch.ts:461; src-tauri/src/mcp/switch/ops.rs (SwitchPlaces::under); apply.rs evict doc comment
Lens: Surgical
Guideline: new code follows the file's idiom; comments stay true
Why: The `actionGroups` map body is mis-indented, and `loadProfile`'s closing `);` sits at column 0. The one-line struct literal and the joined doc comment run past the file's wrap width. The doc for `scanFreeActionsFor` says "today, Recent changes", but it now serves Presets too.
Suggested action: Reformat those lines and fix the comment.
```
---
| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | `propose_profile_load` name, title and description and the amended NotFound text are unsigned; the title says "profile" | Verification | Yes |
| 2 | `none_switchable` fires when some entries are already set; untested | Verification | Yes |
| 3 | The palette lead fix came after V1/V2; no live re-run at the pinned HEAD | Verification | Yes |
| 4 | skill\|global count move reported but not accepted by Karthik | Verification | Yes (his written acceptance) |
| 5 | `profiles.rs` re-implements `write_atomic` and the canonical-uuid gate (repeat offender) | Simplicity | No |
| 6 | Duplicated `codeOf`, count-noun helpers, `app_data_dir` and now-ms (repeat offender) | Simplicity | No |
| 7 | Single-value `profileLabel`, redundant `data_dir()`, unused `Serialize` | Simplicity | No |
| 8 | No-source-list screens listed by hand in three places (repeat offender) | Simplicity | No |
| 9 | Recent changes list read twice after every write | Simplicity | No |
| 10 | Vendor no-reverse test cannot fail | Verification | No |
| 11 | Indentation, line wrap and a stale palette doc comment | Surgical | No |
**Verdict: Trim first.** Blocking items, in order:
1. Sign the MCP tool text (finding 1).
2. Fix and test the `none_switchable` condition (finding 2).
3. Re-run V1 step 3 live on the pinned HEAD (finding 3).
4. Get Karthik's written acceptance of the skill\|global count move (finding 4).
**Repeat offenders for `--release`:**
- Small helpers redefined beside existing ones (findings 5 and 6, in Rust and TypeScript).
- Screen sets spelled out by hand instead of one named set (finding 8).
**Gates:** I did not re-run any of them. `progress.md` records vitest (200 files, 1940 tests), cargo test (1270 passed), tsc and both gitleaks runs exiting 0 at 2a08132, plus a detached-worktree isolation build. I accept those for this tree. `main` has moved since (c3c19c4e), so they will not hold for a merged tree.
**Not checked:**
- The options HTML in `docs/design-ref-prototypes/` against tokens.
- The Design system coverage guard's allowlist.
- Performance of `apply::history`. It reads and hashes the file and its copy for every receipt, and with the 30-day floor the receipt count per file can grow well past 20.
**Risk:** a model gets a false `none_switchable` answer until finding 2 is fixed.

# `--dev` re-check: k97/s2u after the first review's fixes (S2b, "Update as a proposal")

- **Artifact:** the fix commits on `k97/s2u` after the first review's pin, `git log 7a05c90e..k97/s2u`, read by their own diffs. That range also holds a merge of `main` (`877c53c0`, which is also current `main`), whose commits I did not review. First review: `docs/reviews/2026-12-02-dev-k97-s2u.md` (on `k97/s2u-review`, and merged into `k97/s2u` by `1a2a6da8`).
- **Pinned ref:** `f78ea74b70024358591863cef7e1ccf6ae866748` (the tip of `k97/s2u`).
- **Reviewer path:** independent. A fresh worker session that did not write the code or the first review, no subagents. Gates ran in `/tmp/s2u-recheck` (detached at the tip, never edited); plants ran in `/tmp/s2u-recheck-mut` (same commit, a shared `CARGO_TARGET_DIR`), each reverted by inverse edit with `git status` read clean afterwards. The probe test I wrote there was deleted.
- **Date:** 2026-12-02. Machine load was not quiet: one-minute average 17.3 at the start, 4.9 to 44 during the gates (below).

## Verdict: **Trim first**

The first review's blocking finding is closed: its two plants and one of mine are now caught by three guards, and a fourth plant (an alias through a `pub use`) passes, which is the tripwire caveat the guards state about themselves. The lock is real, the order is `DECIDING` then `WRITES` everywhere, nothing that holds `WRITES` can take `DECIDING`, and the approval makes no request. The merge is clean. Every gate is green on the tip.

One finding blocks, and the fixes opened it: an Undo of an Update whose store folder is gone now refuses, and **no control in Hanger clears the record afterwards**. At `7a05c90e` two Undos cleared it (I ran that state, below). Now the Update's Undo refuses, the replaced install's Undo refuses, Update refuses `not_in_store`, the Agent can never install that name, and the band's refusal says "Hanger can't update pdf-tools from this change" to a person who pressed Undo. No data is lost and the author recorded part of it in T53, but T53 and `docs/TODO.md:1700` both state it falsely, and the bar the first review blocked on (a guard hole with no live reach) is lower than a reachable stuck state with a wrong line. Four non-blocking findings follow.

## Findings, most dangerous first

### 1. A refused Undo strands the Update's record and its name, behind a wrong line (blocks push)

```
File: src-tauri/src/skill_source/swap.rs:439 (undo_update, the NotFound arm); src/utils/proposalCopy.ts:150 and :189 (the band's refusal line); docs/TODO.md:1700 and T53
Lens: Verification
Guideline: ui-copy.md, "copy must be literally true of the code"; the first review's own bar, a defect whose reach is live.
Why: with the store folder removed by hand after an Update, every way out answers a refusal. Probe in the mutation worktree, current tip (Update lands, store folder removed):
  undo of the update:               Err(NotUndoable)
  undo of the install it replaced:  Err(NotUndoable)      (not current while the Update stands: undo_install reads current_records)
  records::update_target:           Err(NotInStore)
  proposals::install_name_free:     Err(AlreadyThere)     (any non-undone record blocks the name, whatever is on disk)
The same probe with the old arm re-planted (the code at 7a05c90e), run, not reasoned:
  undo of the update:               Ok(already_gone)
  name free after that:             Err(AlreadyThere)
  undo of the install:              Ok(already_gone)
  name free after the second undo:  Ok(())
So the range removed the only in-app exit. Three things now say otherwise than the code: `docs/TODO.md:1700` ("a live record whose folder the person deleted by hand blocks that name for the Agent (`already_there`) until Undo in Recent changes marks it already gone") is false for an Update's record; T53 says the Undo "cannot succeed until the folder is back or the person updates it away", and Update refuses `not_in_store` with the folder gone, so the second half cannot happen; and the band's Undo path (`useMcpSwitch.ts:803-808` calls `undoFailureLine(code, p)` with `p` the approved Update's own preview, `undo: false`) lands in `installFailureLine(.., undo=false, update=true)` and says "Hanger can't update pdf-tools from this change. Nothing was changed." (I ran `undoFailureLine("not_undoable", <an Update preview>)` and read that line.) The person pressed Undo and is told Hanger can't update. The Recent changes row's own line, "Hanger can't take this one back now. Nothing was changed.", is true, and says nothing about where the old folder is; that folder is safe in the Update's swap folder.
Suggested action: pick the exit with the person's words, and test it. Either put the old folder back into the empty store path (what Undo is for, the same swap), or mark the Update undone with a line that says the old folder is at {path}. Correct T53 and TODO.md:1700 either way. Give the band's Undo of an Update its own `not_undoable` line.
```

### 2. Nothing renders Hanger's Update in `App` (does not block)

```
File: src/__tests__/gh_update_wiring.test.tsx:136-147; src/App.tsx (skillUpdate prop, the hanger.source branch)
Lens: Verification
Guideline: verification.md, "a wiring that drops the control leaves every piece's own test green" (the file's own header says so for gh).
Why: the only App-level test with a record asserts the ⋮ has no Update. Planting `null ? (<HangerSkillUpdate .../>)` in App leaves every test green (plant P2), and so does `ghLine: null` in the hook (P4). The hook tests do render the real hook and the real header menu (planting `[]` for the records turns 6 tests red, one of them the App test, plant P1), but they draw `HangerSkillUpdate` in isolation, never through App. The fixture also gives the App test a record with no `path`; `hangerSourceOf` matches by the exact store-folder path (`s.path === folder`, `hangerSkillOf.ts`), so Hanger's control could not appear there whatever App does, which is why P2 stays green.
Suggested action: give the App test's record a `path` the row matches and assert the button "Update" is in the document for the record skill and absent for the gh skill.
```

### 3. The Undo's refusal is pinned at the swap layer only (does not block)

```
File: src-tauri/tests/skill_swap_tests.rs:393 (the red test a96d2c6f); src-tauri/src/mcp_server/approve.rs:1112 (take_back_install)
Lens: Verification
Why: restoring the old arm in `undo_update` turns `undo_of_an_update_whose_store_folder_is_gone_changes_nothing_and_says_it_cannot` red (plant U1). Swallowing the refusal one layer up, for an Update's record only (`take_back_install` answering `Ok(None)` on `NotUndoable`), leaves `skill_update_lock_tests`, `skill_update_decide_tests`, `skill_update_recent_tests`, `skill_update_card_tests`, `skill_install_undo_tests` and `skill_swap_tests` green (U2). A vendor-layer plant that maps every `NotUndoable` to `Ok` is caught, but only by two install tests that are not about this case (U3). The band's and the row's refusal lines for this case have no test.
Suggested action: one test through `undo_approved` and one through `vendor_cli::undo`, folder removed, expecting `not_undoable` and the Update's record still live.
```

### 4. Docs that still carry the old words or a false claim (does not block)

```
File: docs/ipc.md:1435; docs/TODO.md (T53); docs/plans/2026-12-01-agent-skill-search-and-install.md:1003, :1009, :1322
Lens: Verification
Guideline: ui-copy.md, "A claim of absence goes false when a sibling branch adds X"; grep the old wording at each fix.
Why: ipc.md entry 73 still says `not_in_store` means "the skill is switched off and sits in Hanger's keep: switch it on first". `records::update_target` answers it for any store path that is not a real folder (`records.rs:222-231`), which is what finding 4a fixed in the copy. The plan's lines 1003, 1009 and 1322 still quote "Undo puts it back" and "switch it on first"; the plan is a draft record and the same file's new paragraph (`:1525`) says what changed, so I count only ipc.md as stale. T53 is finding 1.
Suggested action: reword the ipc.md gloss to the code's meaning.
```

### 5. The fsync call-order test is a tripwire on text, and says so (does not block)

```
File: src-tauri/tests/skill_swap_seam_tests.rs:90-100
Lens: Verification
Why: it is honest about what it is (its comment says an fsync cannot be observed, and the plan lists durability as unproven) and it is not decoration: deleting `file.sync_all()` turns it red (plant b2), and so would moving the rename above it. But `at("sync_all()")` finds the first occurrence of the text anywhere in the function body, comments included. Replacing the call with `Ok::<(), io::Error>(()) /* file.sync_all() */` leaves all 5 seam tests green (plant b1). What would make it fail: the text `sync_all()`, `fs::rename(&temp`, `keep::sync_folder(dir)` or `write_all(&bytes[half..])` going missing or out of order. What cannot: a call that is present and does nothing, or commented out with its name kept.
Suggested action: none needed beyond its own caveat; if it is tightened, match the call as code (a line that does not start with `//` and holds no `/*`).
```

### Observed, not findings

- **Liveness, not deadlock.** `gh skill update` holds `WRITES` around its subprocess (`gh_skill.rs:212`). An Update's approval takes `DECIDING` first, so while a `gh` update runs, the approval waits holding `DECIDING`, and every other decision (a Decline, an Undo) waits behind it. Nothing times out in `decide`. Parity with the first review's finding 5, now visible.
- **The new Undo lock is wider than the Update.** `take_back` takes the lock for every `InstallSkill`, new installs included; the approval takes it only for `update_of.is_some()`. Both match the code's own comments.
- **Row 4 of the recovery table** (`(Nothing, Nothing, Folder(i))`, "never none") is still held by one dedicated test: turning it off leaves the two loop tests green (plant d). The first review recorded it the same way; the loops never reach that state.
- **`installUndoLine`** still tests `already_gone || backup === null` before `found.update`; an Update's Undo no longer returns `already_gone`, so that arm is dead for it. Harmless.

## Finding by finding: does the fix close it?

| First review | Fix | Evidence | Closed? |
|---|---|---|---|
| 1 (blocking) Agent guards miss `skill_source::swap`, brace names | `9006dc4f` red, `9773832e` green: `AGENT_EXTRA` gains `skill_source::swap`, `swap::`, `update_with`, `undo_update`; `INSTALLER_MODULES` gains `update`, `swap`; `NAMES` and `names_it` gain the swap and the brace spellings; three copy-scan tests | my plants A, B, D below | **Yes**, with the tripwire caveat (plant C) |
| 2a name term unasserted | `1f89169a` | plant a (drop `old.name != request.name`): `an_update_refuses_what_it_is_not_an_update_of` red | **Yes** |
| 2b fsync unasserted | `0ec1ba01` (order test, comment) | plants b1 green, b2 red | **Yes**, as a tripwire (finding 5) |
| 2c loop admits `failed` | `5bbd66b1`: `swaps_failed == 0` and every journal `Done` | plant c (row 1 off): both loop tests red, plus the dedicated one | **Yes** for row 1; row 4 as before |
| 3 merge conflicts | `a74efd3a`, `c4507741`, `f51dda48` | `git diff main k97/s2u --stat` is 58 files, all s2u's own; README figures regenerate with no diff; IPC 73 follows main's 72 | **Yes** |
| 4a `not_in_store` says switched off | `07056a44` | copy below | **Yes** (ipc.md gloss: finding 4) |
| 4b "Took the update back" when nothing moved | `a96d2c6f`, `a944641a` | red test; plant U1 red | **Partly**: the false line is gone; it opened finding 1 |
| 4c "Undo puts it back" | `07056a44` | copy below | **Yes** |
| 4d telemetry | `c4e95925` | `pin.rs` `resolve`: unchanged `HEAD` returns after the commit request, a recorded `tree_sha` returns after the folder-tree request | **Yes** |
| 5 approval not under the lock | `c242f3cd` red, `d5cb2213`, `0aa64cff` | lock tests; plants L1, L2 red | **Yes** (below) |

## Undo of an Update with the folder gone, against the tests (item 4)

- At `7a05c90e` no test pinned the old "already gone" result for an Update's Undo (a `git grep` of the swap, recovery and recent-changes tests there finds `already_gone` only for installs, and `backup_gone` for Updates), so no test needed changing; `a96d2c6f` is a new red test, then `a944641a` the fix, each its own commit with the cause in the body.
- `9dcaf500` is the forced copy-test edit (three tests that pinned the two old lines), committed separately from the copy fix `07056a44`, with its cause and "no assertion is loosened" in the body.
- The install's Undo of a gone folder is `already_gone`, marks the record undone, and is pinned by `skill_install_undo_tests.rs:258`. The Update's differs on purpose and is consistent with `backup_gone` in being a refusal that changes nothing; it differs from it in that `backup_gone` clears when the folder is put back, and this one clears only if the person copies the old folder out of the swap folder by hand (finding 1).

## Which Update the inspector draws (item 6)

`useInspectorSkillUpdate` takes gh's answer from `useUpdatableGhSkill` (App calls it, `f78ea74b`) and the records from `useHangerSkillUpdate`; both read `get_skill_sources`.

- **A skill with a record:** `hangerSourceOf` matches the selection to a record by the exact store-folder path (`s.path === folder`, trailing slashes cut), not by name. `updatableGhSkill` excludes gh's Update by name (the record's name equals the folder's or gh's listed name, and any gh skill that shares a listed name with one), so gh's menu row cannot show for it. Hanger's control and gh's are exclusive by construction: `ghMenu` and `ghLine` read `gh`, which is `null` for a record's skill, and `ghLine` is also `null` whenever `hanger.source` is set. The hook's own comment says "never a skill with a Hanger record" for `ghMenu`, but the hook does not enforce it; it relies on `useUpdatableGhSkill`. Both read the records independently, so for one render in which only one has answered the two can disagree; the first-render test pins that neither Update is offered before the records answer.
- **A name that is ambiguous:** a project's or an engine's skill with the same folder name as a Hanger-installed global skill gets neither Update: gh's is excluded by name, Hanger's needs the exact store path (`hangerSkillOf.test.ts` third case pins three such paths). That is fail-closed. Hanger's Update cannot act on the global store folder from a project skill's selection.
- **A skill in the keep (switched off):** the selection keeps the store path (the header switch leaves `selectedAsset` as it was), so Hanger's control still shows, and pressing Update answers `not_in_store` ("isn't in the global store. If you switched it off, switch it on and try again."), which is what the hedge in that line is for. gh's menu row needs `switch !== null` (`ghUpdateOffered`), so none shows; for a keep skill with no record the explanatory line is `GhSkillUpdate`'s. I read this from the code and `useHangerSkillUpdate.test.tsx`'s `not_in_store` case; no rendered test selects a switched-off skill through `App`.
- **Tests:** the hook tests render the real hooks (`useBoth` composes `useUpdatableGhSkill` and `useInspectorSkillUpdate` as App does) and the real header menu. Planting `[]` for the records (P1) turns 6 tests red across 3 files, including the App-level `gh_update_wiring` record case. They are not source-text matches. What is not covered is finding 2.

## The guards: the four plants (item 1)

All four in one run, one file each under `src/agent/` (plus the alias in `skill_source/mod.rs`), against `vendor_cli_boundary_tests`, `skill_update_propose_tests`, `skill_install_card_tests`. The tree compiled with all four. The three real-scan guards failed and named:

| Plant | File | Caught? |
|---|---|---|
| A `use crate::skill_source::swap;` (the first review's) | `answer.rs` | **Yes**, `mentions skill_source::swap`, in all three guards |
| B `use crate::skill_source::{update as u_alias};` (the first review's) | `run.rs` | **Yes**, `brace-imports update from skill_source`, and by `skill_source::{update` in the other two |
| C `pub use swap::update_with as store_overwrite;` in `skill_source/mod.rs`, `use crate::skill_source::store_overwrite;` in `agent/event.rs` | `event.rs` | **No.** `event.rs` is in no list. This is the "tripwire on names" caveat, stated in the guard's own comment; it stays |
| D `crate::skill_source::swap::update` by full path (`swap::apply` does not exist) | `models.rs` | **Yes**, `skill_source::swap` and `swap::` |

The copy-scan tests failed in that run only because they copy the planted `src/agent/` and assert it starts clean; that is why I read the attribution from the real scans.

## The lock (item 3)

A production change in `approve.rs` (`decide`, `take_back`) and `swap.rs` (`hold_store_writes`, wrapping `vendor_cli::hold_writes`).

- **Holders of `WRITES` (`grep`, the whole tree):** `gh_skill.rs:212` (`gh skill update`), `claude_plugin.rs:367`, `vendor_cli::undo` and `redo` (`mod.rs:163`, `:202`), and the two new sites. None of the first four can call into `approve`; `vendor_cli` does not name `mcp_server`.
- **Order:** `decide` and `undo_approved` take `DECIDING`, then `WRITES` (`undo_proposal` is reached from `decide`, so the same order). No `WRITES` holder takes `DECIDING`. `install_skill` and `take_back_install` are synchronous, and `shown_holds`' `InstallSkill` arm is `install_card`, also synchronous: nothing under the lock awaits, so it cannot wait on itself.
- **No fetch under the lock:** `decide` has no `Fetcher`; the registry fetch is the `AddFromRegistry` arm, not this one. The fetch is `skill_source::update::propose`, which takes neither lock (`lib.rs:978`). Plant L3 (hold `WRITES` across `propose`) leaves 6 test files green: true by construction, unpinned by a test.
- **The install path, the switch path, the recovery pass:** a new install's approval takes no lock (as before). The app's skill switch commands take none (no `WRITES` in `lib.rs`), so an Update and a switch of the same name can still overlap; both ends are `rename_no_replace`, parity with the first review's finding 5. `recover::at_start` runs in `setup` before the webview and takes no lock.
- **The tests:** `skill_update_lock_tests.rs` holds `WRITES` with `hold_writes`, shows the approval and the Undo each time out at 400 ms with the store untouched, then run once it is dropped. L1 and L2 each turn their own test red.

## Copy (item 5)

Every string the fixes changed. All need Karthik's word; none is signed (`ui-copy.md`).

| String | Where | True of the code? | Humanizer |
|---|---|---|---|
| "{n} isn't in the global store. If you switched it off, switch it on and try again." | `updateCopy.ts` `not_in_store` (the inspector's line) | yes: `update_target` answers it for any non-folder; the "if" clause is the hedge | reads plainly; no flag |
| "This replaces your copy of {n}. Hanger keeps the old folder, so Undo can put it back." | `proposalCopy.ts` `install_skill`, the Update's line | yes: "can" covers `backup_gone`, `changed_since_kept` and the new refusal | no flag |
| telemetry paragraph: "(an unchanged commit stops there), then the folder's tree (a newer commit whose folder has the recorded tree stops there, before any file is asked for)", and the removed duplicate sentence | `docs/telemetry.md` | yes, against `pin.rs` `resolve` | one clause ("The names come from the install record, not from a search; otherwise what goes out is...") has no antecedent for "otherwise" |
| "…so Undo can put it back." | `.claude/DESIGN.md` (the replaces line) | follows the string | n/a |
| "Hanger can't take this one back now. Nothing was changed." | `switchCopy.ts:610`, the Recent changes row's line for an Update's Undo with the folder gone | yes: nothing moves, the record is unchanged | not new; says nothing about where the old folder is (finding 1) |
| "Hanger can't update {n} from this change. Nothing was changed." | `proposalCopy.ts:181` (`UPDATE_FAILURE_LINES.not_undoable`), what the band's Undo of an Update shows for the same refusal: `useMcpSwitch.ts:808` → `undoFailureLine` → `switchLine` → `installFailureLine(.., undo=false, update=true)`, because the preview is the Update's own, not an engine's Undo proposal | **no**: the person pressed Undo, and the line says Update (I ran it) | not new text, but newly reachable by the gone-folder refusal (finding 1) |

Unchanged and still true: "Took the update to {n} back." now appears only when the Undo moved a folder.

## Gates (tip `f78ea74b`, `/tmp/s2u-recheck`)

Each in its own call, the one-minute average from `uptime` before and after. Background runs started with SIGINT reset to default (`perl -e '$SIG{INT}="DEFAULT"; exec @ARGV'`), the first review's lesson.

| Gate | Exit | Result | Load |
|---|---|---|---|
| `cargo check --release` (`src-tauri/`) | 0 | 2 warnings in the lib, none in the fixes | 14.1 to 13.0 |
| `cargo test --no-fail-fast` (`src-tauri/`) | 0 | 2515 passed, 0 failed, 52 ignored, 122 `test result` lines | 4.9 to 8.8 |
| `npx vitest run` (root) | 0 | 320 files, 3512 tests passed, 29.8 s | 8.4 to 43.8 |
| `bunx tsc --noEmit` (root) | 0 | clean | 40.6 to 37.6 |
| `gitleaks detect --source .` | 0 | 2897 commits, no leaks | 24.7 (rerun, for the exit code) |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | 0 | no leaks | 24.7 |
| `bun run src/__tests__/readmeCounts.ts` | 0 | "README counts already current", `git diff` empty | n/a |

No failure, so no rerun. The full `cargo test` finished at load 4.9 to 8.8; the vitest and tsc runs were at load 8 to 44 and passed. The first gitleaks call printed no exit code (my `PIPESTATUS` is zsh's `pipestatus`); I reran both without a pipe and they exit 0.

## Mutations I planted (`/tmp/s2u-recheck-mut`, reverted by inverse edit, tree read clean after each)

| # | Plant | Result |
|---|---|---|
| A-D | the four guard plants above | A, B, D red; **C green** |
| a | drop `old.name != request.name` | red, `an_update_refuses_what_it_is_not_an_update_of` |
| b1 | `file.sync_all()` replaced by `Ok(()) /* file.sync_all() */` | **green** (5 seam tests) |
| b2 | the `sync_all` call removed | red, `the_journal_write_syncs_the_file_before_it_renames_and_the_folder_after` |
| c | recovery row 1 ("nothing moved") off | red, both loop tests and the dedicated test |
| d | recovery row 4 off | red, one dedicated test; loops green |
| L1 | remove the lock from `decide` (`if false`) | red, `approving_an_update_waits_for_another_vendor_write` |
| L2 | remove the lock from `take_back` | red, `the_apps_undo_of_an_update_waits_for_another_vendor_write` |
| L3 | hold `WRITES` across `update::propose` (the fetch) | **green** (6 test files) |
| U1 | Undo of an Update succeeds with the folder gone (the old arm restored) | red, the red test of `a96d2c6f`; with a probe added, the old arm gives Undo(update) Ok, Undo(install) Ok, and the name free (finding 1) |
| U2 | `take_back_install` swallows `NotUndoable` for an Update's record | **green** (6 test files) |
| U3 | `vendor_cli::undo` maps `NotUndoable` to `Ok` | red, 2 install tests (not this case) |
| P1 | `[]` passed as the records to `updatableGhSkill` | red, 6 tests across 3 files, one of them the App test |
| P2 | App never draws `HangerSkillUpdate` | **green** |
| P3 | hook offers Hanger's control for a non-skill | red, `only a skill is offered either` |
| P4 | hook's `ghLine` forced `null` | **green** |

Nineteen plants, six green: C (the stated caveat), b1 (finding 5), L3 (no test holds the lock across the fetch), U2 (finding 3), P2 and P4 (finding 2).

## The real store and folders (item 8)

| | Before I ran anything | After the gates and every plant |
|---|---|---|
| `skill|global`, `skill|project` | 600, 218 | 600, 218 |
| `rule|global`, `rule|project` | 3, 19 | 3, 19 |
| `subagent|global`, `subagent|project` | 302, 4 | 302, 4 |
| `tool|global`, `tool|project` | 81, 2 | 81, 2 |
| `~/.agents/skills` mtime | 2026-12-02 02:19:56 | 02:19:56 |
| `.../com.rkarthik.hanger/kept/skills` mtime | 02:19:56 | 02:19:56 |

The app-data folder holds no `backups/` directory either time, so no Update's or Undo's swap folder was made there. I did not start the dev app, Vite, `#[ignore]` tests, `gh` network, `claude`, `codex` or `gemini`, and did not read `.env.local`.

## What this review cannot see

A real GitHub Update; the card and the band on screen (no screenshot; Karthik's eyes); power loss and whether `sync_all` makes a rename durable on APFS; an overlap of an Update and a skill switch of one name (reasoned from `rename_no_replace`, not run); the intermediate commits `a74efd3a` and `07ac0a6f` (a merge and a red test, not gated individually).

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | A refused Undo strands the Update's record and its name behind a wrong band line; TODO.md:1700 and T53 are false | Verification | **Yes** |
| 2 | No test renders Hanger's Update through `App` (P2, P4 green) | Verification | No |
| 3 | The Undo's refusal is pinned at the swap layer only (U2 green) | Verification | No |
| 4 | `docs/ipc.md:1435` still has the old `not_in_store` gloss | Verification | No |
| 5 | The fsync order test is a text tripwire (b1 green) | Verification | No |

**Verdict: Trim first.** Blocking: finding 1 (a reachable stuck state with no in-app exit, a wrong band line, and two false doc claims). The first review's blocking finding and the lock, copy and merge findings are closed with evidence. Repeat offender for the hygiene pass: a fix that changes which exit a state has, without a test of what remains reachable and what the person is told.

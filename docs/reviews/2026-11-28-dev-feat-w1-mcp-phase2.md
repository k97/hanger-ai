# stage-gate --dev: feat/w1-mcp-phase2 (MCP phase 2, proposals approved in Hanger)

- **Artifact:** `git diff 803491b..aef53f0`, 17 commits, all track Q's (P1). 40 files, +4085 / -64. `docs/reviews/` left out.
- **Pinned ref:** `aef53f07ea677e52bf967435d9453704b71c0cc1` on `feat/w1-mcp-phase2`, worktree `/Users/karthik/.config/superpowers/worktrees/hanger-ai/w1-mcp-phase2`. The working tree was clean apart from the untracked `.superpowers/` ledger.
- **Reviewer:** independent. A fresh reviewer dispatched by the orchestrator, not the author.
- **Read against:** `docs/plans/2026-11-28-mcp-phase2-plan.md` (including the Answers for Gate N and Gate G3), `docs/plans/2026-11-28-harness-design.md`, `docs/plans/2026-11-28-decisions-round-44.md`, `docs/plans/research/2026-11-28-cross-plan-interfaces.md`, and the SDD ledger `.superpowers/sdd/2026-11-28-mcp-phase2-plan/progress.md`.

## The five checks I was asked to make

1. **Proposals stay safe: no model-written text and no config value reaches a preview, an error or the IPC.** Holds.
   - **What the model can write:**
     - `engine_id` is stored only after `context_for` returns a matching item. `context_of` matches `reg.host_id == engine_id` exactly, so the stored id is always a real host id.
     - `key` is stored as `item.key`, the real key, not as the model's string (mutation check below).
     - `asset_id` goes in as a store name checked by `is_store_name`.
     - `proposal_id` must be a canonical UUID before anything touches the filesystem.
     - `asked_by` comes from the one-row table in `engine_of_client`.
   - **What `Preview` holds:**
     - `name` goes through `public_name`.
     - `config_path` goes through `sanitise_path`.
     - `Lines` passes the allowlist in `is_withheld`, on both the forward path and the Undo diff (`lines()`).
     - `Command` is the server's name plus fixed words, and `is_refused` drops control characters.
     - `Unavailable` holds only a code.
   - **The IPC:** `decide` and `undo_approved` return `Err` as a code only, and the `Proposal` they return goes through `fit_to_leave` (`public_key`).
   - `ipc_boundary_tests.rs::proposal_previews_never_carry_a_config_value` covers five markers.
2. **Every write goes through the existing switch code and can be undone.** Holds.
   - `approve::switch` and `take_back` call `mcp::switch::ops::{set_enabled_for, undo_for}` and `skill_switch::ops::{set_enabled_for, undo_for}`. None of them is modified; the only changes in those files make six items `pub(crate)`.
   - The server process writes only `<data>/mcp/proposals/<uuid>.json` (0600, in a 0700 folder, through a temp file and a rename, at an absolute path).
   - Undo has two routes. The in-app one is `undo_approved`, reached through `undo_mcp_proposal`. The model's is `propose_undo`, then an approved `Undo { of }`. Both mark the original `Undone` under the same lock.
3. **The approval lock and the expiry check after it.** Holds.
   - `decide` takes `DECIDING` and only then reads `now()` and `load`s, so expiry is judged after the lock. `undo_approved` takes the same lock.
   - Pinned by `a_second_decide_is_not_waiting_and_writes_nothing`, which includes a yielding `claude` that runs once.
   - Also pinned by `a_proposal_that_expires_while_waiting_behind_another_approval_is_refused`.
4. **The poll and the preview cache.** Holds.
   - For a queue that hasn't changed, `pending` reads only the proposal files. It builds a preview only for a proposal it has not seen. Pinned by `the_poll_builds_no_preview_for_an_unchanged_queue`, which counts 0 builds.
   - `invalidate_previews` runs in these places:
     - `settle`, on every decision and on the Undo of an approved Undo;
     - `undo_approved`, on its failure path too;
     - all four of the app's own switch commands in `lib.rs`.
   - Those four are pinned as source text by `the_apps_switch_commands_invalidate_the_previews`.
   - `GENERATION` stops a build that started before an invalidation from being cached.
5. **`Ask` can be extended, but its shape is final.** Holds.
   - It is tagged `verb`, snake_case, and `the_ask_wire_shape_is_pinned` pins every variant of `Ask` and `Status`, including `stopped_at` being left out when it is `None`.
   - `forward`, `switch` and `take_back` match `Ask` exhaustively. A later plan's variant therefore fails to compile until it has its own preview, decide and Undo arms, which is the extension contract in `cross-plan-interfaces.md`.
   - `undo_of` and `receipt_of` refuse unknown variants by default.
   - A file whose `verb` this build doesn't know fails to parse and is skipped, not misread.

## Checks run against the pinned tree

- **Mutation check (the real key).** Run in a detached worktree at `aef53f0`, with the branch's target directory shared.
  - Plant: in `src-tauri/src/mcp_server/proposals.rs:190` (the plan's old `:107`), `key: item.key` became `key: key.to_string()`.
  - With the plant, `cargo test --test mcp_proposal_tests` failed 1 of 51 with exit 101: `filing::a_server_key_is_resolved_to_the_real_key_and_stored` panicked at `tests/mcp_proposal_tests.rs:340`, `left: "~/.codex/config.toml:github"`, `right: "/private/var/folders/.../home/.codex/config.toml:github"`.
  - Reverted by the inverse edit. `git status --porcelain` came back empty, and the suite then passed 51 of 51 (1 ignored) with exit 0.
  - Only that one test guards the real key. Every decide test saves its ask by hand, so none of them would notice.
- **The intermittent `hangers_own_probe_measures_hangers_own_server` failure.** It did not reproduce in four setups:
  - 8 of 8 passed alone with `--test-threads=1`, each in about 1.0 to 1.5 s;
  - 6 of 6 passed for the whole file at default threads (23 tests, 2.3 to 3.4 s);
  - 2 of 2 passed for the whole file straight after forcing a relink (`touch src/main.rs`);
  - 1 of 1 passed in the full `cargo test`.

  The diff doesn't change the code this test exercises. `serve_stdio`, `run_from_args` and `mcp::probe::probe` are untouched; the only change is a longer `TOOLS` list (5 to 9 entries) and four more `Spec` schemas in `tools/list`, which is trivial work. Cargo runs test binaries one at a time, so the new `mcp_proposal_tests` suite never runs at the same time as this one. Inside this file the diff adds four tests that start the server binary, which adds a little load to the parallel run. My judgment: the test was already sensitive to load, through its 10 s probe timeout, and this diff did not make it flaky. That is not proven, because the failure wasn't reproduced. `assert_eq!(probed.error, None)` already prints the error text (`left: Some("…")`), so if it fails again, keep the whole panic line. That will tell a timeout apart from a failure to start.
- **The four gates, each in its own call at `aef53f0`:**
  - `cargo test` (from `src-tauri/`): 57 suites, 1072 passed, 0 failed, 15 ignored, exit 0.
  - `npx vitest run` (repo root): 192 files, 1815 tests passed, exit 0.
  - `bunx tsc --noEmit`: exit 0.
  - `gitleaks detect --source .`: no leaks found. `gitleaks detect --source . --no-git -c .gitleaks.toml`: no leaks found.

## Findings

```
File: src-tauri/src/mcp_server/approve.rs:1-2
Lens: Surgical
Guideline: a comment true at one commit goes false at a later one (verification.md, "A comment that describes...")
Why: The module doc says previews are "built fresh ... on every call and never stored". Since 80c56a0 they are cached (`PREVIEWS`), as `pending`'s own doc, ten lines down, and docs/ipc.md §25 both say.
Suggested action: Reword the module doc's first sentence to match `pending`'s doc: built once per proposal and cached until `invalidate_previews`.
```

```
File: src-tauri/src/mcp_server/approve.rs:393-421 (server_undo)
Lens: Simplicity
Guideline: one rule in one place (invariants.md, the redactors' lesson)
Why: The preview restates apply::undo's before/after sha256 checks and ops::undo_file's written_for check. They match today, but nothing ties the two copies together, so a change to apply.rs's refusal leaves the Undo preview promising something approval refuses. Recorded as deferred in the ledger (Task 5a minor).
Suggested action: When P4a's apply.rs is free, expose one `apply::undo_refusal` helper and call it from both places. Not this branch.
```

```
File: src-tauri/src/mcp/switch/{ops.rs,apply.rs,vendor.rs}, src-tauri/src/skill_switch/ops.rs
Lens: Surgical
Guideline: touch only what the request needs; files owned by sibling plans (P2, P3, P4a, P5)
Why: Six items become pub(crate) (`Seen`, `look`, `written_for`, `sha256_hex`, `is_refused`, `is_store_name`). These are visibility changes only, ruled in the ledger, and they avoid making second copies. Each is a one-word merge touch with the owning track.
Suggested action: None now. Name them in the merge note to P2, P3, P4 and P5.
```

```
File: src-tauri/src/mcp_server/approve.rs:87,130-134 (BUILDS, preview_builds)
Lens: Simplicity
Guideline: no speculative surface
Why: A counter kept only for tests lives in production code. It is small, `#[doc(hidden)]`, and it is what makes the "the poll builds nothing" ruling testable.
Suggested action: None. Acceptable as is.
```

```
File: src/** (ProposalPill, ProposalBand, App.tsx Review route, useMcpSwitch.decideProposal)
Lens: Verification
Guideline: a described UI outcome without a screenshot from a running build is not evidence (verification.md); Task 6 Step 5
Why: The surface is covered by Vitest under happy-dom only. No capture from the dev app exists: Ruling 3 folded the screenshots into G4, and G4's live write and Undo per kind has not been run.
Suggested action: Run G4 as planned (proposal files, config diffs, `ls` of the keep, transcript, screenshots in both themes, per-kind counts before and after) before any push. The plan already puts push after G4, so this does not block the gate.
```

```
File: src-tauri/tests/mcp_proposal_tests.rs:330-341
Lens: Verification
Guideline: a control proves only what it guards
Why: Only this one test guards "the real key is stored" (shown by the mutation above). It does guard it, and goes red.
Suggested action: None needed. Optionally, file one decide test through `propose_server` instead of `server_ask`.
```

Deferred items already in the ledger and not repeated here:
- the queue cap is soft across server processes;
- the fallback band can't be closed;
- a skill-off notice drops `links_count`;
- if `not_saved` follows a successful switch, the model goes on reading `waiting` (written into Known limits);
- the module doc's "read-only questions" (`mod.rs:2`).

None of them blocks.

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | `approve.rs` module doc says previews are never stored; they are cached | Surgical | No |
| 2 | `server_undo` restates `apply::undo`'s refusal checks | Simplicity | No |
| 3 | Six `pub(crate)` widenings in files owned by sibling plans | Surgical | No |
| 4 | Test-only build counter in production code | Simplicity | No |
| 5 | Approval surface not yet seen in a running build; G4 owed | Verification | No (G4 already gates push) |
| 6 | Real-key resolution guarded by one test only | Verification | No |

**Verdict: Ship.** No finding blocks. Push still waits on G4 and Karthik's word, as the plan says.

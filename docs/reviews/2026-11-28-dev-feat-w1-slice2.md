# --dev review: feat/w1-slice2 (track W, slice 2 per-project overrides)

- **Artifact:** track W's own commits only, `git diff 2e881f0 6fb42bd` (branch minus main `803491b` minus track R's merged `a7efbcc`, `88a3bdc`, `2e881f0`). Commit list: 25 commits, `69dceb5`..`6fb42bd`.
- **Pinned ref:** `6fb42bd4ec63aa6b457e713c7119b9b4023725bb`
- **Reviewer:** independent (fresh subagent, read-only), dispatched by track W's controller.

---

# Gate 2 (`stage-gate --dev`): diff review

**Pinned:** HEAD `6fb42bd4ec63aa6b457e713c7119b9b4023725bb`, worktree `w1-slice2`. **Diff:** `git diff 2e881f0 6fb42bd`, which is this track's 25 commits (`69dceb5`..`6fb42bd`), 28 files, +3331/−133. I read every hunk. Track R's three merged commits (`a7efbcc`, `88a3bdc`, `2e881f0`) are not part of this review.

**What the diff does against the request.** Claude Code, then Codex, then Gemini CLI each get a project context, a `PROJECT_SWITCHES` row and a writer. Every other engine gets `no_per_project_switch`. The webview gained the five reasons, the `project` argument and "Turn off here" on the repository view. The two build-time decisions are both in the code:
- the "Global MCP servers" group in `RepoPane.tsx`;
- the link, home-folder and git-tracked refusals in `project_file_refused` and `refused_files_with`.

Each one has tests. All the tests the plan names exist, including Task 3's editor tests in the `mod` block at the bottom of `mcp_project_switch_tests.rs`.

**Checks.** The controller reports all four pinned gates green on `6fb42bd`: cargo 1094/0/13 ignored, vitest 187 files and 1781 tests, tsc exit 0, both gitleaks runs exit 0. I did not rerun them, so these are the controller's figures, not mine. The per-kind counts in `docs/evidence/2026-11-28-slice2/counts.txt` are identical across baseline, after-task-1 and final.

---

File: `src/components/RepoPane.tsx` (Global MCP servers group, row action; plan Task 9 Step 6)
Lens: Verification
Guideline: A UI outcome with no screenshot from a running build is not evidence. Task 9 Step 6 needs a screenshot that Karthik accepts.
Why: The SDD ledger ends at "Step 6 (screenshot) → checkpoint 5 for the coordinator". No capture exists of the before, "Off here" and after-Undo states, and nothing corroborates them with the `jq` line. Every UI claim in this diff rests on happy-dom tests only.
Suggested action: Run the dev app from this branch. Capture the `metrics-board` row before the switch, after "Turn off here" and after Undo, each with the `jq` line. Karthik accepts or rejects.

File: `src-tauri/src/mcp/registry.rs:590-595` (`PROJECT_SWITCHES` Gemini row)
Lens: Verification
Guideline: The plan's Q5 says "Each other engine follows its own live check". `verification.md` says an incomplete verification item is not merged until Karthik accepts the gap in writing.
Why: The Gemini writer is live for every machine. Its trusted-folder write has never run for real: no "Blocked" in `gemini mcp list`, no Undo. `g6-gemini.txt` covers only the untrusted refusal. The deferral was accepted by the coordinator under the standing order, not by Karthik.
Suggested action: Ask Karthik to accept the gap in writing when push is raised, or to run the pending human step in the plan's "Human gates" first. Otherwise hold the Gemini row back until that check passes.

File: `src-tauri/src/mcp/switch/ops.rs:1094-1151`
Lens: Simplicity
Guideline: Minimum code. Two near-identical branches should be one helper.
Why: The Codex and Gemini arms repeat about 25 lines: the refusal re-check, reading the body, the "already so" test, the invariant check, `create_dir`, `before_write` and `safe_replace`. Only the editor, the checker, the format and one Gemini guard differ.
Suggested action: Write one `write_project_file(path, edit, check, format)` helper and keep the Gemini "no file and asked on" early return before it. Not blocking.

File: `src-tauri/src/mcp/switch/ops.rs:529-556`
Lens: Simplicity
Guideline: No second copy of existing logic.
Why: `contexts_in` re-implements `contexts_for`'s engine ordering and its keeper append (lines 402 and 545 are the same `keeper` lookup).
Suggested action: Pull the "engines with an item, then the keeper" ordering into one function that takes a registration iterator. Not blocking.

File: `src-tauri/src/mcp/switch/context.rs:346,372`
Lens: Surgical
Guideline: New code should name things truthfully.
Why: `ProjectFileSeen` holds Gemini's settings file too, but the binding and the parameter are both called `codex`.
Suggested action: Rename both to `own_file`.

File: `src-tauri/src/mcp/switch/edit/codex_project.rs:75-80`
Lens: Simplicity
Guideline: One line a reader gets at a glance.
Why: In the `gap` match, two arms return `"\n"`, and the comment on the second arm describes a case the first arm already covers.
Suggested action: `let gap = if text.is_empty() { "" } else { "\n" };`

File: `src-tauri/src/mcp/switch/mod.rs:8`, `project.rs:1-2`, `context.rs:156`, `mcp_project_switch_tests.rs:1-2`
Lens: Verification
Guideline: A comment must be literally true. Task 10 Step 2 asks for a grep of claims this slice makes false.
Why: Four comments are now false:
- `mod.rs:8` sits in a hunk this diff edited and still says "No screen calls those commands yet", although RepoPane now calls them. `harness.md` dropped the same sentence.
- `project.rs:1-2` speaks of "the two checks Codex's per-project file needs", but Gemini's file needs them too.
- The `NeedsTrust` doc at `context.rs:156` says "Codex reads the repo's file only…", which also applies to Gemini.
- The test file's header names only Claude Code's switch.

Suggested action: A `docs:`-style comment fix of those four lines.

File: `src-tauri/src/mcp/switch/context.rs:55` (module doc)
Lens: Verification
Guideline: The doc must match the code.
Why: The doc lists "machine mechanism could not be read → `FileUnparseable`" before `NeedsTrust`/`RepoFileTracked`. `in_project` evaluates `standing.or(machine_fault)`, so `NeedsTrust` wins. The ledger had deferred this from Task 5 and nothing closed it.
Suggested action: Move that bullet below the trust and git bullet.

File: `.claude/DESIGN.md:893-922`
Lens: Surgical
Guideline: Insert a new paragraph without changing the meaning of the sentences around it.
Why: The Global MCP servers text went in between "(warning))." and "The engine's brand mark the Engine column drew beside its name did not move". That sentence now reads as if it were about the new group.
Suggested action: Put the Global group text after "a detail is a string." as its own paragraph.

File: `src-tauri/src/mcp/switch/project.rs:46,53,110`
Lens: Simplicity
Guideline: Don't open up surface nobody calls.
Why: `CODEX_PROJECT_FILE`, `GEMINI_PROJECT_FILE` and `resolves_to_itself` are `pub`, and nothing outside `project.rs` uses them.
Suggested action: Make them private, or `pub(crate)`.

---

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | Task 9 screenshot not taken or accepted, so the UI claims have no evidence | Verification | Yes |
| 2 | Gemini project row is live with its trusted-folder write check unrun; Karthik's written acceptance is absent | Verification | Yes, until Karthik accepts in writing or the row is held back |
| 3 | Codex and Gemini write arms duplicated in `switch` | Simplicity | No |
| 4 | `contexts_in` duplicates `contexts_for`'s ordering and keeper append | Simplicity | No |
| 5 | `ProjectFileSeen` bound as `codex` for Gemini too | Surgical | No |
| 6 | Redundant `gap` match in `append_stub` | Simplicity | No |
| 7 | Four comments made false by this slice (`mod.rs:8` and others) | Verification | No |
| 8 | `context.rs` doc's reason order disagrees with `in_project` | Verification | No |
| 9 | DESIGN.md insert splits a paragraph and changes what a sentence refers to | Surgical | No |
| 10 | Three `pub` items in `project.rs` with no outside caller | Simplicity | No |

**Verdict: Trim first.** No code change has to come out. What blocks the push is the two open human gates, in order:
1. The Task 9 screenshot, accepted by Karthik.
2. The Gemini CLI trusted-folder write and Undo live check, or Karthik's written acceptance of that gap.

Repeat offender for Gate 3: comments describing a module's callers or scope ("No screen calls…", "Codex's…") go stale when a sibling engine or surface lands, even in hunks the diff itself touched.

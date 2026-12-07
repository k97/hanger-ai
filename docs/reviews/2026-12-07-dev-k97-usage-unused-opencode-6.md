# `--dev` review: k97/usage-unused-opencode, skills skip hidden folders and same-name rows

- Artifact: `git diff fddaad0f f41d8aa8 -- . ':!docs/reviews'` (commits `ab741c10` docs(plan), `ac231936` and `00b3ea45` fix(scanner), `f41d8aa8` feat(global))
- Pinned ref: `f41d8aa8af832eda66c87824ee3985af1cc70044`
- Reviewer: independent (fresh `general-purpose` subagent, read-only in the shared checkout; gates and plants run in a detached worktree)

---

# `--dev` gate: `k97/usage-unused-opencode`, pinned at `f41d8aa8af832eda66c87824ee3985af1cc70044`

**Verdict: Trim first.** One blocking finding: two same-name skills in the same parent folder still draw identical rows. Everything else passes.

**Fix this before you merge or push: I left a stray directory in the shared checkout.** By mistake I pointed my first `cargo test` at `CARGO_TARGET_DIR=…/butterflyfish/src-tauri/target-review-unused`. I killed it within seconds. It left `src-tauri/target-review-unused/` behind: 1,330 untracked files, not gitignored. They show as `??` and a `gitleaks --no-git` run from the root would walk them. My `rm -rf` was denied by permissions. Please remove it: `rm -rf src-tauri/target-review-unused`. Nothing else in the checkout was touched.

Base `fddaad0f`. I read the diff `git diff fddaad0f f41d8aa8 -- . ':!docs/reviews'`, all four commit bodies, the plan, and its `--plan` review.

## What I ran
All runs were in a detached worktree at f41d8aa8 under the scratchpad, with Cargo's target directory in the scratchpad too. The worktree has since been removed and `git worktree list` confirms it.

| Gate | Result |
|---|---|
| `npx vitest run` (root) | exit 0, 329 files, 3870 tests passed |
| `cargo test` (`src-tauri/`) | exit 0, 2760 passed, 0 failed, 62 ignored, 131 test binaries |
| `bunx tsc --noEmit` | exit 0 |
| `gitleaks detect --source .` | "no leaks found", 3162 commits scanned |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | exit 0, "no leaks found" |

- `engine_status_tests::a_relative_entry_holding_the_binary_is_not_a_hit` passed inside the full run, so it needed no rerun from the main checkout.
- **Real store, read-only, at mtime 20:29:41.** Per-kind counts: rule 3/19, skill 595/218, subagent 302/4, tool 81/2. That is exactly the plan's "expected after" table.
  - 0 global skill rows under `.staging/` or `.trash/`; 7 under `.system`.
  - Running at the time: the release app (pid 53719). No dev app.
  - `lsof` on the db showed no holder, so the writer is unidentified. This read was not taken straight after a branch-build scan.

## Plants
All were reverted by inverse edit, and the tests went green again afterwards.

| # | Mutation | Result |
|---|---|---|
| F1 | Drop the step-up (`if (false && dirs.includes(shared))`) | Red: "labels each copy of a shared name…", and Global's "tells two skills of one name apart…" |
| F2 | `chipTitle` never passed in `ProfilePane` | Red: "tells two skills of one name apart…" |
| F3 | Drop the `kind === "skill"` guard | Stayed green, 1895/1895 in `src/components/`. The guard is unpinned. |
| R1 | `.system` kept at any depth | Red: `hidden_below_skills_root_keeps_only_a_top_level_system`. The walk and sweep tests stayed green; the predicate test is the one that pins this. |
| R2 | Sweep aimed at a non-existent root | Red: `a_scan_forgets_stored_skill_rows_under_hidden_folders` ("the .staging row is gone", left 1, right 0). The walk test also went red, but only because ENV_MUTEX was poisoned (`lock().unwrap()` at :3310), not on its own merits. |

The `--plan` blockers are both handled:
- **B1:** links are deleted first, and the red test seeds a `links` row.
- **B2:** the release-app caveat is in exit criterion 2.

Notes 1 and 3 to 9 are folded into the plan text. The other asset kinds are named as out of scope in the plan and in the 00b3ea45 body, and in my read every untouched category matches the baseline.

## Findings

**1.**
File: `src/utils/listRowCopy.ts:120-135` (`sameNameFolders`)
Lens: Verification
Guideline: New behaviour must meet its own stated rule, and the docs must be literally true of the code.
Why: Labels come from each copy's *parent* folder (`p.slice(0, lastIndexOf("/")+1)`), while grouping uses the frontmatter `name`. So two copies in one parent with different folder names both get the same label. Probe: `sameNameFolders([{name:"x",path:"/S/skills/a"},{name:"x",path:"/S/skills/b"}])` returns `skills` and `skills`. That is identical rows, which is the reported bug. A Finder duplicate (`foo`, `foo copy`) or a renamed folder with untouched frontmatter produces exactly this. This machine's 21 stored pairs all have different parents, so nothing shows it locally. Two docs become false for this shape:
- `known-debt.md` says "Fixed for Global's Skills group".
- DESIGN.md says "its folder below the folders the copies share", which for siblings would be `a` and `b`.

No test covers same parent with different leaf.
Suggested action: either compare the full paths, leaf included, when copies share a parent (which gives `a` and `b`) and add the sibling test, or narrow the known-debt and DESIGN.md claims to exclude this shape. The label shape is UI copy, so Karthik decides which.

**2.**
File: commits 00b3ea45 and f41d8aa8 (plan exit criterion 2)
Lens: Verification
Guideline: `shared-asset-machinery.md` requires per-kind counts from the real store after the last commit, and the plan requires naming the running processes.
Why: No after-counts appear in any commit body or the plan. My read-only read matches the expected table, but it was not taken right after a branch-build scan and the writer is unidentified.
Suggested action: carry the author's own capture, or this read with that caveat, in the report to Karthik. Not a blocker.

**3.**
File: `src/components/ProfilePane.tsx:1489`
Lens: Simplicity
Guideline: No handling for scenarios that cannot occur.
Why: `kind === "skill" ? … : undefined` guards a case the map's keys (global skill folder paths) cannot hit, and F3 shows nothing pins it.
Suggested action: drop it, or leave it as documentation. Nit.

**4.**
File: `src/utils/listRowCopy.ts:132`
Lens: Verification
Guideline: Edge cases when two options are the same size.
Why: Two sibling folders over 12 characters that start with the same four characters get the same chip (probe: two `73ef0845-…` buckets both give `73ef…`). The tooltip still differs. There is one bucket on this machine.
Suggested action: note it, or keep enough characters to tell them apart. Nit.

**5.**
File: f41d8aa8 commit body
Lens: Verification
Guideline: `verification.md` says a description of a test is not its output.
Why: "6 tests failed before the code" is stated, not pasted. The plants are recorded as the rule requires, so this is covered.
Suggested action: none needed. Nit.

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | Same-parent copies get identical chips; "Fixed" and the DESIGN.md rule are false for that shape | Verification | **Yes** |
| 2 | Exit-criterion-2 after-counts not recorded by the author (reviewer read matches) | Verification | No |
| 3 | `kind === "skill"` guard unreachable and unpinned | Simplicity | No |
| 4 | First-four-characters cut can collide for sibling buckets | Verification | No |
| 5 | Frontend red-first described, not pasted | Verification | No |

**Verdict: Trim first.** Fix item 1, or narrow its two doc claims (Karthik's call on the label), then push. Separately, remove `src-tauri/target-review-unused/` before the merge.

Not checked: the Unused reply's skills figure (plan note 7), chip rendering under Unused mode (same `listRow` path, no test), whether Claude Code or Gemini load `.system` skills, and nothing was run in the live app. I did not save the gate report to `docs/reviews/` because I was read-only; the parent should save it.

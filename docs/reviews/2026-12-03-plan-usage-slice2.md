# `--plan` review, usage slice 2 (Show)

- Artifact: `docs/plans/2026-12-03-usage-slice2-show.md`
- Pinned ref: `906754f4`
- Reviewer: a fresh Code Reviewer subagent, read-only

The report below is the reviewer's, unedited.

---

**Gate: --plan.** I gated `/Users/karthik/Work/Labs/hanger-ai/.worktrees/usage-show/docs/plans/2026-12-03-usage-slice2-show.md` at `906754f4`, against the decisions file, the amended design and slice 1's code at `k97/usage-count` `3e0d655b`. Slice 1 has moved three commits past the `8d3095ae` the plan says it read. I read those three commits and found nothing that conflicts with the plan. Per your read-only instruction I did not save or commit this report.

**Verdict: Needs answers.** The plan matches the owner's answers. Two blockers can be fixed by editing the plan. Two decisions belong to the owner.

## Per-step table

| Step | Traceable to request? | Verifiable? | Notes |
|---|---|---|---|
| 0 Base and baselines | yes | yes | |
| 1 Name matching | yes | yes | One dead field and one dead branch (finding 5) |
| 2 One asset's usage | yes (Details, round 2) | weak | Fixtures can hide the engine id mismatch (finding 1) |
| 3 Usage section | yes | yes | |
| 4 Unused list (backend) | yes ("Filter, strict") | yes | Findings 1, 3, 4 and 5 |
| 5 Filter on Global | yes | yes | Figures come from the backend, as required |
| 6 Engines panel row | yes (signed string) | yes | |
| 7 Repository card | yes (A2) | yes | Minor issues only |
| 8 Name probe (owner runs) | yes (merge condition) | yes | |
| 9 Verify screens | yes | partly | Findings 2 and 6 |
| 10 Progress (backend) | yes (round 4) | yes | Held for the timing check, as planned |
| 11 Progress on screen | yes (round 4) | yes | Finding 2 applies to its captures |

## Findings, most severe first

1. **Blocker: the engine ids are spelled two ways, and the plan never maps one to the other (blocks Tasks 2, 4, 7).**
   - `usage_event.engine` stores `"claude-code"` (`usage/mod.rs`, `Engine::id`). The MCP registry's host ids are hyphenated too: `claude-code`, `codex`, `claude-desktop`, `claude-ai` (`mcp/registry.rs`).
   - `engines.key` and `EngineReach.engine_key` use underscores: `claude_code`, `claude_ai` (`scanner::get_engine_key`, `annotations.rs`).
   - The plan's Global Constraints say `claude_code`, and `ServerRegistration.engine_key` doesn't say which form it holds.
   - Task 2's tests insert rows by SQL. An implementer can type `'claude_code'` in both the fixture and the query, stay green, and ship a list that calls every skill unused. That is the "fixture built from the type, not the producer" failure in verification.md.
   - **Fix:** name `get_engine_key` as the one mapping, and require `usage_event` fixtures to be written through `store::commit_batch` or `Engine::id()`, never as a typed literal.

2. **Blocker: verification can read the owner's real session files (blocks Tasks 9, 11).**
   - Only the `cargo test` gate carries `env -u CLAUDE_CONFIG_DIR -u CODEX_HOME`.
   - Task 9 (steps 1 and 3) and Task 11 (step 5) launch the dev app with only `HOME` moved. `tail::roots` resolves through `engine_base`, which honours both variables.
   - If either variable is set in that shell, the worker reads the real `~/.claude/projects` or `~/.codex/sessions`.
   - **Fix:** apply the same unset to every dev-app launch, and assert the variables are absent before the launch.

3. **Owner question: one `held_since` covers both engines (blocks Task 4).**
   - The plan computes `MIN(usage_event.ts)` across every engine, then files short Claude Code history under "none is fixable here".
   - It is fixable: take `MIN(ts)` per engine, and require 30 days held for each counted loader of the asset.
   - Without that, old Codex MCP history makes the list ready while Claude Code holds a few days. That happens with a recent Claude Code install or a `cleanupPeriodDays` under 30. Claude-only skills then get listed, and slice 3 deletes from this list.
   - **Question:** per-engine history, yes or no?

4. **Owner question: "A skill or subagent nothing loads stays eligible" (blocks Task 4).**
   - The plan chose this reading without the owner.
   - "Nothing loads it" is exactly where Reach is most likely incomplete, for example an engine Hanger doesn't model.
   - Treating it as an uncounted loader fits "a doubtful match counts as used".
   - **Question:** list these assets, or leave them out?

5. **Unspecified inputs and dead code (Tasks 1, 2, 4).**
   - **Where `links` comes from is never said.** `skill_aliases(.., links, ..)` takes them, but neither Task 2 nor Task 4 says where (`links` table, symlinks in engine skill folders, or something else). A task brief can't stand alone without it.
   - **`SubagentFrontmatter.skills` does nothing.** The struct isn't `deny_unknown_fields`, so serde already ignores extra keys, and the new field is never read. Cut it and put `preloaded_skills` in `names.rs`. That also removes the slice's only change to shared scanner code.
   - **`KnownServer.plugin` has no production source.** `McpServerRow.plugin` is always `None` (`mcp/servers.rs`: set to `None` in the only builder, with a comment saying it isn't wired). Name a source or cut the plugin branch.

6. **String rules are missing from the merge conditions (blocks Task 9).** ui-copy.md requires two things before strings land: owner sign-off on first-time labels (the plan's draft table) and a `/humanizer` pass on every string. Neither is a step or a merge condition.

## Not blocking, one line each

- **Finder copies keep their creation date**, so a skill copied in yesterday can read as old and be listed. Ask the owner whether to use the later of creation date and `first_seen`. This leaves his ruling to him, not to the plan.
- **Wrong reason for blocked assets:** with Claude's folder blocked and Codex readable, Claude-only assets go into `not_shown.uncounted`. The line then says "an engine Hanger does not count", which is false for Claude Code (ui-copy.md, "literally true").
- **Details and the list disagree:** Details counts Exact matches only, while the list treats Doubtful matches and subagent preloads as used. Details can show "No calls" for an asset the list leaves out, and `NotShown` doesn't explain why.
- **Ambiguous server prefixes:** "longest namespace wins" picks one of two candidates (`my` vs `my__server`), so the shorter one can be listed unused. Matching every candidate fits "doubtful counts as used".
- **Gate command differs:** `env -u … cargo test` is not the pinned `cargo test`. Run both, or get the variant ruled on.
- **Untested fallback:** no test can fail on the `first_seen` fallback for skill age, because APFS always gives a birth time.
- **Task 7, nested repositories:** a call counts for both of two nested linked repositories, while Task 2 labels it with the deepest one only.
- **Task 7 copy:** "In sessions started in this folder" overclaims, because Claude Code records the working directory on every line, not where the session started.
- `invariants.md` still says store version 8; the plan already says to report that and not fix it.

## What I checked and found right

- Every owner answer, rounds 1 to 4, including the signed strings, the dating by kind, the merge conditions and the deferred permission probe.
- The name parser's splits, the Clear cutoff, how `Observed` is emptied and set, and ipc numbering (77 is the last entry, so 78 is next).
- The frontend symbols the plan names: `ViewControl`'s props, `mcpReviewOnly`, `StateFilter` allowing `null`, `USAGE_KEEPS_LINE`, the Actions section, GelMeter's `line` tone, `NeedsReviewPane` using `ScanStatusIndicator`, `CONTEXT_NOTE`. All exist as described.
- Figures come from the backend throughout. The tests in Tasks 4 and 5 that compare figures to rows can fail.

## Blocking questions, in order

1. Fix the engine id mapping and the fixture rule (finding 1) before Task 2 starts.
2. Unset `CLAUDE_CONFIG_DIR` and `CODEX_HOME` for every dev-app launch in Tasks 9 and 11 (finding 2).
3. Owner: track history per engine (finding 3)?
4. Owner: are assets nothing loads eligible (finding 4)?
5. Where do the `links` for `skill_aliases` come from, and do the `skills` field and the plugin branch get cut (finding 5)?
6. Add owner sign-off on the strings and a `/humanizer` pass to the merge conditions (finding 6).

I did not compare the prototype frames, which are drawn by JavaScript, so the plan's note that the frames' Sort options are wrong is unverified. I did not run anything: no tests, no app, no worktrees.

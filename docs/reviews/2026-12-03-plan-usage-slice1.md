# Plan gate: usage counting, slice 1 (2026-12-03)

Gated: `docs/plans/2026-12-03-usage-slice1-count.md` against the spec `docs/plans/2026-12-03-usage-prune-design.md`. Fresh reviewer; nothing built or run.

## Verdict: Needs answers

## Blocking, in the order they bite

1. **Names with spaces are silently dropped (Task 2).** `name_ok` forbids whitespace and "call_id, names and tools pass `name_ok`" (plan 105, 163). Subagent types such as `Code Reviewer` are ordinary; those calls vanish and `skipped` does not rise. CodeBurn only trims (`parser.ts:1301-1311`); spec 40 counts subagents by type.
   Recommend: whitespace ban for typed commands only, with a charset there (`A-Za-z0-9._:-`, since a spaceless pasted string passes today); other names trimmed, 1..=200, no control chars; a rejected name adds to `skipped`; test `"Code Reviewer"`.
2. **An unreadable MCP config reads as "Reading" (Task 6).** `engine_denials` matches only `macOS blocked access to ` or `Permission denied: ` (plan 362). `mcp/discover.rs` `read_one` records `detail: e.to_string()`, so the line is `~/x: Permission denied (os error 13)` or `Operation not permitted (os error 1)`. The row's own description lists MCP server configs. Breaks spec 68 and Review Focus 5.
   Recommend: also match `(os error 13)` / `(os error 1)` (macOS wording for the latter) and add a real `chmod 000` MCP config case to the tests.
3. **Where do the tables live? (owner, before Task 3).** The plan's claim is half right. Older `init_db` skips every step (`preferences.rs:259-690`), so the old app opens a v9 store. `open_read_only` refuses it (`store_read.rs:78`), and that takes down more than external MCP clients: the installed app's own Ask tools run through the same child (`lib.rs:921`, `agent/mcp_client.rs:86`, `mcp_server/agent.rs:307` → `tools::scanned`). After merge, any ordinary dev run under the real HOME triggers it until the next release is installed.
   Options: (a) as planned, worktree plus fake HOME, protection ends at merge; (b) a separate `usage.db` with its own `user_version`; (c) a separate dev data directory for debug builds; (d) a compatible read, which cannot help the already shipped v0.10.0.
   Recommend (b): `hanger.db` is untouched, no forced version-pin edits, no backfill contention with the main store, nothing leaks into export. Keep the gate keys in that file so "Turn off wins" stays one transaction. It departs from the research's "migration 9", not from spec 52's wording; owner's call. If (a), correct the plan's claim and accept it in writing.
4. **Turning counting back on: are calls made while off counted? (owner, before Task 3).** As specified, yes: offsets do not move while refused, so the next sweep reads the whole gap. Clear sets a cutoff, Turn off does not, and neither plan nor copy says. Recommend: count them (matches "backfill what is on disk") and say so in the Data row text; otherwise set a cutoff on re-enable. Pin either with a test.
5. **O1-O5.** O1 accept (slice 2 needs sessions, deleted files cannot be re-read; a hash, no path). O2 accept (stricter than P1 and provable). O3 accept (not counted in slice 1). O5 accept `No saved key found`. O4 gates Tasks 7, **8 and 9** (the header names only 7), as spec 94 gives no label sign-off. In that sign-off fix two strings that omit subagents ("which skills and MCP servers ..." in the notice headline and the Session files description), and "Reading" being both a group title and a state.

## Non-blocking, ranked

1. **`cargo test` can read real sessions.** `tail::roots(fixture_home)` goes through `engine_base`, which honours `CLAUDE_CONFIG_DIR` and `CODEX_HOME` (`agents.rs:506`, `CONFIG_DIR_ENVS` 485). Task 5 test 2 and anything else calling `roots` would sweep the real folders in a shell that exports either (unset in this review's shell). Build `Root`s by hand in tests, or clear both under a mutex; add it to Global Constraints.
2. **Observed state is underspecified (Tasks 4-6).** `RootReport` carries only the root `dir`, so `paths`/`reveal` cannot name the offending folder that Task 8 Step 5 expects. Whether a sweep replaces or merges `Observed` is unsaid (merging makes Blocked sticky). A `sweep` that returns `Err` has no defined state, and the module may not log: the row can stay `Reading` forever. Add the blocked path, replace per completed sweep, and say what an error shows.
3. **Weak tests.** Canary test: the malformed, wrong-typed and oversized lines must carry a prefilter token and the test must assert `skipped >= 3`, or they never reach the parser. Source scan: add `print!`, `eprint!`, `dbg!`, `track_event`, `tracing`. "not during onboarding" cannot fail through rendering (`App.tsx:1927` returns early); assert `get_usage_state` is not invoked.
4. **Codex fixture is built from a state the producer does not write.** At `openai/codex@f85a6e05`, `rollout/src/policy.rs` persists `McpToolCallEnd` only in Legacy history mode and `McpToolCall` items only in Paginated. "c1 in both shapes" in one rollout is insurance, not the real case; add one rollout per mode and cite this next to "Unverified".
5. **Claude fixtures are hand-written too.** The first real run is the only producer check. Make it runnable in Owner steps: counts by `kind` and `sum(skipped)` from the usage tables, compared in magnitude with research §4.
6. **Budgets (Task 4 Step 5).** 45 files hides the cost of one commit per file at about 1,600; add that case. Run with `--test-threads=1`; measure RSS on a run that does not also generate the 270 MB. Cold cache and 8 GB stay unproven, as the plan says.
7. **Load.** Each watch event leads to a full walk after 1 s, so a live session sweeps about once a second; set a minimum interval (5 s). `spawn` in `setup` runs backfill against the startup scan; research §5 put it after the scan.
8. **Permissions polling.** "Every 2 s while a state is `null`" never ends while the notice is unanswered. Poll only when counting and answered, or refetch on focus alone. State how repo paths are normalised before comparing `linked` with `ProjectScan.path` (`scanner.rs:1955`), else "Not checked yet" can stick.
9. **Task 1.** TCC grants are per bundle id, so a never-used id on the owner's own account is a clean subject; a new macOS user is not needed, and the probe records no names. Say that Tasks 2-5 need not wait, and that only the owner can run Step 2 (an agent may build the probe).
10. **Smaller.** Typed counting stores built-ins (`/clear`) too, unlike research §5 (match inventory); fine if slice 2 filters, say so. `SINCE_KEY` has no reader until slice 3, against the plan's own rule at line 58. Coordinator runs need port 8397 free of a peer's dev app.

## Departures from the spec

Justified: button press starts reading (O2), `session_ref` (O1), hashed path, call-id dedupe replacing message-id, MCP name matching deferred, `Nothing to read` and the null state (strings go to O4), banner only on Permissions until figures exist, repositories as one row. Needs owner: O5, blocking 3 and 4. Wrong: blocking 1 and 2.

## Claims checked against the tree

Hold: `STORE_VERSION` 8 (`preferences.rs:9`); the pinned-8 lines in the three test files; `parse_iso_ms` (`provenance.rs:234`) and `TS_MS`; `classify_denial` (`scanner.rs:361`); both denial sentence forms; `set_preference`'s `has_changed` block (`lib.rs:2816`); `scan_targets` shared by `start_scan` and `run_scan`; the three `SettingsPane` builders; `DisclosureBanner` `defaultOpen`/`wrap`; PostHog autocapture and recording off; `.worktrees/` ignored; CodeBurn commit, URL, licence, extractor names and both typed openers. Not checked: `ipc.md` numbering, `canonical` path equality, README guard output.

## Per step

| Step | Traceable? | Verifiable? | Notes |
|---|---|---|---|
| T1 spike | yes (spec 70) | owner only | non-blocking 9 |
| T2 parsers | yes | yes | blocking 1; NB 4, 5 |
| T3 store | yes | yes | blocking 3, 4 |
| T4 sweep | yes | yes; budgets partial | NB 1, 2, 3, 6 |
| T5 worker | yes | yes (one timing test) | NB 1, 7 |
| T6 states | yes | yes | blocking 2; NB 2, 8 |
| T7 notice | yes | tests and capture | O4; NB 3 |
| T8 Permissions | yes | tests and capture; macOS block unprovable | O4, O5 |
| T9 Data | yes | yes | O4 |
| T10 docs, proof | yes | yes | blocking 3 |

# Unused filter: loosen the rule, count OpenCode, read compressed Codex history — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Global's "Unused in 30 days" filter lists skills and subagents from the shared `~/.agents` store again. OpenCode's skill and subagent calls, and the calls in Codex's compressed sessions, count toward "used".

**Architecture:** Three changes on the existing usage pipeline (`src-tauri/src/usage/`).
1. `show.rs`'s unused verdict lists an asset when every loader that counts its kind is ready and silent. Each tab reports the uncounted loaders through the existing `AlsoLoads` shape.
2. OpenCode is read from its SQLite store by a new `usage/opencode.rs`, through the same `store::commit_batch` and `usage_source` cursor the JSONL engines use.
3. `tail.rs` decodes Codex `.jsonl.zst` rollouts with the pure-Rust `ruzstd` decoder.

**Tech Stack:** Rust (rusqlite bundled, serde_json, ruzstd 0.9), React 19 + TypeScript, Vitest.

**Spec:** this file's "Ruling" section, read with `docs/plans/2026-12-03-usage-slice2-show.md` ("Data rules", "One matching rule", "What 'unused' rests on", Task 5) and `docs/plans/2026-12-03-usage-slice2-decisions.md`. Plan reviews: `docs/reviews/2026-12-07-plan-2026-12-07-usage-unused-loosen-opencode.md` (F1–F13) and `…-2.md` (B1, N1–N11). Each finding is cited where it lands.

## Ruling (Karthik, 2026-12-07, in session)

- **Loosen the filter.** This reverses "Filter, strict" (`docs/plans/2026-12-03-usage-slice2-decisions.md:20`) and the "Counted-only" rule (`docs/plans/2026-12-03-usage-slice2-show.md:112`). Why: the strict rule can never list a `~/.agents` skill on a machine where Gemini CLI, Zed or Antigravity CLI also read the store. On this Mac 593 of 604 global skills and 300 of 302 global subagents live there (store query, 2026-12-07). The filter showed one MCP server and no skill.
- **Count OpenCode for skills and subagents.** Evidence from this Mac's `opencode.db`: `session_part` rows with `data.name = 'skill'` carry the skill as `data.state.input.id` (117 calls, 52 skills since 2026-11-24). Rows with `data.name = 'subagent'` carry the agent as `data.state.input.agent`.
- **Read compressed Codex history.** This reverses slice 1's "no `zstd` dependency" (`docs/plans/2026-12-03-usage-slice1-count.md:37`). 33 of the 38 Codex rollouts here are `.jsonl.zst`, and the store holds 6 Codex calls in total.
- **Antigravity CLI is Task 8, gated.** Run it only on the owner's word.

## Global Constraints

- **Engine ids** are `agents.rs` ids, `"opencode"` and `"antigravity"`. `show.rs::key_of` maps them through `scanner::get_engine_key` (`"opencode"` → `"opencode"`).
- **What leaves an OpenCode row:** the part id, `time_created`, the kind, the skill or agent name, the session id, the session's `directory`, and whether the session has a `parent_id`. Never the prompt, output, content, metadata or arguments (`usage/mod.rs` header).
- **Names** pass `name_ok` (1–200 chars, no control chars). Call ids do too (`usage/mod.rs::collect`).
- **Clear and Turn off.** Clear's cutoff and Turn off's gate apply as they do today (`store::commit_batch`, `store::reading_allowed`).
- **Copy.** Two strings change. Both were **signed off by Karthik on 2026-12-07, in session, exactly as below** ("both look good"; `.claude/rules/ui-copy.md`). Land them verbatim:
  - **The note under the chip.** It is a new string, not `usageAlsoLoads`: that one was signed for a card of at most 4 rows, and Global lists hundreds (review F4).
    - One engine: `"{A} also loads some of these. Hanger can't see calls there."`
    - Two engines: `"{A} and {B} also load some of these. Hanger can't see calls there."`
    - Three or more: `"{A} and other engines also load some of these. Hanger can't see calls there."`
    - No count is drawn, because a figure from `.length` would be frontend counting.
  - **The Data switch:** `"Claude Code: skills, MCP servers and subagents. Codex: MCP servers. OpenCode: skills and subagents. Other engines are not counted. If you turn this back on, calls made while it was off are counted too, as long as the engine still keeps them."` The old ending, "as long as the session files are still there", is not true of a database (review F4).
- **Strings left as they are** (review 2, B1; decided in session 2026-12-07 under the standing order, **not signed** — Karthik can overrule). The switch label "Count calls from session files", "Your session files are not changed.", `usageCopy.ts:94`, `:96`, `:111`, `:145`, `:148` and the Permissions row "Session files" stay. Each stays literally true: `opencode.db` is the file OpenCode keeps its sessions in, Hanger opens it read-only and never changes it, and the Permissions row already names it when it refuses (`permissions.rs:120-140`). The switch's old ending was dropped for a different reason: a database prunes sessions without the file going away.
- **No frontend counting** (`no-frontend-counting.test.ts`). The backend sends every figure.
- **README tests region.** No new test file is added, so the region does not move. If one is added, regenerate it in the same commit (`.claude/rules/readme.md`).
- **Commits.** Each production change under `src-tauri/src/` gets its own red/green cycle and commit (`.claude/rules/verification.md`). A test that existed before the change and goes red on its first run proves nothing alone. So each new test whose red is only "doesn't compile" also gets one planted mutation in a detached worktree, reverted by inverse edit (review F5).
- **Dependency.** `ruzstd = "0.9"` (MIT, pure Rust, `rust-version` 1.87; the toolchain here is 1.97.1). Only its decoder is used. No C build, no `zstd` C binding. `THIRD-PARTY-NOTICES.md` lists ported code, not Cargo crates, so ruzstd gets no section there (review 2, N11).
- **Comments that go stale** and move in the commit that falsifies them (review 2, N11): the `usage/mod.rs` header (which engines are read), `show.rs:23` (above `ENGINES`), `tail.rs:6-8` and `:219` (".jsonl only"), and `THIRD-PARTY-NOTICES.md:286-287` ("reads every `.jsonl`").

## Review Focus

1. **A long read of OpenCode's live database.** OpenCode writes while Hanger reads. The read opens read-only and holds one short read transaction. It must not keep a snapshot open across commits to Hanger's store, because that starves OpenCode's checkpoints (review F7). A file Hanger can't open reports `NotReadable`, with no panic and no commit, and the sweep goes on to the next root. Pinned in Task 4 (`an_unreadable_opencode_db_reports_not_readable_and_commits_nothing`), measured in Task 9.
2. **OpenCode changes its schema again.** `part` was emptied for `session_part` before 2026-12-07. A database without `session_part` reports `Missing` and is never `NotReadable`, which Permissions would show as a refusal. Pinned in Task 4 (`an_opencode_db_without_session_part_reports_missing`).
3. **Rows that share a `time_updated`.** 13 values are shared in the real database (review F1). Neither a later sweep nor a same-millisecond write may lose one. Pinned in Task 4 (`a_part_written_in_the_same_millisecond_after_a_sweep_is_read`).
4. **An asset only uncounted engines load** (e.g. only Gemini CLI) stays unlisted and adds to `uncounted`. Pinned in Task 1, with a mutation.
5. **A corrupt or truncated `.zst`** must not stop Codex counting. It counts one skipped line, and Codex stays `Readable`. Pinned in Task 5 (`a_corrupt_codex_archive_is_skipped_and_codex_stays_readable`).

---

### Task 1: Loosen the unused verdict and report uncounted loaders

**Files:**
- Modify: `src-tauri/src/usage/show.rs` (the `verdict` closure in `unused_assets`, lines 664-677; `UnusedTab`, lines 612-616; the skill/subagent loop and the server loop that call `verdict`)
- Modify: `docs/ipc.md` (entry 79, `get_unused_assets`, line 1531: the new `also` field)
- Test: `src-tauri/tests/usage_show_tests.rs`

**Interfaces:**
- Consumes: the existing `AlsoLoads { engines: Vec<String>, names: Vec<String> }` (`show.rs:815`).
- Produces: `pub struct UnusedTab { pub engines: Vec<String>, pub not_shown: NotShown, pub also: Option<AlsoLoads> }`.
  - `also` is `None` when no listed row in the tab has an uncounted loader.
  - `engines` are the uncounted loaders' display names, first seen first, without repeats.
  - `names` are the listed rows' names (skill/subagent `name`, server name).
  - `total` gathers across kinds.

New verdict, first that applies wins. A "counting loader" is a loader that is a known `Engine` and satisfies `counts(e, of)`.
1. No loaders → `Unloaded`.
2. No counting loader → `Uncounted`.
3. A counting loader not in `ready` → `Waiting`.
4. `dated > since` → `Newer`.
5. Otherwise → `Listed(uncounted_display_names)`.

- [ ] **Step 1: Write the failing tests** in `usage_show_tests.rs`, with the file's helpers (`ready`, `claude_only`, `hidden`, the `S` fixture):
  - `a_skill_claude_code_and_gemini_load_is_listed_and_names_gemini`: an old, uncalled skill whose loaders are Claude Code (ready) and Gemini CLI. Assert `r.paths == [it]`, `r.tabs.skills.also == Some(AlsoLoads { engines: vec!["Gemini CLI"], names: vec![<skill name>] })`, and the same in `r.tabs.total.also`.
  - `an_asset_only_uncounted_engines_load_is_uncounted_not_listed`: loaders Gemini CLI only. Not in `paths`, `tabs.skills.not_shown == hidden(1, 0, 0)`, `also == None`.
  - `a_listed_kind_waits_while_any_counting_loader_is_not_ready`: a server whose loaders are Claude Code (ready) and Codex (under 30 days of history). Not listed, `tabs.servers.not_shown == hidden(0, 1, 0)`.
  - `a_tab_with_no_uncounted_loader_has_no_also`: the existing claude-only listed skill. `also == None` on `skills` and `total`.
- [ ] **Step 2: Run** `cd src-tauri && cargo test --test usage_show_tests`. The four fail.
- [ ] **Step 3: Mutation-prove** the second and third tests (they also pass under the old verdict once `also` exists; review F5). In a detached worktree (`git worktree add --detach /tmp/verify-t1 HEAD`), bring Step 1's uncommitted tests over with `git diff -- src-tauri/tests/usage_show_tests.rs | git -C /tmp/verify-t1 apply` (never `cp`; review 2, N8), write the new verdict, then:
  - delete rule 2 and show the second test red;
  - move rule 3 after rule 5 and show the third test red.

  Record both runs in the task report, then remove the worktree.
- [ ] **Step 4: Implement** the verdict above and `UnusedTab.also`, with `Verdict::Listed(Vec<String>)` carrying the names.
- [ ] **Step 5: Run** `cargo test --test usage_show_tests`. The four new tests pass. **List every test that now fails** (review F6 found at least `a_server_claude_desktop_or_an_unknown_engine_also_holds_is_not_listed` :824, `each_tab_counts_only_its_own_kind_as_not_shown` :919, `a_global_skill_under_a_linked_repository_keeps_its_reach` :1128, and `the_reply_is_flat_json_as_ipc_md_entry_79_says` :1153 for the new key). For each one:
  - confirm the failure is this ruling, i.e. an asset with a ready, silent counting loader plus an uncounted one;
  - change its expectation, rename it to say what it now pins, and change no other assertion.

  `each_tab_counts_only_its_own_kind_as_not_shown` loses its per-tab `uncounted` case. Give it a Gemini-only asset so that bucket stays covered.
- [ ] **Step 6: Update `docs/ipc.md` entry 79** with `also`: its shape, the `null` rule, and that `names` are the listed rows.
- [ ] **Step 7: Run** the full `cargo test` from `src-tauri/`. It passes.
- [ ] **Step 8: Commit** in two parts (forced test edits are reported separately):
  - `feat(usage): list an unused asset when every engine that can count it is silent` (show.rs, the new tests, ipc.md);
  - `test(usage): strict-rule expectations follow the 2026-12-07 ruling`, naming each changed test.

  If the first commit cannot pass the gates without the JSON key list, combine them and name the forced edit in the body.

### Task 2: The note under the chip

**Files:**
- Modify: `src/types/usage.ts` (`UnusedTab`, line 98)
- Modify: `src/utils/usageCopy.ts` (new `usageUncountedLoaders`, beside `unusedLine` at line 108)
- Modify: `src/components/ProfilePane.tsx` (line 1342, `unusedNote`)
- Modify: `.claude/DESIGN.md:1044-1050` (the chip line is `unusedLine` plus the note now; review 2, N6)
- Test: `src/components/ProfilePane.unused.test.tsx`

**Interfaces:**
- Consumes: Task 1's `also: { engines: string[]; names: string[] } | null`.
- Produces:
  - `UnusedTab.also: { engines: string[]; names: string[] } | null` in `src/types/usage.ts`;
  - `export function usageUncountedLoaders(engines: string[]): string` in `usageCopy.ts`, returning the signed note for 1, 2 or 3+ engines. Branching on the list's length picks a wording; no figure is drawn. Do not touch the guard's allowlist; if the guard goes red, stop and report (review 2, N11).
- `also.names` is not read by the note. It comes with the reused `AlsoLoads` shape and is left unread on purpose.

- [ ] **Step 1: Write the failing tests.**
  - `usageUncountedLoaders` returns each signed form for `["Gemini CLI"]`, `["Gemini CLI", "Zed"]` and `["Gemini CLI", "Zed", "Amp"]`.
  - In `ProfilePane.unused.test.tsx`: with `tabs.total.also = { engines: ["Gemini CLI"], names: ["brand-voice"] }` and rows drawn, the note is `unusedLine(…)` followed by a space and `usageUncountedLoaders(["Gemini CLI"])`. With `also: null`, the note is exactly `unusedLine`'s output; the existing line-219 assertion still holds.
- [ ] **Step 2: Run** `npx vitest run src/components/ProfilePane.unused.test.tsx src/utils` from the repo root. They fail.
- [ ] **Step 3: Implement.** Every typed `UnusedTab` fixture gains `also: null`. tsc lists them; the edit is forced, combined, and named in the commit body.
- [ ] **Step 4: Run** `npx vitest run` (the full suite, repo root) and `bunx tsc --noEmit`. Both pass, exit 0.
- [ ] **Step 5: Commit** `feat(global): the unused note names the engines Hanger can't see`.

### Task 3: Parse an OpenCode tool part

**Files:**
- Create: `src-tauri/src/usage/opencode.rs`. Header: ported from CodeBurn (`THIRD-PARTY-NOTICES.md`) at `c69d597355e250accf6f4f94bdee428c2c82198a`, `src/providers/session-message.ts:121-130` (`buildAssistantCall`). Differs from it in four ways:
  - it reads `session_part` and the `name` key, where CodeBurn reads `part` and the `tool` key (review F2);
  - the skill is in `input.id`;
  - the subagent tool is `subagent` with `input.agent`;
  - no MCP and no tokens.
- Modify: `src-tauri/src/usage/mod.rs` (`pub mod opencode;`; split `collect` so a caller can pass a time in ms)
- Test: `src-tauri/tests/usage_parse_tests.rs`

**Interfaces:**
- Produces, in `usage/mod.rs`: `fn collect_at<'a>(found: impl IntoIterator<Item = Found<'a>>, ts_ms: Option<i64>, in_subagent: bool, folder: Option<&str>) -> Result<Parsed, BadLine>`. `collect` becomes `collect_at(found, timestamp.and_then(parse_iso_ms), …)`, with unchanged behaviour.
- Produces, in `usage/opencode.rs`: `pub fn calls_in_part(data: &[u8], ts_ms: i64, in_subagent: bool, folder: Option<&str>) -> Result<Parsed, BadLine>`. `data` is the `session_part.data` JSON.
  - `type == "tool"` and `name == "skill"` → `Kind::Skill`, named by `state.input.id`.
  - `name == "subagent"` → `Kind::Agent`, named by `state.input.agent`.
  - `call_id` is `data.id`.
  - Every `state.status` counts (`completed`, `error`, `pending`, `running`), as `claude.rs` counts a `tool_use` whatever its result. 7 of the 117 skill parts here are `error` (review F9).
  - Anything else gives an empty `Parsed`. Unparsable JSON gives `Err(BadLine)`.
  - Older OpenCode spellings (`part` table, `tool` key, `task`/`subagent_type`) are not read. No database here holds them, and a fixture of them would be built from CodeBurn's types, not from OpenCode (review F2).

- [ ] **Step 1: Write the failing tests** in `usage_parse_tests.rs`. Fixtures copy the real shape, whose `state` keys are `status, input, content, metadata`:
  - `an_opencode_skill_part_is_one_skill_call`: `{"type":"tool","id":"toolu_1","name":"skill","state":{"status":"completed","input":{"id":"grilling"},"content":"SECRET","metadata":{"note":"SECRET"}}}` gives one call: `Kind::Skill`, name `grilling`, `call_id == "toolu_1"`, the given ts and folder.
  - `an_opencode_subagent_part_is_an_agent_call_by_its_agent`: `{"type":"tool","id":"toolu_2","name":"subagent","state":{"status":"completed","input":{"agent":"general","prompt":"SECRET"}}}` gives `Kind::Agent`, name `general`.
  - `an_errored_opencode_skill_part_still_counts`: status `error` gives one call.
  - `an_opencode_part_keeps_no_content_metadata_or_prompt`: `format!("{:?}", parsed)` does not contain `SECRET` for either fixture.
  - `other_opencode_tools_and_text_parts_are_no_call`: `name: "read"`, and `type: "text"`, each give an empty result.
  - `an_opencode_name_over_200_chars_is_rejected`: `rejected == 1`.
  - `bad_opencode_json_is_a_bad_line`.
- [ ] **Step 2: Run** `cargo test --test usage_parse_tests`. They fail.
- [ ] **Step 3: Implement** `collect_at` and `calls_in_part`, with private serde structs declaring only the fields read (as `claude.rs` does).
- [ ] **Step 4: Run** `cargo test --test usage_parse_tests`. It passes, and the Claude Code and Codex parse tests still pass unchanged.
- [ ] **Step 5: Commit** `feat(usage): read a skill or subagent call from an OpenCode part`.

### Task 4: Sweep OpenCode's database as a third engine

**Files:**
- Modify: `src-tauri/src/usage/mod.rs` (`Engine::OpenCode`, `id() == "opencode"`)
- Modify: `src-tauri/src/usage/tail.rs`:
  - `roots` gains `Root { engine: Engine::OpenCode, dir: home.join(".local/share/opencode") }`;
  - `sweep_with_progress` lists an OpenCode root with `opencode::list_db` and reads it with `opencode::read_db` after every file root;
  - every `match` on `Engine` stays exhaustive: the file-path arms at `:176`, `:341` and `:360` get `Engine::OpenCode => unreachable!("read by opencode::read_db")`, which is accepted (review F3). The `session_ref` match at `:408` already has a `_` arm and needs none (review 2, N11).
- Modify: `src-tauri/src/usage/opencode.rs` (`list_db`, `read_db`)
- Modify: `src-tauri/src/usage/show.rs`:
  - `ENGINES` gains `Engine::OpenCode`;
  - `counts`: `ClaudeCode` → all kinds, `Codex` → `Server`, `OpenCode` → `Skill | Subagent`;
  - `server_hits`' `match engine` (`:206-209`) gets `Engine::OpenCode => Vec::new()`.
- Test: `src-tauri/tests/usage_sweep_tests.rs`, `src-tauri/tests/usage_show_tests.rs`

**Interfaces:**
- Consumes: Task 3's `calls_in_part`; `store::{commit_batch, sources, reading_allowed, SourceRow, Commit}`.
- Produces:
  - `pub fn list_db(root: &Root) -> RootReport`:
    - first probe `opencode.db` with `std::fs::File::open`, because a rusqlite open failure carries no `io::Error` for `state_for_error` to classify (review 2, N10): an io refusal gives `NotReadable`/`BlockedByMacos` per `state_for_error`, and an absent file gives `Missing`;
    - `Readable` when it then opens read-only and has a `session_part` table;
    - `Missing` when the table is absent;
    - `SQLITE_BUSY`/`SQLITE_LOCKED` keeps `Readable` (review 2, N3): the next sweep tries again, and a lock is not a refusal for Permissions to show;
    - `NotReadable` for any other open or query failure (corrupt, not a database).
  - `pub fn read_db(conn: &mut Connection, root: &Root, report: &mut RootReport, gate: fn(&Connection) -> rusqlite::Result<bool>) -> rusqlite::Result<Commit>`. The sweep passes `store::reading_allowed`, as `Source.gate` does (`tail.rs:309-310`; review 2, N2). `Err` is only ever Hanger's own store. A `SQLITE_BUSY`/`SQLITE_LOCKED` from OpenCode's database commits nothing and leaves the cursor and `Readable` as they were.

**What changes on screen once OpenCode is in `ENGINES`** (review F3):
- **Details.** A skill or subagent that OpenCode called gains an OpenCode line with its calls. Details lists loaders plus any engine with a matching call (`show.rs:503-510`), and `agents.rs` does not make OpenCode a loader of `~/.agents`.
- **Unused filter and both the chip line and the switch** count OpenCode as a counted engine for skills and subagents.
- **Repository card.** It counts OpenCode calls whose `directory` falls in the repository, and can say "Hanger holds OpenCode calls only since …".
- **Permissions › Sessions** names the OpenCode folder when it refuses.
- **OpenCode's own subagents become counting loaders today** (review 2, N4). `agents.rs` gives OpenCode `subagents: Some("agent")`, so a subagent OpenCode loads moves from `uncounted` to `waiting`, then to listed once OpenCode holds 30 days. On a machine where OpenCode has made no skill or subagent call, `held_since` has no OpenCode date (`show.rs:409-425`), so such a subagent waits for as long as that lasts. Codex servers already behave this way with no Codex MCP call. Accepted and pinned by a test below. There are 0 such rows on this Mac.
- **Name matching ignores the engine** (review 2, N11). All 127 OpenCode subagent calls here go to its built-in agents `explore` and `general`, so they count as use of any Hanger subagent with either name. The same is true of every engine today; named, not fixed.

**Read rules for `read_db`:**
- **Open.** Open `root.dir.join("opencode.db")` with `SQLITE_OPEN_READ_ONLY | SQLITE_OPEN_NO_MUTEX` and `busy_timeout` 2 s. Never write it, never checkpoint it.
- **What is not covered.** `OPENCODE_DATA_DIR`, `XDG_DATA_HOME` and other `opencode*.db` files, which CodeBurn reads (`opencode.ts:34-39`, `:82`). Hanger reads none of these for OpenCode's config either (`mcp/registry.rs` hard-codes `.config/opencode`). Named in `docs/scanning.md` (review F12).
- **Cursor.** `usage_source.offset` for `(engine "opencode", blake3(path of opencode.db))` holds the last `time_updated` (ms) committed. `dev`/`inode` are the database file's, and a different inode resets the cursor to 0.
- **Query.** One read transaction, closed before anything is written to Hanger's store:
  `SELECT p.session_id, p.data, p.time_created, p.time_updated, s.directory, s.parent_id IS NOT NULL FROM session_part p LEFT JOIN session_v2 s ON s.id = p.session_id WHERE p.type = 'tool' AND p.time_updated >= ?1 AND json_extract(p.data, '$.name') IN ('skill', 'subagent') ORDER BY p.time_updated`
  - `?1` is the cursor minus a lookback of 60 000 ms (`const LOOKBACK_MS`), floored at 0. `time_updated` is stamped before OpenCode's write commits, and two OpenCode processes take the WAL lock in turn, so a row stamped earlier can commit after a later one was swept (review 2, N1). Rows inside the lookback, and in the cursor's own millisecond, are read again; `usage_event`'s `INSERT OR IGNORE` on `(engine, call_id)` absorbs the repeats (`store.rs:119`; review F1). Since `time_updated` has no index the sweep scans the table either way, so the lookback costs only the rows it re-parses.
  - `ts_ms` is `time_created`, the folder is `directory`, and `in_subagent` is "the session has a `parent_id`".
- **Commit per session** (review F8): one `commit_batch` per `session_id`, with `session_ref` = blake3 of `opencode\0<session_id>`.
  - Every commit but the last writes the **old** cursor; the last writes the largest `time_updated` read. A sweep stopped between sessions re-reads from the old cursor, and nothing is lost.
  - Ask `reading_allowed` before each commit.
- **Shortcuts, kept as comments:**
  - `// shortcut: no index on time_updated, so each sweep scans session_part (16,558 rows here, 2026-12-07); add a rowid cursor if Task 9's timing is over budget.`
  - `// shortcut: a DB read shows no percent; size it if a first read of a large DB is slow.`
- **Watching.** `worker::add_watches` needs no change. It watches the root folder recursively, which covers `opencode.db-wal`; it also covers `log/`, `snapshot/`, `worktree/`, `tool-output/` and `shell/`, so OpenCode's writes wake a sweep at most every 5 s (`worker.rs:23`). Task 9 Step 3 measures the wake rate; if a no-change sweep plus that rate costs more than the budget there, watch the OpenCode root non-recursively before merging (review 2, N7).

- [ ] **Step 1: Write the failing tests.** Each `usage_sweep_tests.rs` test builds a temp home with `.local/share/opencode/opencode.db`, set to `PRAGMA journal_mode=WAL` as the real one is (review 2, N10). The tables use the real columns: `session_v2 (id, directory, parent_id)`, and `session_part (message_id, session_id, ordinal, type, call_id, time_created, time_updated, data)`.
  - `an_opencode_skill_call_is_stored_with_its_folder`: one skill part in a session whose `directory` is `/w` gives one `usage_event` with engine `opencode`, kind `skill`, folder `/w`.
  - `a_part_updated_after_a_sweep_is_one_call`: sweep, bump the row's `time_updated` and status, sweep again. Still one event.
  - `a_part_written_in_the_same_millisecond_after_a_sweep_is_read`: part A at `t`, then sweep; insert part B also at `t`, then sweep. Both are stored (Review Focus 3).
  - `a_part_committed_late_with_an_older_stamp_is_read`: part A at `t`, sweep (cursor `t`); insert part B at `t - 30 000`, sweep. Both are stored (review 2, N1). Mutation: set `LOOKBACK_MS` to 0 and show it red.
  - `two_sessions_in_one_sweep_keep_two_session_refs`: parts from sessions S1 and S2 give two distinct `session_ref`s, and Details counts 2 sessions.
  - `the_usage_roots_include_opencode`: `tail::roots(home)` has a `Root` with `Engine::OpenCode` at `.local/share/opencode` (review 2, N10; the other tests build roots by hand).
  - `a_locked_opencode_db_stays_readable_and_commits_nothing`: a rollback-journal fixture (this one alone not WAL) held under `BEGIN EXCLUSIVE` by a second connection gives `Readable`, no events and an unchanged cursor. It waits out the 2 s busy timeout (review 2, N3).
  - `a_child_session_part_is_in_a_subagent`: `parent_id` set gives `in_subagent == 1`.
  - `an_opencode_db_without_session_part_reports_missing`: only a `part` table gives `Missing` and no events (Review Focus 2).
  - `an_unreadable_opencode_db_reports_not_readable_and_commits_nothing`: a `chmod 000` database gives `NotReadable` and no events. The sweep returns `Commit::Written` and still reads a Claude Code root listed in the same sweep (Review Focus 1).
  - `clear_keeps_old_opencode_calls_out`: with the Clear cutoff after the part's time, there is no event.
  - `turn_off_stops_an_opencode_read`: with `reading_allowed` false, the result is `Commit::Refused` and no events.

  As a unit test inside `opencode.rs` (`#[cfg(test)]`, as `tail.rs:440` does; review 2, N2):
  - `a_sweep_stopped_between_sessions_resumes_from_the_old_cursor`: a `gate` fn that answers true once and false after (a `static AtomicUsize`), over two sessions; the first sweep stores S1 and keeps the old cursor; a second sweep with the gate open stores every part.

  And in `usage_show_tests.rs`:
  - `an_opencode_skill_call_keeps_a_skill_off_the_list`. The skill's only loader is Claude Code (ready, silent), and the `usage_event` holds an OpenCode `skill` call whose name matches. The skill is not listed: name matching ignores the engine (`show.rs:185-191`). OpenCode is not given as a loader, because `agents.rs` does not make it one (review F11).
  - `details_add_an_opencode_line_for_an_opencode_call`: `asset_usage` for that skill has an `EngineLine` named `OpenCode` with `calls == Some(1)` and `counts_kind == true`.
  - `opencode_counts_skills_and_subagents_not_servers`: `counts(OpenCode, Server)` is false, so an OpenCode-only server loader is `uncounted`.
  - `an_opencode_subagent_waits_while_opencode_holds_no_calls`: a subagent whose only loader is OpenCode, with no OpenCode event in the store, is `waiting`, not listed and not `uncounted` (review 2, N4).
  - `the_repository_card_carries_an_opencode_line`: an OpenCode skill call whose folder is inside a linked repository gives that repository's usage an OpenCode line (review 2, F3 partly answered).
- [ ] **Step 2: Run** `cargo test --test usage_sweep_tests --test usage_show_tests`. They fail.
- [ ] **Step 3: Implement** per the rules above.
- [ ] **Step 4: Run** the full `cargo test` from `src-tauri/`. It passes. The `worker`, `permissions` and `store` tests are unchanged and still pass.
- [ ] **Step 5: Commit** `feat(usage): count OpenCode's skill and subagent calls from its database`.

Assumption, stated: this already holds for OpenCode's own subagents (above). If `agents.rs` is later corrected so OpenCode reads `~/.agents`, OpenCode also becomes a counting loader of every shared skill. Each would then wait on OpenCode's 30 days, and on its first skill or subagent call, which is where `held_since` dates OpenCode from (review F13).

### Task 5: Read compressed Codex rollouts

**Files:**
- Modify: `src-tauri/Cargo.toml` (`ruzstd = "0.9"`), `src-tauri/Cargo.lock`
- Modify: `src-tauri/src/usage/tail.rs` (`list`, `Source::read`, `session_ref`)
- Modify: `THIRD-PARTY-NOTICES.md`, the CodeBurn section only (adds `src/fs-utils.ts:28-37` and `src/providers/codex.ts:683-686` to the ported list, and fixes "reads every `.jsonl`" at `:286-287`)
- Create: `src-tauri/tests/fixtures/usage/codex-rollout.jsonl.zst`, made from a synthetic rollout with the real `zstd` CLI (`zstd -19 -o … codex-rollout.jsonl`); commit the plain `.jsonl` beside it as its source
- Test: `src-tauri/tests/usage_sweep_tests.rs`

**Rules:**
- **What is listed.** `list` takes `*.jsonl.zst` under **Codex roots only**. When `x.jsonl` and `x.jsonl.zst` both exist, the plain file wins and the `.zst` is not listed (CodeBurn `codex.ts:683-686`).
- **How it is read.** A `.zst` is read whole every time its stat changes, through ruzstd's `StreamingDecoder` over the opened file (check its module path in the 0.9 docs; it has moved between minor versions).
  - `offset` and `size` are stored as the **compressed** size once the read completes. A mid-file batch stores `offset 0` and `size -1`, so an interrupted read starts again from the top and progress never counts a half-read archive as read (review 2, N10). The `(engine, call_id)` key absorbs the repeat.
  - The decoder must read every frame: Codex may append, and `cat a.zst b.zst` is a valid archive (review 2, N9).
  - The first decoded line is both the Codex head (`codex::head`) and the first line to scan. Nothing can seek back in a stream.
  - `MAX_LINE` applies to decoded lines as it does to plain ones.
- **Session identity.** `session_ref` strips `.jsonl.zst` as well as `.jsonl`, so a rollout keeps one session id when Codex compresses it.
- **Progress.** A `.zst` adds its compressed size to `total`, and progress reports `read.min(pending)` as now.
- **A file that fails to decode** (bad magic, truncated frame) counts one `skipped` and stores its stat, so it is not retried until it changes. It is not a file error: Codex stays `Readable`, because one bad archive must not stop Codex counting (Review Focus 5).

- [ ] **Step 1: Write the failing tests** in `usage_sweep_tests.rs`:
  - `a_compressed_codex_rollout_is_read`: the fixture under `sessions/` gives the same `usage_event` rows as sweeping its plain source alone.
  - `the_plain_rollout_wins_over_its_compressed_twin`: with both present, only the plain file gets a `usage_source` row.
  - `a_rollout_keeps_its_session_ref_when_compressed`: sweep the plain file; replace it with the `.zst`; sweep again. The events have one `session_ref`, and no event is added.
  - `an_unchanged_codex_archive_is_not_read_again`: the second sweep's `usage_source` row is unchanged and the reader is not called (assert through the progress callback: 0 pending bytes).
  - `a_corrupt_codex_archive_is_skipped_and_codex_stays_readable`: a `.zst` of random bytes gives `skipped == 1`, the root report is `Readable`, and a plain rollout beside it is read.
  - `a_zst_outside_a_codex_root_is_not_listed`: a `.jsonl.zst` under a Claude Code root is ignored.
  - `a_multi_frame_codex_archive_is_read_whole`: two halves of a rollout compressed apart and concatenated give every call from both halves (review 2, N9). Build it at test time from the two committed `.zst` halves, or commit the concatenation beside its source.
- [ ] **Step 2: Run** `cargo test --test usage_sweep_tests`. They fail.
- [ ] **Step 3: Implement** per the rules above.
- [ ] **Step 4: Run** the full `cargo test` from `src-tauri/`. It passes.
- [ ] **Step 5: Commit** `feat(usage): read Codex's compressed rollouts`. The dependency, lockfile and the CodeBurn notice lines go in this commit.

### Task 6: Copy and docs

**Files:**
- Modify: `src/utils/usageCopy.ts:5-6` (`USAGE_SWITCH_DESCRIPTION`)
- Modify:
  - `README.md:78`
  - `docs/telemetry.md:270`, `:329` (the compressed-Codex line goes) and `:331`
  - `docs/scanning.md:172` (`.jsonl.zst` is now read under Codex roots, and the OpenCode database and its uncovered locations)
  - `THIRD-PARTY-NOTICES.md` (CodeBurn: add `src/providers/session-message.ts` and `src/providers/opencode.ts`)
  - `docs/plans/2026-12-03-usage-slice2-show.md:160`: one line under "What 'unused' rests on" pointing to this plan's ruling. The old sentence stays; it is the record.
  - `docs/plans/2026-12-03-usage-slice1-count.md:190`: a note that `scanZstdFrames` is DeepSeek Harness's (`dsh.ts:67`), not Codex's.

- [ ] **Step 1:** Set `USAGE_SWITCH_DESCRIPTION` to the signed text. Run `grep -rn "Codex: MCP servers" src` and update each test assertion to it (`DataSection.test.tsx:105` at least). Commit this step alone as `feat(settings): the switch names OpenCode among the counted engines` — production source never goes in a `docs(` commit (review 2, N5).
- [ ] **Step 2: Docs.** README and telemetry.md name the three counted engines, that OpenCode is read from its database read-only, and that Codex's compressed sessions are read. Telemetry's "not counted" list drops OpenCode and compressed Codex history. Grep the code before writing any count or engine list into prose (`ui-copy.md`).
- [ ] **Step 3: Run** `npx vitest run` and `bunx tsc --noEmit` from the repo root, and both gitleaks commands. All pass.
- [ ] **Step 4: Commit** the docs alone as `docs(usage): OpenCode and compressed Codex sessions are counted`.

### Task 7 (lower, not in this plan's build): other gaps from the CodeBurn audit (2026-12-07)

- **Codex skills.** CodeBurn reads a skill from a shell command that reads a `SKILL.md` (`codex.ts:87-93`, `:1352-1393`, `:1495-1502`). Requests and completions carry different ids, so pairing them takes CodeBurn's `itemDedup` (`:940-977`), and `codex.rs:104` admits only `event_msg` lines. Codex does not read `~/.agents` (`agents.rs` → `reads_agents_dir: false`), so this does not move the Global filter for the shared store.
- **Fork replay.** Codex fork replay ends at the first gap over one second (`codex-fork-replay.ts:30-56`). Copilot in VS Code is stale here since 2026-08-30 and is not a Hanger engine.
- **The engines behind the original complaint stay uncounted, and no reader can fix that yet** (review F10). Gemini CLI, Amp, Zed and Roo Code all read `~/.agents`:
  - CodeBurn's `gemini.ts` has no skill or subagent mapping (`:10-28`);
  - `amp.ts` and `zed.ts` record `tools: []`;
  - `~/.gemini/tmp` holds 0 `activate_skill` calls;
  - Zed's `threads.db` holds 0 threads;
  - Amp and Roo Code are not installed here.

  This plan's Task 1 is what fixes the filter for them.

### Task 8 (gated — run only on the owner's word): Antigravity CLI as a counted engine for skills

Not built unless Karthik says so. It needs a decision on whether an opened `SKILL.md` counts as a skill call in **Details' figures** as well as for the unused filter. For the filter, over-counting use only hides rows, which is the safe direction. For Details, it inflates "by the model".

Which store is the CLI's is unsettled, and settling it is this task's first step.
- **What CodeBurn reads for the CLI.** `~/.gemini/antigravity-cli/conversations/*.db`: SQLite holding protobuf, decoded by hand (`src/providers/antigravity.ts:1111`, `:1245-1259`). 18 files here, newest 2026-12-07.
  - Skills: `view_file` of a `SKILL.md` (`:887`, `:970-980`).
  - Subagents: `invoke_subagent` (`:984-997`).
  - MCP: `call_mcp_tool` or `mcp_<server>_<tool>`, split at the first underscore, which is a guess (`:906-933`).
- **The JSONL sampled on 2026-12-07.** `~/.gemini/antigravity/brain/<uuid>/.system_generated/logs/transcript_full.jsonl`, whose `VIEW_FILE` steps name `File Path: \`file:///…/SKILL.md\``. It may belong to the Antigravity desktop app, which Hanger does not track. That is inferred from CodeBurn's split and not checked.

If ruled in, write it as Tasks 3 and 4 were written: a pure parser that keeps only the skill folder name from the path and never the step's content, then a root.

### Task 9: Live proof and gates (controller)

- [ ] **Step 1: Before the first commit,** capture:
  - the per-kind asset counts from the real store (`.claude/rules/shared-asset-machinery.md`, the `sqlite3 … group by category, scope` query);
  - `select engine, kind, count(*) from usage_event group by 1,2` (today: Codex `mcp` 6);
  - the `get_unused_assets` figures from the dev app.
- [x] **Step 2: After the last commit,** run the dev app through one full sweep (`verification.md`, "A live proof against the real store reads what older builds wrote"). Then check:
  - `usage_event` shows `opencode | skill` and `opencode | agent` rows, and Codex `mcp` above 6, from the compressed sessions;
  - the asset counts per category and scope are identical to Step 1;
  - a screenshot of Global › Unused in 30 days shows skill rows and the signed note (`.claude/rules/verifying-ui.md`: filter the window by the dev pid, name the theme);
  - OpenCode's history starts 2026-11-24, so until about 2026-12-24 Details dates OpenCode lines from then. Say so in the report rather than reading it as a defect.
- [ ] **Step 3: Timing** (review F7). Add an `#[ignore]` test to `usage_perf.rs`, `sweep_the_real_opencode_db`, that sweeps a copy of `~/.local/share/opencode/opencode.db` (path from `$USAGE_PERF_OPENCODE`, returning at once when unset). Make the copy with `sqlite3 <db> "VACUUM INTO '<copy>'"`, never `cp`, which drops the `-wal` (review 2, N10). Report the first sweep and a no-change second sweep, in release, with the machine's load. Budget: a no-change sweep under 250 ms. Over that, add the rowid cursor named in Task 4's shortcut before merging.
- [ ] **Step 3b: Wake rate** (review 2, N7). With OpenCode running one session for five minutes, count OpenCode-triggered sweeps from the dev app's log. Report sweeps per minute × the no-change sweep time. If that is over 5 % of a core, watch the OpenCode root non-recursively before merging.
- [ ] **Step 4: Gates.** Run all four pinned gates on the final tree, each in its own call from the directory `CLAUDE.md` names, then `stage-gate --dev`.

---

## Results (2026-12-07, controller)

Recorded here because the `--dev` review (`docs/reviews/2026-12-07-dev-k97-usage-unused-opencode.md`, finding 1) found the Task 9 evidence only in the session. Every figure below was read on 2026-12-07 from this Mac.

### Task 9 Step 1 — before the first commit (store at 14:49 AEDT)

`select category, scope, count(*) from assets group by category, scope` and `select engine, kind, count(*) from usage_event group by 1,2` on `~/Library/Application Support/com.rkarthik.hanger/hanger.db`:

```
rule|global|3        rule|project|19      skill|global|604     skill|project|218
subagent|global|302  subagent|project|4   tool|global|81       tool|project|2

claude-code|agent|1196  claude-code|mcp|12285  claude-code|skill|774  claude-code|typed|154  codex|mcp|6
```

### Task 9 Step 2 — after the dev app (built from `38f55fd4`) finished one sweep (15:50 AEDT)

```
rule|global|3        rule|project|19      skill|global|604     skill|project|218
subagent|global|302  subagent|project|4   tool|global|81       tool|project|2

claude-code|agent|1199  claude-code|mcp|12285  claude-code|skill|774  claude-code|typed|154
codex|mcp|65  opencode|agent|127  opencode|skill|117
```

- Every asset category and scope is identical to Step 1 (`shared-asset-machinery.md`).
- `opencode|skill` 117 is the count both plan reviews read from `opencode.db` directly; `opencode|agent` 127 is review 2's.
- Codex `mcp` 6 → 65: the 59 MCP lines inside the `.jsonl.zst` archives, which review 2 also counted. `select count(*), sum(skipped) from usage_source where engine='codex'` gave `38|0`: every real archive decoded, none skipped. Real archives are single-frame and multi-block (review `--dev`, finding 5), so this is the multi-block proof the synthetic fixtures do not give.
- Claude Code `agent` moved 1196 → 1199 from live sessions between the two reads.
- The installed release app (`/Applications/Hanger AI.app`, started 12:54) was running throughout and writes the same store; it reads Claude Code and Codex `.jsonl` only.

### Task 9 Step 2 — the screen

Driven through `tauri-plugin-mcp-bridge` (`webview_execute_js` click on "Review unused assets · 146", then `webview_screenshot`). The bridge exists only in a debug build, which is what makes this the dev app; `document.title` read "Hanger", the page's own title, which does not tell dev from release. The theme `auto` (dark), and `selected_sidebar_item` read `profile` before and after. Capture: `docs/evidence/2026-12-07-usage-unused/01-global-unused-all-dark.png` (local-only, `documentation.md`). The DOM read at the same moment:

- headings `Skills 138` and `MCP servers 8` (the second is below the fold, so a DOM read only); footer "Showing 146 of 949". Before this branch the filter listed one MCP server and no skill.
- the line under the chip, verbatim: "Hanger counted no calls to these from Claude Code or Codex in 30 days. Not shown: 23 loaded where Hanger does not count these calls; 266 waiting on 30 days of calls or on session files Hanger can't read; 368 newer than 30 days. Codex and other engines also load some of these. Hanger can't see calls there."

Open for Karthik: on the All tab Codex appears in both sentences — counted (servers) and "can't see calls there" (skills). Each is true of its own kind; together they read as a contradiction. Reworded on Karthik's word (2026-12-07): the note now names the kind, one per kind, so the All tab reads "Codex also loads some of these skills. Hanger doesn't count skill calls there." (`ProfilePane.unused.test.tsx` → "names the kind on All, so an engine counted for one kind is not called unseen"). Also seen and not traced: `writing-great-skills` is drawn as two rows. Only Karthik closes this step (`verification.md`, Human-gated steps).

**Closed by Karthik, 2026-12-07, in writing:** "step 2 closed, note reads fine." The dev app he was pointed at ran from this branch at `56f47cb0` (`origin/main` then); which frame he read is not recorded. The `writing-great-skills` duplicate is still untraced and is not covered by this close. His follow-up: move the line and notes into a collapsible banner, which is a separate change.

Step 2 ran at `38f55fd4`, before `829b34c8` and `37d73ad7`. Neither changes a count here: that sweep succeeded, so every row it read was valid JSON and the `CASE` guard drops none, and the watch mode decides only when a sweep runs.

### Task 9 Step 3 — timing

`cargo test --release --test usage_perf sweep_the_real_opencode_db -- --ignored --nocapture --test-threads=1` on a `VACUUM INTO` copy, load 3.79 rising to 26.43:

```
opencode.db, 185 MB: 244 rows; first sweep 405.551541ms, unchanged sweep 6.732417ms
```

Under the 250 ms budget; the rowid cursor is not needed. This times the OpenCode root alone, not a whole wake (review `--dev`, finding 2).

### Task 9 Step 3b — wake rate

Not measured with OpenCode writing: that needs live OpenCode sessions on the owner's model quota. Instead the watch was narrowed, the plan's other branch: OpenCode's root is watched non-recursively (`37d73ad7`), and a change to a `-shm` file alone wakes nothing (`9b52c268`; a read-only open rewrites `-shm`, measured with `python3 sqlite3` on a scratch WAL database: its mtime moved on a second read). With OpenCode idle (its `-wal` mtime unchanged), the dev app used 1.76 s of CPU over 180 s (`ps -o time` 0:14.32 → 0:16.08), including the bridge-driven captures above. That sample is of the `38f55fd4` build, with the recursive watch and the `-shm` filter, before `37d73ad7`. With OpenCode active, each `-wal` write still wakes a whole sweep, capped by `SPACING` (5 s); the cost per wake on this machine is not measured.

### Planted mutations recorded by the implementers (review `--dev`, finding 4)

Copied from the Task 3–5 implementers' reports to the controller, which are not in the tree; no commit body records them, so this table is their description, not their output (`verification.md`). `fd0d5c30` is the merge commit the last row's plants ran on. Each was run in a detached worktree and reverted by inverse edit:

| Commit | Plant | Test that went red |
|---|---|---|
| `566f3ef0` | any tool name counts as a skill | `other_opencode_tools_and_text_parts_are_no_call` |
| `566f3ef0` | type check dropped | `other_opencode_tools_and_text_parts_are_no_call` (text part) |
| `566f3ef0` | subagent named from `input.prompt` | `an_opencode_part_keeps_no_content_metadata_or_prompt` |
| `02953c29` | `LOOKBACK_MS = 0` | `a_part_committed_late_with_an_older_stamp_is_read` |
| `02953c29` | a missing `session_part` read as Readable | `an_opencode_db_without_session_part_reports_missing` |
| `02953c29` | OpenCode counts servers | `opencode_counts_skills_and_subagents_not_servers` |
| `02953c29` | call time from `time_updated` | `clear_keeps_old_opencode_calls_out` |
| `fd0d5c30` | OpenCode counts nothing | `an_opencode_subagent_waits_while_opencode_holds_no_calls`, `details_add_an_opencode_line_for_an_opencode_call` |
| `734f05a2` | plain twin no longer wins | `the_plain_rollout_wins_over_its_compressed_twin` |
| `734f05a2` | `.zst` taken under any root | `a_zst_outside_a_codex_root_is_not_listed` |
| `734f05a2` | decoder stops after the first frame | `a_multi_frame_codex_archive_is_read_whole` |
| `734f05a2` | `session_ref` keeps `.zst` | `a_rollout_keeps_its_session_ref_when_compressed` |
| `734f05a2` | a decode error is a file error | `a_corrupt_codex_archive_is_skipped_and_codex_stays_readable` |
| `734f05a2` | an archive never counts as unchanged | `an_unchanged_codex_archive_is_not_read_again` |

The rest of the Task 3–5 tests went red on behaviour against stubs before the implementation, per those reports. The `--dev` reviewer repeated the `LOOKBACK_MS` and first-frame plants independently.

### Task 9 Step 4 — gates on `8edc847a`

Each in its own call, from the directories `CLAUDE.md` names: `cargo test` 2757 passed, 0 failed, 62 ignored, exit 0; `bunx tsc --noEmit` exit 0; both gitleaks commands "no leaks found", exit 0. `npx vitest run` ran three times while a full `cargo test` and other sessions held the load at 17–26: run 1 failed 1 of 3859 (`Test Files 1 failed | 328 passed`, the failing test not captured), runs 2 and 3 passed 3859 of 3859, exit 0. Run 1 is a red under load that was not identified (`verification.md`), recorded, not explained. The `--dev` re-review's own detached-worktree run at `8edc847a` also passed 3859 of 3859.

### Where the build departed from this plan

- Task 5: ruzstd's `StreamingDecoder` reads one frame only (`ruzstd-0.9.1/src/decoding/streaming_decoder.rs:21-28`), so `tail.rs` loops `FrameDecoder` itself.
- `worker.rs` changed twice though Task 4 said it would not (`9b52c268`, `37d73ad7`), and the OpenCode query skips malformed JSON (`829b34c8`, `--dev` finding 3).
- Reading OpenCode's WAL database creates `opencode.db-wal`/`-shm` beside it when OpenCode has not; the database's contents are never changed. Accepted as SQLite's behaviour and said in `docs/telemetry.md`, rather than "never write it".

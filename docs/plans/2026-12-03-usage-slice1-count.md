# Usage counting (slice 1) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Hanger counts which skills, MCP servers and subagents Claude Code, Claude Desktop (tasks that ran on this Mac) and Codex call, from their own session files, and shows in Settings what it reads and what is blocked.

**Architecture:** A new `src-tauri/src/usage/` module parses session lines into names-only calls and a single background thread sweeps the session folders (woken by `notify`, and every 60 s), writing one SQLite row per call with per-file offsets. Nothing is read until the person presses **OK** on a one-time notice. Settings gains a Permissions section and two controls under Data; no figure is shown anywhere yet.

**Tech Stack:** Rust (Tauri 2, bundled `rusqlite`, `notify` 6, `walkdir`, `regex`, `blake3`, `serde_json`; no new dependency), React 19 + TypeScript, Vitest.

**Spec:** `docs/plans/2026-12-03-usage-prune-design.md` (approved). Research: `docs/plans/research/2026-12-03-invocation-usage-telemetry.md`.

## What changed since your answers (2026-12-03)

- **Claude Desktop is counted**, as you picked: one more place to walk, same line format. Nothing on this Mac to check it against, and newer Cowork tasks write no local files (Task 4, "Claude Desktop").
- **The counts live in the main database.** Task 3 now says plainly what that does to the installed v0.10.0.
- Calls made while counting was off are counted, and the Data row says so (Tasks 5, 9).
- New switch and clear labels: "Count calls from session files", "Clear call history". Notice and Data strings now name Claude Desktop. **The strings are not signed off yet.**
- The review's ten smaller notes are folded in: a 5 s minimum between sweeps and a first sweep after the startup scan, the blocked path in each report, a stronger privacy test, one Codex fixture per history mode, a many-small-files budget, polling that stops, a simpler spike, owner checks for the first real run. `usage_counting_since_ms` is dropped: nothing reads it.

## Owner decisions

| # | Question | Answer (Plannotator, 2026-12-03) |
|---|---|---|
| Store | Where the tables live | The main database (migration 9). Accepted knowing that the installed app refuses an upgraded store |
| Off period | Count calls made while counting was off | Yes, and say so in Settings |
| O1 | A scrambled session id | Yes: `session_ref` |
| O2 | When reading may start | Only after **OK**. Turn off means nothing is read |
| O3 | Claude Desktop's session folder | Count it. **Asked again** in `2026-12-03-usage-slice1-decisions-2.md`, with the facts under Task 4. The plan builds it; if reversed, the variant, its two roots, fixture and test come out. Nothing starts before that sheet is answered |
| O4 | Labels | Data switch name ruled. The strings table is **not signed off**: gates Tasks 7, 8 and 9 |
| O5 | Keychain row with no saved key | `No saved key found` |

## Global Constraints

- Counted: Claude Code skills (model), typed `/skill` (separate), MCP calls, subagents by type; Claude Desktop the same, **only for tasks that ran on this Mac** (not chats, not cloud tasks); Codex MCP only; every other engine "not counted". Because Claude Desktop is counted only in part, its missing calls never make anything "unused" (slice 3). Compressed Codex history (`.jsonl.zst`) is skipped: no `zstd` dependency.
- Only `type:"assistant"` lines yield model calls, de-duplicated by call id across files; subagent files are walked recursively.
- Kept: engine, call id, time, names, whether it ran in a subagent, the repository folder (plus O1). Never message text, arguments or output. Nothing from these tables goes to analytics or crash reports.
- Counting is on by default; nothing is read before the notice is answered. Hanger does not ask for Full Disk Access. A blocked source never reads as zero or as "Reading".
- Budgets: backfill ≤30 s and ≤150 MB RSS for 8 GB; tail batch ≤25 ms at the worst measured minute (26 MB); sweep ≤50 ms; line cap 32 MB; stat sweep every 60 s.
- Counts come from the backend, never the frontend. Styling is semantic tokens only. No blocking webview dialogs. Notices use `DisclosureBanner`. Text roles come from `typeRoles.ts`.
- Schema changes are `PRAGMA user_version` migrations; this one writes the literal `9`. Write transactions are `BEGIN IMMEDIATE` with a 30 s busy timeout.
- Gates, exactly: `npx vitest run` (repo root); `cargo test` (from `src-tauri/`); `bunx tsc --noEmit` (report exit code); `gitleaks detect --source .` and `gitleaks detect --source . --no-git -c .gitleaks.toml` (repo root). `export PATH="$HOME/.bun/bin:$PATH"` first.
- Work only in a dedicated worktree: `git worktree add /Users/karthik/Work/Labs/hanger-ai/.worktrees/usage-count -b k97/usage-count`, with `node_modules` symlinked in. Every path and command below is relative to it. A peer's live `tauri dev` in the shared checkout would otherwise rebuild with this branch under the real `HOME`, and `cargo test` relaunches it. Never push. Every commit ends `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`. Run `/simplify` before a code commit. Commit in its own Bash call (the hook refuses `-n` or a heredoc beside it). Shared files (`App.tsx`, `lib.rs`, docs) are staged by hunk per `shared-checkout.md` if a peer holds edits.
- Any commit that adds a test file or a command also runs `~/.bun/bin/bun run src/__tests__/readmeCounts.ts` and includes `README.md`.
- `tail::roots` honours `CLAUDE_CONFIG_DIR` and `CODEX_HOME` through `engine_base`, so a fixture home alone does not keep a test off real sessions. Tests build `Root`s by hand from the fixture directory. A test that must call `tail::roots` clears both variables under one shared mutex first. `cargo test` is run with both unset.
- Never read the owner's session files, or anything under `~/.claude/projects`, `~/.codex/sessions` or Claude Desktop's `local-agent-mode-sessions`. **Never run this branch's app under the real `HOME`**: dev and release share `com.rkarthik.hanger`, so the migration would make the installed app's MCP server answer `other_version`, and an answered notice would read real transcripts. The owner accepted the store half of this for after the merge; it still binds the whole branch.

## Review Focus

1. **Reading when told not to, or resurrecting cleared history** (notice not accepted, Turn off mid-backfill, a resumed session replaying old ids after Clear). Pinned in Task 3 and Task 5.
2. **Double counting** (request-blob lines, copies across files, re-read after inode change, typed vs `Skill`, both Codex shapes). Tasks 2 and 4.
3. **Private content escaping** (another field stored, a pasted `<command-name>` sentence, a log or panic carrying line text, the transcript path). Task 4.
4. **Offsets** (partial last line, truncation, a line over 32 MB, lines after it). Task 4.
5. **A blocked or unobserved source shown as "Reading" or "Allowed".** Task 6 and Task 8.

## File Structure

| Path | Holds |
|---|---|
| `src-tauri/src/usage/mod.rs` | `Engine`, `Kind`, `Call`, `Parsed`, `BadLine`, `name_ok`, `typed_ok` |
| `src-tauri/src/usage/claude.rs`, `codex.rs` | one line in, calls out (ported) |
| `src-tauri/src/usage/store.rs` | preference keys, gate, batch commit, clear |
| `src-tauri/src/usage/tail.rs` | roots, walk, offsets, line cap, `sweep` |
| `src-tauri/src/usage/worker.rs` | the thread, watcher, observed state |
| `src-tauri/src/usage/permissions.rs` | scan-access record and Permissions rows |
| `src/types/usage.ts`, `src/components/UsageNotice.tsx`, `src/components/settings/PermissionsSection.tsx` | webview |
| `src-tauri/tests/common/usage.rs`, `src-tauri/tests/fixtures/usage/` | synthetic lines and a synthetic home |

No `usage_daily` view, name index, MCP name matcher or count command: none has a reader in slice 1.

## Strings: pending owner sign-off (run `/humanizer` before landing)

| Where | String |
|---|---|
| Section; group titles | `Permissions`; `From your engines`, `Only if you use them` |
| Row labels | `Session files`, `Engine folders`, `Repositories in protected folders`, `Keychain` |
| Row descriptions | `Counts which skills, MCP servers and subagents are called.` `Skills, rules, subagents and MCP server configs.` `Documents, Desktop and Downloads.` `Keys for Ask.` |
| States | `Reading`, `Turned off`, `Blocked by macOS`, `Blocked`, `Not readable`, `Allowed`, `Not checked yet`, `Nothing to read`, `Key saved`, `No saved key found` |
| Actions | `Turn on`, `System Settings`, `Reveal`, `Open AI keys` |
| Footer; banner | `Hanger does not ask for Full Disk Access.`; `Hanger could not read some of these.` |
| Notice | `Hanger now counts calls to your skills, MCP servers and subagents.` Body: `It reads Claude Code, Claude Desktop and Codex session files and keeps names, ids, times, whether a subagent made the call and the folder the session ran in. All of it stays on your Mac. Reading starts when you press OK.` Buttons `OK`, `Turn off` |
| Data switch | `Count calls from session files` / `Claude Code: skills, MCP servers and subagents. Claude Desktop: the same, but only for tasks that ran on this Mac, not chats or cloud tasks. Codex: MCP servers. Other engines are not counted. If you turn this back on, calls made while it was off are counted too, as long as the session files are still there.` |
| Data clear | `Clear call history` / `Removes what Hanger has counted. Your session files are not changed.` Button `Clear…`; confirm `Calls made before now will not be counted again.` `Clear history`, `Cancel`; results `Call history cleared.`, `Call history could not be cleared.` |

The wireframe's notice said "only names, ids and times"; that is not true of what is stored, so it is rewritten. General keeps "Usage analytics" (anonymous app events); the Data switch is named for calls so the two do not read alike.

---

### Task 1: Spike, session-folder permissions (no product code)

**Files:** Create: `docs/spikes/2026-12-03-session-folder-permissions.md`. Throwaway probe in the scratchpad only.

**Interfaces:** Produces a written finding: per folder, (a) does access need a macOS permission, (b) can the state be observed without a prompt.

- [ ] **Step 1: Build the probe** in the scratchpad: a Swift program in a minimal `.app` with a never-used bundle id (`local.spike.perm1`), ad-hoc signed, launched with `open` (run from Terminal it would inherit Terminal's grants). For one folder given as an argument it runs one mode, `stat` or `list` (`opendir` + `readdir`), and writes only `folder, mode, errno` to a result file. It never opens a file and never records an entry name.
- [ ] **Step 2: Human step (owner; an agent may build the probe but not run this).** On the owner's own account: the never-used bundle id is the clean subject, and the probe records no names. Folders: `~/.claude/projects`, `~/.codex/sessions`, `~/Library/Application Support/Claude/local-agent-mode-sessions`. For each run `stat`, watch the screen, then `list`, watch again; note any prompt and its wording. Tasks 2 to 5 do not wait for this.
- [ ] **Step 3: Control.** Same two modes on `~/Documents`. `list` must raise a prompt; if it does not, the probe proves nothing and the finding says so. Use a fresh bundle id (or `tccutil reset All local.spike.perm1`) between rounds.
- [ ] **Step 4: Repeat with the signed release identity** only if Step 2 showed any prompt or EPERM (a Developer ID build; the owner's call).
- [ ] **Step 5 (optional, owner runs it himself; prints two numbers and no content):** `rg -c --no-filename '"content":"<command-name>' ~/.claude/projects | paste -sd+ - | bc` and the same with `<command-message>`. Task 2 accepts both openers either way.
- [ ] **Step 6: Write the finding** with a verdict per folder and the macOS version. Consequences, fixed now: no permission needed → proceed. Permission needed but observable only by trying (a prompt) → the row shows only what a sweep after the notice actually met, never a state read ahead. "Cannot be known" → same, and no `Allowed` claim anywhere. A prompt for `~/.claude`, `~/.codex` or the Claude Desktop folder → **stop and report**: Hanger would raise it for everyone who presses OK, so the notice copy and the Desktop count must be revisited.
- [ ] **Step 7: Commit.** `git add docs/spikes/2026-12-03-session-folder-permissions.md` then `git commit -m "docs(spikes): which session folders macOS guards" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>" -- docs/spikes/2026-12-03-session-folder-permissions.md`

---

### Task 2: Ported recognisers

**Files:** Create: `src-tauri/src/usage/{mod,claude,codex}.rs`, `src-tauri/tests/common/usage.rs`, `src-tauri/tests/usage_parse_tests.rs`. Modify: `src-tauri/tests/common/mod.rs` (`pub mod usage;`; tests use `mod common; use common::usage as fx;`), `src-tauri/src/lib.rs` (`pub mod usage;`), `src-tauri/src/provenance.rs` (`parse_iso_ms` → `pub(crate)`; reuse it), `THIRD-PARTY-NOTICES.md`.

**Interfaces (Produces):**
```rust
pub enum Engine { ClaudeCode, ClaudeDesktop, Codex }  // id(): "claude-code" | "claude-desktop" | "codex"  (the ids agents.rs uses)
pub enum Kind { Skill, Typed, Mcp, Agent }   // id(): "skill" | "typed" | "mcp" | "agent"
pub struct Call { pub call_id: String, pub ts_ms: i64, pub kind: Kind, pub name: String,
    pub tool: Option<String>, pub in_subagent: bool, pub folder: Option<String> }
pub struct BadLine;                          // carries nothing: a serde error quotes the input
#[derive(Default)] pub struct Parsed { pub calls: Vec<Call>, pub rejected: u32 }  // rejected: a name that failed its check
pub fn name_ok(s: &str) -> bool;             // 1..=200 chars, no control; spaces allowed ("Code Reviewer")
pub fn typed_ok(s: &str) -> bool;            // name_ok and only A-Za-z0-9 . _ : -  (typed commands only)
pub fn claude::calls_in_line(line: &[u8], in_subagent_file: bool) -> Result<Parsed, BadLine>;
pub struct codex::Head { pub folder: Option<String>, pub in_subagent: bool }   // derive Default
pub fn codex::head(first_line: &[u8]) -> Head;
pub fn codex::calls_in_line(line: &[u8], head: &Head) -> Result<Parsed, BadLine>;
```
Types derive `Debug, Clone, PartialEq, Eq` (`Engine`, `Kind` also `Copy`).

- [ ] **Step 1: Failing tests.** `common/usage.rs` builds lines with `serde_json::json!` (shapes from the research doc §3; no token-shaped literals):
```rust
pub const TS: &str = "2026-11-01T10:00:00.000Z";
pub const TS_MS: i64 = 1_793_527_200_000;
pub fn tool_line(kind: &str, id: &str, name: &str, input: Value) -> String {
    json!({"type":kind,"timestamp":TS,"cwd":"/work/demo","isSidechain":false,"sessionId":"s1",
           "message":{"id":"msg_1","role":"assistant",
             "content":[{"type":"tool_use","id":id,"name":name,"input":input}]}}).to_string()
}
pub fn typed_line(content: &str) -> String {
    json!({"type":"user","timestamp":TS,"cwd":"/work/demo","message":{"role":"user","content":content}}).to_string()
}
```
`usage_parse_tests.rs`:
```rust
#[test] fn the_four_claude_kinds_are_recognised() {
  // Skill {"skill":" demo-skill "}            -> (Skill, "demo-skill", None), call_id "t1", ts_ms TS_MS, folder Some("/work/demo")
  // Skill {"name":"other"}                    -> (Skill, "other")
  // "mcp__demo_server__do__thing"             -> (Mcp, "demo_server", Some("do__thing"))
  // Agent {"subagent_type":"explorer"}, Task likewise -> (Agent, "explorer")
  // Agent {} and {"subagent_type":"  "}, Bash {}, "mcp__lonely" -> empty
}
#[test] fn only_assistant_lines_count_tool_blocks() { // "api-request-blob" and "user" carrying the same block -> empty
}
#[test] fn each_block_of_one_message_counts() { // two lines, same message.id, ids t1 and t2 -> one call each
}
#[test] fn subagent_flag_comes_from_the_file_or_the_line() { // in_subagent_file=true -> true; isSidechain:true -> true
}
#[test] fn a_typed_command_is_a_separate_kind() {
  // "<command-name>/demo-skill</command-name>…" and
  // "<command-message>demo-skill</command-message>\n<command-name>/demo-skill</command-name>"
  //   -> one (Typed, "demo-skill"), call_id == format!("typed:{TS_MS}:demo-skill")
  // "please run <command-name>/x</command-name>"          -> no calls, rejected 0 (must open the line)
  // "<command-name>a pasted sentence</command-name>"      -> no calls, rejected 1 (typed_ok)
  // "<command-name>pasted;text</command-name>"            -> no calls, rejected 1 (typed_ok)
}
#[test] fn names_with_spaces_are_kept_outside_typed_commands() {
  // Agent {"subagent_type":" Code Reviewer "} -> (Agent, "Code Reviewer"); Skill {"skill":"Demo Skill"} -> (Skill, "Demo Skill")
  // a name holding "\n" -> no calls, rejected 1
}
#[test] fn bad_input_yields_nothing_and_never_panics() {
  // b"{not json \"tool_use\"" -> Err(BadLine); a 300-char skill name of 'é' -> no calls, rejected 1
  // a countable call whose timestamp is missing or unparsable -> Err(BadLine), so it is tallied as skipped
}
#[test] fn codex_counts_both_mcp_shapes_and_nothing_else() {
  // {"timestamp":TS,"type":"event_msg","payload":{"type":"mcp_tool_call_end","call_id":"c1",
  //   "invocation":{"server":"srv","tool":"go","arguments":{}}}}          -> (Mcp,"srv",Some("go"),"c1")
  // {"timestamp":TS,"type":"event_msg","payload":{"type":"item_completed",
  //   "item":{"type":"McpToolCall","id":"c1","server":"srv","tool":"go","arguments":{}}}} -> same call
  // item.type "CommandExecution", "spawn_agent" function_call -> empty
  // head of {"type":"session_meta","payload":{"cwd":"/work/demo","parent_thread_id":"p"}} -> folder, in_subagent
  // payload.source.subagent present -> in_subagent; any other first line -> Head::default()
}
```
- [ ] **Step 2:** `cd /Users/karthik/Work/Labs/hanger-ai/.worktrees/usage-count/src-tauri && cargo test --test usage_parse_tests` → fails: `could not find usage in tauri_app_lib`.
- [ ] **Step 3: Implement.** Private serde structs declare only: `type`, `timestamp`, `cwd`, `isSidechain`, `message.content` (untagged string or blocks), block `type/id/name/text`, `input.{skill,name,subagent_type}` as `Option<Value>`. Codex: `payload.{type,call_id,invocation.{server,tool},item.{type,id,server,tool}}`, head `payload.{cwd,parent_thread_id,source.subagent}`. Names and tools are trimmed; one that is empty after trimming is no call. `call_id`, names and tools pass `name_ok`, typed commands also `typed_ok`; each name that fails adds 1 to `Parsed::rejected`. `folder` is kept verbatim up to 4096 chars. A line that would yield a call but has no parsable time is `Err(BadLine)`. Never slice strings by byte index. Each ported file opens with:
```rust
//! Ported from CodeBurn (MIT, Copyright (c) 2026 AgentSeal; THIRD-PARTY-NOTICES.md),
//! commit c69d597355e250accf6f4f94bdee428c2c82198a: <source path and functions>.
```
`claude.rs`: `src/parser.ts` (`extractSkillNames`, `extractSubagentTypes`, `extractMcpTools`; 200-char cap), typed openers from `src/optimize.ts`. Differs: CodeBurn's message-id de-duplication is for token usage; here the store key `(engine, call id)` covers copies, and skipping a seen message id line by line would lose blocks. `codex.rs`: `src/providers/codex.ts` (`mcp_tool_call_end`); the `McpToolCall` item shape is from `openai/codex@f85a6e05` `codex-rs/protocol/src/items.rs`, `rollout/src/policy.rs`. **Unverified:** that the item `id` equals the legacy `call_id`. MCP server name matching is not ported until slice 2 reads it; `name` + `tool` rebuild the raw name.
Typed commands include built-ins such as `/clear`; slice 2 shows only names that match the inventory.
- [ ] **Step 4: Notice.** Append `## CodeBurn` to `THIRD-PARTY-NOTICES.md` in the mcpick section's form: link `https://github.com/getagentseal/codeburn` (confirm against the clone's `package.json`), the commit, the ported files, "no CodeBurn code is bundled or run", and the clone's whole `LICENSE` text verbatim in a code block. `scanZstdFrames` is not ported.
- [ ] **Step 5:** same command → passes.
- [ ] **Step 6:** regenerate README counts; `git add` the new files; `git commit -m "feat(usage): recognise skill, MCP and subagent calls in session lines" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>" -- src-tauri/src/usage src-tauri/src/lib.rs src-tauri/src/provenance.rs src-tauri/tests/common/mod.rs src-tauri/tests/common/usage.rs src-tauri/tests/usage_parse_tests.rs THIRD-PARTY-NOTICES.md README.md`

---

### Task 3: Migration 9 and the usage store (main database, ruled)

**Files:** Create: `src-tauri/src/usage/store.rs`, `src-tauri/tests/usage_store_tests.rs`. Modify: `src-tauri/src/preferences.rs`, `src-tauri/tests/store_migration_tests.rs`, `canonical_roots_tests.rs`, `links_writer_tests.rs`.

**Interfaces:** Consumes `Call`, `Engine`. Produces:
```rust
pub const COUNTING_KEY: &str = "usage_counting";          // "true"/"false"; unset = on
pub const NOTICE_KEY: &str = "usage_notice_answered";     // "true" once a notice button is pressed
pub const CLEARED_KEY: &str = "usage_cleared_ms";         // Clear's cutoff
pub fn counting_from_stored(v: Option<String>) -> bool;   // same shape as usage_consent_from_stored; never reuse consent_usage
pub fn may_read(conn: &Connection) -> bool;               // answered && counting
pub fn open_writer(db: &Path) -> rusqlite::Result<Connection>;      // busy_timeout 30 s
pub struct SourceRow { pub dev: u64, pub inode: u64, pub offset: u64, pub size: i64, pub mtime_ns: i64, pub skipped: u64 }
pub fn sources(conn: &Connection) -> rusqlite::Result<HashMap<(String, String), SourceRow>>;   // (engine, path_hash)
pub enum Commit { Written, Refused }
pub fn commit_batch(conn: &mut Connection, engine: Engine, path_hash: &str, session_ref: &str,
                    calls: &[Call], row: &SourceRow) -> rusqlite::Result<Commit>;
pub fn clear_history(conn: &mut Connection, now_ms: i64) -> rusqlite::Result<()>;
```
Migration (in `init_db`, `if current_version < 9`, one transaction; `STORE_VERSION` becomes 9; the step writes the literal):
```sql
CREATE TABLE IF NOT EXISTS usage_event (
  engine TEXT NOT NULL, call_id TEXT NOT NULL, ts INTEGER NOT NULL,   -- unix ms
  kind TEXT NOT NULL, name TEXT NOT NULL, tool TEXT,
  in_subagent INTEGER NOT NULL, folder TEXT,   -- session cwd; never opened or stat'ed
  session_ref TEXT NOT NULL,                   -- O1
  PRIMARY KEY (engine, call_id)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS usage_source (
  engine TEXT NOT NULL, path_hash TEXT NOT NULL,   -- blake3 of the path: no transcript path is stored
  dev INTEGER NOT NULL, inode INTEGER NOT NULL, offset INTEGER NOT NULL,
  size INTEGER NOT NULL, mtime_ns INTEGER NOT NULL, skipped INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (engine, path_hash)) WITHOUT ROWID;
PRAGMA user_version = 9;
```
Typed-command key: `typed:<ts_ms>:<name>` (not the line uuid: copies can carry a new one).

Older readers after the bump. An older app's `init_db` skips every step, so v0.10.0 still opens a version 9 store. `store_read::open_read_only` refuses it (`other_version`), and that is more than outside MCP clients: v0.10.0's own **Ask** tools run through the same read-only child (`lib.rs`, `agent/mcp_client.rs`, `mcp_server/agent.rs`). So after the merge, the first dev run under the real `HOME` leaves the installed app's Ask and its MCP server refusing until the next release is installed. The owner accepted this on 2026-12-03, over a separate `usage.db`. No reader change.

- [ ] **Step 1: Failing tests** (`usage_store_tests.rs`; `fresh_store()` as in `store_read_tests.rs`):
```rust
#[test] fn a_fresh_store_is_at_9_with_both_tables() { /* user_version == 9 == STORE_VERSION; columns exactly as above */ }
#[test] fn a_v8_store_migrates_without_losing_preferences() { /* drop tables, wind to 8, set a pref, reopen */ }
#[test] fn nothing_is_written_before_the_notice_is_answered() {
  // both keys unset: commit_batch -> Refused; 0 rows in both tables
  // answered="true", counting unset -> Written
  // answered="true", counting="false" -> Refused
  // counting="false", answered unset -> Refused
}
#[test] fn a_call_id_is_counted_once_across_files() { // same call committed under two path_hashes -> 1 row, first session_ref kept
}
#[test] fn clear_keeps_offsets_and_cleared_calls_stay_cleared() {
  // commit ts=1000; clear_history(now=2000): 0 events, usage_source row intact, CLEARED_KEY "2000"
  // commit ts=1000 again under a NEW path_hash (a resumed session replaying history) -> Written, still 0 events
  // commit ts=3000 -> 1 event
}
```
- [ ] **Step 2:** `cargo test --test usage_store_tests` → fails: no module `store`.
- [ ] **Step 3: Implement.** The rule the whole slice rests on, so given whole:
```rust
let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
if !may_read(&tx) { return Ok(Commit::Refused); }            // re-checked inside the lock: Turn off wins
let cutoff: i64 = pref(&tx, CLEARED_KEY).and_then(|v| v.parse().ok()).unwrap_or(0);
for c in calls.iter().filter(|c| c.ts_ms >= cutoff) {
    insert.execute(/* INSERT OR IGNORE INTO usage_event … */)?;   // first claim wins
}
/* INSERT OR REPLACE INTO usage_source … */
tx.commit()?;
Ok(Commit::Written)
```
`clear_history`: one IMMEDIATE transaction: `DELETE FROM usage_event`, set `CLEARED_KEY` to `now_ms`. `usage_source` is left alone.
- [ ] **Step 4:** run; passes. Then update the pinned `8`s to `9`: `store_migration_tests.rs` (lines near 34, 221, 411, 487, 592, 689, 817 and their messages), `canonical_roots_tests.rs` ~104, `links_writer_tests.rs` ~136 and ~330. `cargo test` → all pass.
- [ ] **Step 5:** regenerate README counts; `git add` new files; one commit, production and forced test edits together (neither passes the gates alone; `verification.md` ordering exception, named in the body): `git commit -m "feat(usage): store version 9, usage tables and the read gate" -m "Forced in the same commit: the user_version pins in store_migration, canonical_roots and links_writer tests move from 8 to 9." -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>" -- src-tauri/src/usage src-tauri/src/preferences.rs src-tauri/tests/usage_store_tests.rs src-tauri/tests/store_migration_tests.rs src-tauri/tests/canonical_roots_tests.rs src-tauri/tests/links_writer_tests.rs README.md`

---

### Task 4: Sweep: backfill and follow in one code path

**Files:** Create: `src-tauri/src/usage/tail.rs`, `src-tauri/tests/usage_sweep_tests.rs`, `src-tauri/tests/usage_perf.rs`, `src-tauri/tests/fixtures/usage/home/{.claude/projects/-work-demo/s1.jsonl,.claude/projects/-work-demo/s1/subagents/agent-a1.jsonl,.codex/sessions/2026/11/01/rollout-legacy.jsonl,.codex/sessions/2026/11/01/rollout-paginated.jsonl,Library/Application Support/Claude/local-agent-mode-sessions/app/space/local_a/.claude/projects/-sandbox/s9.jsonl}`.

**Interfaces:** Consumes Tasks 2 and 3, `scanner::classify_denial`. Produces:
```rust
pub const MAX_LINE: usize = 32 * 1024 * 1024;
pub struct Root { pub engine: Engine, pub dir: PathBuf }
pub fn roots(home: &Path) -> Vec<Root>;  // engine_base(home,".claude")/projects; engine_base(home,".codex")/{sessions,archived_sessions};
                                         // home/Library/Application Support/{Claude,Claude-3p}/local-agent-mode-sessions (ClaudeDesktop)
pub enum SourceState { Missing, Readable, BlockedByMacos, NotReadable }
pub struct RootReport { pub engine: Engine, pub dir: PathBuf, pub state: SourceState, pub blocked: Option<PathBuf> }  // blocked: the first path that refused; all three types derive Debug, Clone, PartialEq
pub fn state_for_error(e: Option<&std::io::Error>) -> SourceState;
pub fn sweep(db: &Path, roots: &[Root], on_root: &mut dyn FnMut(RootReport)) -> rusqlite::Result<store::Commit>;
```
Rules: when `may_read` is false, return `Refused` before walking anything; check it again before opening each file. Walk each root with `walkdir` (links inside are not followed), files ending `.jsonl`, sorted (Claude copies named `*.superseded-*` do not match; `.zst` skipped). Load `sources()` once per sweep; a file with the same `(dev, inode)`, `size` and `mtime_ns` is not opened. Different `(dev, inode)` or length < offset → offset 0. Advance the offset only past a `\n`. A line over `MAX_LINE`: do not buffer it; consume to its newline, add 1 to `skipped`, continue (if no newline yet, leave the offset before it). Prefilter with one `regex::bytes::Regex`: Claude `"tool_use"|<command-name>`, Codex `McpToolCall|mcp_tool_call_end`. `BadLine` adds 1 to `skipped` and `Parsed::rejected` adds its count. Codex: read the first line for `codex::head` whenever a file is opened. Parse outside any transaction; commit every 1,000 calls or 16 MB consumed and at end of file; mid-file batches store `size = -1`, the final one the size and mtime stat'ed **before** reading. `Refused` ends the sweep. `path_hash` = blake3 of the path. `session_ref` = blake3 of engine + (Claude: project folder + second component without `.jsonl`, so `<session>/subagents/**` joins its session; a project-level `subagents/…` file uses its whole relative path; Codex: file stem). `in_subagent_file` = any component `subagents`. `on_root` fires after a root is listed and again if a file in it is later refused; worst state wins (`BlockedByMacos` > `NotReadable` > `Readable`). `shortcut:` a rewrite in place that grows is read as an append.

**Claude Desktop.** Under its two roots, walk only `<app>/<space>/local_*/.claude/projects/**` (a `filter_entry`: the third component starts `local_`, then `.claude`, then `projects`; no other folder is entered, so an error elsewhere never colours the row and the session's working files are never listed). Read the `.jsonl` files there and nothing else (`audit.jsonl`, `local_<id>.json`, `spaces.json`, `usage-ledger/*.ndjson`, which records tokens and no calls). Parse with `claude::calls_in_line`; prefilter and `in_subagent_file` as for Claude Code. Store `folder` as NULL: the session's `cwd` may be a sandbox path, and nothing reads it. `session_ref` = blake3 of engine + the path before `.claude` + the Claude rule applied after `projects`. What is known and not: the layout `<base>/<app>/<space>/local_<id>/.claude/projects/<slug>/…` comes from CodeBurn (`src/providers/claude.ts`, same commit). **Unverified:** no sample from a real producer; on the owner's Mac that folder held no `.jsonl` file on 2026-12-03 (names and counts only were read) and `Claude-3p` did not exist. Anthropic says new Cowork tasks on Pro, Max and Ultra run in the cloud from 2026-10-06, and tasks already started on the computer stay there (https://support.claude.com/en/articles/15520349-use-claude-cowork-on-web-desktop-and-mobile); Team, Enterprise and third-party builds were not checked. Desktop's Code tab appears to write under `~/.claude/projects`, so it would count as Claude Code: **unconfirmed**. Hanger lists no skills or subagents for Claude Desktop (`agents.rs` marks both as lacking), only its MCP servers, so in slice 2 only its server calls can sit beside a listed asset. Add `src/providers/claude.ts` to the notice's file list.

- [ ] **Step 1: Failing tests** (`usage_sweep_tests.rs`, temp dirs, notice answered in each unless stated):
```rust
#[test] fn the_fixture_home_counts_each_call_once() {
  // Claude Code and Codex roots only, built by hand from the fixture directory, never tail::roots
  // s1.jsonl: skill t1, mcp t2, agent t3, typed demo-skill, an "api-request-blob" repeating t1..t3
  // agent-a1.jsonl: mcp t4 and a copy of t2.
  // legacy rollout: c1 as mcp_tool_call_end; paginated rollout: c2 as an McpToolCall item (openai/codex@f85a6e05
  //   rollout/src/policy.rs writes one shape per history mode)
  // rows by (kind): skill 1, typed 1, mcp 4 (t2,t4,c1,c2), agent 1; t4.in_subagent = 1; t2.in_subagent = 0
  // t1 and t4 share session_ref; c1.folder is the session_meta cwd
}
#[test] fn a_second_sweep_adds_nothing() {}
#[test] fn claude_desktop_reads_only_nested_projects_transcripts() {
  // fixture s9.jsonl holds one Skill call -> 1 row, engine "claude-desktop", folder NULL
  // staged beside it, each holding a tool_use: audit.jsonl, local_a/outputs/notes.jsonl, usage-ledger/x.jsonl -> not read
  // chmod 000 local_a/outputs: the root still reports Readable; restore mode
}
#[test] fn a_partial_last_line_waits_for_its_newline() { // write half a line: 0 rows, offset at last '\n'; append rest: 1 row
}
#[test] fn truncation_and_a_new_inode_reread_from_zero_without_double_counting() {}
#[test] fn an_oversized_line_is_skipped_and_the_next_one_counts() { // MAX_LINE+1 bytes, then a call: 1 row, skipped == 1
}
#[test] fn without_the_notice_the_sweep_walks_and_stores_nothing() { // on_root never fires, 0 rows in both tables
}
#[test] fn an_unreadable_folder_is_reported_not_readable() { // chmod 000 a project dir -> root report NotReadable, blocked == that dir; restore mode
  // state_for_error(Some(&io::Error::from_raw_os_error(1))) == BlockedByMacos; (13) == NotReadable  (EPERM cannot be staged)
}
#[test] fn a_marker_in_any_other_field_never_reaches_the_store() {
  // "ZZCANARY" in: project dir and file names, sessionId, uuid, gitBranch, model, user prose, <command-message>, <command-args>,
  // a pasted "<command-name>ZZCANARY text</command-name>", text and thinking blocks, Skill args, subagent prompt,
  // MCP arguments, tool_result, toolUseResult, a malformed line, a wrong-typed field, an oversized line,
  // Codex base_instructions, git, arguments, result; Claude Desktop's app, space and local_ folder names, cwd, audit.jsonl.
  // The malformed, wrong-typed and oversized lines each carry a prefilter token, so they reach the parser or the cap.
  // Assert: the fixture yields rows, sum(skipped) >= 3, and the bytes of every file in the db's folder do not contain "ZZCANARY".
}
#[test] fn the_usage_module_sends_nothing_anywhere() {
  // src/usage/*.rs contains none of "log::", "tracing", "print!", "println!", "eprint!", "eprintln!", "dbg!", "sentry", "track_event"
}
```
- [ ] **Step 2:** `cargo test --test usage_sweep_tests` → fails: no module `tail`.
- [ ] **Step 3: Implement** to the rules above. Header on `tail.rs` names `src/parser.ts` (recursive session and subagent discovery) at the same commit; add `tail.rs` to the notice's file list.
- [ ] **Step 4:** run; passes. Prove the guard: add `log::warn!("x")` to `tail.rs`, see `the_usage_module_sends_nothing_anywhere` fail, remove it by inverse edit.
- [ ] **Step 5: Budgets** (`usage_perf.rs`, all `#[ignore]`): generate 270 MB over 45 files with ~12% of bytes on `tool_use` lines; assert first sweep ≤ 1.0 s (8 GB in 30 s); a first sweep of 1,600 one-call files (one commit per file) ≤ 30 s; the same 1,600 unchanged ≤ 50 ms; a sweep after appending 26 MB ≤ 25 ms of parse and insert over the unchanged-sweep time. Run `cargo test --release --test usage_perf -- --ignored --nocapture --test-threads=1`. For peak RSS ≤ 150 MB, generate the 270 MB in one invocation into a folder named by an environment variable, then run `/usr/bin/time -l` on the built test binary sweeping that folder. Report all figures verbatim; a miss is reported, never loosened.
- [ ] **Step 6:** regenerate README counts; `git add` new files; `git commit -m "feat(usage): sweep session folders, resumable per file" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>" -- src-tauri/src/usage THIRD-PARTY-NOTICES.md src-tauri/tests/usage_sweep_tests.rs src-tauri/tests/usage_perf.rs src-tauri/tests/fixtures/usage README.md`

---

### Task 5: The thread, the watcher and the commands

**Files:** Create: `src-tauri/src/usage/worker.rs`, `src-tauri/tests/usage_worker_tests.rs`, `src/types/usage.ts`. Modify: `src-tauri/src/lib.rs`, `docs/ipc.md`, `README.md`.

**Interfaces:** Produces:
```rust
#[derive(Clone, Default)] pub struct Observed(pub Vec<tail::RootReport>);   // empty = nothing observed
pub fn tick(db: &Path, roots: &[tail::Root], observed: &Mutex<Observed>) -> bool;  // false: gate shut, observed emptied, nothing walked
#[derive(Clone)] pub struct Handle;
impl Handle { pub fn wake(&self); pub fn observed(&self) -> Observed; }
pub fn spawn(db: PathBuf, roots: Vec<tail::Root>) -> Handle;
// commands
fn get_usage_state(app) -> Result<UsageState, String>;       // #[derive(Serialize)] { counting: bool, notice_due: bool }
async fn clear_usage_history(app) -> Result<(), String>;     // Err("usage_clear_failed")
```
```ts
export interface UsageState { counting: boolean; notice_due: boolean }
```
Writes go through the existing `set_preference`: in its `has_changed` block, `usage_counting` and `usage_notice_answered` call `Handle::wake()` (via `app.try_state`). No GA4 event. The first tick waits for the first wake or 60 s, and `lib.rs` wakes the thread when a scan completes, so the backfill does not compete with the startup scan. The thread loop, not `tick`, leaves at least 5 s between two sweeps. `Observed` is replaced by each completed sweep, never merged; a `sweep` that returns `Err` (a store error) empties it, so no row claims a state, and the next tick tries again. Thread loop: `tick`; while it returns true hold a recursive `notify` watcher on each existing root (add missing roots on later ticks; drop the watcher when it returns false); wait on the channel with a 60 s timeout; after a watch event sleep 1 s and drain, then tick again. Events are only a wake-up, so dropped events and sleep are covered by the sweep. Spawned in `setup` after the store exists, with `tail::roots(&scanner::get_home_dir())`.

- [ ] **Step 1: Failing tests:**
```rust
#[test] fn a_shut_gate_walks_nothing_and_forgets_what_it_saw() { // prefill observed; notice unanswered: tick false, observed empty, 0 rows
}
#[test] fn an_open_gate_sweeps_and_records_each_root() { // Roots built by hand over the fixture home: true; claude root Readable, absent archived_sessions Missing
}
#[test] fn calls_made_while_off_are_counted_when_turned_back_on() { // tick; counting off; append a call; tick: unchanged; counting on; tick: 1 more row
}
#[test] fn a_woken_thread_picks_up_an_answer_and_an_append() { // spawn; answer notice + wake; poll <=10 s for rows; append a call; poll <=15 s
}
```
- [ ] **Step 2:** `cargo test --test usage_worker_tests` → fails: no module `worker`.
- [ ] **Step 3: Implement**, register both commands, add `docs/ipc.md` entries (take the next free numbers at execution; peers add entries) including that `usage_counting` and `usage_notice_answered` are set with `set_preference`.
- [ ] **Step 4:** run; passes. `bunx tsc --noEmit` exit 0. (The third test is timing-bound; a red under load is reported per `verification.md`.)
- [ ] **Step 5:** regenerate README counts; `git add`; `git commit -m "feat(usage): count in the background once the notice is answered" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>" -- src-tauri/src/usage src-tauri/src/lib.rs src-tauri/tests/usage_worker_tests.rs src/types/usage.ts docs/ipc.md README.md`

---

### Task 6: Observed permission states

**Files:** Create: `src-tauri/src/usage/permissions.rs`, `src-tauri/tests/usage_permission_tests.rs`. Modify: `src-tauri/src/scanner.rs` (`scan_targets`), `src-tauri/src/lib.rs`, `src/types/usage.ts`, `docs/ipc.md`, `README.md`.

**Interfaces:**
```rust
pub const SCAN_ACCESS_KEY: &str = "scan_access";
#[derive(Serialize, Deserialize)] pub struct ScanAccess { pub engine_denials: Vec<String>, pub repos: BTreeMap<String, bool /* blocked */> }
pub fn scan_access(machine_warnings: &[String], projects: &[ProjectScan]) -> ScanAccess;
#[derive(Serialize)] #[serde(rename_all="snake_case")] pub enum RowId { Sessions, Engines, Repositories }
#[derive(Serialize)] #[serde(rename_all="snake_case")] pub enum RowState { Reading, TurnedOff, BlockedByMacos, Blocked, NotReadable, Allowed, NotCheckedYet, NothingToRead }
#[derive(Serialize)] pub struct PermissionRow { pub id: RowId, pub state: Option<RowState>, pub paths: Vec<String>, pub reveal: Option<String> }
pub fn rows(counting: bool, seen: &Observed, access: Option<&ScanAccess>, linked: &[String], home: &Path) -> Vec<PermissionRow>;
pub const PRIVACY_SETTINGS_URL: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders";
async fn get_permission_report(app) -> Result<Vec<PermissionRow>, String>;
fn open_privacy_settings() -> Result<(), String>;   // tauri_plugin_opener::open_url from Rust with the constant; no argument from the webview
```
```ts
export type PermissionState = "reading" | "turned_off" | "blocked_by_macos" | "blocked" | "not_readable" | "allowed" | "not_checked_yet" | "nothing_to_read";
export interface PermissionRow { id: "sessions" | "engines" | "repositories"; state: PermissionState | null; paths: string[]; reveal: string | null }
```
Sources, no new probing: **engines** and **repositories** come from the last completed scan. At the end of `scan_targets`, unless cancelled, store `scan_access(&global.parse_warnings, &combined.project_scans)` as JSON (take the machine warnings before `global` is moved; with no linked repository they reach no `ProjectScan`, so the inventory cannot be used). A line is a **denial** when it contains `macOS blocked access to ` or `Permission denied: `, or **ends with** `(os error 1)` (macOS blocked) or `(os error 13)` (not readable): that second shape is an unreadable MCP config, written as `<path>: <io error>` (`mcp/discover.rs` `read_one`). `engine_denials` = machine lines that are denials. A repo is blocked when a warning **starts with** one of the two phrases (the contract `RepoPane.tsx` pins) or ends with one of the two codes. Add no new warning to `parse_warnings`. **sessions** comes from the worker's `Observed`; its `paths` and `reveal` are the reports' `blocked` paths. Before comparing `linked` with the recorded repo keys, put it through what `scan_targets` does to produce `ProjectScan.path` (`fs::canonicalize`, falling back to the path as given); one test links a repo through a symlinked path.

| Row | Rule, first match wins |
|---|---|
| sessions | counting off → TurnedOff; nothing observed → `null`; any BlockedByMacos; any NotReadable; any Readable → Reading; all Missing → NothingToRead |
| engines | no record → `null`; any macOS line (phrase or `(os error 1)`) → Blocked; any other denial → NotReadable; else Reading |
| repositories | none linked under `home/{Documents,Desktop,Downloads}` → NothingToRead; any recorded blocked → Blocked; any not recorded → NotCheckedYet; else Allowed |

`paths` lists the offending folders or denial lines; `reveal` is the first offending folder or file (for a phrase line, the text after `access to ` or `denied: `; for a coded line, the text before the last `: `), with a leading `~/` expanded against `home`; a `<sanitised>/…` path (outside home) gives `reveal: null`.

- [ ] **Step 1: Failing tests:** one per table row asserting the exact state, with denial lines produced by really running a scan over a `chmod 000` engine skills folder and repo under a temp home (`HANGER_TEST_HOME`, as existing scanner tests do) plus literal macOS lines in the two sentence forms `get_global_agents_with_denials` emits. A real `chmod 000` MCP config file, once for an engine and once inside a linked repo under `Documents`, must give a non-`Reading`, non-`Allowed` row; a literal `~/x: Operation not permitted (os error 1)` line gives Blocked. Tests that set `HANGER_TEST_HOME` share one mutex. Include: `a_scan_with_no_linked_repo_still_records_engine_denials`; `a_cancelled_scan_records_nothing`; `an_unscanned_protected_repo_is_not_checked_yet_never_allowed`; `nothing_observed_claims_no_state`; `the_settings_link_is_files_and_folders_not_full_disk_access` (contains `Privacy_FilesAndFolders`, not `AllFiles`).
- [ ] **Step 2:** `cargo test --test usage_permission_tests` → fails: no module `permissions`.
- [ ] **Step 3: Implement**; register both commands; `docs/ipc.md` entries.
- [ ] **Step 4:** run it, then all of `cargo test` (scanner and `ai_key_leak_tests` must stay green); `bunx tsc --noEmit`.
- [ ] **Step 5:** regenerate README counts; `git add`; `git commit -m "feat(usage): report what Hanger could and could not read" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>" -- src-tauri/src/usage src-tauri/src/scanner.rs src-tauri/src/lib.rs src-tauri/tests/usage_permission_tests.rs src/types/usage.ts docs/ipc.md README.md`

---

### Task 7: The one-time notice (needs O4)

**Files:** Create: `src/components/UsageNotice.tsx`, `src/components/UsageNotice.test.tsx`, `src/__tests__/usage_notice_wiring.test.tsx`. Modify: `src/App.tsx`, `src/components/DesignSystemPane.tsx` (specimen), `.claude/DESIGN.md`.

**Interfaces:** Consumes `get_usage_state`, `set_preference`. Produces `export default function UsageNotice(p: { onKeep: () => void; onTurnOff: () => void })`: a `DisclosureBanner variant="info" defaultOpen wrap` with the notice strings and two `miniBtnClass` buttons. App keeps `usage: UsageState | null`, loaded when `onboardingComplete === true` (an `null`/failed reply means no notice), and renders the notice in `<main>` as a `relative shrink-0 px-[18px] pb-3` block just above the `mainScrollRef` div while `usage?.notice_due`: new installs and updates alike, on every screen, never a modal. **OK** sets `usage_notice_answered="true"`. **Turn off** awaits `usage_counting="false"` **then** `usage_notice_answered="true"`.

- [ ] **Step 1: Failing tests** (happy-dom; App mock pattern from `settings_sections.test.tsx`):
```ts
it("shows the body and both buttons without a click")
it("appears for an onboarded user while the notice is due")
it("does not call get_usage_state during onboarding")   // assert on invoke, not on the rendered tree
it("OK writes only usage_notice_answered=true and the notice goes")
it("Turn off writes usage_counting=false before usage_notice_answered=true")   // assert invoke call order
it("shows nothing when the state call answers null")
```
- [ ] **Step 2:** `cd /Users/karthik/Work/Labs/hanger-ai/.worktrees/usage-count && npx vitest run src/components/UsageNotice.test.tsx src/__tests__/usage_notice_wiring.test.tsx` → fails: cannot resolve `UsageNotice`.
- [ ] **Step 3: Implement**; add the specimen and a `DESIGN.md` paragraph.
- [ ] **Step 4:** `npx vitest run` (all, including design-system, type-roles, off-token, readme guards); `bunx tsc --noEmit`.
- [ ] **Step 5 (coordinator, running app):** port 8397 free of any other dev app; synthetic home per Task 10. Capture the notice on Global, light and dark; confirm in the store that `usage_event` is empty before the press and filled after OK; relaunch: no notice. Second fresh home: Turn off, 0 rows. Check the sheet's top corners and the cap drag still look and behave right with the banner present.
- [ ] **Step 6:** regenerate README counts; `git add` the new files; `git commit -m "feat(usage): say once what is counted, before reading" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>" -- src/components/UsageNotice.tsx src/components/UsageNotice.test.tsx src/__tests__/usage_notice_wiring.test.tsx src/App.tsx src/components/DesignSystemPane.tsx .claude/DESIGN.md README.md`

---

### Task 8: Settings → Permissions

**Files:** Create: `src/components/settings/PermissionsSection.tsx`, `src/components/settings/PermissionsSection.test.tsx`. Modify: `settings/sections.tsx`, `settings/types.ts`, `SettingsPane.tsx`, `settings/sections.test.tsx`, `src/App.tsx` (~2717), `src/components/DesignSystemPane.tsx` (~1452 specimen; add the three props and extend its note: Permissions also asks live commands), `src/__tests__/settings_sections.test.tsx` (~128), `.claude/DESIGN.md`. These three are the only places that build `SettingsPane`.

**Interfaces:** Section entry `{ id: "permissions", label: "Permissions", icon: ShieldCheckIcon }` between `data` and `about`. `SettingsSectionProps` gains `usageCounting: boolean; onUsageCounting: (on: boolean) => void; onSection: (id: string) => void` (`SettingsPane` passes its own `onSection` down; App passes the other two from its `usage` state and `set_preference("usage_counting", …)`). Consumes `get_permission_report`, `get_ai_key_status`, `open_privacy_settings`, `revealItemInDir`.

Layout: `SettingsGroup title="From your engines"` (sessions, engines) and `title="Only if you use them"` (repositories, Keychain), footer string; one `SettingsRow` each: state text, then at most one `miniBtnClass` action. TurnedOff → Turn on. BlockedByMacos / Blocked → System Settings. NotReadable → Reveal. Reading, Allowed, NotCheckedYet, NothingToRead, `null` → no action; `null` prints no state. Keychain: any provider `state === "keychain"` → `Key saved`, else `No saved key found` + Open AI keys (`onSection(AI_KEYS_SECTION)`); nothing until the call answers. One `DisclosureBanner variant="warning"` above the groups only when a row is blocked or not readable, body = the paths. Refetch `get_permission_report` on mount, on `usageCounting` change, on window focus, and every 2 s, for at most 30 s, while counting is on and a row's state is `null`. Call `get_ai_key_status` once on mount only: each call starts an interactive login shell. Full paths drawn here reach no analytics (`src/posthog.ts` has autocapture and session recording off; `docs/telemetry.md` §2b); the section sends no event. Repository blocks may also be cured by "Choose Folder Again" on the repository's own panel; that panel is unchanged.

- [ ] **Step 1: Failing tests:** a table test over every `(row, state)` asserting the state string and the exact button (or none); `a null state claims nothing` (no "Reading"/"Allowed" in the row); `a blocked row draws one banner, a healthy report none`; `System Settings calls open_privacy_settings with no arguments`; `Reveal reveals row.reveal`, `a saved Keychain key reads Key saved`, `no saved key reads No saved key found and offers Open AI keys`, `polling stops after 30 s and never runs while counting is off`, `the key status is asked once across a focus refetch`. Update `sections.test.tsx`'s arrays to `general, ai-keys, data, permissions, about`.
- [ ] **Step 2:** `npx vitest run src/components/settings` → fails: no `PermissionsSection`; ordering assertion fails.
- [ ] **Step 3: Implement**; DESIGN.md Settings paragraph gains the section.
- [ ] **Step 4:** `npx vitest run`; `bunx tsc --noEmit`.
- [ ] **Step 5 (coordinator):** in the synthetic home capture: all fine; counting off; `chmod 000` a session project folder (Not readable, banner, Reveal opens Finder); `chmod 000` an engine skills folder then Rescan; a linked repo in the throwaway `Documents` before and after a scan. Press System Settings and capture which pane opens (`open` succeeding is not proof). "Blocked by macOS" cannot be staged by chmod: the owner's TCC denial or an unproven state, said as such. `HANGER_DEV_NO_KEYCHAIN=1` shows the Keychain row without a prompt and is not evidence for `Key saved`.
- [ ] **Step 6:** regenerate README counts; `git add` the new files; `git commit -m "feat(settings): a Permissions section for what Hanger reads" -m "Forced in the same commit: sections.test.tsx's section order and settings_sections.test.tsx's props." -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>" -- src/components/settings src/components/SettingsPane.tsx src/components/DesignSystemPane.tsx src/__tests__/settings_sections.test.tsx src/App.tsx .claude/DESIGN.md README.md` (an ordering exception: neither side passes alone)

---

### Task 9: Settings → Data: count switch and Clear

**Files:** Create: `src/components/settings/DataSection.test.tsx`. Modify: `src/components/settings/DataSection.tsx`, `.claude/DESIGN.md`.

**Interfaces:** Consumes `usageCounting`, `onUsageCounting`, `clear_usage_history`. A second `SettingsGroup` in Data: a `Switch` row, and a Clear row with the same two-step inline confirm the import row uses (never a dialog).

- [ ] **Step 1: Failing tests:** `the switch reflects usageCounting and calls onUsageCounting`; `Clear… alone calls nothing`; `Clear history calls clear_usage_history once and says Call history cleared.`; `Cancel calls nothing`; `a rejected call shows Call history could not be cleared. and not the raw code`.
- [ ] **Step 2:** `npx vitest run src/components/settings/DataSection.test.tsx` → fails: no switch named `Count calls from session files`.
- [ ] **Step 3: Implement**; add the DESIGN.md sentence.
- [ ] **Step 4:** `npx vitest run`; `bunx tsc --noEmit`.
- [ ] **Step 5 (coordinator):** capture both rows and the confirm; in the store: switch off then append a synthetic call → no new row; on → it appears; Clear → 0 events, `usage_source` rows remain, and a sweep 60 s later adds none of the old ones.
- [ ] **Step 6:** regenerate README counts; `git add` the new file; `git commit -m "feat(settings): turn usage counting off, or clear it" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>" -- src/components/settings/DataSection.tsx src/components/settings/DataSection.test.tsx .claude/DESIGN.md README.md`

---

### Task 10: Docs, live proof, gates

**Files:** Modify: `README.md`, `docs/telemetry.md`, `docs/scanning.md`.

- [ ] **Step 1: Docs.** README (inside existing sections; the section set is fixed): that Hanger reads Claude Code, Claude Desktop and Codex session files after the notice, what it keeps, how to turn it off. `docs/telemetry.md`: a "Local usage counting (not telemetry)" section with the kept fields (including `session_ref`, hashed paths, the working folder), the preference keys, Clear's behaviour, that nothing is sent, and that other machines, cloud sessions, Claude Desktop chats, `.zst` history and every other engine are not counted. `docs/scanning.md`: the session roots and the `scan_access` record. `.claude/rules/invariants.md` still says "version 8": ask the owner before editing a rules file.
- [ ] **Step 2: Synthetic-home run (coordinator).** In a detached worktree: `export CARGO_HOME="$HOME/.cargo" RUSTUP_HOME="$HOME/.rustup"`, keep the absolute bun path, `cp -R src-tauri/tests/fixtures/usage/home /private/tmp/usage-home`, then `unset CLAUDE_CONFIG_DIR CODEX_HOME HANGER_TEST_HOME` and `HOME=/private/tmp/usage-home HANGER_DEV_NO_KEYCHAIN=1 bun run tauri dev`. Unset variables matter: either config variable would point the sweep at real sessions. Record the real store's mtime before and after; it must not change.
- [ ] **Step 3: Per-kind asset counts** in that throwaway store, base commit build then branch build, using the `shared-asset-machinery.md` query: identical.
- [ ] **Step 4: The four gates**, each in its own call with an explicit `cd`, output pasted with exit codes. Then an isolated-worktree `npx vitest run` of the tip.
- [ ] **Step 5:** `git commit -m "docs(usage): what is counted, kept and not" -m "Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>" -- README.md docs/telemetry.md docs/scanning.md` Request `stage-gate --dev`. **Merging to `main` is the owner's call:** from then on any dev run under the real `HOME` migrates the shared store to 9, and the installed v0.10.0's Ask and MCP server refuse it until the next release. **Owner steps, not claimed by anyone else:** the first real run, which is the only check against real producers: backfill time, then `select engine, kind, count(*) from usage_event group by 1,2` and `select engine, sum(skipped) from usage_source group by 1` against the store, compared in magnitude with research §4; the TCC-denied state; sign-off.

## Spec coverage and gaps

Covered: parser port (T2), store (T3), backfill and follow (T4, T5), permission states (T6, T8), notice (T7), Permissions (T8), Data controls (T9), README and telemetry docs (T10). Not covered or changed, for the owner:
- Claude Desktop is a departure from the approved design, which ruled out every engine beyond Claude Code and Codex (owner's answer, 2026-12-03).
- MCP server name matching (listed as ported) waits for slice 2, its first reader. Message-id de-duplication is replaced by call-id de-duplication (T2).
- "One `DisclosureBanner` on the affected screen links here" and "figures read not counted": no screen has a figure until slice 2; slice 1 draws the banner on Permissions only.
- States added: `Nothing to read`, and no state while nothing has been observed. The wireframe's per-folder repository rows are one row, as the spec's table has it.
- A blocked repository's action is System Settings per the spec, but `RepoPane.tsx` records that choosing the folder again is what works (System Settings has no "+").
- The owner decisions above.
- The spec's unused rule needs "at least 30 days of history". No key records that start; slice 3 derives it: `usage_cleared_ms` if set, else the oldest stored call.

## Verification limits

Tasks 2 to 6 change no UI; their evidence is test output, and their behaviour is seen in the app through the Task 7 to 9 captures. happy-dom proves logic only; every layout, banner and pane claim is a coordinator screenshot. Not provable here: the Claude Desktop layout (no real sample), real macOS TCC denial, cold-cache backfill on 8 GB, whether installed engine versions write the pinned shapes (fixtures are built from the research and pinned source, not recorded). A changed time format or unreadable line raises `skipped`; a renamed type or field yields nothing and raises nothing; the research's drift detector is not in the approved spec and is not built.

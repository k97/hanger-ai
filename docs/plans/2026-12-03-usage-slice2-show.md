# Usage slice 2 (Show) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Show the counted calls: a Usage section in the inspector, an "Unused in 30 days" filter on Global with one row on the Engines panel that opens it, a repository card list, and a passive progress indicator for long reads.

**Architecture:** `usage_event` is read at query time by one new module, `usage/show.rs`, which matches call names to inventory assets (`usage/names.rs`) and answers three read-only commands. Every figure comes from that backend; the webview filters rows by membership in lists the backend sends. No schema migration.

**Tech Stack:** Tauri 2, Rust with bundled rusqlite, React 19 + TypeScript, Tailwind v4 tokens, Vitest.

**Spec:** `docs/plans/2026-12-03-usage-prune-design.md` (with its slice 2 amendment) and `docs/plans/2026-12-03-usage-slice2-decisions.md`. Pictures: `docs/design-ref-prototypes/2026-12-03-usage-show.html` and `2026-12-03-usage-progress.html`. Where a picture's wording differs from "Strings" below, the table wins.

**Each task:** read "Global Constraints" above the tasks, and any section its first line names, before starting.

**Base:** this slice builds on the final tip of slice 1 (branch `k97/usage-count`). Slice 1 is not merged. The code described here was read at `8d3095ae`.

## Global Constraints

- Work only in this worktree, on `k97/usage-show`. Never push. Never merge into `main` (see "Merge conditions" in Task 9).
- Never read real session files: nothing under `~/.claude/projects`, `~/.codex/sessions`, `~/.codex/archived_sessions` or Claude Desktop's `local-agent-mode-sessions`. Tests build `tail::Root`s and rows by hand and never call `tail::roots`. The app is never run against the real HOME.
- Counts come from the backend. No `.length`, `reduce` or sum over inventory or reply arrays to make a figure (`src/__tests__/no-frontend-counting.test.ts`).
- Counted engines: skills and typed commands, Claude Code only (`claude_code`); MCP servers, Claude Code and Codex (`claude_code`, `codex`); subagents, Claude Code only. Rules are never counted and get no Usage section and no filtered rows.
- A doubtful match counts as used. A false "unused" is the expensive error, because slice 3 deletes.
- An engine Hanger cannot read, or does not count, shows "Not counted", never 0.
- Two assets with one name are counted by name on every row.
- Unused means all of: no counted call in 30 days; Hanger holds at least 30 days of history; the asset is older than 30 days by kind (skills and subagents: the file's creation date where macOS gives one, else `assets.first_seen`; servers: earliest `first_seen` of the name's global rows). Keep is slice 3.
- Every on-screen string comes from "Strings" below, verbatim, through `src/utils/usageCopy.ts`. Two are signed off; the rest are drafts.
- No migration. The store stays at the version `src-tauri/tests/store_migration_tests.rs` pins (9). `.claude/rules/invariants.md` still says 8; report that, do not fix it here.
- Tokens only; text roles from `typeRoles.ts`; a new component gets a Design system specimen; a change to a component's shape moves its `.claude/DESIGN.md` paragraph in the same commit.
- A new command gets a `docs/ipc.md` entry (78 onward; renumber if slice 1 adds one) and a regenerated README `ipc` region; a commit that adds a test file regenerates the `tests` region (`~/.bun/bin/bun run src/__tests__/readmeCounts.ts`).
- Red first: each test is run and seen failing before the code exists. A forced edit to an existing test is named in the commit body with its cause.
- Pinned gates, each in its own call: `npx vitest run` (repo root); `env -u CLAUDE_CONFIG_DIR -u CODEX_HOME cargo test` (`src-tauri/`); `bunx tsc --noEmit` (repo root, report the exit code); `gitleaks detect --source .` and `gitleaks detect --source . --no-git -c .gitleaks.toml` (repo root). `export PATH="$HOME/.bun/bin:$PATH"` first.
- Commits end with the attribution line the session's instructions give. A commit hook refuses a Bash call that commits and holds `-n` or a heredoc: write the message to a file and run `git commit -F <file>` alone.

## Review Focus

1. A skill called by its folder name or a qualified name (`apps/web:deploy`, `plugin:name`), or preloaded through a subagent's `skills:` field: never listed unused. (Tasks 1, 4)
2. A fresh launch before the first sweep ends, with a skill used yesterday: the filter says nothing yet, it does not list the skill. (Task 4)
3. A session folder macOS blocks: that engine's assets are not listed unused, and Details says "Not counted". (Tasks 2, 4)
4. A skill deleted from disk whose row stays in the store (reaping is off): not listed, and the row's figure matches the list. (Task 4)
5. A server also registered in Claude Desktop, or in a host Hanger cannot place: not listed unused however Claude Code used it. (Task 4)

## File Structure

| File | Responsibility |
|---|---|
| `src-tauri/src/usage/names.rs` (new) | Which asset names a recorded call name stands for. Pure. |
| `src-tauri/src/usage/show.rs` (new) | The read side: counted engines, loaders, history, ages, the three replies. Takes a connection and values handed in, so tests need no HOME. |
| `src-tauri/src/usage/{store,worker,tail}.rs`, `lib.rs`, `scanner.rs` | First-read key, `usage-changed` event, commands, preload parser; progress last. |
| `src/types/usage.ts`, `src/utils/usageCopy.ts` | Reply types and every string. |
| `src/hooks/useUsage.ts` (new) | One query hook for the three read commands. |
| `src/components/UsageSection.tsx` (new) | The Details section. |
| `AssetDetail`, `McpServerDetail`, `ViewControl`, `ProfilePane`, `OverviewCard`, `RepoPane` | The screens. |

**Shared asset machinery.** All four kinds share the `assets`, `roots` and `engines` tables and Reach. This slice only reads them. Its one change to shared scanner code is a field on the subagent frontmatter (Task 1); skills, rules and MCP servers go through unchanged code. Task 9 proves it with per-kind counts.

## Data rules (shared by Tasks 2, 4 and 7)

- **Counted now.** An engine is counted now when the last sweep saw at least one of its roots `Readable` and none `BlockedByMacos` or `NotReadable`. With nothing observed yet this launch, Details assumes both engines; the unused list waits.
- **History.** `held_since` is the later of `MIN(usage_event.ts)` and `usage_cleared_ms`; either alone if the other is missing; none if both are.
- **Loaders of a global asset.** The union of engines `asset_annotations_on` reports as reached, the row's `engine_id`, and its root's `engine_id`. A project asset under `<repo>/.agents/`: `agents_reading_shared_dir()`. Another project asset: its own or its root's engine. A server: the hosts of its machine registrations, plus the engines of project tool rows of that name; a tool row with no known engine is an uncounted loader.
- **Counted-only.** An asset can be listed unused only if every loader is counted for its kind and counted now. A skill or subagent nothing loads stays eligible.

## Strings

Signed off by the owner on 2026-12-03:

| Where | String |
|---|---|
| Engines panel row | `Review unused assets · {n}` |
| Filter chip | `Unused in 30 days` |

Drafts, awaiting sign-off (`{engines}` joins display names with "or"; `{noun}` is skill, subagent or server):

| Where | String |
|---|---|
| Details section head | `Usage` |
| Head caption | `since {date}` |
| Figure labels | `Calls`, `Sessions`, `Last call` |
| Under Calls, skills | `{m} by the model, {t} typed as a command` |
| Under Calls, subagents | `Started as a subagent of this type` |
| Under Calls, servers | `{c} of its {n} tools called`; without a tool count `{c} tools called` (`1 tool called`) |
| Last call | `Today`, `Yesterday`, else `{d MMM}`; under it `in {repo}` |
| Engine line | `{n}` or `Not counted` |
| No calls | `No calls from {engines}` |
| Uncounted loader | `{engine} also loads this {noun}, and Hanger does not count {engine}.`; several: `{a and b} also load this {noun}, and Hanger does not count them.` |
| Counting off | `Counting is off`, `Turn it on in Settings → Data.` |
| Nothing held | `Hanger holds no calls yet.` |
| First read unfinished | `Session files not read yet` |
| View menu | `Show`, `Everything`, `Unused in 30 days` (the choice reuses the signed chip words; its use in the menu is not signed) |
| Choice disabled | `Needs 30 days of calls. Hanger's count goes back to {date}.`; `Needs 30 days of calls.`; `Counting is off.`; `Session files not read yet`; `Hanger can't read the session files.` |
| Chip's close button (accessible name) | `Show everything` |
| Line under the chip | `Hanger counted no call to these from {engines} in 30 days.` then `Not shown: {a} that an engine Hanger does not count can also load, and {b} that are newer than 30 days.` With one part zero, drop that part; with 1, `1 that is newer than 30 days`; with both zero, drop the sentence. |
| Filtered list empty | `Nothing to review. The line above says what is left out.`; with nothing left out `Nothing to review.` |
| Rules tab under the filter | `Hanger does not count rules.` |
| Repository card | `Its assets, called here`; `since {date}`; `{n} calls`, `1 call`, `No calls`; `In sessions started in this folder on this Mac.`; `{engine} also loads {names}, and Hanger does not count {engine}.` (more than two names: `some of these`) |
| Progress, foot line | `Reading session files · {p}%`; later reads `Reading newer session files · {p}%` (that one in Details too) |
| Progress, Settings and Usage | `Reading session files`, `{p}%` |
| Progress, Usage caption | `Figures appear when the first read finishes.` |

The signed row says "Review unused assets" beside the panel's "Needs review". The filter is strict, so "unused" there means: no counted call in 30 days, loaded only by counted engines, older than 30 days. The line under the chip says so on the screen.

## What 'unused' rests on

Say these in the task reports; none is fixable here. Calls in sessions Claude Code deleted before Hanger read them (a `cleanupPeriodDays` under 30 shortens Claude Code's history while Codex's can satisfy the 30 day rule). Runs with `--no-session-persistence`. Other Macs. `claude --agent X` sessions, which record no Agent call. Who loads an asset is what Reach says. During a later read the list uses what is already stored. Name matching is unproven until Task 8. On a machine with Gemini CLI, Antigravity CLI, Amp, Zed or Roo Code, the strict filter lists no skill from the shared `~/.agents` store.

Out of scope unless the owner asks: `McpServerDetail`'s `CONTEXT_NOTE` may overstate server costs under Claude Code's tool search, which loads only tool names and server instructions at session start (https://code.claude.com/docs/en/mcp, "Scale with MCP tool search"). Slice 3 (Keep, Remove, Needs review "Unused") and slice 4.

---

### Task 0: Base and baselines (controller)

- [ ] **Step 1:** `git merge k97/usage-count` in this worktree (committed work only; slice 1 is being finished at the same time). Expected: merges; this branch's own commits are docs only. Repeat the merge before Task 2, before Task 10 and before Task 9. A conflict in `worker::spawn`, `worker::tick` or `lib.rs`'s `setup` is stopped and reported, not resolved by hand.
- [ ] **Step 2:** Run the four pinned gates on that tree and record the results as the baseline.

---

### Task 1: Name matching and preloaded skills

**Also read:** "Global Constraints" in `docs/plans/2026-12-03-usage-slice2-show.md`.

**Files:**
- Create: `src-tauri/src/usage/names.rs`
- Modify: `src-tauri/src/usage/mod.rs` (`pub mod names;`), `src-tauri/src/scanner.rs` (`SubagentFrontmatter`, new fn)
- Test: `src-tauri/tests/usage_names_tests.rs`

**Interfaces:**
- Produces, in `usage::names`:
  - `pub enum Match { Doubtful, Exact }` deriving `Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord`
  - `pub fn skill_aliases(name: &str, dir: &Path, links: &[PathBuf], nested: Option<&str>) -> Vec<String>`
  - `pub fn skill_match(call: &str, aliases: &[String]) -> Option<Match>`
  - `pub fn namespace(server: &str) -> String`
  - `pub struct KnownServer { pub name: String, pub connector: bool, pub plugin: bool }`
  - `pub fn claude_mcp_servers(call_server: &str, call_tool: &str, known: &[KnownServer]) -> Vec<usize>` (indexes into `known`)
  - `pub fn codex_mcp_servers(call_server: &str, known: &[KnownServer]) -> Vec<usize>`
- Produces, in `scanner`: `pub fn preloaded_skills(content: &str) -> Vec<String>`

Rules, from Claude Code's docs as fetched 2026-12-03 and CodeBurn `src/optimize.ts` (`mcpNamespace`, `mcpServerOf`) at `c69d597355e250accf6f4f94bdee428c2c82198a`:

- Skill aliases: the frontmatter name; the folder's name; the file name of each of `links` whose canonical target is `dir`; for a project skill nested under `<repo>/<sub>/`, `<sub>:<folder>`. `Exact`: call equals an alias. `Doubtful`: call is `<anything>:<alias>`.
- Subagents are matched by exact frontmatter name only (no function needed).
- `namespace`: every character outside `A-Za-z0-9_-` becomes `_`.
- Claude Code MCP: `usage_event` holds the call split at its first `__`, so rebuild `call_server + "__" + call_tool` and pick the longest known namespace `ns` such that the rebuilt string starts with `ns + "__"`. All servers sharing that namespace match. A connector also answers to `claude_ai_` + namespace. Only if nothing matched, a plugin server matches when `call_server` starts with `plugin_` and ends with `_` + namespace.
- Codex MCP: the call's server equals the name or its namespace.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn a_skill_answers_to_its_name_its_folder_and_a_link() {
    // temp: dir "probe-folder", link "probe-link" -> dir, link "whole" -> dir's parent
    let a = skill_aliases("probe-name", &dir, &[link, whole], None);
    assert_eq!(skill_match("probe-name", &a), Some(Match::Exact));
    assert_eq!(skill_match("probe-folder", &a), Some(Match::Exact));
    assert_eq!(skill_match("probe-link", &a), Some(Match::Exact));
    assert_eq!(skill_match("whole", &a), None);
    assert_eq!(skill_match("probe-plugin:probe-name", &a), Some(Match::Doubtful));
    assert_eq!(skill_match("probe-name-2", &a), None);
}
#[test] fn a_nested_skill_is_exact_by_its_folder_path() {
    let a = skill_aliases("deploy", Path::new("/r/apps/web/.claude/skills/deploy"), &[], Some("apps/web"));
    assert_eq!(skill_match("apps/web:deploy", &a), Some(Match::Exact));
}
#[test] fn claude_server_names_are_normalised_and_the_longest_wins() {
    let k = [srv("docs"), srv("my.docs server"), srv("my"), connector("Docs"), plugin("probe")];
    assert_eq!(namespace("my.docs server"), "my_docs_server");
    assert_eq!(claude_mcp_servers("my_docs_server", "look", &k), vec![1]);
    assert_eq!(claude_mcp_servers("my", "_odd__look", &k), vec![2]);
    assert_eq!(claude_mcp_servers("claude_ai_Docs", "read", &k), vec![3]);
    assert_eq!(claude_mcp_servers("plugin_probe-plugin_probe", "x", &k), vec![4]);
    assert_eq!(claude_mcp_servers("unknown", "x", &k), Vec::<usize>::new());
}
#[test] fn a_name_holding_two_underscores_survives_the_split() {
    // "my  server" -> "my__server"; the recorder split it as ("my", "server__look")
    assert_eq!(claude_mcp_servers("my", "server__look", &[srv("my  server")]), vec![0]);
}
#[test] fn codex_matches_raw_or_normalised() {
    assert_eq!(codex_mcp_servers("my.docs", &[srv("my.docs")]), vec![0]);
    assert_eq!(codex_mcp_servers("my_docs", &[srv("my.docs")]), vec![0]);
}
#[test] fn a_subagents_preloaded_skills_are_read_in_either_shape() {
    assert_eq!(preloaded_skills("---\nname: a\ndescription: d\nskills:\n  - one\n  - two\n---\n"), ["one", "two"]);
    assert_eq!(preloaded_skills("---\nname: a\ndescription: d\nskills: one, two\n---\n"), ["one", "two"]);
    assert!(preloaded_skills("no frontmatter").is_empty());
}
```

- [ ] **Step 2:** `cargo test --test usage_names_tests` in `src-tauri/`. Expected: fails to compile, `names` not found.
- [ ] **Step 3:** Implement. `SubagentFrontmatter` gains `skills: Option<serde_yaml::Value>` (any shape, so no file that parsed before can fail now).
- [ ] **Step 4:** Run again: passes. Then `cargo test --test scanner_tests`: unchanged.
- [ ] **Step 5:** Regenerate the README `tests` region; commit `feat(usage): match a recorded call name to the assets it stands for`.

Dropped: Codex plugin-name forms, suffix matching for subagents, any fuzzy matching.

---

### Task 2: One asset's usage (query, command, change event)

**Also read:** "Global Constraints", "Data rules" in `docs/plans/2026-12-03-usage-slice2-show.md`.

**Files:**
- Create: `src-tauri/src/usage/show.rs`
- Modify: `src-tauri/src/usage/{mod,store,worker}.rs`, `src-tauri/src/lib.rs` (command, `generate_handler!`, `spawn` call), `docs/ipc.md`, `README.md`
- Test: `src-tauri/tests/usage_show_tests.rs`; forced edit to `usage_worker_tests.rs` and the in-module tests of `worker.rs` (the `spawn` signature)

**Interfaces:**
- Consumes: Task 1's `names`; `annotations::asset_annotations_on(&Connection)`; `worker::Observed`; `mcp::discover::discover_machine` with `lib.rs`'s `machine_wide`.
- Produces:
  - `store::FIRST_READ_KEY: &str = "usage_first_read_done"`; `worker::tick` stores `"true"` when a sweep answers `Written` with the gate open.
  - `worker::spawn(db: PathBuf, roots: Vec<Root>, on_changed: impl Fn() + Send + 'static) -> Handle`: `on_changed` runs after a tick when `Observed`, the number of `usage_event` rows or the first-read key differs from before it. `lib.rs` emits `"usage-changed"` (no payload).
  - In `usage::show`:
    - `pub fn counted_now(observed: &Observed) -> Vec<Engine>` (both when nothing is observed)
    - `pub struct ServerRegistration { pub name: String, pub engine_key: String, pub engine_name: String, pub config_path: String }`
    - `pub struct ShowInput<'a> { pub observed: &'a Observed, pub annotations: &'a [AssetAnnotation], pub registrations: &'a [ServerRegistration], pub now_ms: i64 }`
    - `pub enum UsageTarget { Asset { path: String }, Server { name: String } }` (serde `tag = "kind"`, snake_case)
    - `pub enum AssetUsage` (serde `tag = "state"`, snake_case): `Off`, `NotReadYet`, `NoCallsHeld`, `Counted { since_ms: i64, calls: Option<CallFigures>, engines: Vec<EngineLine> }`
    - `pub struct CallFigures { total: i64, by_model: i64, typed: i64, sessions: i64, tools_called: Option<i64>, tool_count: Option<i64>, last: Option<LastCall> }`, `pub struct LastCall { ts_ms: i64, repo: Option<String> }`, `pub struct EngineLine { engine_key: String, name: String, calls: Option<i64> }`
    - `pub fn asset_usage(conn: &Connection, input: &ShowInput, target: &UsageTarget, tool_count: Option<usize>) -> rusqlite::Result<Option<AssetUsage>>` (`None`: no such asset, or a rule)
  - Command `get_asset_usage(target: UsageTarget) -> Result<AssetUsage, String>`, `(async)`, errors `usage_unknown_asset`, `usage_query_failed`. `tool_count` comes from the matching `McpServerRow` (probe cache only).

Behaviour: apply "Data rules". State order: `Off` (counting stored off), `NotReadYet` (first-read key unset), `NoCallsHeld` (no `held_since`), `Counted`. Window: `ts >= now - 30 days`; `since_ms = max(now - 30 days, held_since)`. Figures count `Exact` matches only. `sessions` is distinct `session_ref`. `repo` is the label of the deepest `roots.kind = 'project'` path that holds the call's `folder` (`Path::starts_with`, no canonicalising: that can raise a macOS prompt), else null. `engines` lists the loaders, plus a counted engine with calls under the name; a loader not counted for the kind or not counted now has `calls: None`. `calls` is `None` when every line is `None`.

- [ ] **Step 0:** The controller re-merges `k97/usage-count` (Task 0, Step 1). A conflict in `worker::spawn`, `worker::tick` or `setup` is stopped and reported.
- [ ] **Step 1: Write the failing tests** (`usage_show_tests.rs`: a temp store from `PreferencesStore::new`, rows inserted by SQL, real temp folders for skills; `NOW` fixed)

```rust
#[test] fn counting_off_then_unread_then_empty_say_so() {
    assert_eq!(usage(&s.off()), AssetUsage::Off);
    assert_eq!(usage(&s.unread()), AssetUsage::NotReadYet);
    assert_eq!(usage(&s.read_nothing()), AssetUsage::NoCallsHeld);
}
#[test] fn a_skills_figures_split_model_and_typed_and_ignore_older_calls() {
    // 2 'skill' + 1 'typed' in window across 2 sessions, 1 at 31 days, newest in a linked repo's subfolder
    assert_eq!((f.total, f.by_model, f.typed, f.sessions), (3, 2, 1, 2));
    assert_eq!(f.last.unwrap().repo.as_deref(), Some("ledger-web"));
}
#[test] fn since_is_the_first_held_call_when_history_is_short() { assert_eq!(since_ms, NOW - 10 * DAY); }
#[test] fn after_clear_since_is_the_clear_and_calls_are_zero() { assert_eq!((since_ms, f.total), (NOW - 2 * DAY, 0)); }
#[test] fn an_uncounted_loader_and_a_blocked_folder_read_not_counted() {
    assert_eq!(line("gemini").calls, None);
    assert_eq!(line_with_blocked_claude("claude_code").calls, None);
    assert_eq!(blocked_calls, None);
}
#[test] fn a_server_counts_both_engines_and_its_tools() {
    assert_eq!((f.total, f.tools_called, f.tool_count), (112, Some(6), Some(18)));
    assert_eq!((line("claude_code").calls, line("codex").calls), (Some(104), Some(8)));
}
#[test] fn two_skills_of_one_name_both_count_the_call() { assert_eq!((a.total, b.total), (1, 1)); }
#[test] fn a_rule_has_no_usage() { assert_eq!(asset_usage(.., rule_path, None).unwrap(), None); }
```

and in `usage_worker_tests.rs`:

```rust
#[test] fn the_first_written_sweep_is_remembered_and_a_refused_one_is_not() { .. }
#[test] fn a_change_is_announced_once() { // wake twice over an unchanged folder
    assert_eq!(changes.load(SeqCst), 1);
}
```

- [ ] **Step 2:** `cargo test --test usage_show_tests --test usage_worker_tests`. Expected: compile failure.
- [ ] **Step 3:** Implement; register the command; write ipc entry 78 with the reply schema and "reply carries engine names, counts, times and a linked repository's label; no path"; regenerate README regions.
- [ ] **Step 4:** Run the two test files, then the whole `cargo test`: passes.
- [ ] **Step 5:** Commit `feat(usage): answer one asset's usage, and say when it changes`, naming the forced `spawn` test edits.

Dropped: per-registration and per-model splits, subagent-session figures, cost, any chart, an index or migration.

---

### Task 3: The Usage section in Details

**Also read:** "Global Constraints", "Strings" in `docs/plans/2026-12-03-usage-slice2-show.md`.

**Files:**
- Create: `src/hooks/useUsage.ts`, `src/components/UsageSection.tsx`, `src/components/UsageSection.test.tsx`
- Modify: `src/types/usage.ts`, `src/utils/usageCopy.ts`, `src/components/AssetDetail.tsx`, `src/components/McpServerDetail.tsx`, `src/components/DesignSystemPane.tsx`, `.claude/DESIGN.md` (both Details paragraphs, new section), `README.md`

**Interfaces:**
- Consumes: command `get_asset_usage`, event `usage-changed`.
- Produces:
  - In `types/usage.ts`: `UsageTarget`, `AssetUsage`, `CallFigures`, `EngineLine`, mirroring Task 2 field for field (snake_case, `state`/`kind` tags).
  - `export function useUsageQuery<T>(command: string, args: Record<string, unknown> | null, scannedAt?: unknown): T | null`: invokes on mount and when `args` (compared by JSON) or `scannedAt` change, on window `focus` and on `usage-changed`; `args === null` asks nothing; a rejected or empty reply is `null`.
  - `export default function UsageSection({ usage, noun }: { usage: AssetUsage | null; noun: "skill" | "subagent" | "server" })`; draws nothing for `null`.

Layout: frames details-A, details-A-none, details-A-pending, details-agent, details-server. It is the first section of the Details tab for skills, subagents and servers. Rules and Agents get none.

- [ ] **Step 1: Write the failing tests**

```tsx
it("prints the backend's figures and the split for a skill", ..)   // "42", "30 by the model, 12 typed as a command", "17", "Today", "in ledger-web", "since 4 Nov"
it("says Not counted for an uncounted loader, never 0", ..)        // the Gemini CLI row has "Not counted" and no "0"
it("with no calls names the engine counted and the one not", ..)   // "No calls from Claude Code", "Gemini CLI also loads this skill, and Hanger does not count Gemini CLI."
it("prints no figure while off, unread or empty", ..)              // each of the three strings; queryByText("Calls") null
it("counts a server's tools, with and without a tool count", ..)   // "6 of its 18 tools called"; "6 tools called"
it("sits first in the Details tab of a skill and of a server, and not of a rule", ..) // in asset_detail / McpServerDetail tests: section order; get_asset_usage not invoked for a rule
```

- [ ] **Step 2:** `npx vitest run src/components/UsageSection.test.tsx`. Expected: fails, module not found.
- [ ] **Step 3:** Implement, with the specimen. Dates in the user's locale as day and short month.
- [ ] **Step 4:** `npx vitest run` and `bunx tsc --noEmit`: pass. Existing detail tests whose `invoke` mock answers `undefined` for the new command must stay green without edits.
- [ ] **Step 5:** Commit `feat(usage): a Usage section, first in Details`.

happy-dom cannot reach: the section's geometry and wrap at the inspector's width (Task 9 captures).

Dropped: a refresh button, a window picker, a Usage section for rules.

---

### Task 4: The unused list (backend)

**Also read:** "Global Constraints", "Data rules" and "What 'unused' rests on" in `docs/plans/2026-12-03-usage-slice2-show.md`.

**Files:**
- Modify: `src-tauri/src/usage/show.rs`, `src-tauri/src/lib.rs`, `docs/ipc.md`, `README.md`
- Test: `src-tauri/tests/usage_show_tests.rs`, `src-tauri/tests/usage_perf.rs`

**Interfaces:**
- Consumes: Task 2's `ShowInput`, `counted_now`; Task 1's `names`, `preloaded_skills`.
- Produces:
  - `pub enum UnusedAssets` (serde `tag = "state"`, snake_case): `Off`, `Pending`, `Blocked`, `ShortHistory { held_since_ms: Option<i64> }`, `Ready(UnusedReady)`
  - `pub struct UnusedReady { since_ms: i64, counted_engines: Vec<String>, paths: Vec<String>, server_names: Vec<String>, registrations: Vec<String>, figures: UnusedFigures, not_shown: NotShown }`
  - `pub struct UnusedFigures { total: i64, skills: i64, servers: i64, registrations: i64, subagents: i64 }` with `total = skills + servers + subagents`; `pub struct NotShown { uncounted: i64, newer: i64 }`
  - `pub fn unused_assets(conn: &Connection, input: &ShowInput) -> rusqlite::Result<UnusedAssets>`
  - Command `get_unused_assets() -> Result<UnusedAssets, String>`, `(async)`, error `usage_query_failed`.

Behaviour: global-scope skills, tools (by server name) and subagents; never rules. `paths` are `assets.abs_path` of skills and subagents; `registrations` are the `{config_path}:{name}` keys (`RegistrationKey`) of the listed names. Gate order: `Off`; `Pending` (nothing observed this launch, or first-read key unset); `Blocked` (no engine counted now and a root refused; no engine counted now and none refused is `ShortHistory { None }`); `ShortHistory` (`held_since` missing or later than `now - 30 days`); `Ready`.

An asset is listed when all hold: it still exists (skill: `SKILL.md` in its folder; subagent: its file; server: a registration in `input.registrations`); no `Exact` or `Doubtful` match among calls in the window (skill and typed kinds for skills, agent kind by exact name for subagents, mcp kind for servers); for a skill, no subagent file in the store preloads it; every loader is counted-only; it is older than 30 days. Age is read at query time, nothing new is stored: skills use the creation date (`Metadata::created`) of `SKILL.md`, subagents that of their file, both falling back to `assets.first_seen` where macOS gives none; servers use the earliest `first_seen` of the name's global rows. Of the assets that exist and had no call and no preload, one with an uncounted loader adds to `not_shown.uncounted`, otherwise one too young adds to `not_shown.newer`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn a_quiet_old_claude_only_skill_is_listed_and_a_called_one_is_not() { .. }
#[test] fn a_call_by_folder_name_or_a_qualified_name_keeps_a_skill_off_the_list() { .. }  // Review Focus 1
#[test] fn a_skill_a_subagent_preloads_is_not_listed() { .. }                             // Review Focus 1
#[test] fn before_the_first_sweep_of_a_launch_the_answer_is_pending() {                   // Review Focus 2
    assert_eq!(unused(Observed::default()), UnusedAssets::Pending);
}
#[test] fn a_blocked_claude_folder_lists_no_claude_asset() { .. }                         // Review Focus 3
#[test] fn a_deleted_skills_row_is_neither_listed_nor_counted() {                         // Review Focus 4
    assert_eq!(r.figures.total, r.paths.len() as i64 + r.server_names.len() as i64);
    assert!(!r.paths.contains(&gone));
}
#[test] fn a_server_claude_desktop_or_an_unknown_engine_also_holds_is_not_listed() { .. } // Review Focus 5
#[test] fn history_under_30_days_waits_and_clear_restarts_the_wait() { .. }
#[test] fn an_asset_younger_than_30_days_counts_as_newer() { // fresh temp file: birth time is now
    assert_eq!(r.not_shown.newer, 1);
}
#[test] fn rules_are_nowhere_in_the_answer() { .. }
```

Old files in tests: set `now_ms` 40 days after the real clock, which ages every temp file without touching its birth time.

and in `usage_perf.rs`:

```rust
#[test] #[ignore = "timing, release build"] fn the_unused_list_over_200k_calls() { assert!(elapsed < Duration::from_millis(300)); }
```

- [ ] **Step 2:** `cargo test --test usage_show_tests`: compile failure.
- [ ] **Step 3:** Implement; ipc entry 79; README regions.
- [ ] **Step 4:** `cargo test` passes. Then `cargo test --release --test usage_perf -- --ignored the_unused_list`. If it is over 300 ms, stop and report: the fix would be migration 10 with an index on `usage_event(ts)`, which moves the migration pins.
- [ ] **Step 5:** Commit `feat(usage): list what the counted engines never called in 30 days`.

Dropped: any ranking or sort, per-engine unused counts, token share, Keep (slice 3).

---

### Task 5: The strict filter on Global

**Also read:** "Global Constraints", "Strings" in `docs/plans/2026-12-03-usage-slice2-show.md`.

**Files:**
- Modify: `src/components/ViewControl.tsx`, `src/components/ProfilePane.tsx`, `src/types/usage.ts`, `src/utils/usageCopy.ts`, `.claude/DESIGN.md` (View control, foot and list paragraphs)
- Test: `src/components/ViewControl.test.tsx`, new `src/components/ProfilePane.unused.test.tsx`, `README.md`

**Interfaces:**
- Consumes: command `get_unused_assets` through `useUsageQuery`; `UnusedAssets` mirrored in `types/usage.ts`.
- Produces: `ViewControlProps` becomes `{ rows?: { grouping, sort, onGroupingChange, onSortChange }; show: { unusedOnly: boolean; disabledReason: string | null; onChange(on: boolean): void } }`. `unusedOnly` is `useState` inside `ProfilePane` (not persisted, not part of `StateFilter`, Global only); Task 6 turns it on from the card.

Behaviour (frames filter-menu and filter-on; the frames' Sort options are wrong, keep the real ones):

- View moves onto the first group head of every kind. Its "Rows" and "Sort" groups show only while MCP rows do.
- "Unused in 30 days" is enabled only when the reply is `ready`; otherwise disabled with the reason line.
- Turning it on calls `onStateFilterChange(null)` and `onSelectEngine(null)` and clears `mcpReviewOnly`. Choosing a link-state filter, an engine or the review pill turns it off. If the reply stops being `ready`, it turns off.
- While on: skills and subagents filtered to `paths`; MCP rows to `server_names` when grouped, to `registrations` per registration; rules, both "Switched off" groups and config problem rows hidden. Group head figures come from `figures` (`registrations` per registration). A chip in the tabs row, the line under it, and the empty and Rules-tab strings.

- [ ] **Step 1: Write the failing tests**

```tsx
it("offers the filter disabled with the date until 30 days are held", ..)
it("lists only what the backend named, with its figures in the heads", ..)  // fixture figures differ from row counts to prove the source
it("draws one server row per name, and one row per registration in that view", ..)
it("hides rules, switched-off groups and config problems, and says why on the Rules tab", ..)
it("is exclusive with a link-state filter, an engine and the review pill", ..)
it("turns itself off when the reply stops being ready", ..)
it("words the line for one, both and neither left-out part", ..)
```

- [ ] **Step 2:** `npx vitest run src/components/ProfilePane.unused.test.tsx`: fails on the missing menu choice.
- [ ] **Step 3:** Implement. Name each forced test edit: `ViewControl` tests for the prop shape, and any pane test that asserts View is absent when no MCP rows show.
- [ ] **Step 4:** `npx vitest run`, `bunx tsc --noEmit`: pass.
- [ ] **Step 5:** Commit `feat(global): show only what was unused in 30 days`.

happy-dom cannot reach: the chip sitting in the tabs row, the line's wrap, the open menu with a two-line disabled choice.

Dropped: persisting the filter, a repository filter, a loose mode, any figure on a row.

---

### Task 6: The Engines panel row

**Also read:** "Global Constraints", "Strings" in `docs/plans/2026-12-03-usage-slice2-show.md`.

**Files:**
- Modify: `src/components/OverviewCard.tsx`, `src/components/ProfilePane.tsx`, `src/components/OverviewCard.test.tsx`, `.claude/DESIGN.md` (overview card paragraphs)

**Interfaces:**
- Consumes: Task 5's `unusedOnly` and reply in `ProfilePane`.
- Produces: `OverviewCardProps.unused?: { total: number; onOpen(): void }`.

Behaviour (frame engines-B): in the Actions section, under "Needs review" and above Rescan, one row reading `Review unused assets · {n}` where `n` is `figures.total`, in the same row style. Passed only when the reply is `ready` and `total > 0`; a repository's card never passes it. Pressing it selects the All tab and turns the filter on.

- [ ] **Step 1: Write the failing tests**

```tsx
it("draws the signed row with the backend's total and opens the filter", ..) // getByRole("button", { name: "Review unused assets · 6" })
it("draws no row without the prop", ..)
it("in the pane: no row unless ready with a total above 0, and a press lands on All with the chip", ..)
```

- [ ] **Step 2:** `npx vitest run src/components/OverviewCard.test.tsx`: fails.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `npx vitest run`, `bunx tsc --noEmit`: pass.
- [ ] **Step 5:** Commit `feat(global): one Engines panel row opens the unused filter`.

happy-dom cannot reach: the row in the docked card and in the popover.

Dropped: any per-engine figure, any row on a repository's card.

---

### Task 7: The repository card's list

**Also read:** "Global Constraints", "Data rules" and "Strings" in `docs/plans/2026-12-03-usage-slice2-show.md`.

**Files:**
- Modify: `src-tauri/src/usage/show.rs`, `src-tauri/src/lib.rs`, `src/types/usage.ts`, `src/utils/usageCopy.ts`, `src/components/OverviewCard.tsx`, `src/components/RepoPane.tsx`, `docs/ipc.md`, `.claude/DESIGN.md`, `README.md`
- Test: `src-tauri/tests/usage_show_tests.rs`, `src/components/OverviewCard.test.tsx`

**Interfaces:**
- Consumes: Task 2's `ShowInput` and loader rules; `useUsageQuery`.
- Produces:
  - `pub struct RepoUsage { since_ms: i64, rows: Vec<RepoRow>, also: Option<AlsoLoads> }`, `pub struct RepoRow { name: String, calls: i64 }`, `pub struct AlsoLoads { engines: Vec<String>, names: Vec<String> }`
  - `pub fn repo_usage(conn: &Connection, input: &ShowInput, root: &str) -> rusqlite::Result<Option<RepoUsage>>`
  - Command `get_repo_usage(root: String) -> Result<Option<RepoUsage>, String>`, `(async)`.
  - `OverviewCardProps.calledHere?: RepoUsage`, filled by `RepoPane` through `useUsageQuery("get_repo_usage", { root }, scannedAt)`

Behaviour (frame repo-A2): the rows are this repository's own skills, subagents and servers (not rules, not global assets) that at least one counted-now engine loads; their `Exact` calls in the window whose `folder` is the repository or under it (`Path::starts_with`, never canonicalised). At most four, most calls first, then name. `also` names the rows an uncounted engine also loads. `None` while counting is off, before the first read, with no history, or with no eligible asset: the card then draws no section. Section between "By engine" and the link-state section.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn calls_are_counted_in_the_folder_and_below_it_only() { // "/r/ledger-web", "/r/ledger-web/api" count; "/r/ledger-web-2" and "/r" do not
}
#[test] fn four_rows_most_called_first_with_the_quiet_ones_at_zero() { .. }
#[test] fn global_assets_and_rules_are_not_rows() { .. }
```

```tsx
it("draws the section with calls, 1 call and No calls, and the note", ..)
it("draws nothing without the reply", ..)
```

- [ ] **Step 2:** Run both test files: fail.
- [ ] **Step 3:** Implement; ipc entry 80; README regions.
- [ ] **Step 4:** `cargo test`, `npx vitest run`, `bunx tsc --noEmit`: pass.
- [ ] **Step 5:** Commit `feat(repo): list a repository's own assets and their calls here`.

happy-dom cannot reach: the section inside the 280 px card, long names.

Dropped: global assets and a total line (frame repo-A), more than four rows, pending and off states on this card.

---

### Task 8: Prove the names against a throwaway Claude Code run (owner step)

**Also read:** "Global Constraints" in `docs/plans/2026-12-03-usage-slice2-show.md`.

**Files:**
- Create: `src-tauri/tests/usage_name_probe.rs`, `README.md` (tests region)

**Interfaces:**
- Consumes: `usage::claude::calls_in_line`, Task 1's `names`.

The docs do not give the exact strings the Skill tool, a plugin skill or an MCP tool record. This proves them without reading any real session file. It is separate from the permission probe.

- [ ] **Step 1:** Write the ignored test. It reads `HANGER_PROBE_DIR` (a throwaway `CLAUDE_CONFIG_DIR`), refuses a path under `$HOME/.claude`, parses every `.jsonl` under its `projects/`, and asserts each planted asset is matched: the user skill (folder `probe-folder`, name `probe-name`), a skill nested at `web/.claude/skills/`, a subagent, an MCP server named `probe.docs server` (a tiny stdio server written in scratch), and a plugin folder (`plugin.json` name `probe-plugin`) holding a skill and an `.mcp.json`.
- [ ] **Step 2:** Prepare that throwaway folder and project, with invented names only.
- [ ] **Step 3 (owner runs):** with `CLAUDECODE` and every `CLAUDE_CODE_*` unset and `CLAUDE_CONFIG_DIR` set to the throwaway, one `claude -p "<use each of the five once>" --output-format stream-json --verbose --plugin-dir <plugin> --mcp-config <file>`, session persistence on. The owner supplies sign-in.
- [ ] **Step 4:** Compare the run's `system/init` event with the planted names, then `HANGER_PROBE_DIR=<dir> cargo test --test usage_name_probe -- --ignored`. Any miss: add the failing case to `usage_names_tests.rs`, fix `names.rs`, rerun.
- [ ] **Step 5:** Record the observed strings in this plan and commit.

Not covered: Codex's and claude.ai connectors' naming. They stay unestablished.

Dropped: a Codex probe, automating the owner's run.

---

### Task 9: Verify the screens

**Also read:** "Global Constraints" in `docs/plans/2026-12-03-usage-slice2-show.md`.

**Files:**
- Modify: `docs/telemetry.md` only if its "What is kept" no longer reads true.

- [ ] **Step 0:** The controller re-merges `k97/usage-count` (Task 0, Step 1). A conflict in `worker::spawn`, `worker::tick` or `setup` is stopped and reported.
- [ ] **Step 1:** Per-kind counts: scan a throwaway HOME holding all four kinds with the Task 0 commit and with the tip (`select category, scope, count(*) from assets group by category, scope`). Expected: identical. (The rule asks for the real store; running this branch against the real HOME would read the owner's session files.)
- [ ] **Step 2:** The four pinned gates on the final tree, and slice 1's speed tests plus `the_unused_list_over_200k_calls` in release.
- [ ] **Step 3:** Captures from the dev app with `HOME` moved to a throwaway (`CARGO_HOME`, `RUSTUP_HOME` and bun exported first), synthetic session files dated over 30 days back, asset files back-dated with `touch -t` and checked with `stat -f %B`, `first_seen` moved in the throwaway store. Read the real store's mtime before and after: unchanged. Frames, each in light and dark, named for the theme: Details for a called skill, a quiet skill with an uncounted loader, a subagent, a server; the View menu enabled and disabled; the filtered list at All, MCP per registration and Rules; the card row docked and in the popover; the repository card; the first launch before the first read.
- [ ] **Step 4:** A fresh `--dev` review of this slice's commits (not slice 1's).

**Merge conditions (owner, 2026-12-03):** a slice merges into local `main` only after its checks, review, screenshots, speed tests and the owner's probe have all passed. The permission probe is deferred until the other slices are done, so no slice merges before it. Never push.

---

### Task 10: Read progress (backend), held until the coordinator checks timing

**Also read:** "Global Constraints" in `docs/plans/2026-12-03-usage-slice2-show.md`.

Do not start until the coordinator has compared slice 1's speed-test numbers with the 1 second threshold. The only evidence so far is an unverified synthetic figure (270 MB in 88 ms), so many first reads may finish before anything shows. The owner decided this indicator; it is not to be dropped without him.

**Files:**
- Modify: `src-tauri/src/usage/{tail,worker}.rs`, `src-tauri/src/lib.rs`, `docs/ipc.md`, `README.md`
- Test: `src-tauri/tests/usage_sweep_tests.rs`, `usage_worker_tests.rs`; forced edits where `spawn` or `Source::read` change signature

**Interfaces:**
- Consumes: `store::FIRST_READ_KEY`, Task 2's `spawn`.
- Produces:
  - `tail::sweep_with_progress(db: &Path, roots: &[Root], on_root: &mut dyn FnMut(RootReport), on_bytes: &mut dyn FnMut(u64, u64)) -> rusqlite::Result<Commit>` (done, total); `tail::sweep` keeps its signature and calls it with a no-op.
  - `pub struct UsageProgress { pub first_read_done: bool, pub percent: Option<u8> }` (`Serialize`)
  - `pub fn percent(done: u64, total: u64, running: Duration) -> Option<u8>`: `None` under 1 s or for `total == 0`; else `done * 100 / total` capped at 99.
  - `Handle::progress(&self) -> Option<u8>`; `spawn` also takes `on_progress: impl Fn(UsageProgress) + Send + 'static`, run only when the reply differs from the last one; `lib.rs` emits `"usage-progress"` with it.
  - Command `get_usage_progress() -> Result<UsageProgress, String>`, `(async)`.

Behaviour: all roots are listed before any file is read, so every size is known. First read (key unset): total is every listed file's size, done starts at the bytes already read, so a quit halfway resumes near 50%. Later reads: total is the bytes pending when the sweep began, done starts at 0. Updated at each `GATE_BYTES` checkpoint and after each file; a file that refuses counts as done; files that appear or grow mid-sweep wait for the next. Cleared however the sweep ends: written, refused, error or panic. The reply holds no path, file name or file count. No time estimate. The onboarding gate the research asked for is already in slice 1 (`store::reading_allowed`). `docs/plans/2026-12-03-usage-slice2-decisions.md`, round 4.

- [ ] **Step 0:** The controller re-merges `k97/usage-count` (Task 0, Step 1). A conflict in `worker::spawn`, `worker::tick` or `setup` is stopped and reported.
- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn percent_waits_a_second_and_stops_at_99() {
    assert_eq!(percent(50, 100, Duration::from_millis(999)), None);
    assert_eq!(percent(50, 100, Duration::from_secs(1)), Some(50));
    assert_eq!(percent(100, 100, Duration::from_secs(2)), Some(99));
    assert_eq!(percent(0, 0, Duration::from_secs(2)), None);
}
#[test] fn a_first_read_sizes_every_root_before_it_starts() { // two roots: first on_bytes call carries the sum of both
}
#[test] fn a_resumed_first_read_starts_from_what_was_read_and_a_later_one_from_zero() { .. }
#[test] fn a_refused_file_still_reaches_the_total() { .. }  // chmod 000
#[test] fn progress_is_gone_after_a_sweep_that_panics() { assert_eq!(handle.progress(), None); }
```

- [ ] **Step 2:** `cargo test --test usage_sweep_tests --test usage_worker_tests`: fail.
- [ ] **Step 3:** Implement; ipc entry 81; README regions. If an existing sweep test depended on a root being reported only after the one before it was read, stop and report.
- [ ] **Step 4:** `cargo test` passes; slice 1's speed tests in release show no regression.
- [ ] **Step 5:** Commit `feat(usage): say how far a long read has got`.

Dropped: a time estimate, file counts or names, pause or cancel.

---

### Task 11: Progress on screen (after Task 10)

**Also read:** "Global Constraints", "Strings" in `docs/plans/2026-12-03-usage-slice2-show.md`.

**Files:**
- Modify: `src/types/usage.ts`, `src/utils/usageCopy.ts`, `src/hooks/useUsage.ts`, `src/components/ScanStatusIndicator.tsx`, `GelMeter.tsx`, `settings/DataSection.tsx`, `settings/PermissionsSection.tsx`, `UsageSection.tsx`, `DesignSystemPane.tsx`, `.claude/DESIGN.md` (foot line, meter, Data, Usage)
- Test: `GelMeter.test.tsx`, `settings/DataSection.test.tsx`, `settings/PermissionsSection.test.tsx`, `UsageSection.test.tsx`, new `ScanStatusIndicator.progress.test.tsx`

**Interfaces:**
- Consumes: `get_usage_progress`, event `usage-progress`.
- Produces: `export function useUsageProgress(): UsageProgress | null` (modelled on `useScanStatus`: ask once, then listen); `GelMeter` prop `progress?: boolean`, which makes the line tone `role="progressbar"` with `aria-valuenow`, `aria-valuemin={0}`, `aria-valuemax={100}`.

States (`2026-12-03-usage-progress.html`; shown only while `percent` is a number):

| State | Foot line | Settings → Data | Details → Usage |
|---|---|---|---|
| First read | `Reading session files · {p}%` | under `USAGE_KEEPS_LINE`: label, percent, bar | label, percent, bar, `Figures appear when the first read finishes.` |
| Later read | `Reading newer session files · {p}%` | same as first, label `Reading session files` | figures stay; line `Reading newer session files · {p}%` |
| Done, counting off, stopped, under 1 s | as today | nothing | Task 3's state, so before a first read ends `Session files not read yet`, and with counting off `Counting is off` |

The foot line's order is scan, resolving, reading, stamp, and `NeedsReviewPane` shares the component. Its text is not an `aria-live` region. A blocked folder gets no new treatment. With the source list and the inspector open at 1024 px the foot line is mostly cut off; the owner accepted that with this option, and the Usage section covers it while Details is open. Permissions: its "Session files" row stays blank if a first read outlasts its 30 second polling, so it re-reads when `percent` goes back to null.

- [ ] **Step 1: Write the failing tests**

```tsx
it("a line meter marked progress is a progressbar with the value", ..)
it("the foot line shows a scan over a read, and a read over the stamp", ..)
it("Data draws the bar under the keeps line only while a percent is given", ..)
it("Usage shows the bar and caption on a first read, and keeps figures on a later one", ..)
it("Permissions asks again when progress ends", ..)
```

- [ ] **Step 2:** `npx vitest run` on those files: fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** All four pinned gates: pass. happy-dom cannot reach the bar's look, the Data row's layout or the cut-off foot line.
- [ ] **Step 5:** Captures as in Task 9 step 3, over a synthetic first read large enough to pass 1 second: foot line, Settings, Usage first and later read, and the 1024 px cut-off. Then a fresh `--dev` review of Tasks 10 and 11. Commit `feat(usage): show a long read in the foot line, Settings and Usage`.

Dropped: a rail ring, spinner, toast or "done" message.

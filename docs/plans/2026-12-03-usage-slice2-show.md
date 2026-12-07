# Usage slice 2 (Show) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Show the counted calls: a Usage section in the inspector, an "Unused in 30 days" filter on Global with one row on the Engines panel that opens it, a repository card list, and a passive progress indicator for long reads.

**Architecture:** `usage_event` is read at query time by one new module, `usage/show.rs`, which matches call names to inventory assets (`usage/names.rs`) and answers three read-only commands. Every figure comes from that backend; the webview filters rows by membership in lists the backend sends. No schema migration.

**Tech Stack:** Tauri 2, Rust with bundled rusqlite, React 19 + TypeScript, Tailwind v4 tokens, Vitest.

**Spec:** `docs/plans/2026-12-03-usage-prune-design.md` (with its slice 2 amendment) and `docs/plans/2026-12-03-usage-slice2-decisions.md`. Pictures: `docs/design-ref-prototypes/2026-12-03-usage-show.html` and `2026-12-03-usage-progress.html`. Where a picture's wording differs from "Strings" below, the table wins.

**Each task:** read "Global Constraints" above the tasks, and any section its first line names, before starting.

**Base:** this slice builds on slice 1 (branch `k97/usage-count`), merged into this branch at `3453ac69`; slice 1 is not in `main`. The code described here was first read at `8d3095ae`; the symbols named after the 2026-12-03 `--plan` review (`docs/reviews/2026-12-03-plan-usage-slice2.md`) were grepped at `bc5a99fb`, and those named after its re-check at `3453ac69`.

## Global Constraints

- Work only in this worktree, on `k97/usage-show`. Never push. Never merge into `main` (see "Merge conditions" in Task 9).
- Never read real session files: nothing under `~/.claude/projects`, `~/.codex/sessions`, `~/.codex/archived_sessions` or Claude Desktop's `local-agent-mode-sessions`. Tests build `tail::Root`s and rows by hand and never call `tail::roots`. The app is never run against the real HOME.
- Counts come from the backend. No `.length`, `reduce` or sum over inventory or reply arrays to make a figure (`src/__tests__/no-frontend-counting.test.ts`).
- Counted engines: skills and typed commands, Claude Code only (`claude_code`); MCP servers, Claude Code and Codex (`claude_code`, `codex`); subagents, Claude Code only. Rules are never counted and get no Usage section and no filtered rows.
- **Engine ids are spelled two ways.** `usage_event.engine` holds `Engine::id()` (`claude-code`, `codex`), and MCP host ids are hyphenated too. `engines.key`, `EngineReach.engine_key` and every `engine_key` field this slice adds hold the underscore form (`claude_code`, `codex`, `claude_ai`, `claude_desktop`). The one mapping from a recorded engine to its key is `scanner::get_engine_key(engine.id())`; a query binds `Engine::id()`, never a typed string. A registration's host id becomes a key through `mcp::registry::host_by_id(id)` and `McpHost::engine_key()`, because `get_engine_key` has no arm for `claude-desktop` or `claude-ai`.
- **Test fixtures for `usage_event`** are written through `usage::store::commit_batch` (set the preference `onboarding_complete` to `"true"` first, as slice 1's tests do) or bind `Engine::id()`; the engine is never a typed literal. Engine rows in a fixture take their key from `get_engine_key`.
- A doubtful match counts as used, and is counted: one matching rule serves the Usage section, the unused list and the repository card. A false "unused" is the expensive error, because slice 3 deletes.
- A line with no figure never shows 0. An engine Hanger does not count for the kind shows "Not counted". One it counts but cannot read now, with no calls held to show, shows "No figure now". A counted engine whose session folder is read, that has never recorded a call and has had no Clear, shows "No call data yet". Calls already held from an engine Hanger cannot read now are still shown, and that line says they may be incomplete.
- No on-screen string may be false in any state. A blocked folder is never worded as an engine Hanger does not count.
- Two assets with one name are counted by name on every row.
- Unused means all of: no counted call in 30 days; every counted engine that loads the asset has held at least 30 days of history (decided per engine, `2026-12-03-usage-slice2-decisions.md`, round 5); the asset is older than 30 days by kind (skills and subagents: the file's creation date where macOS gives one, else `assets.first_seen`, as decided in `2026-12-03-usage-slice2-decisions.md`, round 5; servers: earliest `first_seen` of the name's global rows). Keep is slice 3.
- Every on-screen string comes from "Strings" below, verbatim, through `src/utils/usageCopy.ts`. All are signed off: two on 2026-12-03, the rest on 2026-12-04 (`docs/plans/2026-12-03-usage-slice2-decisions.md`, "Round 5").
- No migration. The store stays at the version `src-tauri/tests/store_migration_tests.rs` pins (9). `.claude/rules/invariants.md` still says 8; report that, do not fix it here.
- Tokens only; text roles from `typeRoles.ts`; a new component gets a Design system specimen; a change to a component's shape moves its `.claude/DESIGN.md` paragraph in the same commit.
- A new command gets a `docs/ipc.md` entry (78 onward; renumber if slice 1 adds one) and a regenerated README `ipc` region; a commit that adds a test file regenerates the `tests` region (`~/.bun/bin/bun run src/__tests__/readmeCounts.ts`).
- Red first: each test is run and seen failing before the code exists. A forced edit to an existing test is named in the commit body with its cause.
- Pinned gates, each in its own call: `npx vitest run` (repo root); `cargo test` (`src-tauri/`); `bunx tsc --noEmit` (repo root, report the exit code); `gitleaks detect --source .` and `gitleaks detect --source . --no-git -c .gitleaks.toml` (repo root). `export PATH="$HOME/.bun/bin:$PATH"` first.
- **Before every `cargo test`**, in the same call: `[ -z "${CLAUDE_CONFIG_DIR+x}${CODEX_HOME+x}${COPILOT_HOME+x}${HANGER_TEST_HOME+x}" ] || { echo "still set, not running"; exit 1; }`, then the pinned `cargo test` as written above. If it stops, report it.
- **Launching the app** (every launch in Tasks 9 and 11, both builds of Task 9 Step 3 included). Never run `bun run tauri dev` from the session's own environment. Only one dev app can run at a time (the port is pinned at 8397, `strictPort` in `vite.config.ts`): stop your previous launch first, and if the port is held by a process you did not start, report it and leave it. Save this as `launch.sh` in scratch space:

```sh
#!/bin/sh
# Run from the root of the tree to launch. HOME must be a folder made by mktemp for this launch.
set -eu
bad=$(env | cut -d= -f1 | grep -E '^(CLAUDE.*|CODEX_HOME|COPILOT_HOME|HANGER_TEST_HOME)$' || true)
[ -z "$bad" ] || { echo "not launching, still set: $bad"; exit 1; }
[ -n "${TMPDIR:-}" ] || { echo "not launching: no TMPDIR"; exit 1; }
t=$(cd "$TMPDIR" && pwd -P) || { echo "not launching: no TMPDIR folder"; exit 1; }
h=$(cd -P "$HOME" && pwd -P) || { echo "not launching: no HOME folder"; exit 1; }
# Compared after resolving, so a symlink or a "/./" spelling of another folder does not pass.
case "$h" in "$t"/hanger-home.*) ;; *) echo "not launching: HOME is not a mktemp throwaway"; exit 1;; esac
exec bun run tauri dev
```

  Make a new throwaway for every launch, and start `launch.sh` with only these variables (`env -i` drops every other one):

```sh
H=$(mktemp -d "$TMPDIR/hanger-home.XXXXXX") || exit 1
env -i HOME="$H" TMPDIR="$TMPDIR" PATH="$HOME/.bun/bin:$HOME/.cargo/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin" CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" HANGER_DEV_NO_KEYCHAIN=1 sh <scratch>/launch.sh
```

  After the window is up, and again after any relaunch, check the app's own environment; the new `$H` also picks this launch's app out from any other session's. Never print a whole environment. Save this as `check.sh` in scratch space and run `sh <scratch>/check.sh "$H"`:

```sh
#!/bin/sh
# $1 is this launch's throwaway home. Prints "ok" or why not.
set -u
mine=""; n=0
for p in $(pgrep -f 'target/debug/tauri-app'); do
  # One read per process, used for both tests: a process that exits or relaunches between two reads cannot print "ok".
  vars=$(ps eww -o command= -p "$p" | tr ' ' '\n')
  if printf '%s\n' "$vars" | grep -q -x -F "HOME=$1"; then mine=$vars; n=$((n+1)); fi
done
[ "$n" -eq 1 ] || { echo "failed: $n apps run with this HOME, expected 1"; exit 1; }
bad=$(printf '%s\n' "$mine" | grep -E '^(CLAUDE[A-Z0-9_]*|CODEX_HOME|COPILOT_HOME|HANGER_TEST_HOME)=' | cut -d= -f1)
[ -z "$bad" ] || { echo "failed, set in the app: $bad"; exit 1; }
echo ok
```

  Anything but `ok`: stop the launch you started (and only that one) at once, and report.
- Commits end with the attribution line the session's instructions give. A commit hook refuses a Bash call that commits and holds `-n` or a heredoc: write the message to a file and run `git commit -F <file>` alone.

## Review Focus

1. A skill called by its folder name, a per-skill link's name or a qualified name (`apps/web:deploy`, `plugin:name`), or preloaded through a subagent's `skills:` field: never listed unused. (Tasks 1, 2, 4)
2. A fresh launch before the first sweep ends, with a skill used yesterday: the filter says nothing yet, it does not list the skill. (Task 4)
3. A session folder macOS blocks: that engine's assets are not listed unused, and Details never prints 0 for it: "No figure now", or the calls already held. (Tasks 2, 4)
4. A skill deleted from disk whose row stays in the store (reaping is off): not listed, and the row's figure matches the list. (Task 4)
5. A server also registered in Claude Desktop, or in a host Hanger cannot place: not listed unused however Claude Code used it. (Task 4)

## File Structure

| File | Responsibility |
|---|---|
| `src-tauri/src/usage/names.rs` (new) | Which asset names a recorded call name stands for. Pure. |
| `src-tauri/src/usage/show.rs` (new) | The read side: counted engines, loaders, link names, history, ages, the three replies. Takes a connection and values handed in (the home folder included), so tests use a temp home. |
| `src-tauri/src/usage/{store,worker,tail}.rs`, `lib.rs` | First-read key, `usage-changed` event, commands; progress last. |
| `src/types/usage.ts`, `src/utils/usageCopy.ts` | Reply types and every string. |
| `src/hooks/useUsage.ts` (new) | One query hook for the three read commands. |
| `src/components/UsageSection.tsx` (new) | The Details section. |
| `AssetDetail`, `McpServerDetail`, `ViewControl`, `ProfilePane`, `OverviewCard`, `RepoPane` | The screens. |

**Shared asset machinery.** All four kinds share the `assets`, `roots`, `links` and `engines` tables and Reach. This slice only reads them, and changes no scanner code. It calls the skill switch's `link_places` and does not change it. Task 9 proves it with per-kind counts.

## Data rules (shared by Tasks 2, 4 and 7)

- **Counted now.** An engine is counted now when the last sweep saw at least one of its roots `Readable` and none `BlockedByMacos` or `NotReadable`. With nothing observed (before a launch's first sweep ends, or after a sweep that failed), no engine is counted now: Details and the repository card treat every engine as not read now, and the unused list waits. This replaces an earlier rule that assumed both engines, which could say "No calls" for a folder blocked since the last launch (final review, 2026-12-04).
- **History, per engine** (decided, `2026-12-03-usage-slice2-decisions.md`, round 5). An engine's `held_since` is the later of its own `MIN(usage_event.ts)` and `usage_cleared_ms`; either alone if the other is missing; none if both are. An asset can be listed only when every counted engine that loads it has held at least 30 days.
- **Window, per engine.** Every figure (Details, the repository card) and the list's matching count the held calls with `ts >= now - 30 days`, from every engine: no held call in the window is left out. A line's start is `max(now - 30 days, that engine's held_since)`; no stored row is older than its engine's `held_since` (`store::clear_history` deletes every row and `store::commit_batch` drops calls from before a Clear), so the one cut is each engine's own window. The date a section shows is the earliest start among its engines with a figure; an engine that starts later says its own date, and a counted engine with no history says that nothing is held instead of printing 0.
- **Loaders of a global asset.** The union of engines `asset_annotations_on` reports as reached, the row's `engine_id`, and its root's `engine_id`. A project asset under `<repo>/.agents/`: `agents_reading_shared_dir()`. Another project asset: its own or its root's engine. A row under a repository's root whose scope is global (a global asset reached through a linked repository) takes the global union as well as the project rule: loaders are only ever added. A server: the hosts of its machine registrations (`ShowInput.registrations`), plus the loaders of each project tool row of that name.
- **Loaders of a project tool row.** The row's engine. A `<repo>/.mcp.json` row has none (`agents::engine_for_path` matches no engine root there): for such a row, take the hosts of every `mcp::registry::SOURCES` row with `location` `RepoRelative` whose `path` its config path ends with, after a `/`; the config path is the row's `abs_path` before the first `:`, the split `mcp::discover::resolve_registration` uses. A pure match: nothing is read or canonicalised. For `.mcp.json` that is Claude Code and VS Code. A nested file of such a name may add a loader it does not have, which only makes the server less likely to be listed. A row that gets neither an engine nor a host is an uncounted loader; it has no name, so it adds no line.
- **Known server names.** Names are matched against every registration in `ShowInput.registrations` and every `assets` row with `category = 'tool'` and `parse_status = 'ok'`. The registrations alone miss a server declared only in a repository: `discover_machine` reads no repository file.
- **Age of a skill or subagent** (decided, `2026-12-03-usage-slice2-decisions.md`, round 5). The file's creation date where macOS gives one, else `assets.first_seen`. The alternative not taken: the later of the two, so a fresh Finder copy would wait 30 days from when Hanger first saw it, and on a new install every skill 30 days after the first scan.
- **Counted-only.** An asset can be listed unused only if it has at least one loader and every loader is counted for its kind, counted now and holds 30 days.
- **An asset nothing loads is left off the list** (decided, `2026-12-03-usage-slice2-decisions.md`, round 5).
- **One matching rule.** A call matches a skill when `names::skill_match` says so against the skill's aliases: its stored name, its folder's name, the `name` its `SKILL.md` gives now, and link names. A subagent matches when the call names exactly its stored name, the `name` its file gives now, or the file's stem. The store keeps the name it first saw for a path, so a rename or a repaired frontmatter is read from the file at query time. A server matches through `claude_mcp_servers` or `codex_mcp_servers` over "Known server names", from an MCP tool call or from a typed MCP prompt (`/mcp__<server>__<prompt>`, split as a tool call is). A typed prompt counts in a server's total, engine lines, sessions and last call, never in `tools_called`: a prompt is not a tool. Details, the list and the repository card all use it, so none of them says "No calls" about an asset another treats as called. A preload by a subagent is not a call: the list leaves the skill out, and Details says why.
- **Link names.** The `links` table cannot supply them alone: its two writers are the project walk (`scanner::offer_walk_symlink` to `record_walk_symlink_on`) and deploys (`record_deploy_link`), so a link made by hand in `~/.claude/skills` is in neither. `usage::show::link_names` (Task 2) therefore reads the folders `skill_switch::links::link_places` already searches for such links, plus every `links.dest_path`.
- **Which repository a call belongs to.** The deepest `roots.kind = 'project'` path that holds the call's `folder` (`usage::show::repo_of`, `Path::starts_with`, no canonicalising: that can raise a macOS prompt). Details' "in {repo}" and the repository card both use it.

## Strings

Signed off by the owner on 2026-12-03:

| Where | String |
|---|---|
| Engines panel row | `Review unused assets · {n}` |
| Filter chip | `Unused in 30 days` |

Signed off by the owner on 2026-12-04, `docs/plans/2026-12-03-usage-slice2-decisions.md`, "Round 5" (`{engines}` joins display names with "or"; `{noun}` is skill, subagent or server):

| Where | String |
|---|---|
| Details section head | `Usage` |
| Head caption | `since {date}` |
| Figure labels | `Calls`, `Sessions`, `Last call` |
| Under Calls, skills | `{m} by the model, {t} typed as a command` |
| Under Calls, subagents | `Requests for this subagent` |
| Under Calls, servers | `{c} tools called · {n} listed` (`1 tool called · {n} listed`); without a tool count `{c} tools called` (`1 tool called`) |
| Last call | `Today`, `Yesterday`, else `{d MMM}`; under it `in {repo}` |
| Engine line | `{n}`; `{n} since {date}` when the engine's count starts later than the head caption; either one followed by `, may be incomplete` when Hanger cannot read the engine now; with no figure, `No call data yet` for a counted engine that is read and has no history, `No figure now` for a counted engine Hanger cannot read now, else `Not counted` |
| No calls (in place of the three figures when the total is 0) | `No calls from {engines}`, naming the lines that read 0 and carry no date of their own |
| Uncounted loader (only a loader not counted for the kind) | `{engine} loads this {noun}, and Hanger does not count {noun} calls in {engine}.`; several: `{a and b} load this {noun}, and Hanger does not count {noun} calls in them.` |
| Preloaded skill | `A subagent preloads this skill, so it is not listed as unused.` |
| Counting off | `Counting is off`, `Turn it on in Settings → Data.` |
| Nothing held | `Hanger holds no calls from {engines} yet.` |
| First read unfinished | `Session files not all read yet` |
| View menu | `Show`, `Everything`, `Unused in 30 days` (the choice reuses the signed chip words; its use in the menu is not signed) |
| Choice disabled | `Needs 30 days of calls. Hanger's count goes back to {date}.`; `Needs 30 days of calls.`; `Counting is off.`; `Waiting for the session files to be read.`; `Hanger can't read all the session files.` |
| Chip's close button (accessible name) | `Remove filter` |
| Line under the chip | `Hanger counted no calls to these from {engines} in 30 days.` then `Not shown: {a} loaded where Hanger does not count these calls; {c} waiting on 30 days of calls or on session files Hanger can't read; {b} newer than 30 days.` Drop a part that is zero; with all three zero, drop `Not shown`. With no row drawn under the line, leave the first sentence out; with neither, draw nothing. Both are the shown tab's: Skills and Subagents count their own kind and name only engines that count it; MCP servers (either row view) counts servers and names every engine read now that holds 30 days; All counts all three and names the engines that count a kind with something listed. |
| Filtered list empty | `Nothing to review.` |
| Rules tab under the filter | `Hanger does not count rules.` |
| Repository card | `Its assets, called here`; `since {date}`; `Hanger holds {engine} calls only since {date}.`; the "Nothing held" sentence above; `{n} calls`, `1 call`, `No calls`; `Calls recorded with a working folder in this repository, on this Mac.`, followed only when a linked repository sits inside this one by `Calls in a repository linked inside it are counted there.`; `Calls from {engines} may be incomplete.` (engines joined by "and"); `{engine} also loads {names}. Hanger does not count those calls.`, with `also load` for several engines (`some of these` in place of the names for more than two names, or for more than one name with several engines) |
| Progress, foot line | `Reading session files · {p}%`; later reads `Catching up on session files · {p}%` (that one in Details too) |
| Progress, Settings and Usage | `Reading session files`, `{p}%` |
| Progress, Usage caption | `Figures appear when the first read finishes.` |

The signed row says "Review unused assets" beside the panel's "Needs review". The filter is strict, so "unused" there means: no counted call in 30 days, loaded by at least one engine and only by engines counted for it over those 30 days, older than 30 days. The line under the chip says so on the screen.

## What 'unused' rests on

Say these in the task reports; none is fixable here. Calls in sessions Claude Code deleted before Hanger read them (with a `cleanupPeriodDays` under 30 Claude Code may never hold 30 days until Hanger has been counting that long). A Finder copy keeps the original's creation date, so a skill copied in yesterday can read as older than 30 days and be listed; the owner kept that dating rule (decisions, round 5). A server declared only in a `.mcp.json` above a repository is in no list, Details names only the engines that called it, and such a file does not count as a loader of a server declared elsewhere too. An engine that has never recorded a call, and no Clear since, has no history, so assets it loads are never listed. A per-skill link outside the folders `link_places` searches, and not in `links`, is not found, so a call by that link's own name is missed. A skill reached only through per-skill links, with no engine mounting the whole store, is not walked by the global pass, so it is in no list (read from the walker's settings, not tested). Runs with `--no-session-persistence`. Other Macs. `claude --agent X` sessions, which record no Agent call. Who loads an asset is what Reach says. During a later read the list uses what is already stored. Name matching is unproven until Task 8, and so is the form the recorder stores for a typed MCP prompt. A server switched off and back on, or removed and added again under the same name, keeps its old first-seen date and can be listed at once. A skill or subagent that was moved, switched back in, or installed with old file times may read as older than 30 days; how macOS sets the creation date in those cases was not checked. MCP resource reads are recorded as nothing, so a server used only that way can be listed. A subagent set as the main thread through the settings file's `agent` key records no Agent call. Before a launch's first sweep ends, or after a sweep that failed, Details and the repository card count no engine as read now, so for those seconds a line reads "No figure now" or "{n}, may be incomplete" and the card hides its "No calls" rows. The project walk never records `opencode.json`, `kilo.jsonc` or `.devin/config.json`, so such a file cannot add a loader to a global server of the same name. On the repository card, a server removed from a config file that still exists stays a row while reaping is off. On a machine with Gemini CLI, Antigravity CLI, Amp, Zed or Roo Code, the strict filter lists no skill from the shared `~/.agents` store.

Superseded 2026-12-07: the filter is no longer strict. See `docs/plans/2026-12-07-usage-unused-loosen-opencode.md`, "Ruling". The paragraphs above stay as the record.

Out of scope unless the owner asks: `McpServerDetail`'s `CONTEXT_NOTE` may overstate server costs under Claude Code's tool search, which loads only tool names and server instructions at session start (https://code.claude.com/docs/en/mcp, "Scale with MCP tool search"). Slice 3 (Keep, Remove, Needs review "Unused") and slice 4.

---

### Task 0: Base and baselines (controller)

- [ ] **Step 1:** `git merge k97/usage-count` in this worktree (committed work only). First done: `3453ac69`. Repeat the merge before Task 2, before Task 10 and before Task 9 ("Already up to date" is a fine answer). A conflict in `worker::spawn`, `worker::tick` or `lib.rs`'s `setup` is stopped and reported, not resolved by hand.
- [ ] **Step 2:** Run the four pinned gates on that tree and record the results as the baseline.

---

### Task 1: Name matching and preloaded skills

**Also read:** "Global Constraints" in `docs/plans/2026-12-03-usage-slice2-show.md`.

**Files:**
- Create: `src-tauri/src/usage/names.rs`
- Modify: `src-tauri/src/usage/mod.rs` (`pub mod names;`). `scanner.rs` is not touched.
- Test: `src-tauri/tests/usage_names_tests.rs`

**Interfaces:**
- Produces, in `usage::names` (all pure):
  - `pub fn skill_aliases(name: &str, dir: &Path, link_names: &[String]) -> Vec<String>`
  - `pub fn skill_match(call: &str, aliases: &[String]) -> bool`
  - `pub fn namespace(server: &str) -> String`
  - `pub struct KnownServer { pub name: String, pub connector: bool, pub plugin: bool }`
  - `pub fn claude_mcp_servers(call_server: &str, call_tool: &str, known: &[KnownServer]) -> Vec<usize>` (indexes into `known`, ascending)
  - `pub fn codex_mcp_servers(call_server: &str, known: &[KnownServer]) -> Vec<usize>`
  - `pub fn preloaded_skills(content: &str) -> Vec<String>`: the `skills` field of a subagent file's frontmatter, as a list or a comma-separated string; empty for anything else. It does its own parsing: `scanner`'s `parse_subagent_frontmatter` is private and its `SubagentFrontmatter` has no `skills` field. Cut the block the same way (trimmed text starts with `---`, split on `---`, at least three parts), then read `skills` from that YAML with `serde_yaml`.

Where the callers get the inputs: `link_names` is Task 2's `usage::show::link_names`. `KnownServer` is built in Task 2 from "Known server names" in "Data rules": `connector` when a registration's `engine_key` is `claude_ai` (the Claude.ai connectors source in `mcp/registry.rs`); `plugin` when `engine_key` is `claude_code` and `config_path` holds `plugins/marketplaces/` (the registry source `.claude/plugins/marketplaces/*/.mcp.json`).

Rules, from Claude Code's docs as fetched 2026-12-03 and CodeBurn `src/optimize.ts` (`mcpNamespace`, `mcpServerOf`) at `c69d597355e250accf6f4f94bdee428c2c82198a`:

- Skill aliases: the frontmatter name; the folder's name; each of `link_names`. A call matches when it equals an alias or ends with `:` + alias (which covers `plugin:name` and a nested `apps/web:deploy`).
- Subagents are matched by exact frontmatter name only (no function needed).
- `namespace`: every character outside `A-Za-z0-9_-` becomes `_`.
- Claude Code MCP: `usage_event` holds the call split at its first `__`, so rebuild `call_server + "__" + call_tool`. **Every** known server whose namespace `ns` makes the rebuilt string start with `ns + "__"` matches: when `my` and `my__server` both fit, both count as used. A connector also answers to `claude_ai_` + namespace. A plugin server also matches when `call_server` starts with `plugin_` and ends with `_` + namespace.
- Codex MCP: the call's server equals the name or its namespace.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn a_skill_answers_to_its_name_its_folder_a_link_name_and_a_qualified_form() {
    let a = skill_aliases("probe-name", Path::new("/s/probe-folder"), &["probe-link".into()]);
    for call in ["probe-name", "probe-folder", "probe-link", "probe-plugin:probe-name", "apps/web:probe-folder"] {
        assert!(skill_match(call, &a), "{call}");
    }
    assert!(!skill_match("probe-name-2", &a));
    assert!(!skill_match("s", &a));
}
#[test] fn claude_server_names_are_normalised() {
    let k = [srv("docs"), srv("my.docs server"), connector("Docs"), plugin("probe")];
    assert_eq!(namespace("my.docs server"), "my_docs_server");
    assert_eq!(claude_mcp_servers("my_docs_server", "look", &k), vec![1]);
    assert_eq!(claude_mcp_servers("claude_ai_Docs", "read", &k), vec![2]);
    assert_eq!(claude_mcp_servers("plugin_probe-plugin_probe", "x", &k), vec![3]);
    assert_eq!(claude_mcp_servers("unknown", "x", &k), Vec::<usize>::new());
}
#[test] fn every_server_a_call_could_belong_to_matches() {
    // "my  server" -> "my__server"; the recorder split its call as ("my", "server__look")
    assert_eq!(claude_mcp_servers("my", "server__look", &[srv("my"), srv("my  server")]), vec![0, 1]);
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
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run again: passes.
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
- Consumes: Task 1's `names`; `annotations::asset_annotations_on(&Connection)`; `worker::Observed`; `mcp::discover::discover_machine` with `lib.rs`'s `machine_wide`; `skill_switch::links::link_places(home, store, projects)`; `scanner::get_engine_key`; `mcp::registry::host_by_id`; `mcp::registry::SOURCES` ("Loaders of a project tool row").
- Produces:
  - `store::FIRST_READ_KEY: &str = "usage_first_read_done"`; `worker::tick` stores `"true"` when a sweep answers `Written` with the gate open.
  - `worker::spawn(db: PathBuf, roots: Vec<Root>, on_changed: impl Fn() + Send + 'static) -> Handle`: `on_changed` runs after a tick when `Observed`, the number of `usage_event` rows or the first-read key differs from before it. `lib.rs` emits `"usage-changed"` (no payload).
  - In `usage::show`:
    - `pub fn counted_now(observed: &Observed) -> Vec<Engine>` (none when nothing is observed)
    - `pub struct ServerRegistration { pub name: String, pub engine_key: String, pub engine_name: String, pub config_path: String }`; `engine_key` is the underscore form
    - `pub fn server_registrations(found: &[mcp::discover::Registration]) -> Vec<ServerRegistration>`: `engine_key` and `engine_name` from `host_by_id(host_id)` (`engine_key()`, `display_name`); `config_path` as found
    - `pub struct ShowInput<'a> { pub observed: &'a Observed, pub annotations: &'a [AssetAnnotation], pub registrations: &'a [ServerRegistration], pub home: &'a Path, pub now_ms: i64 }`; `lib.rs` fills `home` from `scanner::get_home_dir()`
    - `pub fn link_names(conn: &Connection, home: &Path) -> rusqlite::Result<HashMap<PathBuf, Vec<String>>>`: canonical target to the names of the links that reach it. Sources: every symlink directly inside `link_places(home, &home.join(".agents/skills"), &projects)`, where `projects` are the `abs_path` of `roots.kind = 'project'`, and every `links.dest_path` that is a symlink. A link that does not resolve is skipped. One pass; callers look a skill up by its `abs_path`.
    - `pub fn repo_of<'a>(folder: &str, repos: &'a [String]) -> Option<&'a str>`: "Which repository a call belongs to" in "Data rules"
    - `pub enum UsageTarget { Asset { path: String }, Server { name: String } }` (serde `tag = "kind"`, snake_case)
    - `pub enum AssetUsage` (serde `tag = "state"`, snake_case): `Off`, `NotReadYet`, `NoCallsHeld { engines: Vec<String> }`, `Counted { since_ms: Option<i64>, calls: Option<CallFigures>, engines: Vec<EngineLine>, preloaded: bool }`
    - `pub struct CallFigures { total: i64, by_model: i64, typed: i64, sessions: i64, tools_called: Option<i64>, tool_count: Option<i64>, last: Option<LastCall> }`, `pub struct LastCall { ts_ms: i64, repo: Option<String> }`, `pub struct EngineLine { engine_key: String, name: String, calls: Option<i64>, counts_kind: bool, since_ms: Option<i64>, nothing_held: bool, unread: bool }`
    - `pub fn asset_usage(conn: &Connection, input: &ShowInput, target: &UsageTarget, tool_count: Option<usize>) -> rusqlite::Result<Option<AssetUsage>>` (`None`: no such asset, or a rule)
  - Command `get_asset_usage(target: UsageTarget) -> Result<AssetUsage, String>`, `(async)`, errors `usage_unknown_asset`, `usage_query_failed`. `tool_count` comes from the matching `McpServerRow` (probe cache only; an empty list gives none).

Behaviour: apply "Data rules" and the "Engine ids" constraint. `KnownServer` is built from "Known server names", one per distinct name: `connector` when a registration of the name has `engine_key` `claude_ai`; `plugin` when a `claude_code` registration's `config_path`, or a tool row's `abs_path`, holds `plugins/marketplaces/`. A server exists when a registration or a tool row holds its name. A skill's aliases include its entry in `link_names`.

The reply's engine lines are the asset's loaders, plus any engine with a matching call in the window. Call a line "live" when Hanger counts the kind in it and the engine is counted now; `counts_kind` says whether Hanger counts this kind in that engine. A line has a figure (`calls` is `Some`) when `counts_kind` holds and it either has a matching call in the window or is live with a `held_since`. `nothing_held` is true on a live line with no `held_since`. `unread` is true on a line with a figure whose engine is not counted now. Every other line has `calls` `None` and `nothing_held` false. State order: `Off` (counting stored off), `NotReadYet` (first-read key unset), `NoCallsHeld` (no line has a figure and at least one is `nothing_held`; `engines` are those lines' display names), `Counted`. Dates ("Window, per engine"): `Counted.since_ms` is the earliest start among lines with a figure, `None` when there is none; a line's `since_ms` is `Some(its start)` only when it has a figure and starts later than that. Figures count every match under "One matching rule" with `ts >= now - 30 days`; `CallFigures` is `None` when no line has a figure. `sessions` is distinct `session_ref`. `repo` is the root label of `repo_of`, else null. `preloaded`: the asset is a skill, and some entry of `preloaded_skills` for some subagent row's file satisfies `skill_match` against its aliases.

- [ ] **Step 0:** The controller re-merges `k97/usage-count` (Task 0, Step 1). A conflict in `worker::spawn`, `worker::tick` or `setup` is stopped and reported.
- [ ] **Step 1: Write the failing tests** (`usage_show_tests.rs`: a temp store from `PreferencesStore::new`, a temp home with real skill folders, inventory rows inserted by SQL, `AssetAnnotation` and `EngineReach` values built by hand (`annotations::asset_annotations_on` reads the real home itself), every `usage_event` row written through `store::commit_batch` by one helper; `NOW` fixed. The two engine-id tests come first: they fail if the mapping is skipped.)

```rust
#[test] fn a_call_the_recorder_wrote_reaches_its_engines_line() {
    // one 'skill' call through commit_batch(.., Engine::ClaudeCode, ..); the engines row's key is get_engine_key(Engine::ClaudeCode.id())
    assert_eq!((f.total, line("claude_code").calls), (1, Some(1)));
}
#[test] fn a_registry_host_gets_the_underscore_key() {
    // server_registrations over found registrations of hosts claude-code, codex, claude-desktop
    assert_eq!(keys, ["claude_code", "codex", "claude_desktop"]);
    assert_eq!(get_engine_key(Engine::ClaudeCode.id()), Some(keys[0].as_str()));
    assert_eq!(get_engine_key(Engine::Codex.id()), Some(keys[1].as_str()));
}
#[test] fn a_call_by_a_per_skill_links_name_is_counted() {
    // temp home: .agents/skills/probe-folder, and .claude/skills/probe-link -> it; no links row; the asset row holds the canonical path
    assert_eq!(f.total, 1);
}
#[test] fn no_held_call_is_hidden_and_a_later_engine_says_its_own_date() {
    // claude's oldest call is 5 days old, codex's 40; a server both load, called once, by codex, 20 days ago
    assert_eq!((since_ms, f.total), (Some(NOW - 30 * DAY), 1));
    assert_eq!((line("codex").calls, line("codex").since_ms), (Some(1), None));
    assert_eq!((line("claude_code").calls, line("claude_code").since_ms), (Some(0), Some(NOW - 5 * DAY)));
}
#[test] fn an_engine_with_no_history_prints_no_zero() { // claude holds 40 days, codex nothing
    assert_eq!((line("codex").calls, line("codex").nothing_held), (None, true));
}
#[test] fn a_blocked_engines_held_call_is_still_shown() { // claude blocked now; it holds a call to the skill, 3 days old
    assert_eq!((f.total, line("claude_code").calls, line("claude_code").unread), (1, Some(1), true));
}
#[test] fn a_server_declared_only_in_a_repository_counts_its_calls() {
    // temp repo whose .mcp.json declares "repo-only"; a project root row; its tool row with engine NULL; no registrations; one mcp call
    assert_eq!((f.total, line("claude_code").calls), (1, Some(1)));
    assert_eq!(line("vscode").counts_kind, false);
}
#[test] fn a_preloaded_skill_says_so_and_another_does_not() { assert_eq!((preloaded(named), preloaded(other)), (true, false)); }
#[test] fn a_call_in_a_nested_repository_belongs_to_the_inner_one() {
    assert_eq!(repo_of("/r/app/site/src", &["/r/app".into(), "/r/app/site".into()]), Some("/r/app/site"));
}
#[test] fn counting_off_then_unread_then_empty_say_so() {
    // calls are written first, then counting is turned off
    assert_eq!(usage(&s.off()), AssetUsage::Off);
    assert_eq!(usage(&s.unread()), AssetUsage::NotReadYet);
    assert!(matches!(usage(&s.read_nothing()), AssetUsage::NoCallsHeld { .. }));
}
#[test] fn a_skills_figures_split_model_and_typed_and_ignore_older_calls() {
    // 2 'skill' + 1 'typed' in window across 2 sessions, 1 at 31 days, newest in a linked repo's subfolder
    assert_eq!((f.total, f.by_model, f.typed, f.sessions), (3, 2, 1, 2));
    assert_eq!(f.last.unwrap().repo.as_deref(), Some("ledger-web"));
}
#[test] fn since_is_the_first_held_call_when_history_is_short() { assert_eq!(since_ms, Some(NOW - 10 * DAY)); }
#[test] fn after_clear_since_is_the_clear_and_calls_are_zero() { // through store::clear_history
    assert_eq!((since_ms, f.total), (Some(NOW - 2 * DAY), 0));
}
#[test] fn an_uncounted_loader_and_a_blocked_folder_read_not_counted() { // the blocked engine holds no call to this asset
    assert_eq!((line("gemini").calls, line("gemini").counts_kind), (None, false));
    assert_eq!((blocked("claude_code").calls, blocked("claude_code").counts_kind), (None, true));
    assert_eq!(blocked_figures, None);
}
#[test] fn a_server_counts_both_engines_and_its_tools() {
    assert_eq!((f.total, f.tools_called, f.tool_count), (112, Some(6), Some(18)));
    assert_eq!((line("claude_code").calls, line("codex").calls), (Some(104), Some(8)));
}
#[test] fn two_skills_of_one_name_both_count_the_call() { assert_eq!((a.total, b.total), (1, 1)); }
#[test] fn a_rule_has_no_usage() { // the rule's row is in the store assert_eq!(asset_usage(.., rule_path, None).unwrap(), None); }
```

and in `usage_worker_tests.rs`:

```rust
#[test] fn the_first_written_sweep_is_remembered_and_a_refused_one_is_not() { .. }
#[test] fn a_change_is_announced_for_something_new_only() { // let each sweep finish: first, then a wake over an unchanged folder, then a wake after a call is appended
    assert_eq!((after_first, after_unchanged, after_append), (1, 1, 2));
}
```

- [ ] **Step 2:** `cargo test --test usage_show_tests --test usage_worker_tests`. Expected: compile failure.
- [ ] **Step 3:** Implement; register the command; write ipc entry 78 with the reply schema and "reply carries engine names, counts, times and a linked repository's label; no path"; regenerate README regions.
- [ ] **Step 4:** Run the two test files, then the whole `cargo test`: passes.
- [ ] **Step 5:** Commit `feat(usage): answer one asset's usage, and say when it changes`, naming the forced `spawn` test edits.

Dropped: per-registration and per-model splits, subagent-session figures, cost, any chart, an index or migration.

---

### Task 3: The Usage section in Details

**Also read:** "Global Constraints", "Data rules", "Strings" and Task 2's "Interfaces" with the behaviour under them, in `docs/plans/2026-12-03-usage-slice2-show.md`.

**Files:**
- Create: `src/hooks/useUsage.ts`, `src/components/UsageSection.tsx`, `src/components/UsageSection.test.tsx`
- Modify: `src/types/usage.ts`, `src/utils/usageCopy.ts`, `src/components/AssetDetail.tsx`, `src/components/McpServerDetail.tsx`, `src/components/DesignSystemPane.tsx`, `.claude/DESIGN.md` (both Details paragraphs, new section), `README.md`

**Interfaces:**
- Consumes: command `get_asset_usage`, event `usage-changed`.
- Produces:
  - In `types/usage.ts`: `UsageTarget`, `AssetUsage`, `CallFigures`, `EngineLine`, mirroring Task 2 field for field (snake_case, `state`/`kind` tags).
  - `export function useUsageQuery<T>(command: string, args: Record<string, unknown> | null, scannedAt?: unknown): T | null`: invokes on mount and when `args` (compared by JSON) or `scannedAt` change, on window `focus` and on `usage-changed`; `args === null` asks nothing; a rejected or empty reply is `null`.
  - `export default function UsageSection({ usage, noun }: { usage: AssetUsage | null; noun: "skill" | "subagent" | "server" })`; draws nothing for `null`, or for a `counted` reply with no `engines` and no `calls`. The caption is omitted when `since_ms` is null. A line reads `{n}`, or `{n} since {date}` when its own `since_ms` is set; with `unread` it ends `, not read now`; with `calls` null it reads `Nothing held yet` when `nothing_held`, else `Not counted`. When `calls.total` is 0, "No calls from {engines}" takes the place of the three figures and names the lines whose `calls` is 0 and whose `since_ms` is null. The uncounted-loader sentence names only lines with `counts_kind` false.

Layout: frames details-A, details-A-none, details-A-pending, details-agent, details-server. It is the first section of the Details tab for skills, subagents and servers. Rules and Agents get none.

- [ ] **Step 1: Write the failing tests**

```tsx
it("prints the backend's figures and the split for a skill", ..)   // "42", "30 by the model, 12 typed as a command", "17", "Today", "in ledger-web", "since 4 Nov"
it("says Not counted for an uncounted loader, never 0", ..)        // the Gemini CLI row has "Not counted" and no "0"
it("with no calls names the engine counted and the one not", ..)   // "No calls from Claude Code", "Gemini CLI loads this skill, and Hanger does not count skill calls in Gemini CLI."
it("a blocked counted engine reads Not counted and gets no does-not-count sentence", ..) // calls null, counts_kind true
it("says a held figure from an unread engine is not read now", ..)                       // calls 3, unread true: "3, not read now"
it("gives a later engine its own date, and an engine with no history no zero", ..) // "0 since 29 Nov", "Nothing held yet"; "No calls from Codex" does not name Claude Code
it("says a subagent preloads the skill", ..)                       // preloaded: true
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

**Also read:** "Global Constraints", "Data rules", "What 'unused' rests on" and Task 2's "Interfaces" with the behaviour under them, in `docs/plans/2026-12-03-usage-slice2-show.md`.

**Files:**
- Modify: `src-tauri/src/usage/show.rs`, `src-tauri/src/lib.rs`, `docs/ipc.md`, `README.md`
- Test: `src-tauri/tests/usage_show_tests.rs`, `src-tauri/tests/usage_perf.rs`

**Interfaces:**
- Consumes: Task 2's `ShowInput`, `counted_now`, `link_names`, `server_registrations`; Task 1's `names` (`preloaded_skills` included).
- Produces:
  - `pub enum UnusedAssets` (serde `tag = "state"`, snake_case): `Off`, `Pending`, `Blocked`, `ShortHistory { held_since_ms: Option<i64> }`, `Ready(UnusedReady)`
  - `pub struct UnusedReady { since_ms: i64, paths: Vec<String>, server_names: Vec<String>, registrations: Vec<String>, figures: UnusedFigures, tabs: UnusedTabs }`
  - `pub struct UnusedTabs { total: UnusedTab, skills: UnusedTab, servers: UnusedTab, subagents: UnusedTab }`; `pub struct UnusedTab { engines: Vec<String>, not_shown: NotShown }`
  - `pub struct UnusedFigures { total: i64, skills: i64, servers: i64, registrations: i64, subagents: i64 }` with `total = skills + servers + subagents`; `pub struct NotShown { uncounted: i64, waiting: i64, newer: i64 }`
  - `pub fn dated_ms(created: Option<SystemTime>, first_seen_ms: i64) -> i64`: the creation time in unix ms, else `first_seen_ms`
  - `pub fn unused_assets(conn: &Connection, input: &ShowInput) -> rusqlite::Result<UnusedAssets>`
  - Command `get_unused_assets() -> Result<UnusedAssets, String>`, `(async)`, error `usage_query_failed`.

Behaviour: apply "Data rules" (history is per engine) and the "Engine ids" constraint. Global-scope skills, tools (by server name) and subagents; never rules. `paths` are `assets.abs_path` of skills and subagents; `registrations` are the `{config_path}:{name}` keys (`RegistrationKey`) of the listed names. Gate order: `Off`; `Pending` (nothing observed this launch, or first-read key unset); `Blocked` (no engine counted now and a root refused; no engine counted now and none refused is `ShortHistory { None }`); `ShortHistory` (no engine counted now has held 30 days; `held_since_ms` is the earliest `held_since` among the engines counted now, `None` if none has one, and `None` too when an engine not counted now has an earlier one, so the menu never states a date Details contradicts); `Ready`. `since_ms` is `now - 30 days`. A tab's `engines` are the display names of the engines counted now that have held 30 days and count the tab's kind; `tabs.total.engines`, those that count a kind with something listed.

An asset is listed when all hold: it still exists (skill: `SKILL.md` in its folder; subagent: its file; server: a registration in `input.registrations`); no match under "One matching rule" among calls in the window (skill and typed kinds for skills, with `link_names` among the aliases; agent kind for subagents; mcp kind and typed MCP prompts for servers); for a skill, no subagent row's file preloads it; "Counted-only" holds; it is older than 30 days. Age is read at query time, nothing new is stored: skills use `dated_ms` of the creation date (`Metadata::created`) of `SKILL.md`, subagents that of their file, with `assets.first_seen` as the fallback; servers use the earliest `first_seen` of the name's global rows.

Of the assets that exist and had no call and no preload but are not listed, each adds, in its kind's tab and in `total`, to the first that applies: `uncounted` (a loader not counted for the kind); nothing, if no engine loads it; `waiting` (a loader not counted now, or without 30 days of history); `newer` (younger than 30 days).

- [ ] **Step 1: Write the failing tests**

```rust
// history and calls are written through store::commit_batch, and annotations built by hand, as in Task 2
#[test] fn a_quiet_old_claude_only_skill_is_listed_and_a_called_one_is_not() {
    // the positive half fails if the engine ids are not mapped: no history is found and nothing is listed
    assert_eq!(r.paths, [quiet]);
}
#[test] fn a_call_by_folder_name_link_name_or_qualified_name_keeps_a_skill_off_the_list() { .. } // Review Focus 1
#[test] fn a_skill_a_subagent_preloads_is_not_listed() { .. }                             // Review Focus 1
#[test] fn before_the_first_sweep_of_a_launch_the_answer_is_pending() {                   // Review Focus 2
    assert_eq!(unused(Observed::default()), UnusedAssets::Pending);
}
#[test] fn a_blocked_claude_folder_lists_no_claude_asset_and_counts_it_as_waiting() {     // Review Focus 3
    assert_eq!((r.tabs.total.not_shown.uncounted, r.tabs.total.not_shown.waiting), (0, 1));
}
#[test] fn an_engine_with_five_days_of_history_waits_while_another_has_forty() {
    assert_eq!((r.paths.len(), r.server_names, r.tabs.total.not_shown.waiting), (0, vec!["codex-only".to_string()], 1));
}
#[test] fn an_asset_nothing_loads_is_neither_listed_nor_counted() { .. }                  // decided, decisions round 5
#[test] fn two_servers_sharing_a_prefix_are_both_used_by_one_call() { .. }
#[test] fn the_age_falls_back_to_first_seen_without_a_creation_date() {
    assert_eq!(dated_ms(None, 5), 5);
    assert_eq!(dated_ms(Some(UNIX_EPOCH + Duration::from_millis(9)), 5), 9);
}
#[test] fn a_deleted_skills_row_is_neither_listed_nor_counted() {                         // Review Focus 4
    assert_eq!(r.figures.total, r.paths.len() as i64 + r.server_names.len() as i64);
    assert!(!r.paths.contains(&gone));
}
#[test] fn a_server_claude_desktop_or_an_unknown_engine_also_holds_is_not_listed() { .. } // Review Focus 5
#[test] fn history_under_30_days_waits_and_clear_restarts_the_wait() { .. } // through store::clear_history
#[test] fn a_blocked_engine_with_older_history_takes_the_date_out_of_the_menu() { // claude blocked holds 40 days, codex readable holds 5
    assert_eq!(unused, UnusedAssets::ShortHistory { held_since_ms: None });
}
#[test] fn an_asset_younger_than_30_days_counts_as_newer() { // fresh temp file: birth time is now
    assert_eq!(r.tabs.total.not_shown.newer, 1);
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
it("words the line for any mix of the three left-out parts, and for none", ..)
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

**Also read:** "Global Constraints", "Data rules", "Strings" and Task 2's "Interfaces" with the behaviour under them, in `docs/plans/2026-12-03-usage-slice2-show.md`.

**Files:**
- Modify: `src-tauri/src/usage/show.rs`, `src-tauri/src/lib.rs`, `src/types/usage.ts`, `src/utils/usageCopy.ts`, `src/components/OverviewCard.tsx`, `src/components/RepoPane.tsx`, `docs/ipc.md`, `.claude/DESIGN.md`, `README.md`
- Test: `src-tauri/tests/usage_show_tests.rs`, `src/components/OverviewCard.test.tsx`

**Interfaces:**
- Consumes: Task 2's `ShowInput`, `repo_of`, `link_names`; "Data rules"; `useUsageQuery`.
- Produces:
  - `pub struct RepoUsage { since_ms: i64, later: Vec<EngineSince>, nothing_held: Vec<String>, unread: Vec<String>, rows: Vec<RepoRow>, also: Option<AlsoLoads>, nested: bool }` (`unread`: engines among the shown rows' counted loaders and callers that are not counted now) (`nested`: another linked repository's path is inside this one's), `pub struct EngineSince { name: String, since_ms: i64 }`, `pub struct RepoRow { name: String, calls: i64 }`, `pub struct AlsoLoads { engines: Vec<String>, names: Vec<String> }`
  - `pub fn repo_usage(conn: &Connection, input: &ShowInput, root: &str) -> rusqlite::Result<Option<RepoUsage>>`
  - Command `get_repo_usage(root: String) -> Result<Option<RepoUsage>, String>`, `(async)`.
  - `OverviewCardProps.calledHere?: RepoUsage`, filled by `RepoPane` through `useUsageQuery("get_repo_usage", { root }, scannedAt)`

Behaviour (frame repo-A2): the rows are this repository's own skills, subagents and servers (not rules, not global assets) with at least one loader counted for the kind. A row is this repository's own when `repo_of` of its file's folder is this repository, whatever its `root_id` or `scope` says (a nested repository's walk can store an outer `.mcp.json` row as global); a tool row's file is its `abs_path` without the trailing `:{name}`. The file must still exist (a skill's `SKILL.md`, a subagent's file, a server's config file). A row's calls are every match under "One matching rule" with `ts >= now - 30 days`, from any engine, for which `repo_of(folder, repos)` is this repository, so a call in a nested linked repository belongs to the inner one only. A row is shown when it has such a call, or when all its loaders counted for the kind are counted now and at least one of them holds history (so "No calls" never speaks for a folder Hanger cannot read). Dates ("Window, per engine"), over the counted loaders of the shown rows and the engines of their calls: `since_ms` is the earliest start among those with a `held_since`; `later` names those that start after it; `nothing_held` names those counted now with no `held_since`. The card prints `since {date}` as its caption, then under the rows one "Hanger holds {engine} calls only since {date}." per `later` entry and the "Nothing held" sentence for `nothing_held`. At most four rows, most calls first, then name. `also` names the rows loaded by an engine Hanger does not count for that kind. `None` while counting is off, before the first read, or with no row to show: the card then draws no section. Section between "By engine" and the link-state section. The last note is the "Calls recorded with a working folder" line: Claude Code records a working folder on every line and Codex once per session, so the line says nothing about where a session started. With `nested`, the second sentence follows it, because a call in the inner repository was also recorded inside this one and is not in these figures.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn calls_are_counted_in_the_folder_and_below_it_only() { // "/r/ledger-web", "/r/ledger-web/api" count; "/r/ledger-web-2" and "/r" do not
}
#[test] fn a_nested_linked_repository_keeps_its_own_calls() { // "/r/app" and "/r/app/site" linked; a call in "/r/app/site/x" is not the outer card's
    assert_eq!((outer.nested, inner.nested), (true, false));
}
#[test] fn four_rows_most_called_first_with_the_quiet_ones_at_zero() { .. }
#[test] fn global_assets_and_rules_are_not_rows() { .. }
#[test] fn a_tool_row_stored_as_global_belongs_to_the_repository_its_file_is_in() { .. }
#[test] fn a_deleted_skill_is_not_a_row() { .. }
#[test] fn the_card_hides_no_held_call_and_dates_the_later_engine() {
    // a server in this repo's .mcp.json and .codex/config.toml; claude holds 5 days, codex 40; one codex call here, 20 days ago
    assert_eq!((rows[0].calls, since_ms), (1, NOW - 30 * DAY));
    assert_eq!(later, [EngineSince { name: "Claude Code".into(), since_ms: NOW - 5 * DAY }]);
}
#[test] fn a_server_declared_only_in_the_repository_is_a_row_with_its_call() {
    // .mcp.json only, its tool row with engine NULL, no registrations, one claude mcp call in the repo
    assert_eq!((rows[0].name.as_str(), rows[0].calls), ("repo-only", 1));
    assert_eq!(also.unwrap().engines, ["VS Code"]);
}
```

```tsx
it("draws the section with calls, 1 call and No calls, and the note", ..)
it("adds the linked-inside sentence only when nested", ..)
it("says which engine's calls start later, and which has none held", ..)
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

**Run of 2026-12-04** (Claude Code 2.1.335, tree `86099554`). The owner signed the throwaway config in; the session ran steps 3 and 4. Passed: every planted call had a non-errored result, no tool was denied, and `usage_name_probe` passed (2 session files, 6 calls, 0 unreadable lines, 0 rejected calls).

| Planted | Listed by `system/init` | Recorded name |
| --- | --- | --- |
| user skill, folder `probe-folder`, name `probe-name` | `probe-folder` | `probe-folder` |
| skill under `web/`, folder `probe-nested` | not listed at start (allowed for it alone) | `probe-nested` |
| plugin skill `probe-kit-skill` | `probe-plugin:probe-kit-skill` | `probe-plugin:probe-kit-skill` |
| subagent, file `probe-agent-file.md`, name `probe-helper` | `probe-helper` | `probe-helper` |
| MCP server `probe.docs server` | `probe.docs server`; tool `mcp__probe_docs_server__probe_ping` | `probe_docs_server`, tool `probe_ping` |
| plugin MCP server `kitbox.tools` | `plugin:probe-plugin:kitbox.tools`; tool `mcp__plugin_probe-plugin_kitbox_tools__probe_ping` | `plugin_probe-plugin_kitbox_tools`, tool `probe_ping` |

Not shown by this run: how an installed plugin (not `--plugin-dir`) is recorded, and which repository a call is counted in. The owner's own `Claude Code-credentials` item changed at 10:34:33Z, 6 seconds before the sign-in started and 2 seconds after another `claude` process started; its date did not move during the run or the sign-out, and the throwaway item was gone after sign-out.

Not covered: Codex's and claude.ai connectors' naming. They stay unestablished.

Dropped: a Codex probe, automating the owner's run.

---

### Task 9: Verify the screens

**Also read:** "Global Constraints" in `docs/plans/2026-12-03-usage-slice2-show.md`.

**Files:**
- Modify: `docs/telemetry.md` only if its "What is kept" no longer reads true.

- [ ] **Step 0:** The controller re-merges `k97/usage-count` (Task 0, Step 1). A conflict in `worker::spawn`, `worker::tick` or `setup` is stopped and reported.
- [ ] **Step 1:** Naming brief, before any sign-off (`.claude/rules/ui-copy.md`): research how comparable apps name each first-time label in "Strings" (`Usage`, `Calls`, `Sessions`, `Last call`, `Not counted`, `Nothing held yet`, `Show`, `Everything`, `Show everything`, `Its assets, called here`, and any other label there that is new), citing what was read, with a recommendation and alternatives for each, in `docs/plans/2026-12-03-usage-slice2-naming.md`. `Review unused assets` and `Unused in 30 days` are settled and left out.
- [ ] **Step 2:** Run `/humanizer` over every new string (`src/utils/usageCopy.ts` and the "Strings" tables), re-checking that each is still true of the code. Then put the draft strings, first-time labels first and with the brief, to the owner for sign-off, and record his answer in `docs/plans/2026-12-03-usage-slice2-decisions.md`. A string he changes goes back through the tests. Everything below runs on the tree that holds his strings. Any string changed after this step comes back through it (`/humanizer`, then the owner); one changed after Step 5 also means retaking every frame that shows it, rerunning the gates and a `--dev` review of the change.
- [ ] **Step 3:** Per-kind counts: scan the same fixture holding all four kinds with the base build and with the tip (`select category, scope, count(*) from assets group by category, scope`). The base is the `k97/usage-count` commit last merged here, so that slice 1's own changes do not show as a difference. It runs from its own checkout in scratch space (`git worktree add --detach <scratch>/base <that commit>`, then `ln -s <this worktree>/node_modules <scratch>/base/node_modules`). Keep the fixture as plain files with no store and only relative links, and copy it into each launch's new `$H` (`cp -R <fixture>/. "$H"/`) before launching, with the same onboarding steps for both. One dev app at a time: read the first build's counts and stop it before starting the second. Both launches follow "Launching the app" in Global Constraints, with its check after launch. Expected: identical counts. (The rule asks for the real store; running this branch against the real HOME would read the owner's session files.)
- [ ] **Step 4:** The four pinned gates on the final tree, and slice 1's speed tests plus `the_unused_list_over_200k_calls` in release (each `cargo test` run preceded as Global Constraints says).
- [ ] **Step 5:** Captures from the dev app, launched and checked as "Launching the app" says, with synthetic session files dated over 30 days back, asset files back-dated with `touch -t` and checked with `stat -f %B`, and `first_seen` moved in the throwaway store. Read the real store's mtime before and after: unchanged. Frames, each in light and dark, named for the theme: Details for a called skill, a quiet skill with an uncounted loader, a subagent, a server, and a server whose two engines' counts start on different days; the View menu enabled and disabled; the filtered list at All, MCP per registration and Rules; the card row docked and in the popover; the repository card; the first launch before the first read.
- [ ] **Step 6:** A fresh `--dev` review of this slice's commits (not slice 1's).

**Merge conditions (owner, 2026-12-03):** a slice merges into local `main` only after its checks, review, screenshots, speed tests and the owner's probe have all passed. The permission probe is deferred until the other slices are done, so no slice merges before it. **Also, from `.claude/rules/ui-copy.md`:** the naming brief for the first-time labels, a `/humanizer` pass over every new string, and the owner's sign-off (Steps 1 and 2, and again in Task 11). The three questions once marked provisional in "Data rules" are answered (`2026-12-03-usage-slice2-decisions.md`, round 5). Never push.

---

### Task 10: Read progress (backend), held until the coordinator checks timing

**Also read:** "Global Constraints" in `docs/plans/2026-12-03-usage-slice2-show.md`.

Do not start until the coordinator has compared slice 1's speed-test numbers with the 1 second threshold. Slice 1's speed test (`docs/spikes/2026-12-03-usage-speed.md`: one run, release build, generated files) has a first sweep of 270 MB in 45 files at 94 ms and of 1,600 files at 1.06 s, so many first reads may finish before anything shows. The owner decided this indicator; it is not to be dropped without him.

**Files:**
- Modify: `src-tauri/src/usage/{tail,worker}.rs`, `src-tauri/src/lib.rs`, `docs/ipc.md`, `README.md`
- Test: `src-tauri/tests/usage_sweep_tests.rs`, `usage_worker_tests.rs`; forced edits where `spawn` or `Source::read` change signature

**Interfaces:**
- Consumes: `store::FIRST_READ_KEY`, Task 2's `spawn`.
- Produces:
  - `tail::sweep_with_progress(db: &Path, roots: &[Root], on_root: &mut dyn FnMut(RootReport), on_bytes: &mut dyn FnMut(u64, u64)) -> rusqlite::Result<Commit>` (done, total); `tail::sweep` keeps its signature and calls it with a no-op.
  - `pub struct UsageProgress { pub first_read_done: bool, pub percent: Option<u8> }` (`Serialize`)
  - `pub fn percent(done: u64, total: u64, running: Duration) -> Option<u8>`: `None` under 1 s or for `total == 0`; else `done * 100 / total` capped at 99.
  - `Handle::progress(&self) -> Option<u8>`; `spawn` also takes `on_progress: impl Fn(UsageProgress) + Send + 'static`, run when the reply differs from the last one, and at a sweep's end even when it repeats the last if the sweep could have answered a percent (past its first second with a total above zero); `lib.rs` emits `"usage-progress"` with it.
  - Command `get_usage_progress() -> Result<UsageProgress, String>`, `(async)`.

Behaviour: all roots are listed before any file is read, so every size is known. First read (key unset): total is every listed file's size, done starts at the bytes already read, so a quit halfway resumes near 50%. Later reads: total is the bytes pending when the sweep began, done starts at 0. Updated at each `GATE_BYTES` checkpoint and after each file; a file that refuses counts as done; a file that appears after the listing waits for the next sweep, and bytes a listed file gains mid-sweep are read but not counted in the figure. Cleared however the sweep ends: written, refused, error or panic. The reply holds no path, file name or file count. No time estimate. The onboarding gate the research asked for is already in slice 1 (`store::reading_allowed`). `docs/plans/2026-12-03-usage-slice2-decisions.md`, round 4.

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
- [ ] **Step 4:** Add the progress labels to the naming brief (Task 9, Step 1), run `/humanizer` over the progress strings, and get the owner's sign-off on them, recorded in `docs/plans/2026-12-03-usage-slice2-decisions.md`.
- [ ] **Step 5:** All four pinned gates, on the tree with the signed strings: pass. happy-dom cannot reach the bar's look, the Data row's layout or the cut-off foot line.
- [ ] **Step 6:** Captures from the dev app, launched and checked as "Launching the app" in Global Constraints says (never any other way), over a synthetic first read large enough to pass 1 second: foot line, Settings, Usage first and later read, and the 1024 px cut-off, each in light and dark. Read the real store's mtime before and after: unchanged.
- [ ] **Step 7:** A fresh `--dev` review of Tasks 10 and 11. Any string changed after Step 4 comes back through it; one changed after Step 6 also means retaking its frames, rerunning the gates and reviewing the change. No merge without the sign-off and the review. Commit `feat(usage): show a long read in the foot line, Settings and Usage`.

Dropped: a rail ring, spinner, toast or "done" message.

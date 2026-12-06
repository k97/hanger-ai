# Roadmap

Deferred work, with the reason it was deferred. Written 2026-08-17 alongside the
MCP detector's stage 1.

## MCP

- **Continue's registry row.** Its config was verified upstream —
  `~/.continue/config.yaml`, YAML, top-level `mcpServers` — and the parser can
  already report it honestly via `Dialect::Unsupported`. The row is not added
  because `src/__tests__/brand-coverage.test.ts` requires every id in
  `registry.rs`'s `HOSTS` to resolve to a mark in `src/data/brands.ts`, and a
  mark needs a sourced SVG, a licence and provenance entry in
  `src/assets/brand/SOURCES.md`, and a sprite registration. Two lines the day a
  Continue mark lands.
- **Windows and Linux config locations.** `registry.rs`'s `SOURCES` carries
  macOS paths only. Hanger ships macOS-only today; rows for other platforms
  would be untested paths in a binary that never runs there.
- **OAuth for remote servers.** Ships as an `Auth soon` state only. Open
  question when it lands: does Hanger hold tokens, or observe host authorisation
  and deep-link out? Leaning observe-only — "authorised in Cursor, not in Claude
  Code" is a finding no single host can report.
- **Tool-list diffing on reload.** `github: 26 → 31 tools, 5 added` beats a
  blind reload. Enabled by keying probe results on the launch rather than the
  server name.
- **Register in… and Reconcile.** The list diagnoses conflicts it cannot fix.
  Propagation, not authoring.
- **Hanger now writes engine configuration; adding a server comes later.**
  This bullet read "Not building New MCP Server" until 2026-11-24, when the
  ruling changed: Hanger switches what each engine loads, MCP servers first.
  The plan, its decisions and its list of later slices are in
  [docs/plans/2026-11-24-context-control.md](plans/2026-11-24-context-control.md).
  Adding or removing a server declaration is slice 3 there and is not built.
  What is built is the backend for switching a declared server off and on,
  which no screen calls yet; `docs/harness.md` → "Hanger writes engine
  configuration" states the boundary.
- **A workspace-root `.mcp.json` is one file read for two hosts, under one
  key.** Since 2026-11-25 (Task 8B) both Claude Code and VS Code's Copilot
  harness read it, so a server declared there is two registrations. Both
  carry the same `RegistrationKey` — `{config_path}:{server_name}` names no
  host — so the server's `registrations` list holds that key twice and a
  lookup by key (`discover::resolve_registration`) answers with Claude Code's
  row. The file is still counted once (`coverage`, `servers::file_count`).
  Production reads this file only through the project pass's filename sweep,
  which keeps one row per key, so no screen shows the second host yet. Known
  limit, recorded at the row in `registry.rs`; `RegistrationKey` is unchanged.
- **Plugin-supplied servers.** Reconciling one by hand is undone at the next
  plugin update. Needs a ruling on exclusion from Reconcile.
- **Bridge registry growth.** `registry.rs`'s `BRIDGES` holds `mcp-remote`,
  today's common wrapper. Others will appear; adding one is a row.
- **Divergence detection is blind to remote servers.** The check compares launch
  strings, and a remote server's launch is empty — its endpoint lives in
  `transport`, which the check never reads. Two registrations pointing at
  different URLs read as agreeing. `sanitise_url` also drops the entire query
  string, so `?region=eu` versus `?region=us` compares equal. Both predate this
  work; the fix belongs with a launch normaliser that compares transport too.
- **Two spellings of one asset path, latent.** `upsert_asset` preserves its
  caller's spelling by design (`preferences.rs:1275`): it canonicalises, then
  undoes the `/private` prefix only when the caller had not already asked for
  it. That straddle is load-bearing — `record_walk_symlink` looks assets up by
  exact match on an `fs::canonicalize` path, while the tracked-copy watcher and
  link resolution use raw walk paths. Imposing one policy breaks one or the
  other: stripping `/private` unconditionally fails three tests in
  `asset_annotations_tests`, keeping `fs::canonicalize` output fails four in
  `scanner_tests`. Both measured 2026-08-18.

  The cost is that two callers passing different spellings of one file would
  write two rows. The scanner has two such callers — the per-agent sweep
  pre-canonicalises (`scanner.rs:890`), the registry pass does not (`:1280`) —
  and instrumenting both against a real home showed they are **not disjoint**:

  ```
  site A: 5   site B: 24   INTERSECTION: 5
  [DISJOINT] site=A fresh=true  ~/.codex/config.toml:tauri
  [DISJOINT] site=B fresh=false ~/.codex/config.toml:tauri
  ```

  `fresh=false` is why nothing is broken today: `seen_registrations`
  (`scanner.rs:767`) is keyed on the raw pair and shared by every write site,
  so the second insert collides and that site skips. The divergence is latent,
  held latent by an ordering dependency — pinned since 2026-08-18 by
  `mcp_scanner_tests::one_registration_is_one_row_however_many_passes_reach_it`.

  Not fixed by converging the write sites: forcing the registry pass to
  pre-canonicalise flips `abs_path` for the 19 registrations only it sees, and
  since `upsert_asset` matches on that column, the old rows are orphaned rather
  than updated — while reaping is off by default. A data migration to repair a
  defect that is not occurring.
- **Repo-scoped MCP grouping.** `get_mcp_servers` calls `discover_machine`
  only; there is no repo-scoped equivalent. `RepoPane` therefore receives
  machine-global rows it cannot use — rendering them would put every server
  on the machine inside one repository's view — so its Tools section stays
  per-registration, and `fetchRepoCounts` deliberately does not pass the
  active grouping to `get_asset_counts`, keeping that pane's header and rows
  in agreement with each other (the global path, `refreshGlobalCounts`,
  passes grouping in both). The pieces to close this exist: `discover_repo`
  and `group_servers` are both shipped and already tested. Deferred anyway
  (Task 7 of the mono-tight MCP list, 2026-08-18) because adding a command
  was unasked Rust scope mid-plan; the choice was between a feature gap
  across two panes and a correctness gap where a header contradicts its own
  rows, and the correctness gap was the one removed. Done looks like: a
  `get_repo_mcp_servers` command (`discover_repo` + `group_servers`,
  mirroring `get_mcp_servers`), `RepoPane` rendering grouped rows from it,
  and `fetchRepoCounts` passing the active grouping the way
  `refreshGlobalCounts` already does.

## Reach is gated after declaration — Hanger shows the gate as open

Recorded 2026-08-27. Three mechanisms sit between a declared registration and
an engine actually loading it, and the Reach column models none:

- Claude Code holds `.mcp.json` servers at "Pending approval" until accepted
  in an interactive session (observed on this machine via `claude mcp list`,
  2026-08-27).
- Codex ignores a project `.codex/config.toml` unless the project has
  `trust_level = "trusted"`.
- A deployed `managed-mcp.json` takes exclusive control: every other source is
  suppressed, including plugin servers, and `allowedMcpServers` /
  `deniedMcpServers` in managed settings filter what remains
  (code.claude.com/docs/en/managed-mcp). **Hanger reads that file as of
  2026-08-27 but still lists the suppressed sources as reaching** — shipped
  knowingly on Karthik's ruling that day, with the gap recorded here rather
  than blocking the read.

Also outside registry reach entirely: MDM-delivered policy (the
`com.anthropic.claudecode` preference domain) and server-managed settings from
the claude.ai console, where no local config file exists. The
`ClaudeAiConnectors` breadcrumb (`registry.rs`) is the precedent for naming a
non-file source honestly. This is a design question for the Reach column, not
a registry row, and needs a naming brief per `ui-copy.md` before any state
label ships.

Since 2026-11-24 a switched-off server is modelled, in the backend only
(`mcp::switch::context`, behind `get_engine_context`): for Codex's global
file, Claude Code's user scope and Gemini CLI's machine-level servers. The
Reach column does not draw it, and approval, trust and managed policy are
still not modelled.

**Open question, NOT verified 2026-08-27**: gemini-cli's enterprise
documentation may describe a system *defaults* file alongside the system
settings file at `/Library/Application Support/GeminiCli/` — distinct from
the system settings row this branch already added. Nobody has fetched that
doc to confirm the file exists or that it can carry `mcpServers`; if it can,
it would be a sibling gap to the one above. Flagged here as something to
check, not a confirmed finding.

## Config-directory env vars: honoured, with one ceiling

Updated 2026-08-28. `CLAUDE_CONFIG_DIR` and `CODEX_HOME` are now honoured for
all four asset kinds through one chokepoint, `agents::engine_base` — agent
detection and MCP source resolution both call it, so a relocated directory
cannot be followed for tools and missed for skills.

`COPILOT_HOME` joined them on 2026-11-25 (ruling 24 in
[docs/plans/2026-11-24-context-control.md](plans/2026-11-24-context-control.md)).
It relocates `~/.copilot`, where VS Code's Copilot harness keeps
`mcp-config.json`; Hanger reads no skill, rule or subagent from there, so it
moves one MCP source and nothing else. It follows VS Code's documentation
("setting `COPILOT_HOME` replaces the default `~/.copilot` location", fetched
2026-11-25) and was not measured against the Copilot CLI.

`CLAUDE_CONFIG_DIR` relocating `.claude.json` is measured, not inferred: with
the variable set, `claude mcp list` returned a server declared in
`$DIR/.claude.json` and stopped returning those in `~/.claude.json`, so the
variable substitutes rather than adding a search root.

**Ceiling, unfixed by design.** Hanger reads only its own process environment.
Launched from Finder it inherits launchd's, not the user's shell, so a
variable exported in `~/.zshrc` is invisible and the un-relocated path is
scanned. Reading shell init files to reconstruct the environment is guesswork
with its own failure modes and was not attempted.

**Not covered:** `GEMINI_CLI_SYSTEM_SETTINGS_PATH`, which relocates a
system-absolute path rather than a home-relative one and needs a different
mechanism; and `XDG_CONFIG_HOME`, which affects the Linux layout this
macOS-only app does not ship.

**A relocation made after an asset was persisted leaves a stale row.** Once a
variable is set, a persisted asset row still keyed to its pre-relocation
config path no longer matches anything in `matching_sources`, and resolution
falls back to `read_swept`'s extension guess. A `User`-tier `.claude.json`
server survives that fallback by accident — the guess and `ClaudeJson`'s
`User`-tier both read the top-level `mcpServers` key — while a `Local`-tier
one does not, and renders as failed until the next scan re-persists it at the
new path (self-heals; not a lasting defect). Separately, `relocated()` takes
the environment value verbatim: a trailing slash or a relative path reaches
the UI unnormalised.

## No help surface, and one homeless sentence waiting for it

Recorded 2026-08-28. Hanger has no help, about or terms screen. The rail's
gear opens "Hanger Settings & Maintenance" (`App.tsx`, the settings modal),
which is an export/import dialog for the local store — not a place for
explanatory text about how the harness behaves.

This surfaced when the Contents card's "Only SKILL.md is read into context"
line was removed from the inspector (Karthik's ruling, 2026-08-28: it is a
fact about the harness, not about the asset on screen, so the panel was
restating it on every asset opened). The fact itself now lives in
`docs/harness.md` under the conventions the code encodes, which is the right
home for the model but reaches no user of the app.

Whoever builds the help surface: that sentence is the first thing that
belongs in it, and it is unlikely to be the only one. The Context ledger's
own caveat — "Token figures are bytes divided by four. Every engine
tokenises differently, so treat them as a size, not a count."
(`AssetDetail.tsx`, `CONTEXT_NOTE`) — is the same shape, currently behind an
`InfoPopover` on every asset, and would move there too.

Deliberately not built as part of the provenance work: a help screen is
product work with its own naming and copy decisions under `ui-copy.md`, not
somewhere to tuck a line that had nowhere else to go.

## Windows and Linux: never established, not guessed

`tauri.conf.json` sets `"targets": "all"` while the app ships macOS only, and
nobody has ruled on whether other platforms are intended. What actually assumes
macOS today, and what a second platform would need, is written down in
`docs/platforms.md`. The `targets` tension is not: the config claims a breadth
the project has never committed to.

Moved out of `CLAUDE.md`'s Gaps section on 2026-08-30 — an open question is
roadmap material, not something every session needs in its context window.

## Scan speed: two store changes left on the shelf

Recorded 2026-11-25, at the end of Phase B of
[docs/plans/2026-11-25-context-control-finish.md](plans/2026-11-25-context-control-finish.md)
(decision P6: build only the low-risk fixes). B2–B4 are kept and measured in
[docs/perf-ledger.md](perf-ledger.md). These two are not built.

**What a scan costs now.** On the bench fixture (7 targets, 549 assets), a
warm Rescan in release reads 233 / 235 / 241 ms wall, 208 ms CPU (B3 row),
down from 1522 / 1596 / 1672 ms in the baseline. A Rescan with a server panel
opening beside it reads 228 / 257 / 275 ms (B4 row), where it used to roughly
double. `index_inventory` is 10–17 ms of a scan (baseline row). Wall is close
to CPU in every row, so the scan is mostly CPU. The gap between median wall
and median CPU is about 27 ms warm and 37 ms cold in release, and that gap is
the most that lock waits and commits could add up to on this fixture. Neither
change below can save more than that here. **What no row has yet is a Rescan
of the real store** (Rescan to `scan://complete`, decision P11): B1 to B4 all
deferred it. The figures in the ledger's open finding (~70% CPU, 31 of ~2000
sampled stacks in SQLite's busy handler) were taken before B2, when every
upsert opened its own connection and a server panel ran a second writing
scan. Neither is true now.

**What decides.** Take the real-store Rescan figure, debug and release, and a
3 s `sample` of the Rust process during it. Build one of these only if wall
is well above CPU there, or the sample still shows busy-handler or commit
stacks. If the real Rescan is CPU-bound like the fixture, neither change is
needed.

- **Batch the scan's writes into short `IMMEDIATE` transactions.** Today
  every statement on the scan's one connection (`scanner.rs` → `ScanStore`)
  commits on its own, so a scan takes and releases the write lock once per
  statement. Batching would mean one commit per N rows instead. The risks:
  - *Rollback on drop at early returns.* A rusqlite `Transaction` rolls
    back when dropped. The scan returns early on cancellation (the
    `cancellation_token` checks in `scanner.rs`) and on every `?`, and
    `scanner_tests::test_pass_2_cancellation_preserves_pass_1_rows` pins
    that rows written before a cancellation persist. Each batch must commit
    before every early return, or the cancelled scan's work vanishes.
  - *Most other writers wait 5 s.* Preference writes, link and unlink,
    deploy checksums and the probe cache (`put_probe_result`) write through
    `PreferencesStore::connect` with rusqlite's default 5 s busy timeout. The
    writers that set 30 s are `search.rs` → `index_connection`, the usage
    writer (`usage/store.rs` → `open_writer`, for counting sweeps and Clear),
    `preferences.rs` → `import_store` and the skill switch
    (`skill_switch/ops.rs` → `open_store`). A transaction held for a whole
    pass makes any of these writers wait it out, or fail at its timeout, and a
    pass on the real store has not been measured. That is why the batches
    must be short, bounded by row count, not by pass.
  - *The invariant's wording.* `.claude/rules/invariants.md`'s `asset_search`
    paragraph says what holds the write lock, and today that is the scan's
    many single-statement commits. Long-held locks would change that
    sentence and the 30 s timeout's reason in `search.rs` →
    `index_connection`, in the same commit.
- **WAL (`PRAGMA journal_mode = WAL`).** Readers would stop blocking the
  writer and the writer would stop blocking readers. The risks:
  - *`import_store` is not one of them.* It rewrites its three tables on the
    live store in one `BEGIN IMMEDIATE` transaction (`preferences.rs` →
    `import_store`), with no file copy or rename, so WAL asks for no
    checkpoint or backup step there.
  - *The mode is persistent.* `journal_mode = WAL` is stored in the database
    file, so turning it on is a one-way change for every existing install,
    and it would be a `user_version` migration in `init_db`
    (`invariants.md`).
  - *The invariant's wording.* The `asset_search` paragraph opens "The store
    runs a rollback journal", and its reason for `BEGIN IMMEDIATE` is the
    rollback journal's SHARED-to-RESERVED upgrade. Under WAL the rule still
    holds: a `Deferred` transaction that read, then writes after another
    connection committed, gets `SQLITE_BUSY_SNAPSHOT` without the busy
    handler running. But that paragraph and the comments in `search.rs` would
    need rewriting to give the new reason.

## Antigravity CLI: what the first cut does not read

Recorded 2026-11-27 by [the Antigravity engine plan](plans/2026-11-27-antigravity-engine.md), which split "Gemini / Antigravity" into Gemini CLI (`~/.gemini`) and Antigravity CLI (`~/.gemini/config`). Left out of that change, each a later row or a later model change:

- **Reach across the two engines' roots.** The vendor docs say Antigravity reads `~/.gemini/GEMINI.md` and `~/.gemini/skills`, which Gemini CLI owns. `annotations.rs` → `engine_reach` lets only the owning engine reach an asset in an engine root, so those read as not reached by Antigravity CLI. Karthik's ruling (Q8 of the plan): a known limit, fixed by one model change for every engine pair, the same open question as Cursor and Cline reading Claude Code's folders (`docs/plans/2026-11-27-harness-model-layer-research.md`, section 3).
- **Plugins under `~/.gemini/config/plugins/`.** Only their `agents/` folders are walked. Their skills, rules and `mcp_config.json` are not: on this machine, 7 plugins, 7 with `skills/`, 1 with `rules/`, 1 with `mcp_config.json` (listed 2026-11-27).
- **`~/.gemini/config/rules/*.md`.** The `rules` field on the row is metadata; no code walks it. None exist on this machine.
- **`~/.gemini/antigravity-cli/skills/`.** A CLI-only skills folder in the vendor docs. Absent on this machine.
- **The workspace `<repo>/.agents/mcp_config.json`.** Vendor docs only, and `agy mcp list` did not show it when measured, so it is no `SOURCES` row and Antigravity's switch is Global only.
- **`mcp/observe.rs` → `host_for_process_name`.** No match for `agy`, whose process name was not measured, so a running Antigravity server is not attributed to it.
- **An entry whose `disabled` is not a boolean.** `agy mcp list` drops it from the list altogether (`"disabled": "true"`, `str` in the plan's Evidence). Hanger's `edit::read_flag` reads such a flag as absent, so `mcp/switch/context.rs` lists the server as on with a switch, and the switch then refuses with `FLAG_IS_NOT_A_BOOLEAN` (`mcp/switch/edit.rs`): on screen with a switch that fails, while `agy` hides it. (The plan's Evidence expected `FileUnparseable` here; that reason is not reached for a non-boolean flag.)
- **Deploying an Antigravity skill to a repository refuses**, "Antigravity CLI declares no project directory to deploy into" (`lib.rs` → `resolve_target_path`): its workspace is the shared `.agents/`. Before the split the same skill deployed to `<repo>/.gemini/`, where neither engine reads it.

## Profiles (slice 4): named sets of on/off states

Ruled by Karthik on 2026-11-25 (Q16 of `docs/plans/2026-11-25-t3-code-review.md`). A profile is a named set of on/off states, applied through the MCP switch Hanger already has, so it reuses its receipts and Undo and touches nothing but on/off. Not a separate config folder per profile: that splits sign-in and conversation state, the cost T3 Code documents for its per-instance `CLAUDE_CONFIG_DIR`.

## The gateway shim (slice 6)

Recorded 2026-11-28 by [the slice-6 plan](plans/2026-11-28-slice6-spike-applies-plan.md), Task 11. Answer 12 of the design ([harness-design](plans/2026-11-28-harness-design.md)): the shim is built only if Claude Code and at least one other engine drop a removed tool mid-session. The `list_changed` spike measured that on 2026-11-28 ([the engine matrix](plans/2026-11-24-context-control-engine-matrix.md), "When a change applies — observed"; logs in `docs/spikes/list-changed/runs/`).

- **The bar is met.** Claude Code (default mode, which Karthik's round 51 ruling made the deciding one) and Antigravity CLI both drop a removed tool: no `tools/call` reached the server after the list shrank. The counter-case is Codex, which called `spike_beta` after the server stopped offering it (`offered: false`, `codex-0.172.0.jsonl`, 13:30:10.811). Gemini CLI was not measured because it needed a sign-in.
- **What the bar rests on.** The legacy `notifications/tools/list_changed` path only: no engine used the 2026-07-28 subscription route, so how an engine treats a server speaking that revision is not measured.
- **What is not decided.** Nothing is built. The research's open questions 2 to 4 are still open: the shape (a shim per server, or one aggregator), who opts in (per engine and off by default, or every switchable server), and whether remote servers stay on config writes. The research picked a per-server shim, per-engine opt-in and config writes for remote servers; none of that is ruled. The work is about nine tasks, with a naming brief for the user-facing noun ("gateway" is internal), layout options for the opt-in and Karthik's go-ahead for the first real install write ([research](plans/research/2026-11-28-slice6-gateway.md) §7 and §8).
- **What the spike changes in the meantime.** `EngineContext.applies` now says when a Hanger switch reaches each engine: `next_session` for Claude Code and Codex, `next_turn` for Antigravity CLI, nothing for Gemini CLI. The overview card shows one line for it, under the kinds rows. Tasks 8 and 9 of the plan shipped; Task 10's code is in and its screenshot is owed to Karthik, so it is not closed.
- **What would reopen the question for Gemini CLI.** A sign-in for the spike, then the same protocol.

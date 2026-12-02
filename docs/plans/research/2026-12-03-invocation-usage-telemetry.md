# Invocation counts for skills, MCP servers and subagents (research, 2026-12-03)

Web sources were fetched on 2026-12-03. Tags: **[doc]** official docs, **[src]** vendor source, **[spec]**, **[measured]** this machine. Pages show no date unless one is given. Claude Code docs describe versions up to at least 2.1.331; installed here: Claude Code 2.1.333, codex-cli 0.172.0, Gemini CLI 0.71.1.

> The skill and MCP server names measured on the owner's machine are replaced with placeholders in this copy (`docs/` is tracked in a public repo). Counts are unchanged.

## 1. Answer first

1. Count from the engines' own session files, parsed in Rust, keeping only engine, call id, timestamp and names. No config writes.
2. Backfill once in the background (7.9 GB here; a single-threaded Python pass took 15.5 s on a warm cache), then tail by (inode, byte offset) from a recursive `notify` watch plus a periodic stat sweep.
3. Dedupe on (engine, call id) and read only `type:"assistant"` lines; counting every `tool_use` block overstates calls by 57%.
4. Persist the counts in Hanger's store: Claude Code deletes transcripts after 30 days by default, and calls its format internal, so ship a drift detector.
5. Scope v1 to Claude Code (skills, typed `/skill`, MCP, subagents) and Codex (MCP). Hooks and OpenTelemetry stay optional later layers.

Confirmed: Hanger has no invocation counter (grepping `src/` and `src-tauri/src` for `invocation|call_count|usage_event` finds only the `disable-model-invocation` frontmatter key). It has a process observer (`mcp/observe.rs`) and a tool-description token cost (`mcp/probe.rs` → `tool_cost`).

## 2. Options

| Source × engine | Latency | Accuracy | Cost | Setup / config write | Privacy exposure | Verdict; what breaks silently |
|---|---|---|---|---|---|---|
| Claude Code transcripts | async write, may lag; end to end not measured | all local calls, if deduped; typed `/skill` needs a second rule | measured below, small | none | files hold everything, incl. secrets; Hanger keeps names | **Primary.** Format change; deletion sweep; persistence switched off |
| Claude Code hooks | at call time | complete only while installed; `/skill` needs `UserPromptExpansion` | process per call (command) or loopback POST | writes user `settings.json` | hook receives full tool input and output | Opt-in later. Removed or managed-blocked hooks; Hanger closed = lost |
| Claude Code OTel | logs flush every 5 s, metrics 60 s | `skill_activated` covers model and typed | local receiver | env in user or managed settings | real names need `OTEL_LOG_TOOL_DETAILS=1`, which also sends Bash commands and tool inputs; `user.email` | No for v1. Takes over any existing collector; app closed = gap |
| Claude Code `/usage`, `/skill-doctor`, `~/.claude.json` | manual / unknown | percentages, or an undocumented lifetime counter | none | none | low | Not a source. Counter does not reconcile (section 4) |
| Codex rollouts | on write; not measured | MCP yes; no skill record seen | tiny here | none | full conversation | **MCP in v1.** Cold files may be `.zst`; format not promised |
| Codex hooks | at call time | MCP and `spawn_agent`; hosted tools missed | as above | `hooks.json`, user must trust | tool input and output | Later. Untrusted hook does not run |
| Codex OTel | exporter batch | includes `codex.skill_invocation` | local receiver | `[otel]` in `config.toml` | `tool_result` log carries arguments and output | Only route found to Codex skills |
| Codex `notify` | per turn | no tool calls (only `agent-turn-complete`) | small | `config.toml` | turn text | No |
| Gemini CLI telemetry to a local file | exporter batch | tool and MCP; agents by name | tail one file | settings edit | `logPrompts` defaults **true**; `function_args` | Later, if wanted |
| Gemini / Antigravity / Cursor / Cline / OpenCode hooks | at call time | per engine, section 3 | per call | per-engine file or plugin | tool input | Later, one adapter each |
| MCP proxy (any host) | real time | MCP only; no skills, subagents or unwrapped servers | a process or listener per server | rewrites every host config | sees all arguments, results, auth headers | No. Proxy fault = server fault; host rewrites drop the wrapper |
| In-app OTLP receiver | seconds | as each engine's OTel | idle listener | per engine | as above | Layer iii only |
| FSEvents / `notify` | your chosen latency | a trigger, not a source | negligible | none | paths only | **Use as trigger.** Dropped or coalesced events; sweep covers |
| Endpoint Security | real time | files and processes, not tool names | system extension | Apple-granted entitlement | very high | Ruled out |
| Process-table polling (`observe.rs`) | poll interval | shows servers running, never calls | existing | none | argv, redacted | Not a counter |

## 3. Per-engine facts

### Claude Code

Transcripts
- `~/.claude/projects/<project>/<session-id>.jsonl`; "The entry format is internal to Claude Code and changes between versions, so scripts that parse these files directly can break on any release." [doc] https://code.claude.com/docs/en/sessions
- `cleanupPeriodDays` default 30, minimum 1. Desktop/Cowork transcripts are kept at any age except in listed cases. [doc] https://code.claude.com/docs/en/settings-reference , https://code.claude.com/docs/en/claude-directory
- Subagents: `<project>/<session>/subagents/agent-<id>.jsonl`, removed with the parent. Set-aside copies `*.orphaned-*.jsonl` and `*.jsonl.superseded-*` also exist (none here). Same `claude-directory` page; `$CLAUDE_CONFIG_DIR` moves the root.
- `CLAUDE_CODE_SKIP_PROMPT_HISTORY` and `claude -p --no-session-persistence` write no transcript. [doc] sessions page.
- Observed shapes [measured]: skill `{"type":"tool_use","name":"Skill","input":{"skill":…}}`; MCP `mcp__<server>__<tool>`; subagent `name:"Agent"` (1,132; `Task` 0), whose input field is `subagent_type` per the hooks page. A typed `/skill` is a user line opening with a `<command-name>` tag and produced no `Skill` call in any of 100 cases (same session and name, 60 s window). The tag is observed, not documented.

Hooks [doc] https://code.claude.com/docs/en/hooks
- Input: `session_id`, `prompt_id`, `transcript_path`, `cwd`, `hook_event_name`; `agent_id`, `agent_type` inside subagents; tool events add `tool_name`, `tool_input`, `tool_use_id`; `PostToolUse` adds `tool_response`, `duration_ms`; MCP calls add `mcp_server{name,source}`.
- Matchers with other than word characters are unanchored regex: `^(Skill|Agent)$|^mcp__`. `mcp__server` alone matches nothing; it needs `.*`.
- "typing `/skillname` directly bypasses `PreToolUse`. `UserPromptExpansion` fires on that direct path" (`command_name`, `command_source`). `SubagentStart`/`SubagentStop` carry `agent_type`, `agent_id`. `PostToolUse` is success only (managed hooks also get some failures); `PostToolUseFailure` covers the rest.
- Types: command, http, mcp_tool, prompt, agent. Default timeout 600 s for command and http (30 s on `UserPromptSubmit`, 1.5 s budget on `SessionEnd`). `async: true` is command-only; each run is a new process, and `-p` kills those still running at exit. An HTTP hook's refused connection or non-2xx is a non-blocking error.
- Locations: user, project, local, managed, plugin, skill and subagent frontmatter; entries merge. `allowManagedHooksOnly` blocks user hooks.

OpenTelemetry [doc] https://code.claude.com/docs/en/monitoring-usage
- `CLAUDE_CODE_ENABLE_TELEMETRY=1`, `OTEL_LOGS_EXPORTER=otlp`, `OTEL_EXPORTER_OTLP_PROTOCOL` (`http/json` accepted), `OTEL_EXPORTER_OTLP_ENDPOINT`. Ignored in project settings.
- `claude_code.tool_result` (`tool_name`, `tool_use_id`, `duration_ms`, `success`; `tool_parameters` with `mcp_server_name`, `mcp_tool_name`, `skill_name`, `subagent_type` only with `OTEL_LOG_TOOL_DETAILS=1`).
- `claude_code.skill_activated`: `skill.name` (`custom_skill` for user skills without the flag), `invocation_trigger` = `user-slash` | `claude-proactive` | `nested-skill`, `skill.source`. No `tool_use_id` listed.
- `claude_code.subagent_completed`: `agent_type` (`custom` without the flag), `total_tool_uses`, `duration_ms`. Cost and token counters carry `agent.name`, `skill.name`, `mcp_server.name` (attribution, not invocation counts).

First-party reports
- `/usage` attributes recent plan usage to skills, subagents, plugins and MCP servers as percentages (paid plans). [doc] https://code.claude.com/docs/en/costs
- `/skill-doctor` (≥2.1.252) shows per-skill cost and use; `/doctor` and `/plugin` flag unused items. [doc] https://code.claude.com/docs/en/skills , https://code.claude.com/docs/en/plugins/measure
- `~/.claude/stats-cache.json`: "Aggregated token and cost counts shown by `/usage`" [doc] claude-directory page. Absent on this machine.

### Codex CLI

Source pinned at `openai/codex@f85a6e05` (2026-12-02); [src] paths are relative to https://raw.githubusercontent.com/openai/codex/f85a6e05eb566baf74cddc8927a79ba0ee789804/ (those without `codex-rs/` sit under it). Newer than the installed 0.172.0.
- Rollouts: `$CODEX_HOME/sessions/YYYY/MM/DD/rollout-<ts>-<id>.jsonl` [src] `codex-rs/rollout/src/recorder.rs`. A worker compresses files older than 7 days to `.jsonl.zst` (`compression.rs`) behind feature `local_thread_store_compression`, default off (`features/src/lib.rs`, `core/src/thread_store_builder.rs`); an app-server `rollout/compress` request starts it without that check (`app-server/src/request_processors/rollout.rs`). 32 of 38 files here are `.zst`.
- MCP: persisted as `item_completed` → `McpToolCall`, or legacy `mcp_tool_call_end` [src] `rollout/src/policy.rs`. Measured: 65 `McpToolCall` items with server and tool names.
- Skills: `codex.skill_invocation` log (`skill.name`, `skill.invocation_type` explicit|implicit) [src] `otel/src/skill_invocation.rs`; counter `codex.skill.injected` [src] `core/src/skills.rs`. Implicit means a shell command read a skill's doc or ran its script (`skills/src/invocation.rs`).
- OTel: `[otel]` in `config.toml`, off by default; events include `codex.tool_decision`, `codex.tool_result`; metric `codex.tool.call{tool,success}`. [doc] https://learn.chatgpt.com/docs/config-file/config-advanced . The `tool_result` log carries `mcp_server`, `call_id`, `arguments`, `output` [src] `otel/src/tool_result.rs`.
- `notify`: "currently only `agent-turn-complete`" [doc] same page.
- Hooks: `hooks.json` or `[hooks]`, user `$CODEX_HOME/hooks.json`; `PreToolUse`/`PostToolUse` with `tool_name`, `tool_use_id`, MCP as `mcp__server__tool`, `spawn_agent` also matches `Agent`; hosted tools not covered; `async` supported; "the transcript format isn't a stable interface". [doc] https://learn.chatgpt.com/docs/hooks

### Gemini CLI, Antigravity and others

- README: free and Google AI Pro/Ultra access "moved to Antigravity CLI … on June 18, 2026"; Gemini CLI remains for Code Assist Standard/Enterprise. [doc] https://raw.githubusercontent.com/google-gemini/gemini-cli/d2d10b90a3213704c77c31b58cbb5669cfdadecd/README.md (2026-12-02; the `docs/…` paths below are under the same base)
- Telemetry: `enabled` false by default, `target` `local`, `outfile` overrides `otlpEndpoint`, `logPrompts` true. `gemini_cli.tool_call` has `function_name`, `function_args`, `tool_type`, `mcp_server_name`; `gemini_cli.agent.start/finish` have `agent_name`. `docs/cli/telemetry.md` never says "skill"; skills load via the `activate_skill` tool (`docs/cli/skills.md`).
- Sessions: `~/.gemini/tmp/<project_hash>/chats/`, kept 30 days by default (`docs/cli/session-management.md`). Hooks `BeforeTool`/`AfterTool` give `tool_name`, `mcp_context`, `transcript_path` (`docs/hooks/reference.md`).
- Antigravity: hooks `PreToolUse`/`PostToolUse` in `~/.gemini/config/hooks.json` or `.agents/hooks.json`; MCP as `call_mcp_tool` (`ServerName`, `ToolName`) or `mcp_<server>_<tool>`; subagents via `invoke_subagent`; `transcriptPath` → `…/brain/<conversationId>/.system_generated/logs/transcript.jsonl`. [doc] https://antigravity.google/docs/hooks
- OpenCode: `ctx.tool.hook("execute.before" | "execute.after")` [doc] https://opencode.ai/docs/build/plugins/server ; `opencode debug paths db` locates a SQLite store [doc] https://opencode.ai/docs/cli/
- Cursor (**lead only**, first-party status not established): https://cursor.com/docs/hooks redirected to https://docs.grok.com/build/agents-window/hooks ("Last updated: November 23, 2026"): `preToolUse`, `beforeMCPExecution`, `afterMCPExecution`, `subagentStart/Stop`, in `.cursor/hooks.json`.
- Cline: SDK plugin hooks `beforeTool`, `afterTool` [doc] https://docs.cline.bot/sdk/plugins

### Cross-engine mechanics

- MCP stdio: the client launches the server as a subprocess and exchanges newline-delimited JSON-RPC, so observing means replacing the launch command. [spec] https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/stdio . Streamable HTTP requires `Mcp-Method` and `Mcp-Name` headers, so a proxy can name a `tools/call` without the body; it still sits on the auth path. [spec] https://modelcontextprotocol.io/specification/2026-07-28/basic/transports/streamable-http
- FSEvents: directory granularity by default, coalesced within a caller-chosen latency; dropped events set `MustScanSubDirs` and require a rescan; start watching before scanning. [doc] https://developer.apple.com/library/archive/documentation/Darwin/Conceptual/FSEvents_ProgGuide/UsingtheFSEventsFramework/UsingtheFSEventsFramework.html , https://developer.apple.com/library/archive/documentation/Darwin/Conceptual/FSEvents_ProgGuide/TechnologyOverview/TechnologyOverview.html . File events need `kFSEventStreamCreateFlagFileEvents`, "significantly more events". [doc] https://developer.apple.com/documentation/coreservices/1455376-fseventstreamcreateflags/kfseventstreamcreateflagfileevents
- `notify` 6.1.1 (already locked; used by `watcher.rs`): warns about network filesystems, FSEvents and unowned files, and missed events on very large trees. [doc] https://docs.rs/notify/6.1.1/notify/ . Debouncing is a separate crate (https://docs.rs/notify-debouncer-full/); a one-second drain of a dirty-path set needs no new dependency.
- Endpoint Security: "You must request this entitlement from Apple." [doc] https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.endpoint-security.client

## 4. Measurements on this machine

Scripts (scratch, may be wiped), in a session scratch directory: `stat_sizes.py`, `bench.py`, `scan.py`, `tail.py`, `codex.py`, `cost.py`, `keys.py`, run as `nice python3 -I <script>`. M3 Max, 14 cores, 36 GB, Python 3.15.2. Files were live, so totals drift slightly between runs.

**Volume**
| | Claude Code | Codex |
|---|---|---|
| Files / bytes on disk | 1,565 / 7.91 GB | 38 / 89 MB (138 MB uncompressed) |
| Split | 313 session 4.38 GB; 1,252 subagent 3.52 GB | 6 `.jsonl`, 32 `.zst` (7 archived) |
| Size p50 / p90 / p99 / max (`sessions`) | 2.1 / 6.8 / 83 / 296 MB | 0.09 / 6.6 / 48 / 48 MB |
| Oldest | mtime 2026-10-13; oldest line 2026-08-30; 91 files untouched >30 d | mtime 2026-07-21 |
| Last 14 days | 4.05 GB by line timestamp (avg 289 MB/day, 76–768) | 6 files, about 1 MB, on 3 days |

By file mtime (whole size of files last touched that day, so not growth): 15 MB to 1,096 MB per day for Claude Code.

**Backfill, 270 MB random sample (45 files, 48,442 lines), warm cache.** Full-size figures in the last column are extrapolations.

| Method | Sample | Rate | 7.9 GB (extrapolated) |
|---|---|---|---|
| Python, parse every line | 0.62 s | 435 MB/s | ~18 s |
| Python, parse only lines containing `"tool_use"` (6,813; same 3,364 ids) | 0.22 s | 1.2 GB/s | ~6.5 s |
| `rg -F -j1` count only, no parse | 0.05 s (coarse timer) | ~5 GB/s | ~1.5 s |
| BSD `grep -F -c` / `grep -oE` MCP names | 1.6 / 2.2 s | 120–170 MB/s | ~47 / ~65 s (warm; the earlier >120 s grep was not reproduced) |

Actual full pass (`scan.py`, prefilter plus a timestamp regex on all 1.42 M lines): 15.5–16.8 s, peak RSS 130 MB. `"tool_use"` lines are 12% of bytes.

**Accuracy traps**
| Trap | Count (all retained) |
|---|---|
| `tool_use` blocks anywhere / on `assistant` lines / unique ids | 123,223 / 90,035 / 78,231 |
| Blocks on `api-request-blob` lines (request records repeating history; no id exists only there) | 33,188 → +42% over unique ids; with the copies below, every-block counting is +57% |
| Ids in 2+ files (extra copies) | 11,794 (11,804) → +15% without id dedupe; MCP +21%, Skill +23% |
| Where copies sit: main↔main / sub↔sub / main↔sub | 7,896 / 3,889 / 9; all keep the timestamp, 9,523 the line uuid, 9,485 the sessionId |
| Repeats within one file, assistant lines | 0 |
| Sidechain lines | 489,470 of 1,415,396, all in `subagents/` files; 52 sessions have such a folder |
| Skill / MCP / Agent calls found only in subagent files | 60 of 702 / 1,755 of 12,344 / 415 of 1,132 |
| Files with a Skill call: main / subagent | 100 / 45 |
| Typed `/skill` vs `Skill` calls, 30 d | 92 vs 599: a tool-only count misses 13% overall, 79% of one skill (skill E) |
| Typed lines unique by line uuid / by (timestamp, name) | 162 / 154 (known skills, 30 d: 100 / 92): copies can carry a new uuid |
| `attributionSkill` on `tool_use` lines (means "active skill") | 23,711, so never count it as an invocation |

`~/.claude.json` has `skillUsage` (155 entries: `usageCount`, `lastUsedAt`; sum 1,682) and `pluginUsage` (46). Against retained transcripts (tool + typed): skill A 250 vs 147, another skill 40 vs 3; 54 entries have no retained call at all; 1 called skill has no entry. It may outlive deleted transcripts; its semantics are unknown.

**Incremental cost** (14 days; lower bounds, since 267,671 lines carry no timestamp): 6,261 active minutes; bytes per active minute p50 300 KB, p95 2.3 MB, max 26 MB; files written per active minute p50 2, p95 6, max 12. Longest line 13.4 MB; 390 lines over 1 MB. A 90 s watch of 2 live files: both grew, same inode, earlier bytes unchanged; reading and prefiltering the 19.8 KB appended took 0.3 ms. Stat of all 1,565 files: 14 ms. At the Python rate a p95 minute costs about 2 ms of parsing, the worst about 21 ms (extrapolated).

**Other costs** (synthetic): spawning `sh` to swallow a hook payload p50 4.9 ms, a bare `python3` 15 ms, refused loopback connect <0.1 ms. SQLite, 100k event rows: insert 0.17 s, ignored re-insert 0.09 s, group-by 5 ms, 15.8 MB. This machine already runs synchronous command hooks with matcher `*` on `PreToolUse` and `PostToolUse`; it sets no OTel variables. Codex has `notify` and two hook events configured, no `[otel]`.

**Last 30 days, de-duplicated by `tool_use` id**

| # | Skill | `Skill` calls | typed | total | MCP server | calls | assistant-line copies | distinct tools |
|--|--|--|--|--|--|--|--|--|
|1|skill A|110|22|132|server A|6,946|6,946|12|
|2|skill B|98|0|98|server B|3,764|6,218|22|
|3|skill C|41|0|41|server C|333|451|2|
|4|skill D|40|0|40|server D|233|256|14|
|5|skill E|5|19|24|server E|184|206|23|
|6|skill F|17|4|21|server F|101|101|8|
|7|skill G|17|2|19|server G|78|78|6|
|8|skill H|15|1|16|server H|36|36|9|
|9|skill I|15|1|16|server I|31|31|10|
|10|skill J|7|8|15|server J|16|17|4|

Totals: 691 skill invocations (599 + 92); 11,761 MCP calls across 17 servers; 1,041 `Agent` calls. MCP spread: server A 110 sessions (busiest 5% of its calls), server B 25 (46%), server F 1 (100%), so show sessions beside calls.

## 5. Recommended architecture

**Layer i, backfill.** After the startup scan, one background thread walks the roots resolved by `agents::engine_base` (so `CLAUDE_CONFIG_DIR` and `CODEX_HOME` apply to usage as they do to inventory). Stream lines; substring prefilter; parse into a struct that declares only the wanted fields. Count `assistant` `tool_use` blocks, and typed commands whose name matches an inventoried skill. Commit per file with its offset, so it resumes.

**Layer ii, tail.** Recursive `notify` watch (new subagent files appear in new folders), drained once a second; stat sweep every 60 s and after sleep. If inode changes or size < offset, reread from 0 (dedupe makes that safe). Advance the offset only past the last newline; cap a buffered line at 32 MB and record a skip. Codex compression: treat `x.jsonl.zst` as the same source as `x.jsonl`; reading it needs a `zstd` crate (not in `Cargo.lock`).

**Layer iii, optional.** Only if seconds of lag prove too slow: an HTTP hook (or async command hook) posting to loopback for `^(Skill|Agent)$|^mcp__` plus `UserPromptExpansion`, written through the existing confirm-and-undo machinery. Merge by `tool_use_id`. OTel only for someone who asks for Codex skill counts.

**Store: migration 9** (`preferences.rs::init_db`; `STORE_VERSION` is 8; the step writes the literal 9; `store_migration_tests.rs` is the truth). `store_read` refuses other versions, so check what older readers (Hanger's MCP server) do after the bump.

```sql
CREATE TABLE usage_source(engine TEXT, path TEXT, inode INTEGER, offset INTEGER,
  size INTEGER, mtime INTEGER, skipped INTEGER DEFAULT 0, PRIMARY KEY(engine, path));
CREATE TABLE usage_event(engine TEXT, call_id TEXT,      -- tool_use id / Codex item id / typed: timestamp+command
  ts INTEGER, kind TEXT,                                 -- skill | mcp | agent
  name TEXT, tool TEXT, trigger TEXT, in_subagent INTEGER,
  PRIMARY KEY(engine, call_id)) WITHOUT ROWID;
CREATE INDEX usage_event_name ON usage_event(kind, name, ts);
CREATE VIEW usage_daily AS SELECT engine, date(ts,'unixepoch','localtime') day, kind, name, tool,
  count(*) calls, max(ts) last_ts FROM usage_event GROUP BY 1,2,3,4,5;
```

Start with the view: 100k rows group in 5 ms. At 13.4k calls per 30 days, a year is about 165k rows and 26 MB (extrapolated). Materialise rollups only if that stops being true. Do not prune events early: a resumed session can replay an old id.

- **Writes:** one `BEGIN IMMEDIATE` per batch with a long busy timeout, as `invariants.md` requires of index writers. Insert-or-ignore.
- **Privacy:** store ids, timestamps and names; `usage_source.path` is the only path. Never message text, arguments or output. Test with canaries planted in every other transcript field. Nothing from these tables enters GA4 or Sentry.
- **Counting:** a backend command returns every figure; no frontend sums (`invariants.md`).
- **Budget:** backfill ≤30 s and ≤150 MB RSS for 8 GB; tail batch ≤25 ms at the worst measured minute; sweep ≤50 ms; zero cost added to the engines in layers i and ii.
- **Show beside the token cost:** per server "calls in 30 days · sessions · tools called of tools advertised · last call", per skill "calls (by model / typed) · last call", per subagent "calls". Always with the window's start date. An unread engine or kind says it is not counted, never 0.
**Failure modes**
- Format drift: flag when appended bytes keep arriving but yield no calls, when `tool_use` appears only in unknown line types, or on parse errors; surface through `DisclosureBanner`. Fixtures must be recorded from a real engine, per version.
- Deleted transcripts: counts survive in the store; days Hanger never ran within the retention window are gone for good. Never delete events because a file vanished (same lesson as reaping).
- Double counting: request blobs, copied history, set-aside files, compressed twins, a second capture layer. Typed commands have no `tool_use_id`: key them on (engine, timestamp, command), not line uuid, and count them from one layer only.
- Name joins: transcripts say `plugin_x_y` or `claude_ai_<connector>`, and a bare skill name does not say which scope's copy ran. Keep unmatched names visible rather than guessing.
- Not local: cloud sessions and other machines never appear.
- Shared machinery: usage is a new dimension; prove the four kinds' asset counts unchanged (`shared-asset-machinery.md`).

## 6. Decisions for the owner

| # | Decision | Recommendation |
|--|--|--|
| D1 | Parse a format the vendor calls internal? | Yes, labelled best effort, with the drift check. The supported routes need config writes and miss history |
| D2 | Count typed `/skill`? | Yes, shown separately from model calls |
| D3 | Count attempts, or successes only? | Attempts (every recorded call); add failure status later |
| D4 | Default on? | Off until switched on once, with one sentence saying transcripts are read and only names are kept |
| D5 | Keep history after the engine deletes it? | Yes, with "Clear usage history"; do not change `cleanupPeriodDays` |
| D6 | Hooks or OTel in v1? | No |
| D7 | Use `skillUsage`? | No: undocumented and unreconciled |
| D8 | Codex in v1? | MCP only; skills "not counted". Without `zstd` a backfill sees 6 of 38 files here; a live tail still catches new ones before the 7-day compression age. Add it if history matters |
| D9 | Per-subagent-type counts? | Yes, reading `subagent_type` or the line's `attributionAgent`; this research counted calls only |
| D10 | Commit the name tables in section 4? | Decided 2026-12-03: names replaced with placeholders before committing; labels for the new UI still need a naming brief |

## 7. Unverified / not checked

- Meaning, update rules and stability of `skillUsage`/`pluginUsage` (no fetched page mentions `skillUsage`).
- Cold-cache backfill, Rust parser speed, call-to-line latency, and append-only behaviour across compaction or resume beyond the 90 s watch.
- The rule mapping transcript server and skill names to Hanger's registrations.
- Whether the typed-command tag also covers skills invoked through `-p` or the SDK; a typed command sharing a built-in's name may be misattributed.
- Subagent types per call (not extracted here).
- Codex: what compressed the files here (lead: the ungated `rollout/compress` request, and `~/.codex/app-server-daemon` exists; not traced); whether 0.172.0 emits what `main` does; `codex.skill_invocation` is in source but not in the fetched docs' event list.
- Gemini session file format (no chat files here) and the argument key naming the skill in `activate_skill`.
- Antigravity transcript schema and any skill event; OpenCode database schema; Cursor's docs redirect (why it lands on that domain).
- OTLP retry behaviour while the receiver is down; MCP names in OTel `tool_name` without the details flag.

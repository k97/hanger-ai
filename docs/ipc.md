# Hanger IPC Contract

This document specifies the Tauri IPC command signatures, payload schemas, and response formats for Hanger v1.

---

## 1. link_directory

Links a new root directory containing AI-agent assets to the Hanger preferences store.

- **Command Name:** `link_directory`
- **Arguments:**
  - `path`: `string` (absolute directory path to target)
- **Response:** `null` (success) or `string` (sanitised error message)

### Request Example
```json
{
  "path": "~/Projects/demo-project"
}
```

---

## 2. unlink_directory

Removes a linked directory path from the Hanger preferences store.

- **Command Name:** `unlink_directory`
- **Arguments:**
  - `path`: `string` (absolute directory path to unlink)
- **Response:** `null` (success) or `string` (sanitised error message)

### Request Example
```json
{
  "path": "~/Projects/demo-project"
}
```

---

## 3. get_linked_directories

Retrieves all directories currently registered in the database.

- **Command Name:** `get_linked_directories`
- **Arguments:** None
- **Response:** `string[]` (array of linked directory paths) or `string` (sanitised error message)

### Response Example
```json
[
  "~/Projects/demo-project",
  "~/Projects/another-project"
]
```

---

## 4. run_scan

Runs an inventory scan on all linked directories, returning aggregated Skills, Agents, Tools, and Rules.

- **Command Name:** `run_scan`
- **Arguments:** None
- **Response:** `Inventory` or `string` (sanitised error message)

### Response Example
```json
{
  "skills": [
    {
      "id": "~/Projects/demo-project/.agents/skills/design-tokens/SKILL.md",
      "name": "design-tokens",
      "description": "Standardised design tokens mapping for the Bluesky system.",
      "version": "1.0.0",
      "path": "~/Projects/demo-project/.agents/skills/design-tokens/SKILL.md",
      "source_origin": null
    }
  ],
  "agents": [
    {
      "id": "claude-desktop",
      "name": "Claude Desktop",
      "config_path": "~/.config/claude"
    }
  ],
  "tools": [
    {
      "id": "~/.config/claude/claude_desktop_config.json-weather-mcp",
      "name": "weather-mcp",
      "command": "node weather-server.js",
      "config_path": "~/.config/claude/claude_desktop_config.json"
    }
  ],
  "rules": [
    {
      "id": "~/Projects/demo-project/CLAUDE.md",
      "name": "CLAUDE.md",
      "path": "~/Projects/demo-project/CLAUDE.md",
      "content": "# CLAUDE.md Instructions"
    }
  ]
}
```

---

## 5. deploy_asset

Deploys a source asset to a target path using either a symlink or file copy, executing the transactional-write sequence behind the scenes.

- **Command Name:** `deploy_asset`
- **Arguments:**
  - `sourcePath`: `string` (absolute path of the asset source)
  - `targetPath`: `string` (absolute destination path)
  - `deployType`: `"symlink"` | `"copy"`
- **Response:** `null` (success) or `string` (sanitised error message)

### Request Example
```json
{
  "sourcePath": "~/Projects/src-project/CLAUDE.md",
  "targetPath": "~/Projects/dst-project/CLAUDE.md",
  "deployType": "copy"
}
```

---

## 6. get_preference / set_preference

Gets or sets general key-value settings in the local preferences store.

- **Command Name:** `get_preference` / `set_preference`
- **Arguments (get_preference):**
  - `key`: `string`
- **Arguments (set_preference):**
  - `key`: `string`
  - `value`: `string`
- **Response (get_preference):** `string | null`
- **Response (set_preference):** `null`

---

## 7. export_preferences / import_preferences

Exports asset classifications, rules target memory and deploy checksums as a JSON file, or imports such a file. An import replaces those three tables on the live store in one transaction and leaves the rest of the store as it is. The import runs off the main thread and waits up to 30 s for another writer's lock.

- **Command Name:** `export_preferences` / `import_preferences`
- **Arguments (export_preferences):**
  - `targetPath`: `string` (destination file path)
- **Arguments (import_preferences):**
  - `sourcePath`: `string` (source backup file path to import)
- **Response:** `null` (success) or `string` (sanitised error message)

---

## 8. check_deploy_target

Performs pre-flight checks on a target project workspace path before deploying an asset.

- **Command Name:** `check_deploy_target`
- **Arguments:**
  - `sourcePath`: `string` (absolute path of the asset source)
  - `targetProjectPath`: `string` (absolute path of the destination project root)
- **Response:** `PreflightResult`
  - `target_exists`: `boolean`
  - `collision`: `boolean`
  - `has_permissions`: `boolean`
  - `warning`: `string | null` (e.g., `"handled in Rules deploy"`)

---

## 9. execute_deploy

Deploys a source asset to a target project workspace using either a symlink or file copy. If a copy is executed, the checksum of the deployed asset is recorded to support drift detection on subsequent scans.

- **Command Name:** `execute_deploy`
- **Arguments:**
  - `sourcePath`: `string` (absolute path of the asset source)
  - `targetProjectPath`: `string` (absolute path of the destination project root)
  - `deployType`: `"symlink"` | `"copy"`
- **Response:** `null` (success) or `string` (sanitised error message)

> [!NOTE]
> Symlink deployments point directly to the source target and bypass drift tracking. Thus, symlink deployments skip checksum logging in the database, whereas hard copy deployments calculate and record the `blake3` checksum.

---

## 10. get_rule_sections

Parses a source rule file and target rule file into heading-demarcated blocks.

- **Command Name:** `get_rule_sections`
- **Arguments:**
  - `sourcePath`: `string` (absolute path of the source rule)
  - `targetPath`: `string` (absolute path of the target rule)
- **Response:** `ParsedRuleMergeData`
  - `source_sections`: `RuleSection[]`
  - `target_sections`: `RuleSection[]`

### RuleSection Schema
- `heading`: `string | null`
- `heading_level`: `number`
- `content`: `string`

---

## 11. execute_deploy_merged_rule

Writes a custom compiled merged rule payload to the target rule file path using the transactional backup-temp-validate-replace sequence.

- **Command Name:** `execute_deploy_merged_rule`
- **Arguments:**
  - `targetPath`: `string` (absolute target file path to write to)
  - `mergedContent`: `string` (complete concatenated merged file text)
- **Response:** `null` (success) or `string` (sanitised error message)

---

## 12. get_rules_target_memory

Retrieves the previously selected target file mapping for a rule family and destination project if recorded in the preferences database.

- **Command Name:** `get_rules_target_memory`
- **Arguments:**
  - `projectPath`: `string` (target project root path)
  - `rulePath`: `string` (rule family filename, e.g., `"AGENTS.md"`)
- **Response:** `string | null` (remembered target file path, or `null` if unmapped)

---

## 13. set_rules_target_memory

Records the chosen target file mapping for a rule family and destination project.

- **Command Name:** `set_rules_target_memory`
- **Arguments:**
  - `projectPath`: `string` (target project root path)
  - `rulePath`: `string` (rule family filename, e.g., `"AGENTS.md"`)
  - `targetFile`: `string` (selected target file path)
- **Response:** `null` (success) or `string` (sanitised error message)

---

## 14. clear_rules_target_memory

Removes any remembered target file mapping for a rule family and project.

- **Command Name:** `clear_rules_target_memory`
- **Arguments:**
  - `projectPath`: `string` (target project root path)
  - `rulePath`: `string` (rule family filename, e.g., `"AGENTS.md"`)
- **Response:** `null` (success) or `string` (sanitised error message)

---

## 15. get_engine_context

Returns one engine's MCP servers: which are switched on, which Hanger can switch, and what the switched-on ones cost by the probe cache's estimate. Reads config files and the probe cache. Starts no server: one nobody has asked yet comes back with `estimated_tokens` and `tool_count` both `null`.

- **Command Name:** `get_engine_context`
- **Arguments:**
  - `engineId`: `string` (a host id from `mcp/registry.rs` → `HOSTS`, such as `"codex"`)
  - `project`: `string | null` (optional; a linked repository's path exactly as `get_linked_directories` gives it. The context is then that repository's, and its items have the same shape)
- **Response:** `EngineContext`. An id that is no host's gives a context with no items. With a `project` that is not a linked repository the error is `"not_found"`; otherwise this command does not fail.

### EngineContext Schema
- `engine_id`: `string`
- `engine_key`: `string | null` (the key the asset annotations use for this engine, `"claude_code"` for `"claude-code"`; the webview matches an annotation's `engine_key` against it exactly. `null` for an id that is no host's)
- `engine_name`: `string` (the registry's display name)
- `applies`: `string | null` (when a switch takes effect: `next_turn`, `after_reload` or `next_session`, as observed per engine; `null` for any engine not measured (Gemini, for one) and in a project context)
- `switches_by_name`: `boolean` (the engine is switched by server name alone, so one switch covers every server it declares under that name; `true` for Gemini CLI today)
- `items`: `ContextItem[]`
- `on_count`: `number`
- `off_count`: `number`
- `measured_on_count`: `number` (items that are on and measured)
- `on_tokens_measured`: `number` (the estimates of those items, with a launch the engine declares twice counted once)
- `with_skills?`: `{ tokens: number, at_most: boolean }` (the headline's figure where the engine has a skills estimate: `on_tokens_measured` plus Claude Code's skill-listing estimate, summed in Rust; `at_most` when that estimate is the uncapped upper bound. Absent for every other engine, in a project context, and when the estimate is unknown; `on_tokens_measured` is never changed by it)

### ContextItem Schema
- `key`: `string` (what `set_mcp_server_enabled` takes: the registration's key, or `"stash:<id>"` for a Claude Code server Hanger is keeping while it is off)
- `name`: `string`
- `tier`: `"global"` | `"user"` | `"project"`
- `config_path`: `string` (sanitised; empty for a kept server, which is declared in no file)
- `state`: `"on"` | `"off"`
- `read_only`: `null` (Hanger can switch it) or one of `"engine_not_confirmed"`, `"per_project_comes_next"`, `"switches_by_name_everywhere"`, `"managed_by_plugin"`, `"managed_by_policy"`, `"runs_on_vendor_servers"`, `"file_unparseable"`, or, in a project's context, one of `"no_per_project_switch"`, `"off_everywhere"`, `"not_opened_here_yet"`, `"needs_trust"`, `"repo_file_tracked"`
- `estimated_tokens`: `number | null`
- `tool_count`: `number | null` (`null` exactly when `estimated_tokens` is)

An item holds no command, argument, address or env variable.

### Response Example
```json
{
  "engine_id": "codex",
  "engine_key": "codex",
  "engine_name": "Codex",
  "applies": "next_session",
  "switches_by_name": false,
  "items": [
    {
      "key": "/Users/demo/.codex/config.toml:alpha",
      "name": "alpha",
      "tier": "global",
      "config_path": "~/.codex/config.toml",
      "state": "on",
      "read_only": null,
      "estimated_tokens": 120,
      "tool_count": 4
    },
    {
      "key": "/Users/demo/.codex/config.toml:beta",
      "name": "beta",
      "tier": "global",
      "config_path": "~/.codex/config.toml",
      "state": "off",
      "read_only": null,
      "estimated_tokens": null,
      "tool_count": null
    }
  ],
  "on_count": 1,
  "off_count": 1,
  "measured_on_count": 1,
  "on_tokens_measured": 120
}
```

---

## 16. set_mcp_server_enabled

Switches one MCP server off or on for one engine, where it is declared. How depends on the engine (`mcp/registry.rs` → `SWITCHES`): a flag in the server's own entry (Codex), an entry in the engine's state file (Gemini CLI), or the engine's own command, with Hanger keeping the server's entry while it is off (Claude Code, user scope).

- **Command Name:** `set_mcp_server_enabled`
- **Arguments:**
  - `engineId`: `string`
  - `key`: `string` (a `ContextItem.key` from that engine's context)
  - `enabled`: `boolean`
  - `project`: `string | null` (optional; a linked repository's path. The switch is then for that repository, `key` must be an item of its context, and the reply's `context` is that repository's. A path that is not a linked repository is `"not_found"`. Every item in a project's context is refused as `read_only` until its engine has a per-project switch)
- **Response:** `SwitchReply` or `string` (a failure code, below)

The key is not a path and is not trusted. It is accepted only if it is still the key of an item in that engine's context (that project's, when `project` is given), and that item has `read_only: null`. No path from the webview is opened.

### SwitchReply Schema
- `context`: `EngineContext` (built after the switch)
- `receipt_id`: `string | null` (what `undo_mcp_switch` takes; `null` when the server was already as asked and nothing was changed)
- `undoable`: `boolean` (`true` exactly when `receipt_id` is a string)

### Failure Codes
The error is one of these strings and nothing else. It carries no path, no text from a file and nothing a command printed.

| Code | Meaning |
|---|---|
| `not_found` | The key names no server Hanger found, or the server is gone from its file. |
| `wrong_engine` | The key is another engine's. |
| `read_only` | Hanger shows this server and does not switch it. Also: a kept server asked to be off. |
| `unparseable` | The file that would be changed cannot be read or does not parse. |
| `changed_since_read` | The file is not as Hanger read it. Nothing was written. |
| `write_failed` | The change, or the copy kept before it, could not be written. |
| `not_verified` | What Hanger read back does not confirm the change. It may or may not have been made. |
| `would_not_come_back` | Claude Code would not hand this server back unchanged, so it was not removed. |
| `cli_not_found` | No `claude` is on the search path. |
| `cli_failed` | Claude Code's command did not make the change. |
| `already_there` | A server of that name is declared again. Nothing was run. |
| `name_refused` | The server's name cannot be handed to a command. |
| `needs_trust` | A repository add or remove for Codex or Gemini CLI in a repository that engine does not trust: it would not read the file. Nothing was written. |
| `not_undoable` | `undo_mcp_switch` only: the receipt is not one of this engine's, or what it records can no longer be taken back. |

### Request Example
```json
{
  "engineId": "codex",
  "key": "/Users/demo/.codex/config.toml:alpha",
  "enabled": false
}
```

---

## 17. undo_mcp_switch

Takes back one switch. The reply carries a receipt id of its own, which undoes the Undo.

- **Command Name:** `undo_mcp_switch`
- **Arguments:**
  - `engineId`: `string` (the engine the switch was made for)
  - `receiptId`: `string` (the `receipt_id` of a `SwitchReply`)
  - `project`: `string | null` (optional; the repository the switch was made in, as for `set_mcp_server_enabled`. The reply's `context` is then that repository's)
- **Response:** `SwitchReply` or `string` (a failure code from the table under `set_mcp_server_enabled`)

A receipt is honoured only under the engine it was made for, and a file is put back only while it still holds exactly what the switch left. Anything else is `not_undoable`.

### Request Example
```json
{
  "engineId": "codex",
  "receiptId": "file:00000000-0000-4000-8000-000000000001"
}
```

---

## 18. measure_engine_context

Asks each of one engine's switched-on servers what it provides, one at a time, and returns the context with those answers in it. The only one of these four commands that can start a server, and it does so only when called.

- **Command Name:** `measure_engine_context`
- **Arguments:**
  - `engineId`: `string`
- **Response:** `EngineContext`. This command does not fail: a server that is asked and does not answer is measured at zero.

It starts no server that is switched off, none that has a fresh answer in the probe cache, and none that is already running.

---

## 19. get_kept_off_servers

Returns the MCP servers Hanger is keeping while they are switched off for Claude Code. Claude Code is switched off by removing the server from its config, so while it is off the server is declared in no file. It is therefore not a row of `get_mcp_servers` and not in any figure `get_asset_counts` returns, and comes back here instead, with counts of its own. Reads Hanger's stash and the machine's config files. Writes nothing and starts no server.

- **Command Name:** `get_kept_off_servers`
- **Arguments:** None
- **Response:** `KeptOff`. With nothing kept, or no stash folder, the lists are empty and both counts are `0`. This command does not fail.

### KeptOff Schema
- `servers`: `KeptOffServer[]` (newest first)
- `count`: `number` (the number of servers)
- `only_kept_count`: `number` (servers with `also_declared: false`: names the MCP servers list has no row for)

### KeptOffServer Schema
- `key`: `string` (`"stash:<id>"`: what `set_mcp_server_enabled` takes, with `enabled: true`, to switch it back on)
- `name`: `string`
- `engine_id`: `string` (the host switched through Claude Code's own command, `"claude-code"` today)
- `engine_name`: `string` (the registry's display name)
- `transport`: `string` (`"stdio"`, `"unknown"`, or an address without its userinfo or query string)
- `at_ms`: `number` (when it was switched off)
- `also_declared`: `boolean` (some config file on this machine still declares a server of this name, for any engine, outside one project's local scope; names are matched trimmed and nothing else, as the MCP servers list groups them)

A kept server holds no command, argument, env variable or header.

### Response Example
```json
{
  "servers": [
    {
      "key": "stash:00000000-0000-4000-8000-000000000001",
      "name": "beta",
      "engine_id": "claude-code",
      "engine_name": "Claude Code",
      "transport": "stdio",
      "at_ms": 1795566217263,
      "also_declared": false
    }
  ],
  "count": 1,
  "only_kept_count": 1
}
```

---

## 20. get_engine_contexts

Returns every engine's context from one pass over the machine's config files: for each engine, exactly what `get_engine_context` returns for it. The webview primes the overview from the cache on mount, then re-reads this once per scan; it keeps the one copy every surface reads. Reads config files and the probe cache, and starts no server.

- **Command Name:** `get_engine_contexts`
- **Arguments:**
  - `project`: `string | null` (optional; a linked repository's path. The list is then the engines with an item in that repository, from its context)
- **Response:** `EngineContext[]` (the schema under `get_engine_context`). With a `project` that is not a linked repository the error is `"not_found"`; otherwise this command does not fail.

The list holds each engine that has an item: every engine the config files declare a server for, outside one project's local scope, in the order they were found; then Claude Code, if Hanger is keeping a server for it and it declares none. Any other engine's context has no items and is left out.

---

## 21. get_skill_switch

Returns the On/Off switch for one skill in the global store, `~/.agents/skills`, or why it has none. The only skill-switch command that takes a path, because it only reads: metadata, Hanger's store, and nothing else.

- **Command Name:** `get_skill_switch`
- **Arguments:**
  - `skillPath`: `string` (the skill's folder, as the inventory gives it)
- **Response:** `SkillSwitchInfo | null`. `null` for a path that is not in the global store, for the store itself, and for a path where nothing is. This command does not fail.

A path through a folder that resolves to the store, such as `~/.claude/skills/x` where `~/.claude/skills` links to the store, is the store's.

### SkillSwitchInfo Schema
- `key`: `string` (`"skill:<name>"`: what `set_skill_enabled` takes)
- `read_only`: `"inside_another_folder" | "other_volume" | "has_tracked_copies" | null` (why there is no switch; `null` when there is one)

| `read_only` | Meaning |
|---|---|
| `inside_another_folder` | The skill is inside another folder of the store, not at its top. |
| `other_volume` | The store and Hanger's keep are on different disks, so the skill would have to be copied. |
| `has_tracked_copies` | Hanger copied this skill into a project and tracks the copy by its source path. |

---

## 22. set_skill_enabled

Switches a store skill off, or a kept one back on. Off moves the skill's folder into Hanger's keep, `<app data dir>/kept/skills/<uuid>/<name>`, with one rename, and removes the one-by-one links to it after recording each one's exact text. On renames it back to the same path and recreates each link from that text. Nothing is copied and nothing is overwritten (`docs/harness.md`, "Hanger moves skill folders").

- **Command Name:** `set_skill_enabled`
- **Arguments:**
  - `key`: `string` (`"skill:<name>"` with `enabled: false`, or `"kept-skill:<uuid>"` with `enabled: true`)
  - `enabled`: `boolean`
- **Response:** `SkillSwitchReply` or `string` (a failure code, below)

The key is not a path and is not trusted. `skill:<name>` must name a direct child of the store when it is used, and `kept-skill:<uuid>` must name a receipt in the keep that holds that id. A key asked for the state it is already in changes nothing and has `receipt_id: null`.

### SkillSwitchReply Schema
- `name`: `string` (the skill's folder name)
- `receipt_id`: `string | null` (`"kept:<uuid>"` after Off, `"restored:<name>"` after On; what `undo_skill_switch` takes; `null` when nothing changed)
- `undoable`: `boolean` (`true` exactly when `receipt_id` is a string)
- `links_count`: `number` (the links removed, or recorded for putting back)
- `links_not_restored`: `string[]` (links On could not put back because their folder is gone, each path with the home shown as `~`; no folder is made)
- `kept`: `KeptSkills` (the keep after the switch)

### Failure Codes
The error is one of these strings and nothing else. It carries no path and nothing from a file.

| Code | Meaning |
|---|---|
| `not_found` | No skill of that name is in the store, or no kept entry has that id. |
| `read_only` | Hanger shows this skill and does not switch it (`SkillSwitchInfo.read_only`). |
| `name_refused` | The name could reach outside the store, or a path or link text is not UTF-8. |
| `changed_since_read` | A link changed while Hanger was working. Nothing was moved. |
| `already_there` | A skill of that name is in the store again. Nothing was moved. |
| `link_place_taken` | Something other than the link is where a link was. Nothing was moved. |
| `changed_since_kept` | The kept skill is no longer what was kept. Nothing was moved. |
| `other_volume` | The store and the keep are on different disks. |
| `write_failed` | A move, a link or a receipt could not be written. |
| `not_verified` | The skill came back and does not match what was kept. The keep's record stays. |
| `not_undoable` | `undo_skill_switch` only: the receipt is not one Hanger can take back. |

### Request Example
```json
{
  "key": "skill:figma",
  "enabled": false
}
```

---

## 23. undo_skill_switch

Takes back one skill switch. `kept:<uuid>` switches the kept skill back on; `restored:<name>` switches the skill of that name off again, through every check Off makes. The reply carries a receipt id of its own, which undoes the Undo. The backend holds nothing between calls: the receipt is on disk, so an Undo still works after a rescan.

- **Command Name:** `undo_skill_switch`
- **Arguments:**
  - `receiptId`: `string` (the `receipt_id` of a `SkillSwitchReply`)
- **Response:** `SkillSwitchReply` or `string` (a failure code from the table under `set_skill_enabled`). A receipt id of any other shape, or one whose skill is no longer there to take back, is `not_undoable`.

### Request Example
```json
{
  "receiptId": "kept:00000000-0000-4000-8000-000000000001"
}
```

---

## 24. get_kept_skills

Returns the skills Hanger is keeping while they are switched off. A kept skill is not in the store, so it is in no row of the Skills list and in no figure `get_asset_counts` returns; it comes back here instead, with a count of its own. Reads the keep. Writes nothing.

- **Command Name:** `get_kept_skills`
- **Arguments:** None
- **Response:** `KeptSkills`. With nothing kept, or no keep folder, the list is empty and the count is `0`. This command does not fail.

### KeptSkills Schema
- `skills`: `KeptSkill[]` (newest first)
- `count`: `number` (the number of kept skills: the "Switched off" figure)

### KeptSkill Schema
- `key`: `string` (`"kept-skill:<uuid>"`: what `set_skill_enabled` takes, with `enabled: true`)
- `name`: `string`
- `at_ms`: `number` (when it was switched off)
- `links_count`: `number` (the links Hanger removed and will put back)
- `interrupted`: `boolean` (Hanger stopped partway through switching it off or on; switching it on finishes the job)
- `back_in_store`: `boolean` (a skill of that name is in the store again, so switching this one on refuses with `already_there`)

### Response Example
```json
{
  "skills": [
    {
      "key": "kept-skill:00000000-0000-4000-8000-000000000001",
      "name": "figma",
      "at_ms": 1795566217263,
      "links_count": 1,
      "interrupted": false,
      "back_in_store": false
    }
  ],
  "count": 1
}
```

---

## 25. list_mcp_proposals

Returns the changes engines have proposed through Hanger's MCP server and nobody has decided yet, each as Hanger states it, oldest first. A proposal waits ten minutes; after that it reads `expired` and is left out. This read also deletes every proposal file older than a day, whatever it says, so it writes. Starts no server and runs no command.

- **Command Name:** `list_mcp_proposals`
- **Arguments:** None
- **Response:** `PendingProposals`. With nothing waiting, or no proposals folder, the list is empty and the count is `0`. This command does not fail.

A preview is built the first time a proposal is listed, then kept until a decision, an Undo or a switch made in the app. A file edited outside Hanger in between can make it stale; an approval runs the switch's own checks again whatever the preview said.

### PendingProposals Schema
- `proposals`: `Preview[]` (oldest first)
- `count`: `number` (the number of previews)

### Preview Schema
- `id`: `string` (a lowercase hyphenated UUID: what `decide_mcp_proposal` takes)
- `at_ms`: `number` (when it was proposed)
- `expires_at_ms`: `number`
- `asked_by`: `string | null` (the engine's display name, from a fixed table of client names, or `Hanger's Agent` for a proposal filed in agent mode; `null` for any other client)
- `undo`: `boolean` (the proposal takes back an earlier, approved one)
- `name`: `string` (the server's or skill's name, control characters as spaces, cut at 128 characters; `""` where the key no longer names anything)
- `to`: `"on" | "off" | null` (`null` for a change that is not on or off)
- `target`: `{ "kind": "server", "engine_id": string, "engine_name": string, "config_path": string }` (the file the change lands in, the home shown as `~`) `{ "kind": "skill" }`, or `{ "kind": "profile", "profile": string, "change_count": number, "skipped_count": number }` (a preset load; both counts are the backend's, and `to` is `null`. Its `lines` change reads `"<engine> · <server> · on|off"`, one per switch, and an Undo of a load reads `"<engine> · <server> · put back"`), or `{ "kind": "skill_install", "name": string, "repo": string, "commit_short": string, "engines": string[] }` (an install of one skill folder into the global store: `repo` is `owner/name`, `commit_short` the first 12 characters of the commit Hanger resolved, `engines` the display names of the engines that read that folder in place; `to` is `null`, and every string has passed `clean_text`)
- `entry`: `"add" | "remove"`, absent unless the proposal is an add, a copy or a remove (a copy is an add); an Undo's card carries the verb of the ask it takes back
- `change`: one of

| `type` | Fields | Meaning |
|---|---|---|
| `lines` | `lines: string[]` | The changed lines, each `"- "` or `"+ "` and the line. |
| `withheld` | | A changed line holds more than the flag and the server's name, so none is shown. |
| `command` | `argv: string[]` | The command Hanger would run, in full. A kept entry it would hand on stdin is never shown. |
| `move_skill` | | The skill's folder moves into or out of Hanger's keep. |
| `nothing` | | Already as asked: approving changes nothing. |
| `unavailable` | `code: string` | Hanger can't make this change now; `code` is the switch's failure code. |
| `install_skill` | `files: InstallFile[]`, `file_count`, `total_bytes`, `runs_code_count`, `binary_count: number`, `flags: InstallFlag[]`, `query: string \| null` | An install, built from the proposal and the staged folder on disk, with no network. Every count is the backend's. `unavailable` with `staging_changed` replaces it when the staged folder is gone or a file in it, or a link, is not what the proposal hashed. |

An `InstallFile` is `{ "path": string, "size": number, "executable": boolean, "kind": "text" | "script" | "binary", "runs_code": boolean }`, computed from the staged bytes (a shebang, the executable bit or a script extension is `script` and `runs_code`; a NUL byte or invalid UTF-8 is `binary`). An `InstallFlag` is one of `{ "type": "preset_keys", "keys": string[] }` (`SKILL.md` carries `github-*` keys, found by a line match; Hanger ignores them), `{ "type": "name_differs", "name": string }` (its `name:` is not the folder's), `{ "type": "name_taken", "name": string }` (its `name:` is an installed skill's) and `{ "type": "nested_skills", "count": number }`, and, for an Update, `{ "type": "update", "changes": FileChange[], "local_changes": boolean }`: each file of the new folder and each file the install record has that the new folder lacks, as `{ "path": string, "status": "new" | "changed" | "removed" | "unchanged" }` (a mode bit is a change; paths pass `clean_text`), and whether the folder in the store no longer fingerprints as the record installed (read each time). A person-filed Update is shown as asked by `You`. The files' text is not here: `read_install_file` (entry 71) reads it.

No line of a config file is shown unless every changed line holds only the flag and the server's name.

### Response Example
```json
{
  "proposals": [
    {
      "id": "00000000-0000-4000-8000-000000000001",
      "at_ms": 1795566217263,
      "expires_at_ms": 1795566817263,
      "asked_by": "Claude Code",
      "undo": false,
      "name": "alpha",
      "to": "off",
      "target": { "kind": "server", "engine_id": "codex", "engine_name": "Codex", "config_path": "~/.codex/config.toml" },
      "change": { "type": "lines", "lines": ["+ enabled = false"] }
    }
  ],
  "count": 1
}
```

---

## 26. decide_mcp_proposal

Approves or declines one waiting proposal. An approval runs, in the app, the same switch `set_mcp_server_enabled` or `set_skill_enabled` runs, with all its checks; an approved Undo takes back the earlier proposal's change, as `undo_mcp_switch` or `undo_skill_switch` would, and that proposal then reads `undone`. A decline changes nothing but the proposal. Two decisions on one proposal run one after the other: the second gets `not_waiting` and writes nothing. An install's own failures are the installer's codes: `name_refused` (the name could not be a folder directly under the store), `already_there`, `staging_changed` (the staged folder is gone or a byte or a link in it changed), `cross_volume` (the store is on another disk from Hanger's data folder), `write_failed`, and the decision's `changed_since_read` (the card read again on this disk differs from the one shown) and `not_undoable` (an ask with `update_of` that the person's own command did not file, or whose install is no longer current). Nothing is written to the store on any of them. An Update (`update_of` set, filed only by `propose_skill_update`, entry 73) is approved through the swap, not an install: `skill_source::swap` writes a journal, moves the store folder into a swap folder under `<data dir>/backups/skills/<id>/`, moves the staged folder in, writes the Update's record (which stops the install it names from being current) and its receipt, and puts the old folder back if the second move fails. The links to the skill point at the store path and are never touched. Its codes add `not_in_store` (the skill is switched off or gone), `not_recorded` (both folders moved and the record could not be saved: the next start finishes it from the journal) and `already_there` (something took the store path between the two moves: it is never overwritten, and the old folder is kept in the swap folder). Its card carries an `update` flag (entry 25), compared again at approval, so a folder edited after the card was shown is `changed_since_read`. An approved install checks the global store and Hanger's keep for its name and nothing else: a dangling link of the same name that the person left in an engine's own skills folder points at the new folder and reads it the moment it lands (accepted in writing, S2c review finding 5: a leftover link of the person's own, not a route a skill can make).

- **Command Name:** `decide_mcp_proposal`
- **Arguments:**
  - `id`: `string` (a `Preview.id`)
  - `approve`: `boolean`
- **Response:** `Proposal` or `string` (a failure code, below)

### Proposal Schema
- `id`: `string`
- `at_ms`: `number`
- `asked_by`: `string | null` (an engine id, or `hanger-agent` for agent mode; never the client's own text)
- `ask`: `{ "verb": "server", "engine_id": string, "key": string, "enabled": boolean }` (for display only: the key's path with the home shown as `~` and its name through `public_name`, so it is not a key `set_mcp_server_enabled` accepts), `{ "verb": "skill", "key": string, "enabled": boolean }` (`"skill:<name>"` or `"kept-skill:<uuid>"`), `{ "verb": "undo", "of": string }` (a proposal id), or `{ "verb": "apply_profile", "profile": string, "everything_else_off": boolean }` (a preset load; its receipt is a `profile-load:<uuid>` id), `{ "verb": "add", "engine_id": string, "from_key": string }` (a copy of one server to an engine; `from_key` is shown with the home as `~`), `{ "verb": "remove", "engine_id": string, "key": string }` (`key` shown the same way), or `{ "verb": "add_from_registry", "engine_id": string, "registry_name": string, "version": string }` (an exact Registry version). These three have `to: null` in their preview; their receipts are `file:<id>` or, for Claude Code, `cmd:<id>`. An install is `{ "verb": "install_skill", "repo": string, "repo_id": number, "commit": string, "folder": string, "tree_sha": string, "staging": string, "name": string, "files": [], "found_by": string | null, "update_of": string | null }`: one skill folder, with what Hanger resolved from GitHub and staged and never text a model wrote. Its `to` is `null` too, `files` is always empty in the record that crosses IPC (the card has them). Approving it writes the staged files into the global store, with a record and a `cmd:<id>` receipt, as `skill_source::install` does; the codes it can fail with are the install's own (`already_there`, `staging_changed`, `cross_volume`, `write_failed`, `name_refused`) and `changed_since_read`.
- `status`: `{ "state": "applied", "receipt_id": string | null, "stopped_at"?: string }` (`null`: it was already as asked, and nothing changed; `stopped_at` is a preset load's failed switch code, sent only when switches landed before it), `{ "state": "declined" }`, `{ "state": "undone", "receipt_id": string | null }`, or `{ "state": "failed", "code": string }`

### Failure Codes
The error is one of these strings and nothing else. It carries no path, no text from a file and nothing a command printed. A switch's own code is also saved on the proposal, which then reads `failed`.

| Code | Meaning |
|---|---|
| `not_found` | Hanger can't find that change any more. Also the switch's `not_found`: the server or skill is gone. |
| `expired` | This change expired. Ask the engine again. |
| `not_waiting` | This change was already approved or declined. |
| `not_undoable` | This can't be undone now. (An Undo whose earlier proposal has no change left to take back, or the switch's own `not_undoable`: what its receipt records can no longer be taken back.) |
| `not_saved` | The decision was made and could not be recorded on the proposal. |

Any other code is the switch's: for a server `wrong_engine`, `read_only`, `unparseable`, `changed_since_read`, `write_failed`, `not_verified`, `would_not_come_back`, `cli_not_found`, `cli_failed`, `already_there`, `name_refused` or, for an approved Undo, `not_undoable` (the table under `set_mcp_server_enabled`); for a skill `read_only`, `name_refused`, `changed_since_read`, `already_there`, `link_place_taken`, `changed_since_kept`, `other_volume`, `write_failed`, `not_verified` or, for an approved Undo, `not_undoable` (the table under `set_skill_enabled`).

### Request Example
```json
{
  "id": "00000000-0000-4000-8000-000000000001",
  "approve": true
}
```

---

## 27. undo_mcp_proposal

Takes back the change an approved proposal made, from the app's own Undo. The proposal then reads `undone`, so an engine's later proposal to undo it is refused rather than previewing a state that no longer exists. An Update's Undo is the swap the other way (`skill_source::swap::undo_update`, its own journal): the folder the Update set aside comes back exactly, as it was fingerprinted when it was set aside, and the Update's own folder (with any edits the person made to it) is moved whole into a second swap folder. Nothing is deleted. If the store folder is already gone it moves nothing and deletes nothing: the Update's record is marked undone (the install it replaced is current again, and its own Undo clears the name, as an install's does), and the answer is `already_gone` with `update: true` and the path of the old version, which stays whole in its swap folder; the band's reply carries no facts, so `undo_mcp_proposal` answers the code `already_gone`. Otherwise it refuses before moving anything with `backup_gone` (the folder it set aside is gone: the new files stay) or `changed_since_kept` (that folder was changed in the backups: it stays where it is), and the install the Update replaced is current again once the Update's record is marked undone.

- **Command Name:** `undo_mcp_proposal`
- **Arguments:**
  - `id`: `string` (the id of an approved proposal)
- **Response:** `Proposal` (its `status` is `undone`, with the Undo's own receipt) or `string` (a failure code)

Anything but an approved proposal that changed something, and is not itself an Undo, is `not_undoable` ("This can't be undone now."), including an id Hanger has no proposal for. A switch's failure is its own code, from the tables under `set_mcp_server_enabled` and `set_skill_enabled`, and the proposal stays `applied`. `not_saved` means the Undo was made and could not be recorded. An install's Undo moves its folder into `<data dir>/backups/skills/` and deletes nothing, so it never refuses a folder the person edited; its own codes are `not_undoable`, `changed_since_read` (a link changed while Hanger worked), `other_volume`, `write_failed`, `already_there` and `not_recorded` (the folder was moved and its record could not be saved; the next start completes it). The reply carries no path: Recent changes says where the folder went and offers Redo (entry 72).

### Request Example
```json
{
  "id": "00000000-0000-4000-8000-000000000001"
}
```

---

## 28. get_engine_status

Returns one status per engine CLI (Claude Code, Codex, Gemini CLI, Antigravity, OpenCode): whether it is installed, its version, how it was installed, whether it is signed in, the newest published version and whether it is behind, and whether its settings file opens. Runs each installed CLI's `--version`, and its sign-in command where it has one (Gemini CLI and Antigravity have none), at most 5 seconds each, all at once. Starts nothing else and reads no credential file.

The newest version comes from one GET per installed CLI that has an npm package (Antigravity has none, so it is never asked) to `registry.npmjs.org` (the package's dist-tags), made by a background check at launch and every six hours but never more than once a day per CLI. With `force_check` it asks now. Setting the `engine_update_checks` preference to `"off"` stops every such request; the reply then carries whatever was cached and `checks_on: false`.

- **Command Name:** `get_engine_status`
- **Arguments:**
  - `forceCheck`: `boolean` (ask npm now instead of using a cache under a day old; ignored when checks are off)
- **Response:** `EngineStatusReply`. `Err` is a fixed message, never a path or a command's output.

### EngineStatusReply Schema
- `checks_on`: `boolean` (`false` when `engine_update_checks` is `"off"`)
- `engines`: `EngineStatus[]` (one per CLI, in table order)

### EngineStatus Schema
- `engine_id`, `engine_name`: `string`
- `installed`: `boolean`
- `version`: `string | null` (`null` when not installed or the command gave no version)
- `install_method`: `{ kind: "native" | "npm" | "bun" | "other" } | { kind: "homebrew", name: string } | null` (`null` when not installed)
- `channel`: `"latest" | "stable"` (only Claude Code can be `stable`)
- `latest`: `string | null`, `checked_at_ms`: `number | null` (the cached tag for that channel, and when npm was asked)
- `update_available`: `boolean`, `update_command`: `string | null` (`null` whenever `update_available` is false)
- `auth`: `{ state: "signed_in", method: string | null } | { state: "signed_out" } | { state: "not_reported" }`. Only a coarse state and a short method token: never an email, organisation or key fragment.
- `settings`: `{ path: string, health: "missing" | "ok" | "unreadable", modified_ms: number | null }[]`

---

## 29. get_recent_changes

Returns every write Hanger made to an engine's configuration, with the servers and skills it keeps switched off, newest first. Reads the backups folder, the stash, the keep and the command receipts folder. Writes nothing. A receipt's description never crosses: engine, name and direction are parsed from it here.

- **Command Name:** `get_recent_changes`
- **Arguments:** None
- **Response:** `RecentChanges`. With nothing recorded the list is empty and the count is `0`. This command does not fail.

### RecentChanges Schema
- `changes`: `RecentChange[]` (newest first by `at_ms`)
- `count`: `number` (`changes.length`, computed in Rust)

### RecentChange Schema
- `id`: `string` (`"file:<uuid>"` for a file or key write: what `undo_recent_change` and `restore_backup` take. `"kept:<stash id>"` for a kept server: what `undo_mcp_switch` takes. `"kept:<uuid>"` for a kept skill: what `undo_skill_switch` takes. `"cmd:<uuid>"` for a write made through a vendor's own CLI: `undo_vendor_change` takes it, and `undoable` is `vendor_cli::can_undo` of the receipt: true for a skill-switch receipt with its reverse, and for an install receipt (`skill_install`) while its record is not undone; false for every Claude and `gh` receipt until 5c)
- `source`: `"file" | "key" | "kept_server" | "kept_skill" | "vendor_cli"`
- `at_ms`: `number`
- `engine_id`: `string | null`
- `engine_name`: `string | null` (the registry's display name)
- `name`: `string | null` (the server's or skill's name)
- `direction`: `"on" | "off" | "unknown"` (a restore is `unknown`)
- `via`: `"switch" | "undo" | "restore"`
- `path`: `string` (the sanitised config file; `""` for a kept entry)
- `project`: `string | null` (a key write under `projects`: the sanitised project path)
- `verb`: `string | null` (a `vendor_cli` row's verb, the receipt's second description segment: `install`, `uninstall`, `enable`, `disable`, `update`, `marketplace-add`, `marketplace-remove`; `null` for every other row). A Hanger Update's row says `update`: its Undo is offered while the Update stands, never its Redo, and the install it replaced offers none while it is replaced
- `undoable`: `boolean`
- `redoable`: `true`, present only when it is true: an install made by Hanger whose Undo moved its folder aside and left it there (the record is undone and the backups entry it names is still kept). `redo_vendor_change` (entry 72) takes the row's `id`. Absent for every other row, for an Undo that found nothing to move, once the set-aside folder is gone or was changed in the backups (a Redo would be refused for good), and while a Redo is under way. A refusal the person can clear (`already_there`, a link's place taken) keeps it
- `restorable`: `boolean` (`false` for a key write and for a kept entry)

### Response Example
```json
{
  "changes": [
    {
      "id": "file:00000000-0000-4000-8000-000000000002",
      "source": "file",
      "at_ms": 1795566217263,
      "engine_id": "codex",
      "engine_name": "Codex",
      "name": "beta",
      "direction": "off",
      "via": "switch",
      "path": "~/.codex/config.toml",
      "project": null,
      "verb": null,
      "undoable": true,
      "restorable": true
    }
  ],
  "count": 1
}
```

---

## 30. undo_recent_change

Takes back one file or key write. Only a `file:<uuid>` id is accepted, and only a receipt in Hanger's own backups folder named for its contents; any other id is refused. Kept entries are undone through `undo_mcp_switch` and `undo_skill_switch`.

- **Command Name:** `undo_recent_change`
- **Arguments:**
  - `receipt_id`: `string` (a `RecentChange.id` starting `file:`)
- **Response:** `RecentReply`, or `string` (a `SwitchFailure` code: `not_undoable`, `changed_since_read`, `write_failed`, `not_verified`)

### RecentReply Schema
- `receipt_id`: `string` (the new entry's `"file:<uuid>"`, which undoes the Undo)
- `changes`: `RecentChanges` (the list after the write)

---

## 31. restore_backup

Puts back the copy a file write kept, as a write of its own, so it has a receipt and can be undone. Later edits to that file are overwritten. A key write has no restore. Only a `file:<uuid>` id is accepted.

- **Command Name:** `restore_backup`
- **Arguments:**
  - `receipt_id`: `string` (a `RecentChange.id` starting `file:`)
- **Response:** `RecentReply` (as `undo_recent_change`), or `string` (a `SwitchFailure` code: `not_undoable`, `changed_since_read`, `write_failed`, `not_verified`)

---

## 32. list_profiles

Every saved profile (a named file of which switchable MCP servers are on or off), by name. Files that do not parse are left out.

- **Command Name:** `list_profiles`
- **Arguments:** none
- **Response:** `ProfileSummary[]`

### ProfileSummary Schema
- `name`: `string`
- `saved_at_ms`: `number`
- `server_count`: `number`

---

## 33. save_profile

Saves the on or off state of every switchable server, per engine, under `name`. The file holds names and booleans, never a launch or a config value. A name that differs from a saved one only in case counts as the same name.

- **Command Name:** `save_profile`
- **Arguments:**
  - `name`: `string` (`A-Z a-z 0-9`, then up to 63 of those plus space, `.`, `_`, `-`)
  - `replace`: `boolean`
- **Response:** `ProfileSummary`, or `string` (a `ProfileError` code: `name_refused`, `already_there`, `write_failed`)

---

## 34. delete_profile

Deletes one saved profile.

- **Command Name:** `delete_profile`
- **Arguments:**
  - `name`: `string`
- **Response:** `null`, or `string` (a `ProfileError` code: `name_refused`, `not_found`, `write_failed`)

---

## 35. preview_profile

What loading a saved profile would change now, worked out against the machine's config files at the moment of asking. Writes nothing. Project-scope servers are ignored, and a profile never adds a server.

- **Command Name:** `preview_profile`
- **Arguments:**
  - `name`: `string`
  - `everything_else_off`: `boolean` (also switch off every other switchable server that is on)
- **Response:** `ProfilePlan`, or `string` (a `ProfileError` code: `name_refused`, `not_found`, `unreadable`)

### ProfilePlan Schema
- `changes`: `PlannedSwitch[]` (engines in `SWITCHES` order, any other after them by id, then names by byte order)
- `skipped`: `Skipped[]` (same order)
- `change_count`: `number`
- `already_count`: `number` (servers already in the saved state)
- `skipped_count`: `number`

### PlannedSwitch Schema
- `engine_id`: `string`
- `engine_name`: `string`
- `key`: `string` (a `ContextItem.key`)
- `name`: `string`
- `enabled`: `boolean`

### Skipped Schema
- `engine_id`: `string`
- `engine_name`: `string`
- `name`: `string`
- `reason`: `{ "kind": "not_declared" }` or `{ "kind": "read_only", "reason": ReadOnlyReason }`

---

## 36. load_profile

Loads a saved profile. It plans again at load time (the preview is not trusted), then runs each change through the same switch as `set_mcp_server_enabled`, one at a time, and stops at the first that fails. What landed is recorded, so one `undo_profile_load` takes it all back. A failed switch is reported in the reply, not as `Err`.

- **Command Name:** `load_profile`
- **Arguments:**
  - `name`: `string`
  - `everything_else_off`: `boolean`
- **Response:** `ProfileLoad`, or `string` (a `ProfileError` code: `name_refused`, `not_found`, `unreadable`)

### ProfileLoad Schema
- `load_id`: `string | null` (`"profile-load:<uuid>"`; `null` when nothing landed, or when the record could not be written)
- `landed`: `Landed[]` (in the order they were made)
- `failed`: `LoadFailure | null`
- `not_attempted_count`: `number` (changes after the failed one, not tried)
- `skipped`: `Skipped[]` (as `preview_profile`)
- `contexts`: `EngineContext[]` (as `get_engine_contexts`, after the load)
- `landed_count`: `number` (`landed`'s length, counted in the backend)
- `skipped_count`: `number` (`skipped`'s length, counted in the backend)

### Landed Schema
- `engine_id`: `string`
- `engine_name`: `string`
- `name`: `string`
- `receipt_id`: `string` (as `set_mcp_server_enabled` or `undo_mcp_switch` returned it: `file:…`, `kept:…`, or `restored:…` for a kept Claude Code server turned back on; an Undo's record can hold any of the three)

### LoadFailure Schema
- `engine_id`: `string`
- `engine_name`: `string`
- `name`: `string`
- `code`: `string` (a `SwitchFailure` code, such as `write_failed` or `cli_not_found`)

---

## 37. undo_profile_load

Takes back a load, or the Undo of one: each landed switch through the same Undo as `undo_mcp_switch`, last first, stopping at the first that fails. The reply's own `load_id` undoes the Undo, which loads the profile's changes again. Only `profile-load:<uuid>` with the uuid in canonical lowercase form, naming a record Hanger wrote, is accepted; anything else touches no file.

- **Command Name:** `undo_profile_load`
- **Arguments:**
  - `load_id`: `string` (a `ProfileLoad.load_id`)
- **Response:** `ProfileLoad` (`skipped` is empty and `skipped_count` is 0; `landed_count` and `not_attempted_count` count the Undo's own steps), or `string` (a `ProfileError` code: `not_found`)

---

## 38. get_gh_skills

Returns the skills `gh skill list` reports at user scope, each with the switch Hanger reads for it. A missing `gh`, or one without the `skill` command, is not a failure: the reply carries its `status` and no skills. Reads. Writes nothing.

- **Command Name:** `get_gh_skills`
- **Arguments:** None
- **Response:** `GhSkills` or `string` (a `VendorFailure` code: `not_run`, `cli_refused` or `unparseable`)

### GhSkills Schema
- `status`: `"ready" | "not_installed" | "no_skill_command" | "not_signed_in"`
- `skills`: `GhSkill[]` (`name`, `path`, `source_url`, `version`, `pinned`, `switch`)
- `count`: `number`

---

## 39. search_gh_skills (retired)

Removed with the Find on GitHub row, its only caller (round 61 answer 4, `docs/plans/2026-12-01-agent-skill-search-and-install.md` S3). The Agent searches through its own host tool, `search_skills`, in the app process; nothing in the webview does. The number is kept: `DESIGN.md` and `src/types/` cite entries by it.

---

## 40. preview_gh_skill (retired)

Removed with the Find on GitHub preview. Nothing replaces it: the install card (entry 71) shows the staged files themselves. The number is kept for the same reason as entry 39.

---

## 41. install_gh_skill (retired)

Removed with the Find on GitHub row. A skill is installed by approving the Agent's proposal (`decide_mcp_proposal`, entry 26), which fetches, checks and writes the files itself and does not run `gh skill install`. The number is kept for the same reason as entry 39. Receipts that the old command wrote (a `skill_switch` receipt with a `skill:<name>` reverse, `what` "gh skill · install · <name>") stay on disk, appear in Recent changes and are still undone by entry 43.

---

## 42. update_gh_skill

Updates one store skill with `gh skill update`, limited to the store. Keeps a receipt with no reverse, so the update has no Undo.

- **Command Name:** `update_gh_skill`
- **Arguments:**
  - `name`: `string`
- **Response:** `GhUpdated` (`name`, `changed`, `previous_version`, `receipt_id`, `undoable`) or `string` (a `VendorFailure` code). `undoable` is always false: a changed update records a receipt (it appears in Recent changes) with no reverse, because gh records a branch ref as the version and reinstalling `name@<ref>` would pin the skill.

---

## 43. undo_vendor_change

Takes back one vendor write by the `receipt_id` its reply carried. A receipt left by the retired `install_gh_skill` can be undone (it is a skill switch: the skill goes into Hanger's keep); a gh update cannot. A Claude plugin or marketplace receipt can be undone when its reverse is one of the six forms Hanger writes (install, uninstall, enable, disable, marketplace add, marketplace remove); the Undo records the original write as its own reverse. A Claude MCP receipt cannot until P3. An id that names no receipt, or a receipt whose write has no reverse, is `not_undoable` and nothing is run.

- **Command Name:** `undo_vendor_change`
- **Arguments:**
  - `receiptId`: `string`
- **Response:** `UndoReply` (`receipt_id`: `string | null`, and `install`, present only for an install's Undo: `already_gone` (nothing was at the skill's place, so the record is marked undone and nothing moved), `update` (this Undo took back an Update: the old folder is back in the store and `backup` is where the new one went; an install's Undo sends `false`), `changed_since_install` (the folder's fingerprint when moved differs from the install's; a `.DS_Store` does not count, a mode bit does) and `links_removed` and `backup`: where the folder went, a path under Hanger's data folder with the home as `~` (never content), `null` when nothing moved. Undo never refuses a folder the person replaced or edited, so this is how the notice tells them where it is) or `string` (a `VendorFailure` code). An install made by Hanger (`program` `skill_install`, reverse `install:<record id>`) is undone by moving its folder into `<data dir>/backups/skills/<uuid>/` and deleting nothing; the person's edits and a `.DS_Store` do not refuse it.
- **Failure codes the Recent changes row words:** `already_there` (a skill with that name is back in the store), `not_undoable` (no receipt, no reverse, or a program Undo cannot run yet), `refused_value` (a skill-switch reverse that is not one `skill:<name>` key, or a Claude plugin reverse that is not one of the six forms), `unparseable` (a Claude Undo whose CLI answer Hanger could not read; the Gh arm never returns it). A Claude Undo can also fail `not_run`, `cli_refused`, `not_user_scope`, `marketplace_in_use` or `not_installed`; for those the Plugins pane and a Claude row in Recent changes show the Plugins pane's line for that code. `backup_gone` (an Update's Undo: the folder it set aside is gone, so nothing moved and the new files stay) has the row line "Hanger can't find the folder it set aside, so it left {name} as it is." and keeps the row's Undo, since the refusal clears when the folder is put back. `not_recorded` (an install's Undo: the folder was moved and the record could not be saved) has the row line "{name} is out of the global store, but Hanger couldn't save its record." A non-Claude row gets the generic line for any other code. An install's Undo is taken back by `redo_vendor_change` (entry 72).

---

## 44. get_skill_budgets

Claude Code's skill-listing budget: the skills it reaches through user-level roots, summed as it writes the listing and capped at the budget its model's context window allows. One entry, `"claude-code"`; other engines are not measured. `estimated_tokens` is `null` (and `at_most` false) when the settings file exists but cannot be read or does not parse. When the settings file is absent, or the model is unset or not in Hanger's window table, `at_most` is true and the figure is the uncapped sum.

- **Command Name:** `get_skill_budgets`
- **Arguments:** none
- **Response:** `SkillBudget[]` (`engine_id`: `string`, `skills_counted`: `number`, `estimated_tokens`: `number | null`, `over_cap`: `boolean`, `at_most`: `boolean`)

---

## 45. get_claude_plugins

Claude Code's user-scope plugins and marketplaces. Plugins that ship inside Claude Code (ids ending `@builtin`) are left out. `hooks_file` is `<installPath>/hooks/hooks.json` when that file exists; `cache_dir` is `<~/.claude>/plugins/cache` when it exists. Marketplace `source` is where it lives: the repo (`owner/name`) for a GitHub marketplace, the URL for a git one (without any `user:token@` in it), the path for a directory, otherwise the CLI's own type word. `claude plugin list` rewrites `~/.claude.json`, so call this when the pane opens, never on scan. Without `claude` installed the reply is `installed: false` with empty lists.

- **Command Name:** `get_claude_plugins`
- **Arguments:** none
- **Response:** `Plugins` (`installed`: `boolean`, `plugins`: `{ id, version, enabled, needs_setup, hooks_file: string | null }[]`, `count`: `number`, `marketplaces`: `{ name, source }[]`, `marketplace_count`: `number`, `cache_dir`: `string | null`) or `string` (a `VendorFailure` code)

---

## 46. change_claude_plugin

Installs, updates, turns on or off, or uninstalls one Claude Code plugin at user scope, with `claude plugin <verb> <id> --scope user --json` (uninstall adds `--keep-data`; nothing passes `-y`, `--prune` or a config flag). Keeps a receipt whose reverse is the mirror write (install and uninstall, enable and disable). An update has no reverse, and an update that finds nothing new keeps no receipt. Install of an id already listed at user scope is `already_there`, refused before `claude` runs, so an Undo can never uninstall a plugin Hanger did not install. Enable of an enabled plugin, or disable of a disabled one, runs nothing and keeps no receipt. The reply re-reads the plugins.

- **Command Name:** `change_claude_plugin`
- **Arguments:**
  - `id`: `string` (`name@marketplace`, each part `[A-Za-z0-9_.-]`, not starting with `-`)
  - `verb`: `"install" | "uninstall" | "update" | "enable" | "disable"`
- **Response:** `PluginChange` (`receipt_id`: `string | null`, `undoable`: `boolean`, `changed`: `boolean`, `plugins`: `Plugins` as in `get_claude_plugins`) or `string` (a `VendorFailure` code: `refused_value`, `not_installed`, `not_user_scope` for an id listed only at another scope, `already_there` for an install of a listed plugin, `not_run`, `cli_refused`, `unparseable`). A refusal carries no CLI text. `changed` is false for an update that found nothing newer and for an enable or disable that found the plugin already so; `add_plugin_marketplace` and `remove_plugin_marketplace` reply the same struct, with `changed` true.

---

## 47. add_plugin_marketplace

Adds a marketplace at user scope with `claude plugin marketplace add <source> --scope user --json`. The receipt's reverse removes the marketplace that appeared in `marketplace list` after the add and not before; if the result line names another one, the list difference wins. The receipt's `what` names the new marketplace from that difference, else the source. Adding one that was already listed keeps a receipt with no reverse. Once the CLI run has succeeded the receipt is kept even if a later read fails; that read's code is then the reply.

- **Command Name:** `add_plugin_marketplace`
- **Arguments:**
  - `source`: `string` (`owner/repo`, or an `https://` URL with no `user:token@` in its authority)
- **Response:** `PluginChange` or `string` (a `VendorFailure` code, as `change_claude_plugin`)

---

## 48. remove_plugin_marketplace

Removes a marketplace at user scope with `claude plugin marketplace remove <name> --scope user --json`. Refused while any installed plugin's id ends `@<name>`. The receipt's reverse adds the source as listed before the removal, only when `add_plugin_marketplace` would take it (a repo or an `https://` URL); a directory marketplace has no reverse.

- **Command Name:** `remove_plugin_marketplace`
- **Arguments:**
  - `name`: `string`
- **Response:** `PluginChange` or `string` (a `VendorFailure` code; `marketplace_in_use` when a plugin still depends on it)

---

## 49. search_mcp_registry

Searches the official MCP Registry (`registry.modelcontextprotocol.io`) for servers by name or keyword, latest versions only. With `get_mcp_registry_entry`, the only network calls among the add, remove and copy commands. It sends the path `/v0.1/servers`, `search` (the query), `version=latest`, `limit=30`, `cursor` when given, and the User-Agent `Hanger`.

- **Command Name:** `search_mcp_registry`
- **Arguments:**
  - `query`: `string`
  - `cursor`: `string | null` (a `next_cursor` from an earlier reply)
- **Response:** `RegistrySearch` (`results: { registry_name, version, description, ... }[]`, `next_cursor: string | null`) or `string`. `Err` is `registry_unreachable`, `registry_bad_status` or `registry_unparseable`, and nothing else.

Never carries a path, an error body from the Registry, or anything read from this machine.

## 50. get_mcp_registry_entry

Fetches one exact Registry version as a `NewServer` for the add form to fill from. Nothing is written. A network call: it sends the encoded name and version in the path and the User-Agent `Hanger`.

- **Command Name:** `get_mcp_registry_entry`
- **Arguments:**
  - `registryName`: `string`
  - `version`: `string`
- **Response:** `NewServer` or `string`. `Err` is a refusal code (`not_active`, `not_exact_version`, `unsupported_package_type`, `not_stdio`, `needs_runtime_argument`, `nothing_to_run`) or an error code as for `search_mcp_registry`.

Never carries a path or anything read from this machine.

## 51. get_mcp_server_entry

Fills the add form from a server declared on this machine, to copy it to another engine. Nothing is written.

- **Command Name:** `get_mcp_server_entry`
- **Arguments:**
  - `fromKey`: `string` (a registration key from an engine's context)
- **Response:** `{ server: NewServer, literal_keys: string[] }` or `string`. `Err` is a `SwitchFailure` code (`not_found`, `read_only`, `unparseable`, `secret_in_entry`, `url_has_credentials`, `url_has_query`, ...).

`server` holds the launch (command and arguments, or URL and transport) and references to shell variables. `literal_keys` are the names, sorted, of the non-secret literal env and header values a copy carries; the reply never holds a value. The form passes the key back as `copyFrom` to `add_mcp_server`, which carries those values file to file.

## 52. check_mcp_server_entry (retired)

Removed with the old Add server form, its only caller. `check_new_server` (entry 69) answers the same findings, in `NewServerCheck.findings`, with the refusals and each engine's verdict. The number is kept: `DESIGN.md` and `src/types/` cite entries by it.

## 53. add_mcp_server

Declares a new server for one engine, in that engine's own config, and records an Undo.

- **Command Name:** `add_mcp_server`
- **Arguments:**
  - `engineId`: `string`
  - `server`: `NewServer`
  - `copyFrom`: `string | null` (optional): the registration key of the server being copied (the key `get_mcp_server_entry` took). The backend merges that server's non-secret literal env and header values into the entry after it is rendered, so a person's copy equals `copy_for`'s; a literal the secret detector flags is `secret_in_entry`. No value is in the form or the reply.
  - `project`: `string | null` (optional): a linked repository's path. The server goes in that repository's own Codex or Gemini CLI file, only when git does not track it; an unlinked path, or a store that cannot be read, is `not_found` (the only code `project` adds; no store text is ever sent), a tracked file `read_only`, a repository Codex or Gemini CLI does not trust `needs_trust`, Claude Code `no_entry_write`. Only Codex and Gemini CLI have a `Project` row in `ENTRY_WRITES`; a project add for Claude Code or Antigravity CLI answers `no_entry_write`.
- **Response:** `SwitchReply` (as `set_mcp_server_enabled`'s, with a `receipt_id` for `undo_mcp_switch`) or `string`. `Err` is a `SwitchFailure` code, including `already_there`, `no_entry_write`, `refs_unconfirmed`, `env_rename_unsupported`, `url_unconfirmed`, `url_transport_unsupported`, `secret_in_entry`, `launch_mismatch`, `url_has_credentials`, `url_has_query`, `var_refused`, `bearer_not_authorization`, `input_reference`, `needs_trust`, `name_refused`, `key_refused`, `input_too_large`.

Never carries a path, a value from a file, or text a command printed. The Add server screen calls it once per ticked engine; `check_new_server` (entry 69) says beforehand what each call would answer.

## 54. remove_mcp_server

Removes one declared server from one engine's config, keeping a backup so Undo can put it back.

- **Command Name:** `remove_mcp_server`
- **Arguments:**
  - `engineId`: `string`
  - `key`: `string` (as `set_mcp_server_enabled`'s)
  - `project`: `string | null` (optional), as for `add_mcp_server`; the key is then one of that repository's context.
- **Response:** `SwitchReply` or `string`. `Err` is a `SwitchFailure` code (`no_entry_write`, `not_found`, `wrong_engine`, `read_only`, `unparseable`, `changed_since_read`, `write_failed`, `needs_trust`, ...).

Never carries a path or a value.

## 55. get_mcp_add_targets

The engines the add form offers under "Add to": every first-cut engine (Claude Code, Codex, Gemini CLI, Antigravity CLI) that Hanger detects on this machine, whether or not it declares a server yet. `get_engine_contexts` lists only engines that already have one, so a fresh machine could not add its first.

- **Command Name:** `get_mcp_add_targets`
- **Arguments:**
  - `project`: `string | null` (optional), as for `add_mcp_server`. With it, each target also says whether git tracks that engine's file in the repository. A path that is no linked repository does not fail the read: every target reads as not tracked, and the write refuses with its own reason.
- **Response:** `AddTarget[]` in the form's order, each `{ engine_id, engine_name, engine_key, can_add, can_add_in_project, repo_file_tracked }`. "Detects" is `scanner::get_global_agents` (the set `get_mcp_coverage` counts against). `can_add` is whether an `ENTRY_WRITES` row writes the engine's entries at the machine (`EngineContext.can_add_servers`'s rule); `can_add_in_project` whether its `Project` row exists (`can_add_servers_in_project`'s). `repo_file_tracked` is `true` only when `project` was given, the engine has a `Project` row, and `refuse_if_tracked` refuses its file there (git tracks it, or Hanger can't confirm it is safe to write). It cannot fail.

Reads folders and writes nothing.

Since A3 the Add server screen asks it without `project` and reads only `engine_id`, `engine_name` and `engine_key`: what each engine can take, at the machine or in a repository, including a tracked file (a `read_only` verdict), is `check_new_server`'s answer (entry 69). `can_add`, `can_add_in_project` and `repo_file_tracked` are still sent and nothing in the webview reads them; retiring them is owed and deletes three tests in `add_targets_tests.rs`, so it waits for a ruling.

---

## 56. get_agent_readiness

Removed in 0.9.2: replaced by entry 66, `get_agent_setup`. The command asked the `claude` CLI for its version and sign-in and the login shell for `ANTHROPIC_API_KEY`; the Agent runs on a provider's API now, so none of that is asked. The number stays so entries 57 onward keep theirs. A stored `agent_engine` preference is left in the store and read by nothing.

---

## 57. start_agent_run

Starts one agent run on the provider the person has a key for, and returns its id. The provider is the `agent_provider` preference if that provider has a key (Keychain or login shell), else the first of Anthropic, OpenAI and Gemini that has one; the model is `list_ai_models`' pick for it (the stored `agent_model_<provider>` if the provider still lists it, else the default by name, stored now). Hanger's own MCP server (`<app> mcp --agent <id>`, environment `HOME` and `PATH` only) is the run's tool set, plus a `submit_answer` tool whose arguments are the answer and, when the run is given a skill source (the app's own start gives it GitHub, through the person's `gh`), `search_skills`, a read-only search that runs in the app and not in the child (its caps and cleaning are in `agent/host_tools.rs`; the request it makes is in `docs/telemetry.md`). The model is asked to write the answer as text blocks inside the call, and the schema offers them. A run that streams is also asked, by one more sentence at the end of the system prompt (`STREAM_ANSWER_SENTENCE`), to write its whole answer as plain text first and then call `submit_answer` with the references it used and the same text in a text block (contract F): the plain text is the preview and the call's text block is the answer. The sentence is fixed text, so a streaming run sends the provider nothing more about the person than a plain one does; a run that does not stream gets the prompt it always had. Hanger also defines what happens when the call holds no text: when the reply that carries the call has prose and the call holds no text block with anything in it, that prose leads the validated answer as one text block, and the call's references follow it. It is validated like any text block (control and format characters removed, 16,000 characters in all). Text from an earlier reply that was nudged is never carried over. A reply with text and no call is still not an answer and is nudged once. The run gets its own folder under `<data>/agent/runs/<id>/` (0700; files 0600) holding `scope.json` while it is live, `record.json` after and `turn.json` when the run ends. The key goes into one request header to the provider's own origin and nowhere else: not a URL, a body, a file, an event, the record, an error or the MCP child's environment (`gh` and `claude`, the vendor CLIs, run with an allowlisted environment: `docs/findings.md`). The question goes to the provider and is kept in two places on disk. `record.json` holds a SHA-256 of it and a `title` (its first 60 characters, trimmed to one line), so the opening of the question is on disk there; it also carries the provider's id as `engine_id`, the model as `engine_version`, where the key came from as `key_source` (`keychain` or `shell`), `tokens`, and the `thread_id` the run was given (`null` for a run from before threads). `turn.json` (0600, written once as the run ends, best effort, before `finished` is sent) holds `{ question, tool_calls, answer, outcome, worked_ms }`: the question as asked, without its subject line, the names of the tools the run called, the validated answer (`null` when the run gave none), the outcome, and how long the run worked in milliseconds (the figure `finished` carries; absent from a file written before it existed). It never holds a preview, narration or reasoning. It holds no key, header or path. The one provider text in it besides the validated answer is a failed outcome's `detail`: the HTTP status, the provider's own error status and its error message, with the run's key and anything shaped like one removed and each text cut to 200 characters. A secret typed into a question stays in `turn.json` whole, and the first 60 characters of one stay in `record.json`'s `title`. Both files are local and owner-only; `turn.json` also goes into later requests of the same thread, to the provider the person picked. When the run ends, after `record.json` is written, its `scope.json` is deleted; the record and the rest of the folder stay. Events arrive on `on_event`, a Tauri `Channel`, not an `app.emit` event. A run is capped at 12 provider requests, 200,000 tokens summed over the provider's usage figures, 120 seconds per request (a request that is not streamed) and 10 minutes in all.

- **Command Name:** `start_agent_run`
- **Arguments:**
  - `subject`: `{ kind: "machine" } | { kind: "engine", engine_id: string } | { kind: "asset", asset_id: string }`
  - `question`: `string` (1 to 2000 characters)
  - `threadId`: `string | null` (a uuid, lowercase and hyphenated, the webview mints on the first question of a thread and sends with each one; any other spelling is `bad_thread`; `null` starts a run that belongs to no thread). The earlier turns are never sent from the webview: Hanger reads them from the run folders whose `record.json` names the thread (see entry 68), so a thread cannot be forged, and only from the 300 most recently modified run folders, so a thread older than that starts over with no memory. Of the thread's finished runs that left a text answer it replays the last 6, then as many of those, newest first, as fit 12,000 characters of questions and answers together, each answer cut at 2,000 characters. A replayed turn is the question as asked and the answer's `text` blocks joined by blank lines; asset, engine and proposal blocks are left out, and no tool call or result from an earlier run is replayed. Each goes to the provider as a user message and then an assistant text message, ahead of the new question, which alone carries the subject line. A uuid with no runs yet is a new thread.
  - `onEvent`: `Channel<AgentEvent>`
- **Response:** `string` (the run id) or `string`. `Err` is a code, and nothing a provider said: `empty_question`, `question_too_long`, `bad_thread` (`threadId` is not a uuid; checked before anything starts), `settings_unreadable` (the store holding the preferences will not open), `busy`, `unknown_engine`, `not_found` (an asset the store does not know), `not_scanned_yet`, `store_unreadable`, `no_key` (no provider has a key), `authentication_failed`, `rate_limited`, `provider_error` and `unreachable` (the provider's model list refused or could not be reached, so nothing started), `no_model` (the list gave no model Hanger can use), `not_saved`, `no_executable` (Hanger cannot find its own executable). `no_engine`, `not_installed`, `version_unknown` and `needs_update` were this command's codes while it ran `claude`; it no longer returns them. An asset subject needs an annotation (`get_asset_annotations`; engine-global roots only), so the Ask bar offers asset questions only for an annotated asset. The new question names the subject by its public id (`This question is about the whole machine.`, `... the engine {id}.` or `... {~/-style id}.`), a blank line, then the question; the record's hash and `turn.json` hold the question alone. When the app quits, the live run's MCP child group is killed (`RunEvent::Exit`).

In a debug build only, `HANGER_AI_MOCK_PROVIDER=http://127.0.0.1:<port>` points all three providers at that origin and keeps the keys in memory instead of the Keychain (every key command shares that one store), so a screenshot run reaches neither the Keychain nor a provider. The name is compiled out of release builds; `agent_run_tests.rs` pins that it appears once, in a `cfg(debug_assertions)` item. `HANGER_DEV_NO_KEYCHAIN=1`, also debug only, skips the Keychain without a mock: `set_ai_key` and `clear_ai_key` answer `keychain_unavailable`, and a lookup reads as no saved key, so `get_ai_key_status` and a run take the key from the login shell (`dev_no_keychain_tests.rs` pins that the name appears once, in a `cfg(debug_assertions)` item). `scripts/dev-mock-provider.mjs [port]` is a dependency-free stand-in for all three providers on 127.0.0.1 (a model list, then a `list_engines` call, then a `submit_answer` call whose text block says how many earlier turns the request carried; a question that says `contract` gets prose and a references-only call instead, and one that says `nudge` gets a prose-only reply first, so Hanger nudges; a refusal when the question says `refuse`; a question that asks to find a skill ("Find a skill for terraform") gets a `search_skills` call with the word after `for`, then an answer that says how many results came back or why the search was not available; a 401 with no key), and `agent_dev_mock_tests.rs` drives it with the app's own wires.

### AgentEvent Schema
Tagged by `kind`, in this order: `started { run_id }`; then any number of `tool_called { tool, detail? }` (`tool` is Hanger's own tool name; `detail` is a `search_skills` call's query as Hanger sent it, after its checks: 2 to 80 characters of letters, digits, spaces and `+ # . _ -`, every word one the person used in their questions in the thread, none shaped like a key; absent for every other call and for a search that was refused; `turn.json` keeps tool names and not these words, so a chat reopened from disk shows titles only) and `proposal_filed { proposal_id }`; then, when the run answered, one `answered { answer }`; then one `finished { outcome, turns, tokens, ttft_ms, worked_ms }`. A run that **streams** also sends `turn_started { turn }`, `text_delta { turn, text }`, `tool_finished { tool, ok, ms }` and `turn_ended { turn, calls }`, described below; a run that does not stream sends none of them and its events are exactly the ones listed here. No provider streams yet: `Wire::streams` is false for all three, so no run does until a later change sets it for a provider that has a committed recording. Gemini's keyed runs of 2026-12-01 did not meet the bar for it (`docs/TODO.md` T49), so it is dark. `worked_ms` is the milliseconds from `started` to `finished`, always a number. `ttft_ms` is the milliseconds from `started` to the first `text_delta` of the run's last turn (the one `turns` counts), stamped when the run loop receives the delta, so up to 50 ms before the coalescer sends it, a number or `null`; it is `null` when the run did not stream or that turn showed no text, and an earlier turn's narration does not count. `turns` is the replies the run asked a provider for (a call that got 429, 500 or 503 is made once more, after about 2 s or the reply's `Retry-After` up to 10 s, and the retry is not a turn; a call that has not started replying within 30 s gets the same one retry, then ends `failed { code: "unreachable" }`, and a non-streaming reply starts when it is whole, so 30 s is also the longest one may take; a streamed reply's headers arrive at once, so that 30 s bounds only the headers, and a stream is bounded by an idle limit instead: 30 s without a byte, which gets one silent retry when nothing was shown yet and otherwise ends `failed { code: "unreachable" }`, with no 120 s total) and `tokens` what the provider said the run used, `null` if it never said. `answer` is `{ blocks, shortened? }`, each block tagged by `kind`: `text { text }`, `asset { asset_id }`, `engine { engine_id }` or `proposal { proposal_id }`. Hanger validates it in Rust: text has control and format characters (except newline) removed and is capped at 16,000 characters in all (the answer schema carries the same `maxLength` on each text block). Text over the cap is cut at the last paragraph break, else the last line break, else the last whitespace, and at the cap only inside one unbroken run; trailing whitespace is trimmed and nothing after a cut block is let through. `shortened` is `true` when any text was cut or a text block was dropped for lack of room, and is absent otherwise (an answer saved without it reads as `false`); Hanger sets it itself and ignores one the model sends, and the cut text is not kept; an asset id is the public id the tools gave the model, mapped back to the one real key in the run's scope (a machine run: in the store's annotations) and dropped if no key or more than one has it, an engine id is kept only if it is in the run's scope (an engine key such as `claude_code` is mapped to its registry id), a proposal id only if the run filed it; ids are 1 to 512 characters with nothing invisible or control, and blocks carry ids and never names. An answer that fails that check, or has no block left after it, ends the run as `failed { code: "unreadable_answer" }` with no `answered` event. `outcome` is tagged by `kind`: `answered`, `tokens_reached`, `turns_reached`, `cancelled`, `timed_out` or `failed { code, detail? }`. A `failed` code is a fixed string, never the provider's words: `authentication_failed` (401, 403), `rate_limited` (429), `provider_error` (any other non-2xx, or a reply Hanger cannot read), `unreachable` (no connection), `refused` (the provider declined), `no_answer` (two replies with no `submit_answer`), `unreadable_answer`, `unexpected_tool` (a tool name Hanger did not offer), or a code of the MCP child that ended the run as it was (`mcp_start`, `mcp_closed`, `mcp_timeout`, `mcp_protocol`). When a provider's reply ended the run (`authentication_failed`, `rate_limited`, `provider_error`), `detail` is `{ http_status, status?, message? }`: the HTTP status, the provider's own error status or type (a 2xx reply's `finishReason` when it has no error), and its error message, each at most 200 characters, with the run's key and anything shaped like a key replaced by `<redacted>` and `observe::redact`'s flag, header and URL rules applied (`wire::provider_detail`). `detail` is absent when no reply was read (`unreachable`, `refused`, a body over 4 MiB, the MCP child's codes) and its `status` and `message` are absent when the body had none; show it as plain text. #### The events of a streamed run
Sent only when the run streams. Field names are exactly these.
- `turn_started { turn: number }`: a provider request begins. `turn` counts from 1 and is the request's own number; the one silent retry of a request is not a new turn and sends nothing.
- `text_delta { turn: number, text: string }`: preview text of that turn, in the order the provider wrote it. It is model text, so it has passed the same cleaning as an answer's text (`validate`: control and format characters removed, newlines kept) in Rust before it leaves, and each turn's preview stops at 16,000 characters, the answer's cap. Deltas are coalesced: text waits and goes out on a 50 ms tick, before any event of another kind, when the next turn's text starts and when the reply ends, in frames of at most 4 KB. So a delta is neither one provider chunk nor one word, and text of different turns never shares a frame. Plain text only: draw it as text. A preview is not the answer: `answered` replaces it, and a run that ends any other way (`cancelled`, `timed_out`, `failed`, `tokens_reached`, `turns_reached`) gives no answer, so the webview is to remove the preview. Text still waiting in the coalescer when a run ends without an answer is dropped, never sent; text already sent as previews before a failed or cancelled run is the webview's to remove, since the coalescer drops only what it still holds.
- `tool_called { tool, detail? }`: the tool is now running, on the MCP child or, for `search_skills`, in the app; `detail` is as above. `tool_finished` follows a `search_skills` call too.
- `tool_finished { tool: string, ok: boolean, ms: number }`: sent after `tool_called` for the same call once the child has answered; `ok` is `!is_error`, `ms` is how long the child took. Not sent for a call that never ran (arguments that were not an object, or beyond the eighth in a reply). No result text, ever.
- `turn_ended { turn: number, calls: number }`: the reply of `turn` is complete and every `text_delta` of it has been sent. `calls` is the Hanger tool calls in it that will now run, at most 8, and never counts `submit_answer`: it is 0 for the reply that calls `submit_answer` (no other call in it runs) and for a reply with no call. `calls > 0` means that turn's text was narration before tools, whose `tool_called` events follow. `calls == 0` means the text is a candidate answer: the answer if that reply called `submit_answer`, a preview a nudge will replace if it did not (a reply with text and no call is nudged once, ruling 1 of the Ask streaming plan). Not sent for a reply that ended the run (`refused`, `unexpected_tool`, or a reply Hanger could not read).
- Order within a run is the order of emission: `started`, then per turn `turn_started`, its `text_delta`s, `turn_ended`, then that turn's `tool_called` / `tool_finished` pairs; `proposal_filed` between them as filed; then `answered`, then `finished`.
- A stream that fails ends the run `failed { code: "provider_error" }` and is not retried (only a stream that goes quiet is, above): an error object in a frame, a stream cut before its terminal event, a frame that is not JSON, or more than 4 MiB. An error frame's words go through the same `detail` rule as a failed reply's, with `http_status` the stream's own 2xx (an error inside a stream has none of its own) and the provider's error status in `status`; a cut or unreadable stream carries no `detail`. A 2xx that is not `text/event-stream` is read whole, as a reply is today.

No event but `answered` and `text_delta` carries model prose, and `text_delta` carries it only as the cleaned, capped preview above; `tool_called`'s `detail` is the one other model text, words the person used, checked word by word in Rust (which words, and in what order, is the model's), and a search result's name, repository or description is in no event; none but a `failed` outcome's `detail` carries provider text (an error frame's words, cleaned, among them); none carries a key, a path or a config value.

---

## 58. cancel_agent_run

Interrupts the live run. Proposals it already filed stay in the queue until they expire.

- **Command Name:** `cancel_agent_run`
- **Arguments:**
  - `runId`: `string`
- **Response:** `null`. `Err` is `"not_running"` when `runId` is not the live run. The run then ends with a `finished` event whose outcome is `cancelled`.

---

## 59. resolve_asset_keys

Maps inventory paths to the key their annotation carries. A row's path is the spelling the walk found; `get_asset_annotations` keys an asset by the stored, canonicalised path, and the two differ wherever a symlink sits between them. The webview asks once per inventory and reads annotations through the answer.

- **Command Name:** `resolve_asset_keys`
- **Arguments:**
  - `paths`: `string[]` (a skill's folder, a rule's or subagent's file, or a `config_path:name` registration key)
- **Response:** `{ [path: string]: string }`, holding only the paths the store has an asset under. A path equal to its key is included.

---

## 60. set_ai_key

Saves the key the person typed for one provider in the macOS Keychain (service `com.rkarthik.hanger.ai-keys`, account the provider id). It is the one inbound secret in this contract: the webview sends a key once, from a write-only field, and no command returns one. One trailing newline is trimmed (a paste usually brings one). The value is never logged and is not written anywhere else. It does not touch a key in the person's shell.

- **Command Name:** `set_ai_key`
- **Arguments:**
  - `provider`: `"anthropic" | "openai" | "gemini"`
  - `key`: `string` (1 to 512 bytes after the trailing newline is trimmed)
- **Response:** `null`. `Err` is a fixed code and never text from the platform or the value: `unknown_provider` (the id is not one of the three, matched exactly), `empty_key` (empty or only whitespace), `key_too_long` (over 512 bytes), `keychain_unavailable` (the Keychain could not be reached, refused the write or is locked).

---

## 61. clear_ai_key

Removes the key saved for one provider. A key that is not there is a success. A key set in the person's shell is not touched.

- **Command Name:** `clear_ai_key`
- **Arguments:**
  - `provider`: `"anthropic" | "openai" | "gemini"`
- **Response:** `null`. `Err` is `unknown_provider` or `keychain_unavailable`.

---

## 62. get_ai_key_status

Where each provider's key comes from, in the order the Ask bar offers them. It asks the Keychain once per provider, then the login shell once for the providers the Keychain lacks (a script that prints a marker per provider that has a non-empty variable and never a value; for Gemini the variable is `GEMINI_API_KEY`, else `GOOGLE_API_KEY`). The Keychain wins over the shell. A Keychain that cannot be read counts as "no key there", so a locked Keychain does not hide a key in the environment. It takes a moment when the shell is asked.

- **Command Name:** `get_ai_key_status`
- **Arguments:** none.
- **Response:** `AiKeyStatus[]`, one per provider, in the order `anthropic`, `openai`, `gemini`. It cannot fail.

### AiKeyStatus Schema
- `provider`: `"anthropic" | "openai" | "gemini"`
- `state`: `"keychain" | "shell" | "none"`. Where the key comes from, never the key.

---

## 63. list_ai_models

The chat models one provider offers, and the one in force. It asks the provider's list endpoint once (Anthropic `GET /v1/models`, OpenAI `GET /v1/models`, Gemini `GET /v1beta/models`, one page: Anthropic and Gemini are asked for up to 1,000, OpenAI sends its whole list) with the saved key, else the shell's, in a request header and nowhere else. Models kept are those that can call tools: Anthropic all; OpenAI ids starting `gpt-`, `o` and a digit, or `chatgpt`, minus any with `audio`, `realtime`, `transcribe`, `tts`, `image`, `embedding`, `moderation` or `search`; Gemini those whose methods include `generateContent`, minus any with `embedding`, `image`, `tts`, `live` or `aqa`. `selected` is the `agent_model_<provider>` preference if the provider still lists it; otherwise the default, which is stored now. The default is the newest of the small fast family by name (Anthropic `haiku`; OpenAI a `gpt-` id with `mini`; Gemini `flash` without `lite`, `image`, `tts` or `live`), newest by the provider's own release time, else by the version in the name. With no match `selected` is `null` and nothing is stored: Hanger writes no model id down. A run calls the same resolution before it starts. This command writes the preference, so it is not a pure read.

- **Command Name:** `list_ai_models`
- **Arguments:**
  - `provider`: `"anthropic" | "openai" | "gemini"`
- **Response:** `ModelChoices`, or an `Err` code: `unknown_provider`, `no_key`, `authentication_failed` (401, 403), `rate_limited` (429), `provider_error` (any other failure status, or a reply that is not the expected JSON), `unreachable` (no connection or no TLS), `settings_unreadable`. No code carries text from the provider.

### ModelChoices Schema
- `models`: `string[]` (the provider's own ids, in the order it listed them)
- `selected`: `string | null`

---

## 64. set_ai_model

Stores the model the person picked for one provider, as the `agent_model_<provider>` preference. It does not ask the provider whether the model exists; a pick the provider no longer lists is replaced by the default the next time the model is resolved (`list_ai_models`, or the start of a run).

- **Command Name:** `set_ai_model`
- **Arguments:**
  - `provider`: `"anthropic" | "openai" | "gemini"`
  - `model`: `string` (1 to 100 characters of `A-Z a-z 0-9 . _ : / -`, with no `..` and no leading `/`, so an id cannot read as a path)
- **Response:** `null`. `Err` is `unknown_provider`, `invalid_model` or `settings_unreadable`.

---

## 65. set_agent_provider

Remembers which provider the Ask bar runs, as the `agent_provider` preference. Only a provider that has a key, in the Keychain or the login shell (asked once, like `get_ai_key_status`). `"auto"` is the other value: it stores the word `auto`, which names no provider, so the run goes back to the first of `anthropic`, `openai`, `gemini` that has a key. It needs no key and changes no stored model.

- **Command Name:** `set_agent_provider`
- **Arguments:**
  - `provider`: `"anthropic" | "openai" | "gemini" | "auto"`
- **Response:** `null`. `Err` is `unknown_provider`, `no_key` or `settings_unreadable`.

---

## 66. get_agent_setup

What the Ask bar needs before it asks a question; it replaced `get_agent_readiness` (entry 56, removed). It asks the Keychain and the login shell as `get_ai_key_status` does, and reads the stored preferences; it asks no provider. `selected` is the provider a run would use: the `agent_provider` preference if that provider has a key, else the first of `anthropic`, `openai`, `gemini` that has one, else `null`. `auto` is true when `selected` was not picked (nothing stored, `auto` stored, or the stored provider has lost its key), and with nothing keyed. `busy` is whether a run is live (one at a time).

- **Command Name:** `get_agent_setup`
- **Arguments:** none.
- **Response:** `AgentSetup`, or `Err` `settings_unreadable`.

### AgentSetup Schema
- `providers`: `{ provider: "anthropic" | "openai" | "gemini", state: "keychain" | "shell" | "none", model: string | null }[]`, in that order. `state` is where the key comes from, never the key. `model` is the stored choice, not checked against the provider's list; `null` until one is picked.
- `selected`: `"anthropic" | "openai" | "gemini" | null`
- `auto`: `boolean`
- `busy`: `boolean`

---

## 67. list_agent_threads

The history list behind the Ask bar: the threads whose runs left a `thread_id` and a `title`, newest first, at most 30. It reads each run folder's `record.json` and nothing else (a thread whose `turn.json` is gone still lists), and only the 300 most recently modified run folders (the folder set has no retention, so a thread older than that is not listed). A thread's `title` is its first titled run's and its `started_ms` the start of its latest run, so a continued thread rises. Runs from before threads have no title and are not listed.

- **Command Name:** `list_agent_threads`
- **Arguments:** none.
- **Response:** `ThreadSummary[]`.

### ThreadSummary Schema
- `thread_id`: `string` (a uuid)
- `title`: `string` (the first question's first 60 characters on one line)
- `started_ms`: `number` (Unix milliseconds)

---

## 68. get_agent_thread

The turns of one thread, for display, oldest first by `started_ms`. It reads `turn.json` for the runs of that thread only (same 300-folder bound as entry 67); a run whose `turn.json` is missing or unreadable, such as one still live, is skipped. The next question sent with this `threadId` (entry 57) continues it.

- **Command Name:** `get_agent_thread`
- **Arguments:**
  - `threadId`: `string` (a uuid)
- **Response:** `ThreadTurn[]`. `Err` is `bad_thread` when `threadId` is not a uuid. A uuid with no runs answers `[]`.

### ThreadTurn Schema
- `run_id`: `string`
- `question`: `string` (as asked, without the subject line)
- `tool_calls`: `string[]` (Hanger's tool names, in call order)
- `answer`: `{ blocks, shortened? } | null` (the validated answer of entry 57's `AgentEvent` schema, `shortened` included when it was `true`; `null` when the run gave none)
- `outcome`: the `outcome` of entry 57's `AgentEvent` schema (`answered`, `tokens_reached`, `turns_reached`, `cancelled`, `timed_out` or `failed { code, detail? }`, the `detail` of a provider's failed reply kept as the run ended)
- `worked_ms`: `number | null` (how long the run worked, the figure its `finished` event carried; `null` for a turn saved before the figure existed, and always present as a key, never undefined)
- `ended_ms`: `number | null` (when the run ended, in milliseconds since the epoch, read from the run's `record.json`, so no `turn.json` gained a field; `null` when that record never got an end, and always present as a key. The Ask card prints it as the time under the last answer; a turn with `null` prints none)

---

## 69. check_new_server

Judges a parsed server entry before it is written, for each first-cut engine at one scope. It takes the entry the person is adding (`NewServer`: the launch command and arguments or the URL, the name, variable and header names; never a literal env or header value, nor the value of an `-e` or `--env` pair in a docker, podman, nerdctl or finch launch, which the webview drops before this call). It answers codes and field names only. The entry crosses IPC as the person's own configuration: the judge refuses a token-shaped argument, a `NAME=value` after an `-e` or `--env` anywhere in a docker, podman, nerdctl or finch launch (whatever the value; every word is read and no image is looked for, so a flag after the image is read too, a rare false refusal that is accepted), a URL's user name or password, any query, fragment or `@` that `sanitise_url` would cut, and a token-shaped name, variable or header name, a server's name included; and the reply never carries any text it was sent. A secret that is not credential-shaped and sits in some other argument is not found by anything here. Reads engine config files and trust lists (a target file is read whole, whatever its size), resolves the engine command's path, which may start the person's login shell to learn `PATH` (once it answers; asked again if it does not, with a time limit), and runs `git ls-files`; writes nothing; starts no engine.

- **Command Name:** `check_new_server`
- **Arguments:**
  - `server`: `NewServer`
  - `project`: `string | null` (optional): as `add_mcp_server`'s. An unlinked path, or a store that cannot be read, is `not_found`.
  - `copyFrom`: `string | null` (optional): as `add_mcp_server`'s, so a copy's literal values count in the verdict: a plain literal env value on a URL entry, or a literal header value on a command entry, is `launch_mismatch` for every engine (a limit in the verdict). A source that cannot be copied is not a verdict but an `Err`, with the code `add_mcp_server` answers for it.
- **Response:** `NewServerCheck`. `Err` is a `SwitchFailure` code: `not_found` (an unlinked repository, a store that cannot be read, a source that is not there) or one of the copy source's own refusals: `read_only`, `unparseable`, `no_entry_write`, `var_refused`, `secret_in_entry` (a secret literal in the source, a credential-shaped key or a credential in its launch), `input_reference`, `url_has_credentials`, `url_has_query` or `launch_mismatch`. A copy source whose docker, podman, nerdctl or finch launch has a literal `-e NAME=value` is `secret_in_entry` too, whatever the value: a literal env value never crosses.

### NewServerCheck Schema
- `fields`: `FieldProblem[]` (each refusal of `entry::check`, on the field that caused it; empty when the entry is clean)
- `findings`: `ConfigFinding[]` (what Needs review would raise, none for an entry that is over a size cap; `key` is the kind of place the finding was, `arg`, `launch`, `userinfo`, `url-username` or a runner's name, never a flag or a query key)
- `engines`: `EngineVerdict[]` (always four, in the order Claude Code, Codex, Gemini CLI, Antigravity CLI)

### FieldProblem Schema
- `field`: `string` (`name`, `launch`, `env`, `headers`, `env.<i>.key`, `env.<i>.var`, `header.<i>.name`, `header.<i>.var`; a fixed spelling and an index, never text that was sent)
- `code`: `SwitchFailure` (`name_refused`, `key_refused`, `var_refused`, `secret_in_entry`, `bearer_not_authorization`, `launch_mismatch`, `input_reference`, `input_too_large`)

### EngineVerdict Schema
- `engine_id`: `string`
- `take`: `{ kind: "ok" }` or `{ kind: "limit", code }`, where `code` is the `SwitchFailure` the write would answer. It names only what a write can find without running anything: a refusal of the entry or the engine's row, a repository the engine does not trust, a tracked file, a missing engine command, a name already declared, a config that does not parse. What only a write finds (`would_not_come_back`, `cli_failed`, `not_verified`, `changed_since_read`, `write_failed`) is never in a verdict. `ok` means Hanger would write it, not that the engine reads it.
- `note`: `null`, or `"variable_substituted"` on a row whose `take` is `ok`: the entry's command or an argument holds `${NAME}` or `$NAME` and this engine replaces it with a variable's value when it starts the server (Claude Code for `${NAME}`, Gemini for both; Codex and Antigravity are never noted, they are unmeasured). A warning, not a refusal: it is no `SwitchFailure` and no add code. Always sent, `null` on a limited row; a fixed code, nothing the person sent.

The verdict is the answer of `plan_add` and `plan_add_io`, the two functions `add_mcp_server` calls, so it cannot differ from the write; `mcp_add_gate_tests.rs` asserts that for every cell of its table.

---

## 70. get_skill_sources

The skills Hanger installed itself, and where each came from. It reads `<app data dir>/skill-installs/*.json`, Hanger's own install records (`skill_source::records`), and answers one row per skill: its newest record that is not undone and not replaced. An Update's record names the install it replaces (`update_of`), so while the Update stands the install before it is not current; Undo of the Update marks only the Update undone, and the install is current again. A file that does not parse, is a link, is over 1 MiB or names no folder is left out, so one damaged record hides no other. The webview draws no `gh skill update` for a skill listed here: gh's Update follows the `github-*` keys a skill's own `SKILL.md` carries, which its author chooses, and Hanger's record is what says where a skill came from (plan R2, R9). Nothing in a skill's files is read to answer this.

`changed_locally` is read each time and never stored: `tree::fingerprint` of the folder in the global store against the record's (a byte, a mode bit, a file added or removed; Finder's `.DS_Store` does not count). It is `false` when no folder is there to read, so nothing is claimed about a skill switched off.

- **Command Name:** `get_skill_sources`
- **Arguments:** none.
- **Response:** `SkillSourceRow[]`, ordered by name. It has no `Err`: a missing or unreadable folder is `[]`, and the webview treats a failed call as "not known" and offers no gh Update (`useSkillSources`).

### SkillSourceRow Schema
- `name`: `string` (the store folder's name)
- `repo`: `string` (`owner/name`, as Hanger resolved it)
- `commit`: `string` (40 hex, the commit Hanger staged)
- `changed_locally`: `boolean`

---

## 71. read_install_file

One file of a waiting install, for its card (`mcp_server::approve::install_file`). It reads the staged bytes on this disk, never the network, and answers only for a proposal that is waiting, is an install and lists that exact path, so no other file is reachable by it. Each file is read through a handle that never follows a link, after its size and git blob hash are checked against the proposal's: a staged file that is not what was hashed is `staging_changed`. Every line passes `clean_text` (no control or format character reaches the webview); a tab is four spaces. The webview's command: the Agent and the MCP server name nothing like it (`skill_install_card_tests.rs`).

- **Command Name:** `read_install_file`
- **Arguments:**
  - `proposalId`: `string` (a `Preview.id` of an install)
  - `path`: `string` (one of the card's `files[].path`)
  - `full`: `boolean` (`false`: the first 200 lines, each cut at 2,000 characters with "… N more characters"; `true`: every line whole, up to the 256 KiB a file may hold)
- **Response:** `FileText` or `string` (a code: `not_found`, `not_waiting`, `staging_changed`, `binary`)

### FileText Schema
- `lines`: `string[]`
- `shown_lines`: `number` (the backend's count of `lines`)
- `total_lines`: `number`
- `truncated`: `boolean` (there is more than `lines` shows: lines past the 200th, or a line that was cut)

---

## 72. redo_vendor_change

Puts an install back that its Undo moved aside (`skill_source::undo::redo_install`), by the same `cmd:<uuid>` receipt id the Recent changes row holds. The receipt must be an install's (`program` `skill_install`, one `install:<record id>` reverse); anything else, an id that names no receipt, an install that is not undone and one whose set-aside folder is gone is `not_undoable` and nothing moves. It is the skill switch's own `switch_on` on the backups entry: the folder comes back with `rename_no_replace`, each link Undo removed is put back with its own text, and the entry is removed. It takes the same lock as every other vendor write, so it cannot overlap an Undo. It reads and writes Hanger's data folder, the store and the links Undo removed (each put back with `symlink`, in an engine's skills folder or a linked project, where its own folder still exists), makes no network request and runs no program.

- **Command Name:** `redo_vendor_change`
- **Arguments:**
  - `receiptId`: `string`
- **Response:** `Redone` or `string` (an `UndoError` code)

### Redone Schema
- `links_restored`: `number`
- `links_not_restored`: `number` (links whose own folder is gone, so they could not be put back)

### Failure Codes
`not_undoable`; `already_there` (something is at the skill's place again: the set-aside folder is kept and nothing is overwritten); `changed_since_kept` (the folder in the backups is no longer what was put there; nothing moved); `other_volume`; `write_failed`; and `not_recorded`: the skill **is** back, and its record could not be marked installed. The next start repairs the record (`skill_source::recover`) when the folder is the one that was installed; a Redo of a folder the person had edited before the Undo is not found that way, and its record stays undone.

`changed_since_read` is not a Redo code: the switch it runs never answers it (the webview's line for it is unreachable and harmless). `not_undoable` also covers a link's place taken by something else (nothing moved) and a folder that came back but did not verify (it is back, so the row's "Nothing was changed" is then false: a known limit, recorded in the plan).

A Redo's refusals leave the backup and the place as they were. `changed_since_kept` and a kept folder that is gone are final, so the row stops offering Redo (`redoable`, entry 29); the rest can be cleared by the person, so it stays. Two limits of the start-up repair for a Redo killed before its record write: a Redo of a folder edited before the Undo is not found, and neither is the difference between that kill and a person who removed the backups entry and put the same bytes back (the record is marked installed in both; nothing is moved or deleted).

### Request Example
```json
{
  "receiptId": "cmd:00000000-0000-4000-8000-0000000000c2"
}
```

---

## 73. propose_skill_update

The person's Update of a skill Hanger installed (`skill_source::update::propose`). It starts from the install record and from nothing a skill's own files say: the repository, its id, the folder and the installed commit are the record's. It asks GitHub for the repository (its id must be the record's: a name deleted and made again is `repo_moved`) and its current `HEAD`. The same commit, or a newer one whose folder has the tree sha the record holds, is `up_to_date` and files nothing; neither a folder's tree nor a file is asked for in the first case, and no file in the second. Otherwise it pins, fetches and stages as the Agent's `propose_install_skill` does (`skill_source::pin` and `fetch::stage`: the same caps, the same checks, the same staging) and files an install with `update_of` set, recorded as asked by the person (`PERSON_ASKER`, shown "You"), which waits in the band like any other (entries 25 and 26). Nothing is written to the store: the swap happens only if the person approves (entry 26).

It is the person's command and never the Agent's: no row of `HOST_TOOLS` files an update, `propose_install` refuses an ask with `update_of`, and `skill_update_propose_tests::the_agent_cannot_reach_propose_skill_update_or_read_install_file` fails if the Agent's code or the MCP child's names this command or the file reader. Every refusal that the disk can decide is given before any request is made.

- **Command Name:** `propose_skill_update`
- **Arguments:**
  - `name`: `string` (the store folder's name, as `get_skill_sources` lists it)
- **Response:** `Outcome` or `string` (a code)

### Outcome Schema
- `{ "state": "up_to_date" }`: nothing was filed.
- `{ "state": "filed", "proposal_id": string }`: a proposal is waiting.

### Failure Codes
`no_record` (Hanger holds no current install record of this name, or the name could not be a folder); `not_in_store` (the store path is not a real folder: the skill was switched off, removed by hand or replaced by a link or a file, so there is nothing to update); `queue_full` (five proposals already wait); `already_waiting` (an Update of this install already waits); and, from GitHub, the codes the Agent's install uses: `repo_moved`, `root_skill`, `write_failed`, `source_gone`, `source_changed`, `too_large`, `unsupported_entry`, `binary_executable`, `moved_or_lfs`, `rate_limited`, `unreachable`, `archived` and `not_public`. A refusal leaves nothing staged.

### Request Example
```json
{
  "name": "pdf-tools"
}
```

---

## 74. get_usage_state

Whether Hanger counts calls from session files (`usage::store::usage_state`). The setting is written with `set_preference` (entry 6): `usage_counting` (`"true"` or `"false"`; unset is on). A write that changes it wakes the counting thread (`usage::worker`). Nothing is read from a session file with counting off, or until `onboarding_complete` is `"true"`.

- **Command Name:** `get_usage_state`
- **Arguments:** none
- **Response:** `UsageState` or `string` (`usage_state_failed`: the store could not be read, which says nothing about whether counting is on)

### UsageState Schema
- `counting`: `boolean`, the switch alone: it is `true` before onboarding is finished, when nothing is read yet

---

## 75. clear_usage_history

Deletes every counted call (`usage::store::clear_history`) and records the time, so a call stamped before it is not written again. How far each session file has been read is kept, and no session file is changed.

- **Command Name:** `clear_usage_history`
- **Arguments:** none
- **Response:** `null` or `string` (`usage_clear_failed`)

---

## 76. get_permission_report

What Settings → Permissions draws: whether session files, engine folders and repositories in `~/Documents`, `~/Desktop` and `~/Downloads` could be read (`usage::permissions::report`). No folder is listed or read for the answer; the linked repository paths and those three folders are only resolved. The session files row is what the counting thread's last sweep saw. The other two rows come from the last completed scan, which stores what it could not read in the `scan_access` preference; `start_scan` stores it before it sends `scan://complete`, and the scans inside `get_inventory` and `get_mcp_processes` store it without an event. A cancelled scan stores nothing. A row whose source could not be read has no state.

- **Command Name:** `get_permission_report`
- **Arguments:** none
- **Response:** `PermissionRow[]` (sessions, engines, repositories, in that order) or `string` (`permission_report_failed`)

### PermissionRow Schema
- `id`: `"sessions" | "engines" | "repositories"`
- `state`: `"reading" | "turned_off" | "blocked_by_macos" | "blocked" | "not_readable" | "allowed" | "not_checked_yet" | "nothing_to_read" | null` (`null`: not known)
- `paths`: `string[]` (for `sessions`, at most one path per session folder that met a refusal: the folder or file that refused, or, when that cannot be looked up, the nearest folder above it that can, each listed once; for `repositories`, the linked repositories under `~/Documents`, `~/Desktop` or `~/Downloads`, as resolved paths, whose walk in the last completed scan met a refusal; for `engines`, the scan's refusal lines, identical ones listed once: its warnings that report one, and for reads it was refused without warning, one line per distinct path named, which is the nearest path that can be looked up ([scanning.md](scanning.md), "The access record"))
- `reveal`: `string | null` (the first of them as an absolute path; `null` when there is none or the scan kept only its name)

---

## 77. open_privacy_settings

Opens System Settings at Privacy & Security → Files and Folders. The address is a constant in Rust (`usage::permissions::PRIVACY_SETTINGS_URL`); the webview sends nothing.

- **Command Name:** `open_privacy_settings`
- **Arguments:** none
- **Response:** `null` or `string` (`open_privacy_settings_failed`: the address could not be handed to macOS; success does not say which pane opened)

---

## 78. get_asset_usage

One asset's Usage section (`usage::show::asset_usage`): how often the calls Hanger holds named it in the last 30 days, per engine that loads it or called it. The match is by name (`usage::names`), so two assets of one name count the same calls. A skill also answers to the `name` its `SKILL.md` gives now, and a subagent to the `name` its file gives now and to the file's stem. A typed MCP prompt (`/mcp__<server>__<prompt>`) counts for its server, in `typed`, never in `tools_called`. The reply carries engine names, counts, times and a linked repository's label; no path. The counting thread emits `usage-changed` (no payload) after a sweep that changed the roots' states, the number of calls held, or `usage_first_read_done`, the preference it writes `"true"` after its first sweep with counting on.

- **Command Name:** `get_asset_usage`
- **Arguments:**
  - `target`: `UsageTarget`
- **Response:** `AssetUsage` or `string` (`usage_unknown_asset`: no asset at that path or no server of that name, or a rule, which has no usage; `usage_query_failed`: the store could not be read)

### UsageTarget Schema
- `{ "kind": "asset", "path": string }`: a skill, subagent or MCP server row's `abs_path`; a server row answers for its server's name
- `{ "kind": "server", "name": string }`: an MCP server by name; its tool count comes from the probe cache

### AssetUsage Schema
- `{ "state": "off" }`: counting is stored off
- `{ "state": "not_read_yet" }`: no sweep has finished with counting on
- `{ "state": "no_calls_held", "engines": string[] }`: no engine has a figure, and these engines (display names) are read and counted and hold no call yet
- `{ "state": "counted", "since_ms": number | null, "calls": CallFigures | null, "engines": EngineLine[], "preloaded": boolean }`: `since_ms` is the earliest start among engines with a figure; `calls` is `null` when no engine has one; `preloaded` is whether a subagent's `skills:` names this skill

### CallFigures Schema
- `total`, `by_model` (calls not typed as a command), `typed`, `sessions` (distinct sessions): `number`
- `tools_called`: `number | null` (servers only: distinct tools called)
- `tool_count`: `number | null` (a `server` target only, from the probe cache; never 0: an empty cached list, a failed probe's included, gives `null`. An `asset` target gets `null`, a server row's included)
- `last`: `{ "ts_ms": number, "repo": string | null } | null` (`repo`: the label of the deepest linked repository that holds the call's working folder)

### EngineLine Schema
- `engine_key`: `string` (the `engines.key` form, `claude_code`)
- `name`: `string`
- `calls`: `number | null` (`null`: no figure: Hanger does not count this kind in this engine, cannot read it now and holds no matching call, or holds nothing from it. Before a launch's first sweep ends, and after a sweep that failed, no engine counts as read now)
- `counts_kind`: `boolean`
- `since_ms`: `number | null` (only when this engine's count starts later than the section's)
- `nothing_held`: `boolean` (read and counted now, never recorded a call, no Clear)
- `unread`: `boolean` (a figure from an engine Hanger cannot read now, which includes every engine before a launch's first sweep ends and after a sweep that failed)

---

## 79. get_unused_assets

The global skills, MCP servers and subagents that the engines Hanger counts did not call in the last 30 days (`usage::show::unused_assets`). Calls are matched by the same rules as entry 78. An asset is listed only when it still exists (a skill's `SKILL.md`, a subagent's file, a server's registration in a config file read now), no subagent's `skills:` names it (skills), at least one engine that loads it is counted for its kind, every such engine is read now and holds 30 days of history, and it is older than 30 days (a skill's or subagent's file creation date where macOS gives one, else when Hanger first saw it; a server's earliest first sighting). Rules are never in the answer. Unlike entry 78, the reply carries paths: each listed skill's and subagent's `abs_path`, and each listed server's `{config_path}:{name}` registration keys.

- **Command Name:** `get_unused_assets`
- **Arguments:** none
- **Response:** `UnusedAssets` or `string` (`usage_query_failed`: the store could not be read)

### UnusedAssets Schema
- `{ "state": "off" }`: counting is stored off
- `{ "state": "pending" }`: the counting thread has not finished a sweep since launch, none has ever finished with counting on, or the last sweep failed or was refused while counting is stored on (onboarding not finished, a store error, a panic, or counting turned off during it and back on since), which empties what it saw
- `{ "state": "blocked" }`: no engine is read now, and macOS or the file system refused a session folder
- `{ "state": "short_history", "held_since_ms": number | null }`: no engine read now holds 30 days of history. `held_since_ms` is the earliest start of history among the engines read now; `null` when none has one, or when an engine not read now holds older calls
- `{ "state": "ready", "since_ms": number, "paths": string[], "server_names": string[], "registrations": string[], "figures": UnusedFigures, "tabs": UnusedTabs }`: `since_ms` is 30 days before now; `paths` are listed skills' and subagents' `abs_path`s, `server_names` listed servers' names and `registrations` their `{config_path}:{name}` keys

### UnusedFigures Schema
- `total` (`skills + servers + subagents`), `skills`, `servers`, `registrations`, `subagents`: `number`

### UnusedTabs Schema
What the line under the chip says, tab by tab: `total` (All), `skills`, `servers` (the MCP servers tab, one row per server or per registration) and `subagents`, each `{ "engines": string[], "not_shown": NotShown, "also": { "engines": string[], "names": string[] } | null }`:
- `engines`: display names of engines read now that hold 30 days and count the tab's kind. `skills` and `subagents` never name Codex, which counts servers only; `servers` names every such engine; `total` names those that count a kind with something listed, so it is empty with nothing listed
- `not_shown`: over the tab's kind; `total` over all three
- `also`: the shape entry 80's `also` has, `null` when no listed row of the tab's kind has a loader Hanger does not count for it. `engines` are those loaders' display names, first seen first, without repeats; `names` are the listed rows that have one (a skill's or subagent's `name`, a server's name). `total` gathers both over all three kinds. The pane reads the three kinds' entries instead, one note per kind, and `total.also` stays in the reply unread

### NotShown Schema
Of the assets that exist and had no call and no preload but are not listed, each in the first that applies (an asset nothing loads is in none):
- `uncounted`: `number` (no engine that loads it is one Hanger counts for its kind)
- `waiting`: `number` (an engine that loads it and is counted for its kind is not read now, or holds under 30 days of history)
- `newer`: `number` (younger than 30 days)

---

## 80. get_repo_usage

A repository card's "Its assets, called here" (`usage::show::repo_usage`): the repository's own skills, subagents and MCP servers and the calls made in it in the last 30 days. An asset is the repository's own when the deepest linked repository holding its file's folder is this one, whatever root or scope the store gives it (a skill's `SKILL.md`, a subagent's file, a server's config file, which must still exist); rules and global assets are never rows. A server is one row however many of the repository's files declare it, and its loaders are those files' hosts. A call counts when it matches by the same rules as entry 78 and its working folder is in this repository and in no linked repository inside it; a call with no working folder counts nowhere. A row needs at least one loader Hanger counts for its kind, and is shown when it has a call here, or when every such loader is read now and one of them holds history. The reply carries asset and engine names, counts and times; no path.

- **Command Name:** `get_repo_usage`
- **Arguments:**
  - `root`: `string` (the linked repository's `roots.abs_path`)
- **Response:** `RepoUsage | null` or `string` (`usage_query_failed`: the store could not be read). `null`: counting is stored off, no sweep has finished with counting on, or no row is shown.

### RepoUsage Schema
- `since_ms`: `number` (the earliest start among the shown rows' counted loaders and the engines of their calls: 30 days ago, or an engine's first held call or Clear when later)
- `later`: `{ "name": string, "since_ms": number }[]` (engines whose own start is later than `since_ms`)
- `nothing_held`: `string[]` (engines among those that are read now and hold no call and no Clear)
- `unread`: `string[]` (engines among the shown rows' counted loaders and the engines of their calls that Hanger does not read now: the last sweep found no readable session folder for it, or met a blocked or unreadable one; every such engine before a launch's first sweep ends, and after a sweep that failed, since nothing is observed then)
- `rows`: `{ "name": string, "calls": number }[]` (at most four, most calls first, then by name)
- `also`: `{ "engines": string[], "names": string[] } | null` (engines that load a shown row and that Hanger does not count for its kind, and those rows' names)
- `nested`: `boolean` (another linked repository's path is inside this one's; its calls are counted there, not here)

---

## 81. get_usage_progress

How far the counting thread's sweep has got through the session files, as a share of bytes (`usage::worker::usage_progress`). A sweep lists every session folder before it reads any file. On a first read (no sweep has finished with counting on yet), the total is every listed session file's whole size, and the count starts from what earlier sweeps stored as read, so a read stopped halfway resumes near 50. On a later read, the total is the bytes added since, and the count starts from 0. A file that cannot be read counts as read; bytes written after the listing are not counted in the figure. The figure moves after every megabyte read within a file and after each file. The counting thread emits `usage-progress` with a `UsageProgress` whenever the reply differs from the last one it sent: once a sweep is past its first second and as it moves on, and when the sweep ends, however it ended (`percent` back to `null`), which it also sends when it equals the last one if the sweep was past its first second with a total above zero. The reply names no file and holds no file count and no time estimate.

- **Command Name:** `get_usage_progress`
- **Arguments:** none
- **Response:** `UsageProgress` or `string` (`usage_progress_failed`: the store could not be read)

### UsageProgress Schema
- `first_read_done`: `boolean` (while a sweep runs, whether a sweep had finished with counting on before this one began; between sweeps, whether one has: the `usage_first_read_done` preference)
- `percent`: `number | null` (0 to 99, never 100 while a sweep runs; `null` between sweeps, in a sweep's first second, and when the sweep's total is zero. A first read whose bytes were all read by earlier sweeps answers 99 once past its first second)

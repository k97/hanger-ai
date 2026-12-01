# Hanger's MCP server

Hanger ships an MCP server inside the app: `Hanger AI mcp`. Add it to an
engine and that engine's model can ask about the engines on your Mac and
their skills, rules, subagents and MCP servers. Answers come from Hanger's
store and the engines' config files. The server writes one kind of file: a
proposal, under Hanger's data folder in `mcp/proposals`, readable only by
you. It never writes an engine's config or moves a skill. Hanger's window
does that, after you approve.

It runs without the app open. The engine starts it in the background, it
reads what Hanger's last scan stored, and it exits when the engine closes
it. Until Hanger has finished one scan on your Mac, every tool answers that
it hasn't, rather than reporting an empty machine.

## What it answers

Thirteen tools: five that read and eight that propose or report. These are the descriptions the engine's model reads:

- **`list_engines`**: Lists the engines Hanger finds on this Mac. For each engine that declares MCP servers, says how many are on and how many are off, and what the ones Hanger has measured cost in tokens. Engine folders and config files are read when you call this; the asset totals come from Hanger's last scan.
- **`engine_context`**: Lists one engine's MCP servers: each server's name, its config file, whether it is on, and its tool count and token cost if Hanger has measured it. Reads the engine's config files when you call this. Launch commands, arguments and environment values are left out. Takes an engine_id from list_engines.
- **`find_assets`**: Searches the names and text of the skills, rules, subagents and MCP servers in Hanger's last scan, and the tools of servers Hanger has measured. Returns up to 50 matches, each with its kind, name, path and where it lives. The matching text is not returned. Paths start with ~/.
- **`reach`**: Says which engines read one asset in an engine's global folder, and through which folder link. Takes the asset's id as find_assets returns it. Assets in project folders aren't covered. Uses Hanger's last scan, and checks links on disk when you call it.
- **`findings`**: Lists broken and drifted links in engines' global folders, and files Hanger couldn't parse in any folder, from Hanger's last scan. Duplicates and drift in project folders are left out, so this is less than Hanger's Needs review list. Parser messages are not returned.
- **`propose_server_switch`**: Asks Hanger to switch one MCP server on or off for one engine. Nothing changes yet. Hanger shows the change in its window, and the person using this Mac approves or declines it there. Takes engine_id from list_engines, key as engine_context returns it, and state, on or off. Returns a proposal_id for get_proposal.
- **`propose_skill_switch`**: Asks Hanger to switch one skill in the global store on or off for every engine. Off moves the skill into Hanger's keep, and on puts it back. Nothing changes until the person using this Mac approves it in Hanger's window. Takes asset_id as find_assets returns it, and state, on or off. Returns a proposal_id for get_proposal.
- **`propose_undo`**: Asks Hanger to take back a change it made for an earlier proposal. Nothing changes until the person using this Mac approves it in Hanger's window. Takes the proposal_id of a proposal that get_proposal says is applied and undoable. Returns a proposal_id for get_proposal.
- **`propose_preset_load`**: Asks Hanger to load one of the person's saved presets. A preset switches MCP servers on or off across engines to match how they were when it was saved. Nothing changes until the person using this Mac approves it in Hanger's window. Takes preset, the name the person saved it under, and optionally everything_else_off, true to also switch off every server the preset doesn't name. Returns a proposal_id for get_proposal. propose_undo can take back what it changed.
- **`get_proposal`**: Says where a proposal stands: waiting, applied, undone, declined, expired or failed. A failed one carries Hanger's failure code. Also says whether the change can be undone. Takes a proposal_id from a propose tool.
- **`propose_server_add`**: Asks Hanger to copy one MCP server of this Mac to another engine. Nothing changes until the person using this Mac approves it in Hanger's window, where Hanger shows what the engine's config would gain. Secrets are never copied. Takes engine_id from list_engines and from_key, a server's key as engine_context returns it. Returns a proposal_id for get_proposal. propose_undo can take it back.
- **`propose_server_remove`**: Asks Hanger to remove one MCP server from one engine's config. Nothing changes until the person using this Mac approves it in Hanger's window. Takes engine_id from list_engines and key as engine_context returns it. Returns a proposal_id for get_proposal. propose_undo can take it back.
- **`propose_registry_add`**: Asks Hanger to add a server from the official MCP Registry to one engine, at one exact version. Nothing changes until the person using this Mac approves it in Hanger's window. Hanger reads the Registry's record again when they approve, and adds nothing if it has since been deprecated. Takes engine_id from list_engines, registry_name as the Registry spells it, and version, like 1.4.2. Returns a proposal_id for get_proposal. propose_undo can take it back.

Each of the three files identifiers only: a copy names its source by key, a removal names the server by key, and a Registry add gives the Registry's name, which must have the Registry's own shape (`io.github.x/y`), and an exact version. A proposal holds no entry and no free text. A copy from a server whose entry holds a secret, and any add or remove for an engine Hanger doesn't write to, is refused when it is filed.

On approval Hanger works the change out again and applies it only if it matches what the window showed (a source edited since, or a preview that said it was unavailable, refuses the approval). Then it runs the same add or remove as its own buttons: a copy carries over the source's non-secret literal values file to file, a Registry add fetches the record again and refuses one that is no longer active, and each answers a receipt that Undo takes back. The window shows an add as the lines the file gains (a literal appears by its key name, never its value; a file written on one line is withheld), Claude Code's add and remove as the `claude` command, and a remove from a file only as the server's name and the file. Hanger reads the Registry once for a Registry add's preview, and again at approval.

## Approving a change

A proposal waits in Hanger's window for 10 minutes, and at most five wait at
once. Approve applies it through the same switch the app uses, with a backup
and an Undo. Decline writes nothing. A proposal file is deleted a day after
it was filed.

## What never leaves it

No launch command, argument, environment name or value, skill description,
skill body, tool description or parser message. Paths are written from `~/`,
never with your home folder spelled out.
`src-tauri/tests/mcp_server_boundary_tests.rs` plants each of these in a
fixture and checks that no reply carries one.

Names are cut at 128 characters, with line breaks and other control
characters turned into spaces, because a skill's name is whatever its file
says. `src-tauri/tests/mcp_server_tests.rs` checks that
(`public_name_strips_control_characters_and_caps_at_128`).

## Adding it

Each engine launches the app's own binary with the argument `mcp`. The path
has a space in it, so keep it quoted. Use a Hanger build that includes the
server: an older build ignores `mcp` and opens the app window instead.

**Claude Code**, for every project (`--scope user`):

```bash
claude mcp add --scope user --transport stdio hanger -- "/Applications/Hanger AI.app/Contents/MacOS/Hanger AI" mcp
```

The syntax is `claude mcp add [options] <name> -- <command> [args...]`.
Options go before the name, and everything after `--` is passed to the
server untouched
([Claude Code MCP docs](https://code.claude.com/docs/en/mcp), accessed
2026-11-27). The docs show `--scope user` only with an HTTP server, so the
line above combines the two forms. Not yet run. Check it with
`claude mcp list`, or `/mcp` inside Claude Code.

**Codex**, in `~/.codex/config.toml`:

```toml
[mcp_servers.hanger]
command = "/Applications/Hanger AI.app/Contents/MacOS/Hanger AI"
args = ["mcp"]
```

`command` is the "launcher command for an MCP stdio server" and `args` the
"arguments passed to the MCP stdio server command"
([Codex configuration reference](https://learn.chatgpt.com/docs/config-file/config-reference),
accessed 2026-11-27). Not yet run.

**Other engines** that take a JSON `mcpServers` entry:

```json
{
  "mcpServers": {
    "hanger": {
      "command": "/Applications/Hanger AI.app/Contents/MacOS/Hanger AI",
      "args": ["mcp"]
    }
  }
}
```

Unverified for any particular engine. Check its own docs for the file and
the key it uses.

## Once it is added

Hanger's server is then one more MCP server in that engine's config. After
the next scan it shows up in Hanger's MCP servers list like any other, and
for an engine Hanger can switch, you can switch it off there.

## Agent mode

`<app> mcp --agent <run-id>` is the same server narrowed to one run of
Hanger's own agent. Only Hanger launches it, from the config it writes for
that run; you never add it to an engine. The run id is lowercase hex and `-`,
and the server exits without serving if the id is malformed or the run's
`scope.json` (under Hanger's data folder, `agent/runs/<run-id>/`) is missing.

The scope is what the run was asked about: the whole machine, one engine, or
one asset. Inside it `engine_context` and `reach` answer as they do above.
Outside it they file a read proposal, which you approve or decline in
Hanger's window; the call waits up to two minutes for your answer, and an
approved read is answered for the rest of the run. `find_assets` and
`findings` are always answered, minus what sits outside the scope, with
`outside_scope_count` saying how many were left out and every other count
recomputed over what stays. A scope names an asset by its real key, and an id
that two assets share is never answered from scope.

A model may ask for what Q10 allows, and only that: switch a server or skill
on or off, undo, add or remove a server (by Registry id or by copying an
existing entry), load a preset, and, since round 61 answer 5, install one
skill as a proposal that waits for approval. It may not ask to restore an old
copy, to update a skill, or to install or update plugins. The table is `AGENT_TOOLS` in
`src-tauri/src/mcp_server/agent.rs`, and
`src-tauri/tests/agent_mode_tests.rs` calls each tool to check which verb it
files. A run may have two proposals waiting at once; a third is refused with
`waiting_full` while the user's own engines keep the other slots of the five.
Agent mode writes nothing but proposal files and the run's own `filed` list.

The run has two tools this server does not. `search_skills` searches GitHub for
skills through the person's own `gh`. `propose_install_skill` takes one `result_id` that
search returned and files an install of that skill as a proposal that waits for the person's
approval; it never installs, and until the installer exists (S2.4) a real run is not offered it. Both run in Hanger's own process, from the runner
(`src-tauri/src/agent/host_tools.rs`, one table of tools and the verbs they may file: none for
the search, `install_skill` for the install, and no row may file an update), and this server
stays offline and never reaches a vendor CLI: its guard,
`vendor_cli_boundary_tests.rs`, now covers `src/agent/` as well. The install tool pins the
skill's folder to a commit Hanger resolves itself, fetches and hash-checks every file, and
stages the bytes; the proposal holds only what Hanger resolved, and the card the person
reads shows every file. The search is read only.
Its words must be words the person used, and `docs/telemetry.md` says what it sends.

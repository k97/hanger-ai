# Phase B spike results

Run 2026-11-28, `claude --version` = `2.1.332 (Claude Code)`. Section "Claude" below. This is the **no-key half** only: the keyed runs (Task 1 Steps 3 and 4) were not run because they need Karthik's API key, and no key was read, set or stored. Every `claude` run used `env -i PATH=<PATH> HOME=<fresh mktemp -d>`, so no `CLAUDE*` or `ANTHROPIC_*` variable was inherited, and an empty temp cwd.

## Claude

### Fake server (`fake_mcp.py`, Python stdlib)

```python
#!/usr/bin/env python3
# Fake stdio MCP server: two tools, logs request methods and env var NAMES only.
import sys, json, os, time
LOG = os.environ.get("FAKE_LOG", os.path.join(os.path.dirname(os.path.abspath(__file__)), "fake.log"))
def log(s):
    with open(LOG, "a") as f: f.write(s + "\n")
log("start env_names=" + ",".join(sorted(os.environ)))
log("HOME_is_set=" + str("HOME" in os.environ) + " ANTHROPIC_API_KEY_present=" + str("ANTHROPIC_API_KEY" in os.environ))
log("HOME_value_basename=" + os.path.basename(os.environ.get("HOME", "")))
TOOLS = [
 {"name": "ping", "description": "Return pong immediately.", "inputSchema": {"type": "object", "properties": {}}},
 {"name": "slow", "description": "Sleep 130 seconds then return.", "inputSchema": {"type": "object", "properties": {}}},
]
def send(o): sys.stdout.write(json.dumps(o) + "\n"); sys.stdout.flush()
for line in sys.stdin:
    line = line.strip()
    if not line: continue
    m = json.loads(line); meth = m.get("method"); log("method=" + str(meth))
    i = m.get("id")
    if meth == "initialize":
        send({"jsonrpc": "2.0", "id": i, "result": {"protocolVersion": m["params"].get("protocolVersion", "2024-11-05"), "capabilities": {"tools": {}}, "serverInfo": {"name": "fake", "version": "0"}}})
    elif meth == "tools/list":
        send({"jsonrpc": "2.0", "id": i, "result": {"tools": TOOLS}})
    elif meth == "tools/call":
        n = m["params"]["name"]
        if n == "slow": time.sleep(130)
        send({"jsonrpc": "2.0", "id": i, "result": {"content": [{"type": "text", "text": "pong"}]}})
    elif i is not None:
        send({"jsonrpc": "2.0", "id": i, "result": {}})
```

It logs request methods and the NAMES of its environment variables (never values; for HOME it logs only the basename of the path, to compare dirs).

### Harness (`run.sh`)

```zsh
#!/bin/zsh
# usage: run.sh <label> <extra claude args...>; stdin "call ping"
S=$(dirname $0); L=$1; shift
H=$(mktemp -d); W=$(mktemp -d)
CFG="{\"mcpServers\":{\"hanger\":{\"command\":\"python3\",\"args\":[\"$S/fake_mcp.py\"],\"env\":{\"HOME\":\"$H\",\"FAKE_LOG\":\"$H/../fake-$L.log\"}}}}"
cd $W
echo "HOME=<tmp> cwd=<empty tmp>"
echo "call ping" | timeout 60 env -i PATH="$PATH" HOME="$H" claude --bare -p --tools "" --strict-mcp-config --mcp-config "$CFG" --allowedTools "mcp__hanger__*" --output-format stream-json --verbose --no-session-persistence --max-turns 2 "$@" > $S/out-$L.jsonl 2> $S/err-$L.txt
echo "exit=$?"
echo "--- find HOME"; find "$H" -type f
echo "--- fake log"; cat "$H/../fake-$L.log" 2>/dev/null
echo "$H" > $S/home-$L.txt
```

### Run A: no key, the brief's argv (Step 2)

Command (as in `run.sh a`; `$CFG` = `{"mcpServers":{"hanger":{"command":"python3","args":["<fake>"],"env":{"HOME":"<throwaway>","FAKE_LOG":"<file>"}}}}`):

```
echo "call ping" | timeout 60 env -i PATH="$PATH" HOME="$H" claude --bare -p --tools "" --strict-mcp-config --mcp-config "$CFG" --allowedTools "mcp__hanger__*" --output-format stream-json --verbose --no-session-persistence --max-turns 2
exit=1
```

Stream: 4 lines. `system/ui_invalidate`, `system/init`, one `assistant`, one `result`.

- `init.tools` = `["mcp__hanger__ping","mcp__hanger__slow"]` exactly. PASS (this is a no-key run: tools list is built at session init, before any API call).
- `init.mcp_servers` = `[{"name":"hanger","status":"connected","source":"dynamic"}]`. PASS.
- The server was spawned and answered `server/discover`, `initialize`, `notifications/initialized`, `tools/list` (fake log), all before the auth failure.
- No key: `assistant` message text `Not logged in · Please run /login`, `"error":"authentication_failed"`, `"is_api_error_message":true`, `model:"<synthetic>"`, zero usage. `result`: `subtype:"success"`, `is_error:true`, `terminal_reason:"api_error"`, `api_error_status:null`, `result:"Not logged in · Please run /login"`, `num_turns:1`, `duration_ms:25`, `total_cost_usd:0`, `permission_denials:[]`. **Process exit code 1.**
- Readiness signal for the app: `subtype` is `success` even on failure, so it is useless. Key off `is_error:true` + `terminal_reason:"api_error"` + the assistant event's `error:"authentication_failed"` + exit 1. `init.apiKeySource` = `"none"`.

`find "$HOME" -type f` after the run (HOME shown as `<HOME>`):

```
<HOME>/.claude/plugins/store/cc-plugin-agents-md_builtin-b049b47b3618.json
<HOME>/.claude/backups/.claude.json.backup.<epoch-ms>
<HOME>/Library/Caches/claude-cli-nodejs/<cwd-slug>/mcp-logs-hanger/<timestamp>.jsonl
<HOME>/.claude.json
```

So `--bare` still writes four files under HOME even with `--no-session-persistence` and no key. Contents seen: `.claude.json` top-level keys only `firstStartTime, firstStartVersion, hasResetAutoModeOptInForDefaultOffer, machineID, migrationVersion, opusProMigrationComplete, pluginUsage, seenNotifications, userID` (**no `projects` entry**; no session file); the plugin store file holds one `usage-rows-queued` string; the mcp-logs file holds connection debug lines (connected via stdio in 28 ms). This is the evidence for Decision 9's run-folder `HOME`: Claude writes under whatever `HOME` it gets. Note Claude lists four builtin plugins in `init.plugins` (`cc-plugin-agents-md`, `cc-plugin-telemetry`, `cc-plugin-privacy`, `cc-plugin-plugin-authoring`, path `builtin`) and skills/slash commands, but none add tools.

Fake server log, run A:

```
start env_names=AI_AGENT,CLAUDECODE,CLAUDE_CODE_CHILD_NOTES_DIR,CLAUDE_CODE_ENTRYPOINT,CLAUDE_CODE_LAUNCHED_BY_SESSION_IDS,CLAUDE_CODE_SESSION_ID,CLAUDE_CODE_SIMPLE,CLAUDE_PROJECT_DIR,COREPACK_ENABLE_AUTO_PIN,FAKE_LOG,HOME,LC_CTYPE,NoDefaultCurrentDirectoryInExePath,PATH,__CF_USER_TEXT_ENCODING
HOME_is_set=True ANTHROPIC_API_KEY_present=False
HOME_value_basename=<same as claude's HOME>
method=server/discover
method=initialize
method=notifications/initialized
method=tools/list
```

The `CLAUDE*`, `AI_AGENT` names are set by Claude itself for the child (our `env -i` supplied only PATH and HOME), so the server's env is Claude's, not the caller's.

`system/init` event, key names only (shape; text values omitted): `type, subtype, cwd, session_id, tools[str], mcp_servers[{name,status,source}], model, permissionMode, slash_commands[str], terminal_slash_commands[str], apiKeySource, claude_code_version, output_style, agents[str], skills[str], plugins[{name,path,source}], capabilities[str], analytics_disabled, product_feedback_disabled, served_by_anthropic, uuid, sandbox_enabled, original_cwd, additional_directories[], fast_mode_state, fast_mode_disabled_reason, per_turn_effort_active, ultrathink_available, ultrathink_typed_raises, view_mode`. Note `model` is present (`claude-opus-5-5` by default) and `permissionMode` was `default`.

Sanitised fixture (shape only, text replaced by `"<text>"`):

```
{"type":"system","subtype":"init","tools":["mcp__hanger__ping","mcp__hanger__slow"],"mcp_servers":[{"name":"hanger","status":"connected","source":"dynamic"}],"permissionMode":"default","apiKeySource":"none","claude_code_version":"2.1.332", ...}
{"type":"assistant","message":{"role":"assistant","model":"<synthetic>","content":[{"type":"text","text":"<text>"}]},"error":"authentication_failed","is_api_error_message":true,"session_id":"<id>"}
{"type":"result","subtype":"success","is_error":true,"terminal_reason":"api_error","api_error_status":null,"result":"<text>","num_turns":1,"permission_denials":[],"total_cost_usd":0,"session_id":"<id>"}
```

### Run D: `--append-system-prompt "placeholder"` under `--bare` (no key)

Same command plus `--append-system-prompt "placeholder"`. `exit=1`, no stderr, the flag was accepted (no usage error), init `tools` and `mcp_servers` identical to run A, same auth failure result, same four files under HOME. Accepted at parse and session-init; whether the prompt is honoured by the model is OWED (needs a key).

### Run G: does an mcp-config `env` HOME reach the server (no key)

`env -i PATH HOME=<H>` for Claude, mcp-config `env` `HOME=<H2>` (different directory). Server log: `HOME_value_basename=<basename of H2>`, not H. So **the mcp-config `env` entry overrides HOME for the spawned server. PASS** (g, HOME half). `ANTHROPIC_API_KEY_present=False` in every run, but that is vacuous here (no key was in Claude's env); whether Claude forwards a key to the server is OWED. Files under `H2`: 0; Claude's four files went to `H`.

## Answers (a) to (g)

| | Question | Answer |
|---|---|---|
| (a) | `call ping` called, not denied by Manual mode | OWED, needs the user's key. Run A shows `permission_denials:[]` only because no turn ran. |
| (b) | 130 s `slow` call, then `MCP_TOOL_TIMEOUT=150000` | OWED, needs the user's key. Bears on `AGENT_WAIT = 120 s`. |
| (c) | `apiKeyHelper` | Not run (round 44 Q4). |
| (d) | `--append-system-prompt` accepted under `--bare` | ANSWERED: accepted, exit and init identical (run D). Effect on the model OWED. |
| (e) | `MIN_CLAUDE` | `2.1.332 (Claude Code)` (`claude --version`). |
| (f) | Full stream per run, sanitised | no-key stream captured and sanitised above; keyed streams OWED. |
| (g) | Server env | ANSWERED partly: env var NAMES logged (list above); `ANTHROPIC_API_KEY` absent (vacuous, no key set); mcp-config `HOME` reaches the server. Key forwarding OWED. |

## Step 5 verification

- `init.tools` holds only the two `mcp__hanger__` tools: PASS (no-key).
- (a) denied: not observable without a key.
- `find "$HOME" -type f` lists files Claude wrote: **YES**, four paths (above). No `projects` entry and no session file, but `.claude.json`, a backup, a plugin store file and an MCP log are written. Decision 9's run-folder `HOME` is required; Task 10 should confirm the Decision also covers the `Library/Caches/claude-cli-nodejs` path (macOS cache dir under HOME).
- (g) HOME reaches the server: PASS.

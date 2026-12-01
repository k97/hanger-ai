# The Add server redesign: build plan

Written 2026-12-01 for round 63, answer 2 (Karthik, 2026-12-01, `a15c3fba`): build the
recommended design in `docs/design-ref-prototypes/2026-12-01-add-server-v2.html` (`c5e5d48f`):
a paste box, a read-back card, "Save in" and "Add to" ticks with each engine's limit on its row
before Add, and a result row per engine with its own Undo. Round 62, answers 2 and 3
(`ec84e8be`): one add may reach several engines, each written through Hanger's own path; "Save in"
defaults to the repository when the add starts from one. Research: `docs/plans/research/2026-12-01-add-mcp-server-ux.md`
(`dc59e849`). The three first layouts: `docs/design-ref-prototypes/2026-12-01-add-server-options.html` (`c79b6e62`).

This is a plan. No production code or test changed. Every symbol below was grepped against this
tree on 2026-12-01; where I could not check something it says so. This plan has not been through the
`--plan` stage gate: someone other than its author owes that (CLAUDE.md, Gates).

## 0. Summary and recommendation

**Build design A.** Five decisions carry the plan:

1. **The parser is TypeScript** (`src/utils/pasteServer.ts`). A Rust parser would take the raw
   paste, tokens included, over IPC, and `invariants.md` says one secret goes in over IPC
   (`set_ai_key`) and none comes out. Nothing would go red if that changed: `ai_key_leak_tests.rs`
   scans `Serialize` field names, not command arguments. Rust stays the judge: every reading is
   handed to one new command that runs the write path's own checks. Section 3.
2. **One gate, shared by the card and the writer.** `write_new` (`mcp/switch/ops.rs`) has its
   pre-write checks inline, and `dry_add` repeats them. Extract them once as `plan_add`; `write_new`,
   `dry_add` and the new command `check_new_server` all call it. Each engine's row text is then the
   writer's own refusal code. Section 4.
3. **Several engines are N sequential calls of the existing `add_mcp_server`**, not a new write
   command. It already carries the checks, backup, receipt, `invalidate_previews` and the
   `fold_claude_skills` fold, and a guard pins it. A loop adds nothing Rust has to own, and per-row
   progress comes free. Section 5.
4. **"Added" means written.** Nothing in the app asks an engine what it reads today, and the
   engines' own listings may start the server. Ship without them; name the trust state; leave the
   engine listing to the live check. Section 6.
5. **Four phases, each shipping alone** (section 9): A1 the parser and the gate (no UI, no writes),
   A2 the entry-group notice and Undo (one rescan, telemetry), A3 the screen and the removal of the
   old one, A4 the live checks (the coordinator runs them).

Sizes: A1 L, A2 M, A3 L, A4 M (live, coordinator). Nothing here needs a new crate.

**What I defaulted for Karthik** (details in section 10): ticks are checkboxes, not Switches,
against `DESIGN.md`'s Switch ruling; no silent fall back from "This repository" to Global; Enter reads
only when the line already reads cleanly; a pasted env or header value is always dropped, even a
harmless one; the all-success pane closes (as drawn), so per-engine Undo lasts only while the pane is
open; no engine-listing check ships.

## 1. What I checked, and what the HTML or the research gets wrong

`add-server-v2.html` and the research doc each make claims about code. Checked against the tree:

| Claim | Verdict |
|---|---|
| "Nothing parses these today" (HTML, "What each design needs") | **Partly wrong.** `entry.rs` already parses one JSON entry shape: `split` / `from_entry` read `command`, `args`, `url`, `type`, `env`, `headers`, Codex's `env_vars`, `bearer_token_env_var` and `env_http_headers`, with `reference()` recognising `${NAME}`, `${NAME:-}`, `${env:NAME}` and (only where the engine expands it) bare `$NAME`, plus `has_input_reference` and `bearer_rest`. The TypeScript reader must match those rules, and the shared fixture (section 3) pins that it does. Nothing parses a command line, a URL, a wrapper, a deeplink or a `claude mcp add` line. |
| "`AddEngine.refused` carries only `no_entry_write` or `repo_file_tracked`; `needs_trust` arrives at submit" | **Right.** `App.tsx` builds `addEnginesInRepository` that way. It also conflates two cases: no row at all and no row at this scope are both `no_entry_write`. |
| State 2: "Gemini CLI doesn't trust this repository yet" before Add | **Not buildable today.** `AddTarget` has no trust field; `engine_trusts` runs only inside `write_new`. Section 4 adds it. |
| The row line for `needs_trust` | The existing `needs_trust` line (`READ_ONLY_LINES.needs_trust` in `switchCopy.ts`) says "Hanger can't *switch* its servers here". The HTML's line says "add". A new, add-worded line is needed. |
| "Hanger doesn't write Claude Code servers to a repository" replacing the `no_entry_write` line | Right that the old line is wrong at repository scope ("hasn't confirmed how Claude Code stores them" is false of the user scope). The fix is scope-aware copy for one code, not a new code (section 4). The same holds for `url_unconfirmed` on Codex: "Hanger hasn't confirmed how Codex stores a URL server" is false at global scope where Codex takes URLs; the HTML's "Codex takes command servers only in a repository" is the true line. |
| State 7: "Hanger can't read .gemini/config/mcp_config.json" | **The frontend gets no path.** `ipc.md` entry 53 says the add "never carries a path"; `file(n)` in `switchCopy.ts` falls back to "<engine>'s config". Shipping the HTML line needs a static file label on the target. I defaulted to the no-path line. |
| State 8: "One Undo … the way `useMcpSwitch` undoes a group" | **The precedent is switch-shaped.** `LastGroup` carries `lastEnabled`, its lines come from `groupSwitchedLine`, and `undoGroup` calls `undo_mcp_switch` with **no `project`**. A repository add's Undo needs the project (`undo_file` finds a project file only with it), so an entry group is new work, and reusing `undoGroup` as it stands would fail on a repository add. |
| "Four calls and four receipts, so `announceEntry`…" | Each call to `announceEntry` runs `onChanged` (a rescan). Four calls means four rescans. Plan one rescan per group. |
| Research: "The decision record for round 62 is not in this tree" | Now it is: `ec84e8be`. |

## 2. Decisions this plan rests on

- Design A, recommended: Karthik, round 63 answer 2, `a15c3fba`.
- One add reaches several engines; "Save in" defaults to the repository from a repository screen:
  round 62 answers 2 and 3, `ec84e8be`.
- The screen is the inspector column: `INSPECTOR_MIN_WIDTH` is 384 (`src/utils/inspectorLayout.ts`),
  18px padding. It is not the content column (round 62, `ec84e8be`, "One correction to my own brief").
- Labels: "Global" is a ruled noun (`ui-copy.md`). "Save in", "Add to" and "This repository" exist in the
  current form. New first-time labels in the HTML: "Result", "Done" (and "Try again"); they need
  Karthik's sign-off before they land (`ui-copy.md`; the HTML says so too).

## 3. Question A: the parser

### 3.1 Where it lives: TypeScript

| | TypeScript (webview) | Rust command |
|---|---|---|
| Raw paste crosses IPC | **No.** | Yes, tokens included. Breaks "one secret goes in over IPC" (`invariants.md`) and the HTML's own premise ("a pasted literal is dropped before anything crosses IPC"). `NewServer`'s own comment says "nothing secret crosses IPC". |
| Instant read-back | Yes, per keystroke, no round trip. | A round trip per read. |
| Write path and read-back cannot disagree | Needs controls (below). | By construction. |
| Reuse | Cannot reuse `entry::split`. | Could. |

The deciding row is the first. Rust's guarantee, "the two cannot disagree", is bought back by
three controls:

1. **The reader holds no secret rule for values.** It drops every literal env and header value
   unconditionally, secret-shaped or not (the HTML's state 3). So it needs no `VALUE_PATTERNS`
   mirror. A third copy of the secret predicates is how a bearer token shipped once (`invariants.md`,
   "The two redactors"); this plan adds none.
2. **Rust judges the reading.** The card sends the `NewServer` to `check_new_server` (section 4),
   which runs `entry::check`, `entry::render`, `refuse_new_launch`, and `check_entry`'s findings.
   Command, arguments and URL do cross IPC there, as they already do for `check_mcp_server_entry`
   today; Rust refuses a token-shaped one with `secret_in_entry` (`launch_is_secret`) and the card
   says which field, never the value. The parser's only job is to produce a `NewServer`.
3. **One shared fixture.** `src-tauri/tests/fixtures/paste_cases.json` holds the cases of 3.4. A
   Vitest reads it and asserts the parser's output; a cargo test reads the same file and feeds each
   expected `NewServer` through `entry::check`, `entry::render` for all four engines and the gate,
   asserting the expected verdicts. Add a case in one place and both sides run it. (At least one guard,
   `no-adhoc-registration-format.test.ts`, skips directories named `fixtures` when it walks source.)

What this does not buy: a token-shaped *variable name* or launch argument still crosses IPC (as
today's form already sends it) and is refused in Rust. Say so in the code comment, not "never".
If Karthik wants those caught before IPC, mirror `VALUE_PATTERNS` in TypeScript behind a parity test
that reads `findings.rs` through `rustTables.ts` → `block()`; I do not recommend it, because the
refusal can come back from Rust within one debounce.

### 3.2 Output shape

```ts
type PasteReading = {
  shape: "command" | "url" | "json" | "cli" | "link";   // what the text was
  server: NewServer;               // references only; src/types/newServer.ts
  nameFrom: "pasted" | "argument" | "package" | "host" | "path" | "none";
  dropped: Dropped[];              // see below
  warnings: PasteWarning[];        // codes, each with the field it is about
};
type Dropped = { kind: "env_value" | "header_value" | "inline_env" | "default_value" | "field"; name: string };
type PasteResult = { ok: true; reading: PasteReading } | { ok: false; refusal: PasteRefusal };
```

`Dropped.name` is a variable, header or field **name**, never a value. A dropped field whose name
looks like a secret (`apiKey`) is dropped like an env literal and named the same way. `NewServer`
gains no field. `name === ""` (nameFrom `none`) leaves Name required and Add off.

### 3.3 Rules

**Shape detection**, in this order: a leading prompt (`$ `, `> `) is stripped; a `cursor://`,
`vscode:mcp/install?`, `vscode-insiders:` or `lmstudio://add_mcp?` link is decoded (`name` and
`config`, base64 or percent-encoded JSON; `atob` exists in the webview); text whose first
non-space character is `{` is JSON; `http://` or `https://` alone is a URL; `claude mcp add`,
`claude mcp add-json`, `codex mcp add`, `gemini mcp add` and `code --add-mcp` lines are CLI lines;
anything else is a command line. `npx add-mcp …` is refused (another installer).

**JSON**: a bare entry; `{"mcpServers": {…}}` (Claude Desktop, Cursor, Windsurf, Cline);
`{"servers": {…}}` (VS Code; its `inputs` array is ignored, and any `${input:id}` in the entry is a
refusal, the same rule as `has_input_reference`); `{"context_servers": {…}}` (Zed). Key aliases:
`url`, `serverUrl` (Windsurf), `httpUrl` (Gemini); `type` / `transport` of `stdio`, `http`,
`streamable-http`, `streamableHttp`, `sse` (`ws` is refused). A `command` that holds spaces, with no
`args` and not starting with `/` or a drive letter, is split by the command tokenizer and a warning
is raised. Numbers and booleans in `args` become text. Unknown fields (`timeout`, `disabled`,
`autoApprove`, `cwd`, `envFile`, `description`, …) are dropped and named, because `NewServer` cannot
carry them; the card says so ("Hanger doesn't carry `timeout`").

**Command line**: a POSIX-style tokenizer: single quotes are literal; double quotes honour
`\" \\ \$ \` ` and a newline; a backslash outside quotes escapes the next character only before a
space, a quote, `$`, a backtick, a backslash or a newline (so `C:\tools\x` survives); a trailing
backslash-newline continues the line; curly quotes are read as straight quotes, with a warning. An
unterminated quote is a refusal. Leading `NAME=value` words are inline env: the value is dropped,
`NAME` is kept as a variable (`inline_env`). `docker run … -e NAME=value …` / `podman`: the value is
dropped and `-e NAME` kept, with `NAME` added to the env references so the engine passes it.
(Whether `launch_is_secret` already misses `-e NAME=value` where the value is not token-shaped is
unchecked; reading `launch_pairs` and `redact_launch` suggests it does. A1 pins it with a Rust test.)

**Variables**: a value is a reference when it is `${NAME}`, `${NAME:-}`, `${env:NAME}` or a bare
upper-case `$NAME`; Hanger writes `${NAME}`/the engine's own form either way. `${NAME:-default}`
keeps `NAME` and drops the default (`default_value`). Anything else in an env value is a literal:
dropped, `key` kept, `var` defaults to `key` (the HTML's state 3, which makes Codex's rename limit
never show). A header literal has no valid default (`X-API-Key` is not a variable name):
`var` is left empty, the field is marked, and Add stays off until it is filled. `Authorization:
Bearer <literal>` becomes `scheme: "bearer"` with an empty `var`. `${workspaceFolder}`, `${userHome}`
and the like are refused (`editor_variable`).

**Names**, first match wins: the JSON key; the CLI line's name argument or a link's `name=`; the
entry's own `name` (`code --add-mcp`); the package (`@upstash/context7-mcp` → `context7`; strip the
scope, a version, a leading `mcp-server-` or `server-`, a trailing `-mcp`, `-mcp-server` or
`-server`; `uvx mcp-server-fetch` → `fetch`; a docker image's last path segment without its tag;
`python /x/server.py` → `server`); the URL host (`mcp.context7.com` → `context7`: drop `www.`, `mcp.`,
`api.`, then the registrable suffix). *shortcut: host rule drops the last label, or the last two when
they look like `co.uk`; no public-suffix list, upgrade if a real host comes out wrong.* Then
sanitise to `[A-Za-z0-9_-]`: a *derived* name is rewritten silently; a *pasted* name that changes
is rewritten and a warning says so. Rust's own bar is looser (`name_is_refused`: empty, leading `-`,
a control character), and Claude Code takes only letters, digits, hyphens and underscores (research
doc, §2); the stricter rule is deliberate (section 10).

**Transport**: explicit `type`, `--transport`, `-t` win. A bare URL whose path ends in `/sse` reads
as SSE, with a warning; otherwise streamable HTTP.

### 3.4 What fails, with the exact line

Drafts in the app's voice; no count, no value, no engine name hard-coded. Each needs the
`/humanizer` pass in A3 before it lands (section 8).

| Refusal code | Trigger | Line |
|---|---|---|
| `empty` | nothing pasted | none; Add is off |
| `not_recognised` | prose, a file path alone, a bare word | "Hanger reads a command, a URL or JSON. This is none of those." |
| `json_unreadable` | invalid JSON | "Hanger can't read this as JSON. Check for a missing comma or quote." |
| `json_no_server` | JSON with no `command` or `url` | "This JSON has no server in it. Hanger looks for a command or a URL." |
| `several_servers` | a wrapper with more than one entry | "This block holds more than one server. Paste one at a time." |
| `both_launches` | entry with `command` and `url` | "This entry has both a command and a URL. A server has one." |
| `format_toml` / `format_yaml` | `[mcp_servers.x]` or YAML keys | "Hanger doesn't read TOML yet. Paste the command or the JSON form." (YAML alike) |
| `shell_syntax` | pipe, `;`, `&&`, `\|\|`, redirect, `$(`, backtick, here-doc | "This line chains commands or uses shell syntax. Hanger needs the one command the server starts." |
| `unterminated_quote` | odd quote | "This line has a quote that never closes." |
| `url_unreadable` | URL that does not parse | "Hanger can't read this URL." |
| `url_scheme` | `ws://`, `file://`, … | "Hanger adds servers that run a command or sit at an http or https address." |
| `link_unreadable` | deeplink config fails base64 or JSON | "Hanger can't read the settings in this install link." |
| `installer_command` | `npx add-mcp …` | "That command installs a server with another tool. Paste the server's own command or URL." |
| `editor_variable` | `${workspaceFolder}`, `${userHome}` | "This uses a variable only that editor fills in. Replace it with a path." |
| `input_reference` | `${input:id}` | the existing `input_reference` line in `switchCopy.ts` |

A paste that reads but that Rust then refuses (`secret_in_entry`, `url_has_query`,
`url_has_credentials`, `var_refused`, `launch_mismatch`, `bearer_not_authorization`) is not a parser
refusal: its line is the existing `FAILURE_LINES` entry, drawn under the field (state 6), from the
verdict in section 4. A shell reference as a flag's value (`--token $TOKEN`) is judged a literal by
`launch_is_secret` (`bare_ref` is false there), so it is refused as `secret_in_entry` naming `--token`.
That is a false positive today; the table pins it so a change shows.

### 3.5 Table-driven tests (red first)

Each row is an entry in `paste_cases.json` and a Vitest case; the "ok" ones also run in the cargo
test of 3.1. Inputs (abbreviated):

| # | Input | Expected |
|---|---|---|
| 1 | `npx -y @upstash/context7-mcp` | command, name `context7`, no env |
| 2 | `npx -y @modelcontextprotocol/server-github@1.0.0` | name `github` |
| 3 | `uvx mcp-server-fetch` | name `fetch` |
| 4 | `/usr/local/bin/my-server --port 8080` | name `my-server`, args `["--port","8080"]` |
| 5 | `python3 /Users/x/srv/server.py` | name `server` |
| 6 | `$ npx -y @x/y` | prompt stripped, as 1 |
| 7 | `npx -y "@x/y z" --flag='a b'` | args keep the spaces |
| 8 | `npx -y @x/y \` + newline + `  --verbose` | continuation joined |
| 9 | `“npx” -y @x/y` (curly quotes) | read as straight, warning |
| 10 | `API_KEY=abc123 npx -y @x/y` | env `API_KEY`→`API_KEY`, `inline_env` dropped, no value anywhere in the output |
| 11 | `docker run -i --rm -e GITHUB_TOKEN=abc ghcr.io/x/y:1` | value dropped, `-e GITHUB_TOKEN` kept, env ref added |
| 12 | `cd x && npx y` | refused `shell_syntax` |
| 13 | `npx y \| tee log` | refused `shell_syntax` |
| 14 | `npx -y "@x/y` | refused `unterminated_quote` |
| 15 | `https://mcp.context7.com/mcp` | url, streamable, name `context7` |
| 16 | `https://api.githubcopilot.com/mcp/` | name `githubcopilot` |
| 17 | `https://mcp.asana.com/sse` | sse inferred, warning |
| 18 | `https://x.example.co.uk/mcp` | name `example` |
| 19 | `https://u:p@host/mcp` | reads; the gate refuses `url_has_credentials` |
| 20 | `ws://host/mcp` | refused `url_scheme` |
| 21 | bare entry `{"command":"npx","args":["-y","x"]}` | name from package |
| 22 | `{"mcpServers":{"github":{…,"env":{"GITHUB_PERSONAL_ACCESS_TOKEN":"<your-token>"}}}}` | var kept, value dropped (the HTML's state 3) |
| 23 | same with the key `ghp_` + 24 letters | reads; the gate refuses `secret_in_entry` on the variable, field named, value never echoed (state 6) |
| 24 | `{"servers":{…}, "inputs":[…]}` (VS Code) | entry read, `inputs` ignored |
| 25 | VS Code entry with `"${input:token}"` | refused `input_reference` |
| 26 | `{"mcpServers":{"a":{…},"b":{…}}}` | refused `several_servers` |
| 27 | `{"mcpServers":{"Context 7":{…}}}` | name `Context-7`, warning |
| 28 | `{"url":"https://x/mcp","type":"http","headers":{"Authorization":"Bearer ${TOKEN}"}}` | bearer header, var `TOKEN` |
| 29 | same, `"Bearer abc123"` | bearer header, `var` empty, `header_value` dropped, Add off |
| 30 | `{"serverUrl":"https://x"}` (Windsurf) | url |
| 31 | `{"httpUrl":"https://x"}` (Gemini) | url |
| 32 | `{"command":"npx x","args":[]}` | split, warning |
| 33 | `{"command":"x","url":"https://y"}` | refused `both_launches` |
| 34 | `{"command":"x","timeout":600,"cwd":"/p"}` | `timeout`, `cwd` dropped and named |
| 35 | `{"command":"x","env":{"A":"${A:-fallback}"}}` | var `A`, `default_value` dropped |
| 36 | `claude mcp add --transport http github https://x/mcp -H "Authorization: Bearer abc"` | name `github`, header literal dropped |
| 37 | `claude mcp add --scope project db -- npx -y pkg` | name `db`; the scope flag is ignored with a warning (Hanger asks where after) |
| 38 | `claude mcp add-json s '{"type":"http","url":"https://x"}'` | name `s` |
| 39 | `code --add-mcp '{"name":"pw","type":"stdio","command":"npx","args":["-y","@playwright/mcp@latest"]}'` | name `pw` |
| 40 | `cursor://anysphere.cursor-deeplink/mcp/install?name=x&config=<base64 of an entry>` | read; a decoded `{ "<name>": entry }` is also accepted (the research doc gives that shape; the Cursor page was not re-read) |
| 41 | `[mcp_servers.x]` + `command = "npx"` | refused `format_toml` |
| 42 | `npx add-mcp https://x` | refused `installer_command` |
| 43 | `--token $TOKEN` inside args | reads; the gate refuses `secret_in_entry` naming `--token` |
| 44 | `hello` | refused `not_recognised` |

A mutation proof per rule is part of A1: plant a defect in the tokenizer, the reference rule and the
value-dropping, in a detached worktree, and watch a row go red (`verification.md`, "what would make
this fail?"). One assertion is positive: no value from any input appears anywhere in the serialised
`PasteReading` (a canary string in every literal position).

## 4. Question B: limits before Add

### 4.1 Where the facts live today

- **Per engine and scope**: `registry.rs` → `ENTRY_WRITES` (`EntryRow`: `env_refs`, `header_refs`,
  `urls`). Claude Code has a user row only (`file: None`: its own command writes). Codex has global
  (refs, headers, URLs) and project (variables only). Gemini has global (none of the three) and
  project (variables). Antigravity has global (none).
- **Beyond the table**, in `entry::render`: Gemini and Antigravity refuse any URL (`UrlUnconfirmed`
  before the row is read); Codex refuses SSE (`UrlTransportUnsupported`) and a renamed variable
  (`EnvRenameUnsupported`).
- **Trust**: `ops::engine_trusts` (Codex through `codex_trusts`, Gemini through `gemini_trusts`);
  inside `write_new` only.
- **Tracked file**: `refuse_if_tracked` (git), also `write_new`, and `add_targets_in` for the flag
  on `AddTarget`.
- **Claude Code**: `claude_cli_for` (the CLI present: `CliNotFound`), `vendor::claude_add`'s name
  check (`AlreadyThere`) and its trial `add-json` (`WouldNotComeBack`).
- **Existing name and file checks**: `entries::add_server` (`AlreadyThere`, `Unparseable`).

`write_new` runs, in order: `entry::check`; `literals_fit`; the row (`NoEntryWrite`); `entry::render`;
`env_refs`/`header_refs` (`RefsUnconfirmed`); `urls` (`UrlUnconfirmed`); `refuse_new_launch`;
`merge_literals`; then by branch: project (`entry_target_in`, trust, tracked), Claude (CLI, then
`claude_add`), file (`read_body`, `add_server`, `safe_replace`). `dry_add` repeats the first seven
at machine scope only (it calls `entry_row`, not `entry_row_for`, so it ignores `Project` rows);
`approve.rs` (the model-facing proposals) calls it. That is two copies of the prefix today.

### 4.2 The function: yes, and it is the writer's own

Extract the prefix into one function and call it from the three places:

```rust
// mcp/switch/ops.rs
pub(crate) fn plan_add(rows: &[EntryRow], engine_id: &str, project: Option<&KnownProject>,
                       server: &NewServer, literals: &Literals) -> Result<Planned, SwitchFailure>;
```

`Planned` holds the row and the rendered entry. It does no I/O. Then:

- `write_new` calls `plan_add`, then does its project / Claude / file branches unchanged.
- `dry_add` calls `plan_add` (gains project awareness for free, so it stops disagreeing with the
  writer there).
- A new `check_for_add` and its Tauri command run `plan_add` for each of `ADD_ENGINES` at the
  scope, then the cheap I/O in `write_new`'s own order: trust, tracked, CLI present, then reading the
  file for `already_there` / `unparseable`. It never runs `claude`, never writes.

```rust
pub enum Take { Ok, Limit(SwitchFailure) }
#[tauri::command] async fn check_new_server(server: NewServer, project: Option<String>,
                  copy_from: Option<String>) -> NewServerCheck;
// NewServerCheck { fields: Vec<FieldProblem>, findings: Vec<ConfigFinding>, engines: Vec<EngineVerdict> }
// FieldProblem { field: "name" | "env.<i>.key" | "env.<i>.var" | "header.<i>.var" | "launch", code }
// EngineVerdict { engine_id, take: Take }
```

`fields` carries `entry::check`'s refusals against the field that caused them (the check today
returns the first one only; `check` becomes a collector for this, keeping `check`'s own contract).
`findings` is `check_entry`'s result, so `check_mcp_server_entry` (entry 52) is subsumed and retired
with the old form. `copy_from` is passed so a copy's literals count (`literals_fit`,
`SecretInEntry`).

**What the preview cannot know**, and the card must not pretend to: Claude Code's pre-flight
(`WouldNotComeBack`, which runs `claude` in a trial folder), `CliFailed`, `NotVerified`,
`ChangedSinceRead`, `WriteFailed`. These are refusals at write time and show in the result row
(state 7). A test lists them so the set is explicit.

**Cost.** `refused_files` calls `search_path().await` each time (it may wait on the login shell
before falling back; `engine_status::resolve`), then runs `git`. The command runs after the parse
settles (debounce ~300ms), not per keystroke, and the card shows the previous verdicts as stale
(Add off) while one is in flight, as `ProfilePreviewSheet` does with `stale`. The real latency is
unmeasured; A1 measures it on this machine before A3 relies on it.

### 4.3 The row text comes from the code

The row's line is `failureLine(code, { engine, scope })` in `switchCopy.ts`. Two codes get a
scope-aware variant through a new `Names.inRepository`:

| Code | User scope | Repository scope |
|---|---|---|
| `no_entry_write` | the existing line | "Hanger doesn't write {engine} servers to a repository." |
| `url_unconfirmed` | the existing line | "{engine} takes command servers only in a repository." |
| `needs_trust` | (not reachable) | "{engine} doesn't trust this repository yet, so Hanger can't add servers here. Trust the folder in {engine} first." |
| `refs_unconfirmed`, `env_rename_unsupported`, `already_there`, … | existing lines | existing lines |

Engine names are always interpolated from the target, never typed (`no-hardcoded-engine-copy.test.ts`
guards strings in the view layer; the HTML's "Codex takes command servers only" must not be a
literal). The HTML's "Takes commands only" lines belong to design B and are not built.

### 4.4 The drift test

1. **Differential, behavioural** (`src-tauri/tests/mcp_add_gate_tests.rs`): for a matrix of
   {four engines} × {user; repository trusted, untrusted, tracked} × {about twelve servers: command,
   command with variables, renamed variable, URL, SSE, URL with headers, Bearer, secret in an argument,
   token-shaped variable name, name already there, unreadable file}, run `check_for_add` and
   `add_at_with` in a throwaway home (`ClaudeCli { program: None }` so Claude Code answers
   `CliNotFound` from both). Assert: `Take::Ok` iff the write succeeds; `Limit(code)` iff the write
   fails with `code`. Red first: write it against today's `write_new` where possible (the engines'
   facts agree); the refactor is then proven by it staying green.
2. **Planted divergence**: add one extra `if` in `write_new` after the `plan_add` call, run the
   matrix, watch a row go red, undo it by inverse edit (never `git checkout`, `shared-checkout.md`).
3. **Coverage of copy**: a Vitest asserts every code `check_new_server` can answer has a non-empty
   line for every {engine, scope}, and that the lines name no engine but `n.engine`.
4. **Structural**: a guard that `write_new`, `dry_add` and `check_for_add` each contain
   `plan_add(`. (A text guard is weak and says so in its comment; test 1 is the real one.)

## 5. Question C: writing to several engines

**N sequential calls of `add_mcp_server`, from one hook (`useAddServer`).** Reasons: the command is
already the unit that checks, backs up, records a receipt, invalidates previews (`ipc_boundary_tests.rs`
→ `the_six_wrappers_send_codes_and_the_writers_invalidate` pins that) and folds the Claude skills
figure; a plural command would be a loop over it that Rust has to own, test and document; rows update
as each lands (Claude Code's trial `add-json` takes seconds and must not hold the file engines'
rows); and partial failure is the loop's natural shape. What a plural command would buy, atomic
refusal before any write, is explicitly not wanted ("never roll back").

- **Order and concurrency**: sequential, in `ADD_ENGINES` order (Claude Code, Codex, Gemini CLI,
  Antigravity CLI). Distinct files, so parallel would work; there is no lock, and the vendor module
  records that "nothing serialises two switches of one server". Sequential costs seconds, not
  correctness.
- **Result type** (frontend only; `src/types/newServer.ts`):
  `AddOutcome = { engineId; status: "added"; reply: SwitchReply } | { engineId; status: "refused"; code: string }`.
  The task suggests a third state, "skipped". I do not build it: a row that cannot take the server is
  disabled and unticked (it cannot be ticked), and a tick whose verdict went stale between check and
  write is simply `refused` with the writer's own code. A row that was never ticked has no result.
- **First failure**: continue with the rest. Never roll back an engine already written; each has its own receipt.
- **Idempotence**: every file engine answers `already_there` on a repeat (`EntryEditError::AlreadyThere`),
  and Claude Code too (`claude_add`). "Try again" re-sends only the refused engine; the hook never
  re-sends an added one. A double click is stopped by an in-flight ref (the same guard `useMcpSwitch`
  uses for two clicks in one frame).
- **Undo**: per row, `undo_mcp_switch(engineId, receiptId, project)`, on the row. The `project` must
  travel (see section 1). After the pane closes on all-success (state 8, as drawn), the black pill
  carries one Undo for the whole add: a new `entry` kind of `LastGroup` that holds `project` and
  mirrors `undoGroup`'s order (last made, first undone) and its rule of stopping at the first failure
  with a line that says which engine stayed. One `onChanged` after the group: one rescan.
- **`announceEntry`** becomes `announceEntries(group)`; its single-engine caller (the old form) is a
  group of one until A3 deletes it.
- **`docs/ipc.md`**: no new write command, so entry 53 gets one sentence ("the new screen calls this
  once per ticked engine"). New entry **69. `check_new_server`** (arguments, response, "reads folders,
  files and runs `git ls-files`; writes nothing; never carries a path or a value"; the codes). The
  last entry today is 68, `get_agent_thread`; re-grep when writing, peers append. Entry 52
  (`check_mcp_server_entry`) is retired when its only caller goes (A3). Entry 55's
  `repo_file_tracked` is then dead: the verdict carries it. The mirror is in `src/types/newServer.ts`
  (header cites "docs/ipc.md §49-53"; update it). `ipc_boundary_tests.rs`'s list (`six`) gets
  `check_new_server` and drops `check_mcp_server_entry`; that edit is forced by the change and is
  its own reported commit.
- **Telemetry**: PostHog from the webview, like `mcp_server_switch_changed` in `useMcpSwitch`
  (`docs/telemetry.md`, Events), not Rust `track_event`. One event, `mcp_server_added`, with fixed
  properties: `engines_ticked` (number), `engines_added`, `engines_refused` (named without `count` or `total`:
  `no-frontend-counting.test.ts` matches identifiers containing them), `scope`
  (`"global"` or `"repository"`), `source` (`"command"`, `"url"`, `"json"`, `"cli"`, `"link"`,
  `"registry"`, `"copy"`), `first_refusal` (a `SwitchFailure` code, or absent). No server name, path,
  URL or value. Pin the key list in a test beside the call (as `askTelemetry.test.ts` does for the Ask
  events) and add the event to `docs/telemetry.md`.

## 6. Question D: added means written, not working

**Today, nothing in the app asks an engine what it reads.** What exists: Claude Code's `claude_add`
re-reads `~/.claude.json` after the command and compares the entry (`NotVerified` otherwise); the
other three go through `apply::safe_replace`, which reads the file back; and the reply's
`EngineContext` is built from Hanger's own discovery after the write, so the new server appears in the
list. That confirms Hanger can read what it wrote. It does not confirm the engine does. The engine
listings exist only in the `#[ignore]` harness `tests/mcp_entry_live.rs`, run by hand in a throwaway
home. No product code runs `claude mcp list`, `codex mcp list` or `gemini mcp list`.

**What the screen does after the write:**
- Each row says "Added" (written, read back by Hanger). The pill line is the existing `entryLine`:
  "{server} is added to {engines}."; never "connected", "running" or "ready" (`ui-copy.md`: copy must
  be literally true).
- Codex and Gemini at repository scope: the row is only reachable because `engine_trusts` held, so
  the row names the state Hanger read: "Hanger read {engine}'s settings as trusting this repository."
  That is true of the code (`engine_trusts` reads `config.toml` or `trustedFolders.json`, and
  `NeedsTrust` is refused before any write) and claims nothing about the engine; `gemini_trusts` is
  itself marked `shortcut` for one version. That the engine then reads the file is A4's to prove.
- An engine that cannot confirm says nothing it cannot back. No "restart to pick it up" line ships:
  the research doc quotes add-mcp ("some agents require a restart") and Codex's app ("select
  Restart"), none of which this tree has verified for the four engines.

**Why not run the engines' listings after Add.** `claude mcp list` and `gemini mcp list` print a
"Connected" state (the research doc quotes both), and the Gemini docs it cites say stdio servers are
"tested", which reads as connecting; that would start the command the person just pasted. Not measured here. The probe's rule is that nothing
starts unasked (`measure_engine_context`: "The only one of the four that can start a server, and only
on request"), and the HTML's own success line says Hanger has not started the server. Whether
`codex mcp list` and `agy mcp list` start servers is unmeasured (`registry.rs` records that
`agy mcp list` does not, as a comment). So A4 measures it first (section 9), by listing a server whose
command touches a sentinel file. If an engine's listing is read-only, a later "Check in {engine}"
button on that row, run on request only, is a candidate; it is not in this plan's scope.

## 7. Question E: the UI

### 7.1 Component tree (inspector column, 384 minimum, `px-[18px]`, as `AddServerPane` today)

```
AddServerPane                      rewritten; owns the hook useAddServer
 ├ PasteBox                        new: textarea, three example chips, caption, "Search the MCP Registry" link
 │   └ RegistrySearch              existing; opens under the link; onFill writes text into the box
 ├ ReadBackCard                    new, when a reading exists
 │   ├ head line ("Hanger read a command server.")
 │   ├ Name field (+ field problem), Runs / Connects to row
 │   ├ Variable rows or Header rows (+ field problem, "Use a different shell variable")
 │   ├ dropped lines ("You pasted a value for X. Hanger kept the name and dropped the value.")
 │   └ DisclosureBanner × findings  existing, unchanged use
 ├ SaveIn                          radio pair, only when opened from a repository
 ├ EngineTickRows                  new: tick + EngineLabel + limit caption, per engine
 ├ AddCaption + Add / Cancel       "Adds to Codex."  ·  "No engine can take this server in this repository."
 └ ResultRows                      new, replaces the card after Add when any row is refused
     └ row: EngineLabel, "Added" | "Not added", Undo | Try again, reason; footer caption; Done
```

Existing pieces reused: `EngineLabel`, `DisclosureBanner` (findings only: no new banner, per
`known-debt.md`), `Tooltip`, `miniBtnClass`/`miniBtnFillClass`, `captionClass`/`rowLabelClass`/
`sectionHeadClass`, `Switch` (kept for the Bearer toggle). I found no "editor panel" component or
`DESIGN.md` section by grep (`EditorPicker`/`EditorSetting` are the open-in-editor settings); I read
the brief's term as the column's existing body shell. `OverflowMenu` is the cap's ⋮ / ViewControl menu
and nothing in the design needs one.

### 7.2 Ticks: checkbox, not Switch (a defaulted ruling)

`DESIGN.md` records Karthik's 2026-11-30 ruling: "every on/off setting uses [Switch], never a pair of
pressed-state buttons or a checkbox". The HTML draws `<input type="checkbox">` for "Add to". I
defaulted to checkboxes because these are not settings: they are a selection submitted with a button
(like the "Turn everything else off" checkbox in `ProfilePreviewSheet`), and a Switch promises an
immediate effect Add does not have. Cost if wrong: swap the control (36×20 per row; four rows fit at
384), no logic changes. This needs his word; the ruling says "never" and I read around it.

### 7.3 States

The HTML's eight, plus those it omits:

1. Empty (box, chips, registry link; Add off; no Save in, no engines). 2. Command from a repository
(Save in = This repository; only Codex ticked; reasons on rows). 3. JSON from Global (dropped value
named; Codex ticked, no note). 4. URL from Global (Connects to, Add header; Gemini and Antigravity
limited). 5. No engine can take it (Add off, caption, link "Save in Global"). 6. Refusal under its
field. 7. Several engines, one refused (result rows, Try again). 8. Success (pane closes, pill, one
Undo for the group).

Not in the HTML, and needed: **9** a refused paste (the refusal line under the box, no card); **10**
"checking" (verdicts stale, Add off); **11** the engines cannot be read (`Hanger couldn't read the
engines.`, existing); **12** Copy to… (the box is replaced by "Copying {server}", card prefilled,
button "Copy", `copyValuesLine`); **13** a Registry fill (box shows the serialised line or JSON).

**Ticks.** On a verdict the engines that can take the server are ticked, and a limited engine is
unticked and disabled. A tick the person changed stays as they set it across later verdicts: the hook
keeps a set of engines the person touched and re-applies defaults only to the rest; a tick that
becomes limited is cleared and its row says why.

**Save in default.** Repository when `addPane.repository` is set (`App.tsx` holds it), Global
otherwise. If every engine is limited at the repository, the pane does **not** switch to Global by
itself (that would write machine-wide without being asked); it shows state 5 with the one-click link.
This is the same ground as `docs/TODO.md` T37 (a tracked file); check what T37 still owes when A3 starts.

### 7.4 Focus and keyboard

Tab order: paste box → chips → registry link → Name → variable or header fields → Save in → ticks →
Add → Cancel. Reading is automatic (on paste, and after a pause when typing); Enter is not required.
**Enter** in the box reads at once and moves focus to Name *only when the text so far reads cleanly*;
otherwise it inserts a newline, so multi-line JSON is typeable (a first line of `{` never reads).
**Shift+Enter** always inserts a newline. **⌘Enter** reads now and focuses Name. Limit captions are
tied to their tick with `aria-describedby`. After Add, focus moves to the result region (a polite
live region announcing "Added to …"); Undo and Try again are tab stops; Done closes the column.

### 7.5 Registry "Add" fills the box (pattern 2)

`RegistrySearch`'s result button says "Add" but only fills the form (the first file's confusion
list). It becomes "Use", and `onFill(server)` writes the *serialised* server into the paste box and
the card reads from the box like any paste: a command or URL line when there are no variables, JSON
when there are (a command line cannot say `env: {KEY: "${VAR}"}`). Property test: `parse(serialise(s))`
equals `s` for args with spaces and quotes, env and headers. The registry stays the quiet second
route.

### 7.6 Strings

Verbatim from the HTML's strings table (each carries its humanizer note there): the box label, the
caption, the head lines, "Runs" / "Connects to", "Variable" and its caption, "Use a different shell
variable", the dropped-value line, "Global" / "This repository", the engine-limit lines (rewritten as
code-driven, 4.3), "No engine can take this server in this repository.", "Adds to …", "Added" /
"Not added" / "Try again" / "Done", the partial-result caption, the success line.

New or changed by this plan, so the `/humanizer` pass is **owed and not done** (I only read them for
tells; the skill has to run before they land, `ui-copy.md`): every line in section 3.4 and 4.3; the
"trusts this repository" row; "Use" for the registry button; "Copying {server}"; the
"Hanger doesn't carry {field}" line; the SSE-inferred and curly-quote warnings; the empty-variable
field marks. Labels needing Karthik's sign-off: "Result", "Done", "Try again", "Use".

### 7.7 Guards and other things touched

- `no-hardcoded-engine-copy` (engine names in strings), `no-off-token-styles`, `type-roles` (use
  `typeRoles.ts`), `no-blocking-dialogs`, `no-frontend-counting` (no count in any string).
- `no-launch-args-in-ipc.test.ts`: its ALLOWLIST entry names the line `AddServerForm.tsx` has
  (`launch.args.join("\\n")`). That file is deleted, so the entry goes stale and the guard fails.
  The new card edits args too; it will need its own allowlist entry. Both are forced enforcement-file
  edits: their own reported commit, with the cause named (`verification.md`, Scope).
- `design-system-coverage.test.ts` fails a component with no specimen: `PasteBox`, `ReadBackCard`,
  `EngineTickRows`, `ResultRows` each need one on the Design system page; the `AddServerForm` and
  `AddServerPane` specimens are rewritten. `.claude/DESIGN.md` → "The Add server column" is rewritten
  in the same commit as the component (`coding-guardrails.md` 3).
- Not yet seen in the running app, as DESIGN.md already says of this column: the 384px fit, the
  sheet corner, the refused rows' ink. A3's evidence is real screenshots (`verifying-ui.md`).

## 8. Question F: the other kinds

The add writes MCP entries; the files it touches live in directories the other three kinds share:

| Engine | MCP file written | Same directory also holds (`AGENT_CONFIGS`) |
|---|---|---|
| Claude Code | `~/.claude.json`, through `claude mcp add-json` | `.claude`: skills, rules, subagents |
| Codex | `.codex/config.toml` (and a repository's own) | `.codex`: skills, subagents |
| Gemini CLI | `.gemini/settings.json` (and a repository's) | `.gemini`: skills |
| Antigravity CLI | `.gemini/config/mcp_config.json` | `.gemini/config`: skills, rules, subagents |

Cross-kind touches to name:

- **`fold_claude_skills`** is called by `add_mcp_server` on a Claude Code reply: skills figures enter
  Claude Code's headline. N calls means at most one fold per add (only the Claude Code reply folds).
  This plan changes nothing there.
- **`engine_base` / `home_base_for`**: MCP targets and agent roots resolve through the same
  chokepoint (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`). The plan adds no environment handling, so MCP and
  skills cannot see different directories (the half-fix `shared-asset-machinery.md` warns about).
- **The rescan after an add** is the shared `run_scan`; it re-walks every kind. `seen_registrations`
  (the dedup set across the agent sweep, machine pass and project pass) and `count_assets` are not
  touched. A registration is a tool row; the other three kinds' rows come from files this feature
  never writes.
- `plan_add` also changes `dry_add`, which serves the **model-facing proposals** (`mcp_server`:
  `approve.rs`, `proposals.rs`). That is MCP-kind but a different caller: its tests
  (`mcp_proposal_tests.rs`, `mcp_switch_tests.rs`) must stay green and are the first check after the
  A1 refactor.

**Proof, per kind.** Capture before A1's first commit and after A3's last, from the real store
(re-capture the baseline immediately before; a peer's scan moves it):

```
sqlite3 "$HOME/Library/Application Support/com.rkarthik.hanger/hanger.db" \
  "select category, scope, count(*) from assets group by category, scope order by category, scope;"
```

Skills, rules and subagents must come back identical at every scope. Tool rows move only if someone
adds a server in the real app; the build and test runs touch no real store (A4 runs in a throwaway
`HOME`, and the real store's mtime and counts are read before and after, `verifying-ui.md`).

## 9. Question G: phases

Each phase ships alone: green gates (`CLAUDE.md` → Verification: `npx vitest run`, `cargo test` from
`src-tauri/`, `bunx tsc --noEmit`, both gitleaks), a `--dev` review before push, and a regenerated
README (`~/.bun/bin/bun run src/__tests__/readmeCounts.ts` in any commit that adds a test file or a
command: `readme-sync` fails otherwise). `cargo test` relaunches the dev app (`verifying-ui.md`): run
the gate before or after a capture, never alongside.

### A1: the parser and the gate (pure; no UI, no writes) · size L

| Task | Files | Red first | Size | Risk |
|---|---|---|---|---|
| A1.1 A baseline for the writer | `src-tauri/tests/mcp_add_gate_tests.rs` (matrix, against today's `write_new`) | the matrix runs green on the current code, then is the net for A1.2 | M | the matrix must really reach `write_new`; use the throwaway-home pattern of `mcp_switch_tests.rs` |
| A1.2 Extract `plan_add` | `mcp/switch/ops.rs` (`write_new`, `dry_add`), `entry.rs` (`check` as a collector, same contract) | a planted extra `if` in `write_new` turns A1.1 red | M | `write_new` is shared by `add_for`, `add_at`, `add_copying`, `copy_for`; `dry_add` serves proposals. Production source changes get their own red/green cycle and diff (`verification.md`) |
| A1.3 `check_for_add` + `check_new_server` | `ops.rs`, `lib.rs` (command, handler list), `docs/ipc.md` entry 69, `src/types/newServer.ts`, `ipc_boundary_tests.rs` | verdict equals write result, per A1.1's matrix | M | latency (measure `search_path` + git on this machine); a wrapper that formats an error fails the boundary guard |
| A1.4 The parser | `src/utils/pasteServer.ts`, `src-tauri/tests/fixtures/paste_cases.json`, `src/utils/pasteServer.test.ts`, one cargo test reading the fixture | the 44 rows of 3.5 | L | the tokenizer and reference rules; mutation-prove each in a detached worktree |
| A1.5 Scope-aware copy | `src/utils/switchCopy.ts` (`Names.inRepository`, new lines), its test | line exists for every code × engine × scope | S | the `FAILURE_LINES` Record must grow with `SwitchFailure` |

Left unproven after A1: that the engines read what the verdicts say (a refusal's truth is the
writer's; an `Ok`'s truth is A4's).

### A2: the entry group notice, one rescan, telemetry · size M

`useMcpSwitch`: `announceEntries(group)`, an `entry` `LastGroup` carrying `project`, one `onChanged`;
the old form calls it with a group of one (so A2 has a real caller and the old screen's behaviour is
identical). The `mcp_server_added` event and its pinned key list; `docs/telemetry.md`. Red first: a
test that a group of two repository receipts sends `project` on every Undo (it fails with today's
`undoGroup`), and that two receipts cause one `onChanged`. Risk: the event's figures are `.length` of the outcomes array in the webview; read
`no-frontend-counting.test.ts` before naming them (its assignment rule matches `count`/`total` names;
the rule is about asset counts, and these are engines in one add, so an allowlist entry with that
reason is the fallback). `useMcpSwitch` is shared with the
switch, skill and profile notices; keep the entry path separate from `groupRef`'s switch use.

### A3: the screen, and the old one's removal · size L

Sequenced commits, each green: (a) `useAddServer` (N sequential calls, outcomes, in-flight guard, Try
again) with its test; (b) `PasteBox` and `ReadBackCard`; (c) `EngineTickRows`, `SaveIn`, the caption
and Add; (d) `ResultRows` and the pane-closes-on-success rule; (e) Copy to… and the Registry fill
into the card; (f) delete `AddServerForm.tsx` and its test, rewrite `AddServerPane.tsx`, the specimens,
`DESIGN.md`, `ipc.md` (retire entry 52, `repo_file_tracked` in 55), the guard allowlist and
`ipc_boundary_tests.rs` edits as their own reported commit. Red first per piece: the state it draws
(from 7.3) as a Vitest, then the code. Screenshots from the real dev app for states 1 to 8 at 384
and 480 wide, in light and dark (read the `theme` preference from the store first), via the MCP
bridge (`verifying-ui.md`). Risks: `verification.md` ("Stacking fixes on a diverged tree") applies; keep (a) to (e) behind
the old form until (f) so the old screen is not half-gone mid-phase. Karthik signs off the new labels
and the Switch-or-checkbox ruling before (c) lands.

**What the old screen's removal touches.** Callers: `App.tsx` (`addPane`, `addEngines`,
`addEnginesInRepository`, `onAdded`, `openAddPane`, `openAddPaneIn`), `RepoPane` (`onAddServer`),
`DesignSystemPane` (three specimens). Tests: `AddServerForm.test.tsx`, `AddServerPane.test.tsx`,
`RepoPaneAddServer.test.tsx`, `add_server_entry_point.test.tsx`, `RegistrySearch.test.tsx`
(button label). Guards: `no-launch-args-in-ipc`, `design-system-coverage`, `ipc_boundary_tests`.
Docs: `ipc.md` 52, 53, 55; `DESIGN.md`; `docs/telemetry.md`; README `ipc` and `tests` regions
(regenerate, never hand-edit). Types: `AddEngine`, `AddTarget` in `src/types/engineContext.ts`.

### A4: live checks, run by the coordinator · size M

In a throwaway `HOME` (`HANGER_LIVE_HOME_IS_THROWAWAY=1`, `CLAUDE_CONFIG_DIR` and `CODEX_HOME`
inside it), extending `tests/mcp_entry_live.rs` (it already drives `add_for_with`, the engines' own
listing, remove and Undo, with the repository-scope variants and the `_untrusted` pair). Scrub
`CLAUDECODE` and every `CLAUDE_CODE_*` first (`verification.md`, T32). Checks, each with its output:

1. Every cell of the 4.4 matrix that is `Ok` is actually listed by that engine's own listing (Codex
   and Gemini run with the repository as working directory; Gemini "not Disabled"), and every `Limit`
   cell is as the engine behaves.
2. A server whose command touches a sentinel file: does each engine's `mcp list` / `mcp get` start
   it? This decides whether a later "Check in {engine}" is possible.
3. Names with a dot or a space in Codex's TOML and in Claude Code; the parser's name rule is stricter
   than the writer's on purpose, and this shows whether it needs to be.
4. A URL ending `/sse` against Codex (refusal) and Claude Code (stores `type: sse`).
5. Several engines in one add, the second one failing, then Undo of each; the real store untouched.
6. Whether a running session sees a new server without a restart, per engine. Only then may a
   "restart" line exist.

### What stays unproven until A4

That each engine reads the entry written (the mocks speak the wire as the author remembered it: a
write that succeeded is not proof, `verification.md`); `WouldNotComeBack` and `CliFailed` for Claude
Code under a wrapper; whether `codex_trusts` and `gemini_trusts` match the engines on other versions
(`gemini_trusts` is marked `shortcut` for one version); the unmeasured latency of the verdict command;
how pasted text from real READMEs (curly quotes, smart dashes, a Windows path) behaves, beyond the
44 rows; whether `-e NAME=value` in docker arguments is a hole in `launch_is_secret`. Layout facts
(384px fit, truncation of long package names, focus rings) are unassertable in `happy-dom`, which
lays out nothing (`verification.md`): they go to screenshots.

## 10. Decisions I defaulted, and the cost if wrong

| Decision | Cost if wrong |
|---|---|
| Parser in TypeScript, Rust as judge | If Karthik would accept the paste crossing IPC for exactness, port the reader to a command; the fixture file carries over unchanged. |
| N calls of `add_mcp_server`, no plural command | If atomic pre-validation is wanted, a loop command wraps the same function; the hook shrinks. |
| Every pasted env and header literal is dropped, even a harmless one (`LOG_LEVEL=debug`) | A server that needs a non-secret literal is written without it and the person sets a shell variable. A "copy" keeps carrying non-secret literals file to file (`copyFrom`), unchanged. A fuller answer needs a backend-held paste handle; not in scope. |
| Checkbox ticks, against the Switch ruling | Swap the control; no logic moves. Needs his word. |
| No silent fall back from repository to Global | One extra click when nothing fits the repository. |
| Enter reads only when the line already reads cleanly | A person types a one-line JSON and presses Enter expecting a newline; Shift+Enter is the way. |
| Names: stricter than Rust (`[A-Za-z0-9_-]`) | A name a server needs with a dot is rewritten; A4 item 3 says whether to relax. |
| A bare URL ending `/sse` reads as SSE | A streamable server at `/sse` is refused by Codex; rare, and the warning names the reading. |
| No engine-listing confirmation ships | The person must run the engine's own listing; the copy says "added", never "working". |
| The all-success pane closes (as drawn), so per-engine Undo lasts only while it is open | The pill's group Undo is the only Undo afterward. Keeping the pane open on success is a one-line change but departs from the HTML. |
| One Undo stops at its first failure (mirrors `undoGroup`) | Later engines stay added; the line names which. |
| Result rows say "Hanger can't read {engine}'s config", not the file path | The HTML's path line needs a static file label on the target; small, not built. |
| `repo_file_tracked` on `AddTarget` is retired once the verdict carries it | Two sources of one fact would drift; cost is an `ipc.md` and test edit in A3. |

## 11. Process notes

- Verify before building: every symbol above came from a grep today; re-grep at the start of each
  task, and the first line of each brief names which symbols it relies on.
- A plan's checkboxes are not evidence; none exist here.
- Subagents working in one worktree share one git index: dispatch A1's tasks to disjoint files and
  say that each commits with explicit paths (`shared-checkout.md`, concurrent subagents). `ops.rs` is
  touched by A1.2 and A1.3: do not run those two concurrently.
- Not done and owed: the `--plan` stage gate on this document, the `/humanizer` pass on the new
  strings, Karthik's sign-off on four labels and the checkbox ruling.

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
   paste, tokens included, over IPC. The TypeScript parser sends Rust only the parsed entry
   (`NewServer`): launch, URL, names. That is configuration, and Rust refuses anything token-shaped in
   it; `invariants.md` is corrected to say so (ruling 4, section 12). Rust stays the judge and the
   only authority on names: every reading is handed to one new command that runs the write path's own
   checks. Section 3.
2. **One gate, shared by the card and the writer.** `write_new` (`mcp/switch/ops.rs`) has its
   pre-write checks inline, and `dry_add` repeats them. Extract them once as `plan_add`; `write_new`,
   `dry_add` and the new command `check_new_server` all call it, and the file, trust and git checks
   that follow are one `plan_add_io` that `write_new` and `check_new_server` both call. Each engine's
   row text and the writer's refusal line come from the same code. Section 4.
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

Sizes: A1 XL (it grew with the gate's rulings, section 12), A2 M, A3 L, A4 M (live, coordinator).
Nothing here needs a new crate.

**What I defaulted for Karthik** (details in section 10): ticks are checkboxes, not Switches,
against `DESIGN.md`'s Switch ruling; no silent fall back from "This repository" to Global; Enter reads
only when the line already reads cleanly; a pasted env or header value is always dropped, even a
harmless one; the all-success pane closes (as drawn), so per-engine Undo lasts only while the pane is
open; no engine-listing check ships. **Karthik ruled on the gate's seven questions** (section 12);
the sections below were edited to match, and section 12 records each ruling with its reason and cost.

## 1. What I checked, and what the HTML or the research gets wrong

`add-server-v2.html` and the research doc each make claims about code. Checked against the tree:

| Claim | Verdict |
|---|---|
| "Nothing parses these today" (HTML, "What each design needs") | **Partly wrong.** `entry.rs` already parses one JSON entry shape: `split` / `from_entry` read `command`, `args`, `url`, `type`, `env`, `headers`, Codex's `env_vars`, `bearer_token_env_var` and `env_http_headers`, with `reference()` recognising `${NAME}`, `${NAME:-}`, `${env:NAME}` and (only where the engine expands it) bare `$NAME`, plus `has_input_reference` and `bearer_rest`. The TypeScript reader must match those rules, and the shared fixture (section 3) pins that it does. Nothing parses a command line, a URL, a wrapper, a deeplink or a `claude mcp add` line. |
| "`AddEngine.refused` carries only `no_entry_write` or `repo_file_tracked`; `needs_trust` arrives at submit" | **Right.** `App.tsx` builds `addEnginesInRepository` that way. It also conflates two cases: no row at all and no row at this scope are both `no_entry_write`. |
| State 2: "Gemini CLI doesn't trust this repository yet" before Add | **Not buildable today.** `AddTarget` has no trust field; `engine_trusts` runs only inside `write_new`. Section 4 adds it. |
| The row line for `needs_trust` | The existing `needs_trust` line (`READ_ONLY_LINES.needs_trust` in `switchCopy.ts`) says "Hanger can't *switch* its servers here". The HTML's line says "add". A new, add-worded line is needed. |
| "Hanger doesn't write Claude Code servers to a repository" replacing the `no_entry_write` line | Right that the old line is wrong at repository scope ("hasn't confirmed how Claude Code stores them" is false of the user scope). The fix is scope-aware copy for one code, not a new code (section 4). The HTML's "Codex takes command servers only in a repository" is **also not true of the code** (ruling 5): `urls: false` on the `Project` row means unconfirmed, not unsupported, and Codex's Global row takes URLs. 4.3 words it as what Hanger has confirmed. |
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
| Raw paste crosses IPC | **No.** The parsed entry does (see below). | Yes, the whole text, with every literal value in it. Breaks the HTML's own premise ("a pasted literal is dropped before anything crosses IPC") and `NewServer`'s own comment ("nothing secret crosses IPC"). |
| Instant read-back | Yes, per keystroke, no round trip. | A round trip per read. |
| Write path and read-back cannot disagree | Needs controls (below). | By construction. |
| Reuse | Cannot reuse `entry::split`. | Could. |

The deciding row is the first. Rust's guarantee, "the two cannot disagree", is bought back by
three controls:

1. **The reader holds no secret rule for values.** It drops every literal env and header value
   unconditionally, secret-shaped or not (the HTML's state 3). So it needs no `VALUE_PATTERNS`
   mirror. A third copy of the secret predicates is how a bearer token shipped once (`invariants.md`,
   "The two redactors"); this plan adds none.
2. **Rust judges the reading, and Rust wins.** The card sends the `NewServer` to `check_new_server`
   (section 4), which runs `entry::check`, `entry::render`, `refuse_new_launch`, and `check_entry`'s
   findings. The command, arguments, URL and names do cross IPC there (once per check, and once per
   engine on Add), as they already do for `check_mcp_server_entry` today. That is the person's own
   server entry, not a stored secret. The judge refuses a token-shaped argument, URL userinfo, any
   query or fragment, and a token-shaped name, with a code and a field, and never returns text it was
   sent. Every TypeScript reading is a proposal; the card shows Rust's verdict as the last word. The
   parser's only job is to produce a `NewServer`.
3. **One shared fixture.** `src-tauri/tests/fixtures/paste_cases.json` holds the cases of 3.4. A
   Vitest reads it and asserts the parser's output; a cargo test reads the same file and feeds each
   expected `NewServer` through `entry::check`, `entry::render` for all four engines and the gate,
   asserting the expected verdicts. Add a case in one place and both sides run it. (At least one guard,
   `no-adhoc-registration-format.test.ts`, skips directories named `fixtures` when it walks source.)

What this does not buy, said plainly: a token-shaped *name* or launch argument still crosses IPC (as
today's form already sends it) and is refused in Rust. Ruling 4 (section 12) accepts that and
rewrites the `invariants.md` sentence so it stops claiming otherwise; no pre-IPC check of arguments is
built (it would be a third copy of `VALUE_PATTERNS`). **Size caps** (ruling 3): the parser refuses a
paste over 64 KiB before tokenising, and the textarea's paste handler refuses it before it is stored,
so a 10 MB paste never reaches the tokenizer or the judge. Rust caps every string field of
`NewServer` (4.2) and refuses oversize with the fixed code `input_too_large`.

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

**Size first.** Text over 64 KiB (UTF-8 bytes) is refused `too_large` before anything else runs.

**Shape detection**, in this order (ruling 6): a leading prompt (`$ `, `> `) is stripped; a
`cursor://`, `vscode:mcp/install?`, `vscode-insiders:` or `lmstudio://add_mcp?` link is decoded
(`name` and `config`, base64 or percent-encoded JSON; `atob` exists in the webview); text whose first
non-space character is `{` is JSON (a `[` is `json_no_server`); `claude mcp add`, `claude mcp add-json`,
`codex mcp add`, `gemini mcp add` and `code --add-mcp` lines are CLI lines; `npx add-mcp …` is
refused (another installer). Then the one rule that separates a URL from a command: if the first
token matches `^[A-Za-z][A-Za-z0-9+.-]+:` (a scheme of two or more characters, so `C:\x` is a path),
the text is a URL attempt. `http` and `https` read as a URL only when that token is the whole text;
any other scheme (`javascript:`, `file:`, `data:`, `ftp:`, `ws:`, `wss:`, `ssh:`) is `url_scheme`
with one fixed line; an http(s) token followed by more text is `url_unreadable`. Everything else is a
command line.

**No command is allowlisted.** Any executable name or path reads as a command: `hello`, `my-server`,
`/usr/local/bin/x`, `python3`. The card's `Runs` row (the whole line, wrapped, never truncated, never a
link) and the person's decision are the consent; the parser does not guess which words are programs.

**Shell syntax, exactly.** The tokenizer notes, outside quotes only: `;`, `&&`, `||`, `|`, `&`, a
backtick, `$(`, `>`, `<` (so `<<EOF` too) and an unquoted newline (a newline inside quotes is part of
the argument). Any of them is `shell_syntax`. Inside single or double quotes every character is a
literal argument character. An unmatched quote is `unterminated_quote`. JSON `args` are never shell
parsed; a JSON `command` that holds spaces is split by this same tokenizer and gets this same rule.
A `command` of `sh`, `bash`, `zsh`, `fish`, `cmd`, `powershell` or `pwsh` with `-c`, `/c` or
`-Command` is *read* (no allowlist) and raises one warning, `shell_wrapper`: "This runs a shell. Check
the line above." **Is `shell_syntax` a control?** It is a courtesy and a consent aid, not a security
boundary: Hanger passes arguments as an argv array, and whether an engine spawns the command through
a shell is unknown (A4 item 7). If any engine does, `$(` and a backtick inside double quotes become a
risk the quoting rule leaves open; the A4 result decides whether to refuse them even inside quotes.
**A4 result (2026-12-02, `docs/diagnostics/2026-12-02-add-server-live-checks.md`).** Claude Code 2.1.333
and Gemini CLI 0.71.1 start a command directly: `a;touch <file>` and `$(touch <file>)` as an argument
created nothing in either, so `shell_syntax` stays a courtesy for them. Codex and Antigravity are not
decidable (neither starts a server on `mcp list` or `mcp get`), so it stays a courtesy there by default,
not by measurement. **Known limit (A4 review F4):** the run measured one upper-case name in an argument at user
scope, with the variable set. `launch_refs` also counts a lower-case name, a reference in the command's own
position and `${NAME:-default}`, none of them measured, so the note can over-fire (a Gemini `$price`); it is a
warning, not a write. Narrowing it waits for a measurement. **Known limit (A4 review F6):** the test that pins each
`confirmed` text's version (`each_entry_row_says_the_engine_version_the_a4_run_listed_it_on`) must be edited by
the next live run; that is its job, and it is kept. What the run did find is that both of the two replace a variable reference in an
argument themselves: Claude Code `${NAME}` (a bare `$NAME` reaches the server literally), Gemini both. That
is not a code-execution path, so it is no refusal; it is a note on that engine's row ("{engine} replaces
a variable in the command or an argument with its value when it starts the server", `EngineVerdict.note`, `VerdictNote`,
`registry::substitutes_in_launch`), because the `Runs` row would otherwise show text the server never
receives. Codex and Antigravity say nothing: unmeasured. The note is no add code (`ADD_CODES` is refusals,
and `wroteNothing`, the telemetry's code set and the result rows' "Not added" all read `ADD_LINES`), so it has
its own pair, `NOTE_CODES` and `NOTE_LINES`.
**What the judge refuses and what only the reader refuses** (A1 review, findings 5 and 6, ruling 5):
Rust refuses `${input:id}` in the command, an argument or the URL (`input_reference`) and an empty
command (`launch_mismatch`) on the field `launch`, so an entry edited in the card after the read meets
them. `shell_syntax` and `editor_variable` are **TypeScript-only**: Rust does not look for chained
commands or `${workspaceFolder}`, so a command typed or edited in the card after the read reaches the
writer unchecked. They are courtesy checks that spare the person a surprise, not a boundary; the
`Runs` row is the person's consent.
At most one warning is shown on the card, in this priority: `shell_wrapper`, `sse_inferred`,
`name_rewritten`, `smart_dash`, `curly_quotes`, `split_command`; the rest are not drawn.
A token that starts with U+2013 or U+2014 where a flag is expected is not converted to `--`; it raises
`smart_dash`.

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
run the result through `suggestName`, which only **suggests** (ruling 2, section 12): lowercase,
every character outside `[a-z0-9_-]` becomes `-`, runs of `-` collapse, leading `-` and `_` are cut,
the result is cut to 64, and `constructor`, `prototype` or an empty result is no suggestion (the
field stays empty and required). A suggestion that differs from a *pasted* name raises
`name_rewritten`. The rule that decides is Rust's (4.2, `entry::NAME_RULE`); the parser never refuses
a name. A *typed* name is never rewritten: it goes to the judge, which answers `name_refused` on the
field.

**Transport**: explicit `type`, `--transport`, `-t` win. A bare URL whose path ends in `/sse` reads
as SSE, with a warning; otherwise streamable HTTP.

### 3.4 What fails, with the exact line

Drafts in the app's voice; no count, no value, no engine name hard-coded. Each needs the
`/humanizer` pass in A3 before it lands (section 8).

| Refusal code | Trigger | Line |
|---|---|---|
| `empty` | nothing pasted | none; Add is off |
| `too_large` | over 64 KiB | "This is too long to be one server. Hanger reads up to 64 KiB." |
| `not_recognised` | text that is empty after stripping, or only a prompt | "Hanger reads a command, a URL or JSON. This is none of those." |
| `json_unreadable` | invalid JSON | "Hanger can't read this as JSON. Check for a missing comma or quote." |
| `json_no_server` | JSON with no `command` or `url` | "This JSON has no server in it. Hanger looks for a command or a URL." |
| `several_servers` | a wrapper with more than one entry | "This block holds more than one server. Paste one at a time." |
| `both_launches` | entry with `command` and `url` | "This entry has both a command and a URL. A server has one." |
| `format_toml` / `format_yaml` | `[mcp_servers.x]` or YAML keys | "Hanger doesn't read TOML yet. Paste the command or the JSON form." (YAML alike) |
| `shell_syntax` | pipe, `;`, `&&`, `\|\|`, redirect, `$(`, backtick, here-doc | "This line chains commands or uses shell syntax. Hanger needs the one command the server starts." |
| `unterminated_quote` | odd quote | "This line has a quote that never closes." |
| `url_unreadable` | URL that does not parse | "Hanger can't read this URL." |
| `url_scheme` | any scheme but http and https: `javascript:`, `file:`, `data:`, `ftp:`, `ws:`, … | "Hanger adds servers that run a command or sit at an http or https address." |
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
| 13a | `npx x; rm -rf ~` | refused `shell_syntax` (`;`) |
| 13b | ``npx `id` `` and `npx $(id)` | refused `shell_syntax` (backtick, `$(`) |
| 13c | `npx x > out` and `npx x < in` | refused `shell_syntax` |
| 13d | `npx x <<EOF` | refused `shell_syntax` |
| 13e | `npx x &` and `npx x \|\| y` | refused `shell_syntax` |
| 13f | `npx x` + an unquoted newline + `rm y` | refused `shell_syntax` |
| 13g | `npx x --q "a;b"` and `npx x --q 'a && b'` | reads; the argument is the literal `a;b` / `a && b` |
| 13h | `{"command":"npx x; y"}` | the split command gets the same rule: refused `shell_syntax` |
| 13i | `{"command":"sh","args":["-c","curl x \| sh"]}` | reads (args are never shell parsed); one warning `shell_wrapper`; the `Runs` row shows the whole line |
| 14 | `npx -y "@x/y` | refused `unterminated_quote` |
| 15 | `https://mcp.context7.com/mcp` | url, streamable, name `context7` |
| 16 | `https://api.githubcopilot.com/mcp/` | name `githubcopilot` |
| 17 | `https://mcp.asana.com/sse` | sse inferred, warning |
| 18 | `https://x.example.co.uk/mcp` | name `example` |
| 19 | `https://u:p@host/mcp` | reads; the gate refuses `url_has_credentials` |
| 20 | `ws://host/mcp` | refused `url_scheme` |
| 20a | `javascript:alert(1)` | refused `url_scheme`, never a command |
| 20b | `file:///etc/passwd`, `data:text/plain,x`, `ftp://x` | refused `url_scheme` |
| 20c | `https://x/mcp extra words` | refused `url_unreadable` |
| 20d | `C:\\tools\\srv.exe` | reads as a command (a one-letter scheme is a path) |
| 20e | `{"url":"javascript:alert(1)"}` and a deeplink whose config holds a `file:` URL | refused `url_scheme` |
| 20f | the card for a pasted `https://x` | the URL is plain text, never an `<a href>` (a test renders it and finds no anchor) |
| 21 | bare entry `{"command":"npx","args":["-y","x"]}` | name from package |
| 22 | `{"mcpServers":{"github":{…,"env":{"GITHUB_PERSONAL_ACCESS_TOKEN":"<your-token>"}}}}` | var kept, value dropped (the HTML's state 3) |
| 23 | same with the key `ghp_` + 24 letters | reads; the gate refuses `secret_in_entry` on the variable, field named, value never echoed (state 6) |
| 24 | `{"servers":{…}, "inputs":[…]}` (VS Code) | entry read, `inputs` ignored |
| 25 | VS Code entry with `"${input:token}"` | refused `input_reference` |
| 26 | `{"mcpServers":{"a":{…},"b":{…}}}` | refused `several_servers` |
| 27 | `{"mcpServers":{"Context 7":{…}}}` | name `Context-7`, warning. **Stale** (A1 review, finding 12): ruling 2 and row 48 lowercase it, `context-7`, and `paste_cases.json` says so |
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
| 44 | `hello` | **reads as a command named `hello`** (no allowlist); name `hello` |
| 45 | `{"__proto__":{"command":"x"}}` as the whole document | refused `json_no_server`; `JSON.parse` makes an own key and nothing is merged or assigned (a test checks `Object.prototype` is untouched) |
| 46 | `{"mcpServers":{"__proto__":{"command":"x"}}}` and a typed name `constructor` | the suggestion is empty; the judge refuses `name_refused` on the field. **Stale for `__proto__`** (A1 review, finding 12): the shared rule cuts the leading underscores, so the suggestion is `proto__`, a valid and harmless name, with `name_rewritten`; the suggestion for `constructor` is empty, as the row says. `paste_cases.json` rows 46a and 46b say so |
| 47 | `{"mcpServers":{"a\u202eb":{"command":"x"}}}` and a name with U+200B | the suggestion drops them; a typed one is refused by the judge |
| 48 | `{"mcpServers":{"../../x":{"command":"x"}}}`, `a/b`, `a.b`, `Context 7` | suggestions `x`, `a-b`, `a-b`, `context-7`; typed, each is refused by the judge |
| 49 | 64 KiB + 1 byte of any text | refused `too_large`; a spy shows the tokenizer was not called |
| 50 | a 10 MB paste | the paste handler refuses it, nothing is stored or sent; the judge is never called (spy) |
| 51 | a JSON document nested 60 000 deep (inside 64 KiB) | refused `json_unreadable`; `JSON.parse`'s `RangeError` is caught |
| 52 | `{"a":{"command":"safe"},"a":{"command":"evil"}}` | the last key wins, as `JSON.parse` does; the card shows what was parsed and that is what is written |
| 53 | `npx — y` (U+2014) | reads; warning `smart_dash`; not converted |
| 54 | an env `key` of `ghp_` + 24 letters, `var` then edited to `MY_TOKEN` | a **Rust** test, red today: `check` passes it now; after A1.0 it is refused (section 12, ruling 1) |
| 55 | an empty env `key`, or a header `name` that is token-shaped or `a b` | refused by the judge on that field |

A mutation proof per rule is part of A1: plant a defect in the tokenizer, the reference rule and the
value-dropping, in a detached worktree, and watch a row go red (`verification.md`, "what would make
this fail?"). One assertion is positive: no value from any input appears anywhere in the serialised
`PasteReading` (a canary string in every literal position). A second is on the judge: no string
sent to `check_new_server` (a canary in an argument, a URL, a name) appears in its reply.

## 4. Question B: limits before Add

### 4.1 Where the facts live today

- **Per engine and scope**: `registry.rs` → `ENTRY_WRITES` (`EntryRow`: `env_refs`, `header_refs`,
  `urls`). Claude Code has a user row only (`file: None`: its own command writes). Codex has global
  (refs, headers, URLs) and project (variables only). Gemini has global (none of the three) and
  project (variables). Antigravity has global (none).
- **Beyond the table**, in `entry::render`: Gemini and Antigravity refuse any URL (`UrlUnconfirmed`
  before the row is read); Hanger refuses SSE for Codex (`UrlTransportUnsupported`; the engine's own CLI stores an `/sse` URL as streamable HTTP, A4) and a renamed variable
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

`Planned` holds the row and the rendered entry. It does no I/O. The checks that read the disk or run
`git` are a second shared function, not a re-implementation (ruling 7):

```rust
pub(crate) async fn plan_add_io(places: &SwitchPlaces, cli: &ClaudeCli, engine_id: &str,
                  project: Option<&KnownProject>, planned: &Planned, server: &NewServer)
                  -> Result<PlannedIo, SwitchFailure>;   // PlannedIo { body, next } for a file engine
```

It runs, in `write_new`'s own order: project target, `engine_trusts`, `refuse_if_tracked`; or for
Claude Code the CLI lookup and the name check `claude_add` already makes (`vendor::read_entry`, made
`pub(crate)` with its `Read` enum); or for a file engine `read_body` and `entries::add_server` in
memory (`unparseable`, `already_there`). It never runs `claude` and never writes. Then:

- **The repository file.** `write_new`'s repository branch reads and edits the file *inside*
  `write_project_file`'s edit closure, not through `read_body`. So `plan_add_io` reads the project file
  itself (the same `NotFound`-is-empty read) and runs `entries::add_server` on it in memory, which gives
  `unparseable` and `already_there` for a repository add exactly as for a global one; it returns that
  text in `PlannedIo`. `write_project_file` keeps its own read and edit and `safe_replace` keeps its
  `ChangedSinceRead` check, so the repository branch reads the file twice (once to judge, once to write);
  the second read is the writer's own guard and stays. The matrix has repository cells for "name already
  there" and "unreadable", so a gap shows red.
- `write_new` calls `plan_add`, then `plan_add_io`, then writes with the `body` and `next` that
  `plan_add_io` returned for a global file engine (so that writer reads the file once, as it does now).
- `dry_add` calls `plan_add` (gains project awareness for free, so it stops disagreeing with the
  writer there).
- A new `check_for_add` and its Tauri command call `plan_add` and `plan_add_io` for each of
  `ADD_ENGINES` at the scope and keep only the verdict.

```rust
pub enum Take { Ok, Limit(SwitchFailure) }
#[tauri::command] async fn check_new_server(server: NewServer, project: Option<String>,
                  copy_from: Option<String>) -> NewServerCheck;
// NewServerCheck { fields: Vec<FieldProblem>, findings: Vec<ConfigFinding>, engines: Vec<EngineVerdict> }
// FieldProblem { field: "name" | "env.<i>.key" | "env.<i>.var" | "header.<i>.name"
//                      | "header.<i>.var" | "launch", code }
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
(state 7). 4.5 makes the set explicit in the type.

**Caps (ruling 3).** `entry::check` also refuses, with the fixed code `input_too_large` and the
field: a name over 64 characters; a command over 4,096; an argument over 4,096; more than 256
arguments; a URL over 2,048; a variable or key or header name over 128; more than 64 env entries or
32 headers; and a `NewServer` whose serialised size is over 64 KiB. The caps run first, before any
regex or `reqwest::Url::parse`. After them `check` also refuses a URL launch whose scheme is not `http`
or `https` (and one `reqwest::Url::parse` cannot read), with the existing code `launch_mismatch` on the
field `launch`: no new code, so the code set, `ADD_CODES` and `ipc.md` entry 53 do not move, and A1.5
words the `launch_mismatch` line so it is true of a bad scheme as well as of a mixed entry. The parser
refuses `javascript:`, `file:` and the rest first (`url_scheme`); this is the Rust backstop for a URL
that arrives another way (a Registry fill, a copy, a bug), because Rust wins. A 10 MB string is still deserialised by serde before the command body
runs (whether Tauri bounds an IPC payload is unchecked; section 9, unproven), so the real defence is
that the normal path never sends one: the paste is capped in the webview, and the card's typed fields
take `maxLength` one past Rust's cap, so an over-long paste lands as over-cap and is refused by the
judge rather than silently cut to a valid length.

**Cost.** `refused_files` calls `search_path().await` each time (it may wait on the login shell
before falling back; `engine_status::resolve`), then runs `git`. The command runs after the parse
settles (debounce ~300ms), not per keystroke, and the card shows the previous verdicts as stale
(Add off) while one is in flight, as `ProfilePreviewSheet` does with `stale`. The real latency is
unmeasured; A1 measures it on this machine before A3 relies on it.

### 4.3 The row text comes from the code, and is true of it

The add screen has its own table, `ADD_LINES: Record<AddCode, (n) => string>` in `switchCopy.ts`, and
does not read `FAILURE_LINES`. That table is worded for switching ("can't switch", "left it on", "kept
its copy"), and several of its lines are false of an add. Each line below says which symbol emits the
code and why the sentence is literally true of that path (`ui-copy.md`). Engine names are always
interpolated from the target (`no-hardcoded-engine-copy.test.ts`); the HTML's engine-specific lines
are not literals.

| Code | Emitted by | Line |
|---|---|---|
| `read_only` | `refuse_if_tracked` (`ops.rs`): `refused_files` non-empty, i.e. git tracks the file *or Hanger cannot confirm it is safe*, failing closed. Not reachable another way for the four add engines (`EntryEditError::UnsupportedDialect` also maps to it, but their dialects are `McpServers` and `CodexToml`; A1.1's matrix proves the claim) | "Hanger won't change this repository's settings file. Git tracks it, or Hanger couldn't confirm the file is safe to change." (the existing `READ_ONLY_LINES.repo_file_tracked`, which says exactly that) |
| `url_unconfirmed`, user scope | `render` for Gemini and Antigravity (any URL), or `!row.urls` | "Hanger hasn't confirmed how {engine} stores a URL server. Add it in {engine} by hand." (existing; true: it claims a lack of confirmation, which is what `urls: false` records) |
| `url_unconfirmed`, repository scope | `!row.urls` on the Codex and Gemini `Project` rows (`urls: false`: "true only where that engine's live check showed it") | "Hanger hasn't confirmed that {engine} reads a URL server from a repository's file." Not "takes command servers only": `urls: false` means unconfirmed, and Codex's own Global row takes URLs |
| `no_entry_write`, user scope | no `ENTRY_WRITES` row for the engine | the existing line ("Hanger can't add or remove {engine} servers yet. It hasn't confirmed how {engine} stores them.") |
| `no_entry_write`, repository scope | no `Project` row (Claude Code, Antigravity CLI) | "Hanger doesn't write {engine} servers to a repository." |
| `needs_trust` | `engine_trusts`: `codex_trusts` (an exact path under `[projects."<path>"]` with `trust_level = "trusted"`, nothing else) or `gemini_trusts` (the longest `trustedFolders.json` entry). Both are narrow readings; `gemini_trusts` is a one-version `shortcut` | "Hanger doesn't see {engine} trusting this repository, so it won't add a server here. Trust the folder in {engine}, then try again." Says what Hanger read, not what the engine believes; "won't add" is true (`NeedsTrust` is returned before any write) |
| `would_not_come_back` | `vendor::claude_add`'s pre-flight (`comes_back`) | "{engine}'s own command wouldn't save this server exactly as given, so Hanger didn't add it." (the switch line says "left it on") |
| `not_verified` | `claude_add`: the entry is there but different, or the file is unreadable; or `apply`'s read-back | "Hanger couldn't confirm what {engine} saved. The server may or may not be added; check {engine}'s own list." (the switch line says "kept its copy") |
| `cli_failed` | `claude_add`: the command ran and the file shows no entry; the receipt is dropped | "{engine}'s command didn't add the server. Nothing was changed." |
| `unparseable` | `read_body` / `entries::add_server` | "Hanger can't read {engine}'s config. Fix it in an editor and try again." (no path: the frontend has none) |
| `already_there` | `entries::add_server` (`EntryEditError::AlreadyThere`) or `claude_add`'s name check, a server of that name already declared in that file | **Rewrite, named in A1.5's checklist.** The existing `FAILURE_LINES` line ends "kept its copy", which is switch and copy wording and false of an add: nothing is kept. The add line says what is true: "{engine} already has a server with this name. Hanger didn't change anything." (A1.5 shows it to the humanizer pass.) Same-name servers in *other* scopes or engines are not refused (section 6) |
| `secret_in_entry`, `url_has_credentials`, `url_has_query`, `input_reference`, `launch_mismatch`, `var_refused`, `key_refused`, `bearer_not_authorization`, `name_refused`, `input_too_large`, `env_rename_unsupported`, `refs_unconfirmed`, `url_transport_unsupported`, `cli_not_found`, `changed_since_read`, `write_failed` | `entry::check`, `plan_add`, `plan_add_io`, `write_new` | the existing line where it is true of an add (checked one by one in A1.5), else a rewrite; field-level lines are in the next paragraph |

Field lines (shown under the field, from `FieldProblem`): a token-shaped name or variable, "That looks
like a secret, not a variable name. Put the secret in a shell variable and enter that variable's
name."; a token-shaped header name, "That looks like a secret, not a header name. Use the header's real
name, and put the secret in a shell variable."; an empty or badly spelt key, the existing `var_refused`
line for keys; `name_refused`, "A name uses lowercase letters, digits, hyphens and underscores, up to
64, and starts with a letter or digit."; `input_too_large`, "This is too long."

**One string per code, tested.** `SwitchFailure::add_stage()` (4.5) returns `Option<AddStage>` by an
exhaustive match; the codes with `Some` are `pub const ADD_CODES`. A Vitest reads `ADD_CODES` from
`ops.rs` through `rustTables.ts`'s `block()` and asserts `Object.keys(ADD_LINES)` equals it, each
value is non-empty, and the pre-Add row and the result row for a code render the same text. A second
guard fails when a file of the add screen imports `failureLine` or `FAILURE_LINES` (so a code cannot
get a second string). Adding a `SwitchFailure` variant does not compile until `add_stage` has an arm,
and the Vitest fails until `ADD_LINES` has the code.

### 4.4 The drift test

1. **Differential, behavioural** (`src-tauri/tests/mcp_add_gate_tests.rs`, written first, A1.1): for a
   matrix of {four engines} × {user; repository trusted, untrusted, tracked, file unreadable} ×
   {about fourteen servers: command, command with variables, renamed variable, URL, SSE, URL with
   headers, Bearer, secret in an argument, token-shaped variable name, token-shaped key, name already
   there, unreadable file, an over-long field, a name that breaks the strict rule}, run `check_for_add` and
   `add_at_with` in a throwaway home (`ClaudeCli { program: None }` so Claude Code answers
   `CliNotFound` from both). Assert: `Take::Ok` iff the write succeeds; `Limit(code)` iff the write
   fails with `code`. Red first: write it against today's `write_new` where possible (the engines'
   facts agree); the refactor is then proven by it staying green.
2. **Planted divergence**: add one extra `if` in `write_new` after the `plan_add` call, run the
   matrix, watch a row go red, undo it by inverse edit (never `git checkout`, `shared-checkout.md`).
3. **Coverage of copy**: a Vitest asserts every code `check_new_server` can answer has a non-empty
   line for every {engine, scope}, and that the lines name no engine but `n.engine`.
4. **Structural**: a guard that `write_new`, `dry_add` and `check_for_add` each contain `plan_add(`,
   and `write_new` and `check_for_add` each contain `plan_add_io(`. (A text guard is weak and says so
   in its comment; test 1 is the real one. The matrix carries the I/O cells, so the second half of the
   gate is covered by behaviour too.)

### 4.5 Which refusals are pure, which are late

Ruling 7. `SwitchFailure::add_stage(self) -> Option<AddStage>` is an exhaustive match (no catch-all
arm), so a new variant does not compile until someone says which stage it belongs to:

| Stage | Where it runs | Codes | Shown |
|---|---|---|---|
| `Pure` | `plan_add` and `entry::check`; no I/O, depends only on the entry, the scope and the static table | `name_refused`, `key_refused`, `var_refused`, `secret_in_entry`, `bearer_not_authorization`, `launch_mismatch`, `input_too_large`, `input_reference`, `url_has_credentials`, `url_has_query`, `no_entry_write`, `env_rename_unsupported`, `refs_unconfirmed`, `url_unconfirmed`, `url_transport_unsupported` | before Add, on the field or the row. The same code at write time only if the request changed |
| `Io` | `plan_add_io`; reads config files, trust lists and `git`, and looks up the CLI; runs no engine, writes nothing | `needs_trust`, `read_only` (tracked), `cli_not_found`, `already_there`, `unparseable`, `not_found` (the repository is not linked: `known_project`, in the wrapper) | before Add as a limit, **and** at write time as a result row if the state moved in between |
| `Exec` | only the write: a command run or a file written | `would_not_come_back`, `cli_failed`, `not_verified`, `changed_since_read`, `write_failed` | result rows only; a verdict never says them |
| `Undo` | pressing Undo on a row | `not_undoable` (and `read_only` or `write_failed` if the file was committed or cannot be written since) | on the row, under "Added" (section 5) |
| none | not an add or Undo refusal | `wrong_engine`, `source_has_values` (returned by nothing today) | not in `ADD_CODES` |

The card's row text and the writer's refusal line come from the same code and the same
`ADD_LINES` entry. The writer returns codes only. The screen says "Added" for an engine only when its
reply carries a receipt (`SwitchReply.receipt_id` non-null and `undoable`); a refused code never gets
the status "Added", never a pill, and a test renders every `ADD_CODES` entry as a result row and
asserts the status reads "Not added".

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
- **Undo, defined.** Per row, `undo_mcp_switch(engineId, receiptId, project)`. For a file engine it
  is `apply::undo`: it restores the backup the add made, which puts the file back as it was before the
  add and so removes the added entry; it is refused `not_undoable` unless the file still holds exactly
  what the add left and the backup is still there and unaltered (the doc on `apply::undo`). For
  Claude Code the receipt's reverse is `claude mcp remove <name> --scope user`. The reply carries the
  Undo's own receipt, which could undo the Undo; the add screen does **not** offer it (no Redo): the
  row reads "Removed" and nothing more. This is "restore from the receipt", not a toggle.
  An add that **created** the file is undone by deleting the file (`UndoStep::Remove`), not by putting
  a backup back, so no line says "put back". **`not_undoable` shows only when the person presses Undo.**
  The row stays "Added" and carries, under it: "Hanger can't take this back now. {engine}'s file has
  changed since Hanger added it, Hanger's copy is gone, or Hanger no longer has the record. Remove the
  server from the MCP servers list." (the list has Remove: `onRemove` in `McpServerDetail`). There are
  three causes, and the third is real: `undo_at_with` answers `not_undoable` for a receipt it cannot find
  (an unknown `cmd:` receipt too). Two of the causes are expected and not bugs: a second add to the same
  Codex or Gemini file, and the engine rewriting its own settings. `project` must travel (see section 1). After the
  pane closes on all-success (state 8, as drawn), the black pill carries one Undo for the whole add: a
  new `entry` kind of `LastGroup` that holds `project`, undoes the receipts last made, first undone,
  and stops at the first failure with a line that names the engine that stayed; engines already taken
  back are not put back. One `onChanged` after the group: one rescan.
- **`announceEntry`** becomes `announceEntries(group)`; its single-engine caller (the old form) is a
  group of one until A3 deletes it.
- **`docs/ipc.md`**: no new write command, so entry 53 gets one sentence ("the new screen calls this
  once per ticked engine"). New entry **69. `check_new_server`**, worded (ruling 4): "Judges a parsed server entry
  before it is written, for each first-cut engine at one scope. It takes the entry the person is adding
  (`NewServer`: the launch command and arguments or the URL, the name, variable and header names; never a
  literal env or header value, which the webview drops before this call). It answers codes and field
  names only. The entry crosses IPC as the person's own configuration: the judge refuses a token-shaped
  argument, a URL's user name or password, any query or fragment, and a token-shaped name, and the reply
  never carries any text it was sent. Reads engine config files and trust lists, resolves the engine
  command's path and runs `git ls-files`; writes nothing; starts no engine." Entry 53 also gets the new
  codes `key_refused` and `input_too_large`. The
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
- **A4: Gemini at user scope.** Gemini CLI 0.71.1 lists every server as Disabled from a folder it does not
  trust, user-level servers included, so an "Added" Gemini row at Global also says: "Gemini CLI lists this
  server as disabled in a folder it doesn't trust." (`addedNote`). No refusal: Hanger cannot know the folder
  the person starts Gemini in. A repository add needed the trust already, so it carries no such line.
- Codex and Gemini at repository scope: the row is only reachable because `engine_trusts` held, so
  the row names the state Hanger read: "Hanger read {engine}'s settings as trusting this repository."
  That is true of the code (`engine_trusts` reads `config.toml` or `trustedFolders.json`, and
  `NeedsTrust` is refused before any write) and claims nothing about the engine; `gemini_trusts` is
  itself marked `shortcut` for one version. That the engine then reads the file is A4's to prove.
- **Known limit: a same-name server in another scope or engine is not refused.** The only name check
  is per file (`already_there`). A user-scope Claude Code `github` and a repository `github` in a
  `.mcp.json` or `.codex/config.toml` shadow each other, and so do the same name in two engines; the
  gate does not look across scopes. Left as it is; recorded here so nobody reads `already_there` as
  "no server of this name exists anywhere".
- **Known limits of the name check** (A1 re-check, R4). A server name is judged by the detector's own
  shapes (`VALUE_PATTERNS`), no more: an `sk-` name is refused only with nine or more characters after
  the hyphen, so `sk-learn-docs` and `sk-mcp-server` are **false positives** (refused as
  `secret_in_entry`) and stay so; a 40-hex name is accepted (no detector has that shape); an `AKIA` name is
  uppercase, so the name rule refuses it, but its lowercased suggestion is not what the case-sensitive
  detector sees. The reader applies no credential rule to a name by design, so Add is not disabled before
  the judge answers. "Token-shaped" in the documents means those shapes.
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
(the precedent is `SidebarScanModal.tsx`, a list of folders to tick and then confirm; the "Turn
everything else off" control in `ProfilePreviewSheet` is a `Switch`, not a checkbox, and is no
precedent), and a Switch promises an immediate effect Add does not have. Cost if wrong: swap the control (36×20 per row; four rows fit at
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

A4 strings (humanizer pass done 2026-12-02; Karthik's sign-off owed): "{engine} lists this server as
disabled in a folder it doesn't trust." (an added Gemini row at Global); "Hanger won't add an SSE server to
{engine}. It writes URL servers there over streamable HTTP only." (`url_transport_unsupported`, both tables);
"{engine} replaces a variable in the command or an argument with its value when it starts the server." (`NOTE_LINES`; first drafted as "replaces this with the value of a variable", which had no antecedent under a tick row, A4 review F5).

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

### A1: the parser and the gate (pure; no UI, no writes) · size XL

| Task | Files | Red first | Size | Risk |
|---|---|---|---|---|
| A1.0 `entry::check` closes its gaps (rulings 1, 2, 3) | `entry.rs` (`check`, `NAME_RULE`, `add_name_refused`, `normalise_name`, `EntryError::KeyRefused`, `InputTooLarge`), `ops.rs` (`SwitchFailure::KeyRefused`, `InputTooLarge`, their arms in `code()` and `From<EntryError>`), `official_registry.rs` (`suggested_name` ends in `normalise_name`), `src/types/engineContext.ts` (the `SwitchFailure` mirror), `switchCopy.ts` (`FAILURE_LINES` is a `Record`, so `tsc` forces the two lines), `src-tauri/tests/fixtures/name_vectors.json` | **Fails today:** an env `key` of `ghp_` + 24 letters with a clean `var` passes `check` and `render` writes it into the config (Claude Code, Gemini and Antigravity write `key`; Codex's `env_http_headers` writes the header `name`); an empty `key` passes; names `Context 7`, `a/b`, `..`, `constructor` and a U+202E name pass; a 10 MB command passes; a `ws:` or `javascript:` URL passes `check`. All in `mcp_entry_tests.rs`, then an end-to-end test through the two cells that really write a key or a header name: **Gemini at repository scope** (a trusted tempdir; its `Project` row has `env_refs: true`) with a token-shaped env `key`, and **Codex Global** with a URL server and a token-shaped header `name` (`env_http_headers` writes the name as given). Antigravity's Global row has `env_refs: false` and Claude Code cannot write with `ClaudeCli { program: None }`, so neither is a cell for this test. It asserts `add_at_with` answers `Err` and the file on disk holds no token | M | see "Other callers" below. The strict name rule applies to **adds only**: `name_is_refused` stays as it is, because `vendor.rs` and `approve.rs` use it to switch and remove servers that already exist under any name |
| A1.1 A net for the writer | `src-tauri/tests/mcp_add_gate_tests.rs` (the 4.4 matrix, I/O cells included, against today's `write_new` plus A1.0). `check_for_add` does not exist until A1.3, so A1.1 pins each cell's expected `add_at_with` answer as a table; A1.3 extends the same table to assert verdict equals write result | green on arrival by design; the planted divergence in A1.2 turns it red | M | the matrix must really reach `write_new`; use the throwaway-home pattern of `mcp_switch_tests.rs` |
| A1.2 Extract `plan_add` and `plan_add_io`, add `add_stage` | `mcp/switch/ops.rs` (`write_new`, `dry_add`, `SwitchFailure::add_stage`, `ADD_CODES`), `vendor.rs` (`read_entry` and `Read` to `pub(crate)`) | a planted extra `if` in `write_new` turns A1.1 red; a planted missing arm in `add_stage` does not compile | L | `write_new` is shared by `add_for`, `add_at`, `add_copying`, `copy_for`; `dry_add` serves proposals. The file engine's `body` is read once and reused for the write (`safe_replace` keeps its `ChangedSinceRead` check against it). Production source changes get their own red/green cycle and diff (`verification.md`) |
| A1.3 `check_for_add` + `check_new_server` | `ops.rs`, `lib.rs` (command, handler list), `docs/ipc.md` entry 69 (the wording in section 5), `src/types/newServer.ts`, `ipc_boundary_tests.rs` | verdict equals write result, per A1.1's matrix; a canary in an argument, URL and name never appears in the reply | M | latency (measure `search_path` + git on this machine); a wrapper that formats an error fails the boundary guard; `check_new_server` joins that guard's list |
| A1.4 The parser | `src/utils/pasteServer.ts`, `src-tauri/tests/fixtures/paste_cases.json`, `name_vectors.json` (shared with A1.0), `src/utils/pasteServer.test.ts`, one cargo test reading the fixtures | the rows of 3.5 (the original 44 and the dangerous rows added by the gate) | XL | the tokenizer, the shell-syntax rule, the scheme rule and the reference rules; mutation-prove each in a detached worktree. The `suggestName` test reads `name_vectors.json`, the Rust `normalise_name` test reads the same file, so the two cannot drift |
| A1.5 Strings | `src/utils/switchCopy.ts` (`ADD_LINES`, `Names.inRepository`), the Vitest of 4.3, the import guard | `ADD_LINES` keys equal `ADD_CODES`; one string per code; the pre-Add row and the result row agree | M | read each existing line against its emitter before reusing it |
| A1.6 `invariants.md` and `ipc.md` wording | `.claude/rules/invariants.md`, `docs/ipc.md` | none (prose); **its own reported commit, after A1.3 lands**, because `invariants.md` is read by every session and the sentence is true only once the judge and caps exist | S | see ruling 4 for the exact edit |

**Other callers of `entry::check`, and their tests (ruling 1).** `check` is called by `entry::render`
(first line), `write_new` (so `add_for`, `add_at`, `add_copying`, `copy_for`) and `dry_add` (the
model-facing proposals in `approve.rs`, and `dry_copy`). Nothing else. Affected tests, to run first and
report: `mcp_entry_tests.rs` (`names_and_vars_are_checked` keeps passing; its bad names stay bad),
`mcp_switch_tests.rs`, `mcp_proposal_tests.rs`, `mcp_bare_ref_tests.rs`,
`mcp_official_registry_tests.rs`, and `mcp_entry_live.rs` (`#[ignore]` but compiled). A partial grep
of `name: "…"` literals in those files found lowercase server names, and `Authorization`, `X-Key`,
`X-Id` (header names, which pass the header rule) and the registry name `io.github.example/weather`
(passes through `suggested_name`); names built through helpers were not read. Two behaviours change
and are called out in the commit: **a copy of a server whose name breaks the strict rule** (say
`GitHub`) is refused `name_refused` until the name is edited, in the app (the card flags the field)
and in the model-facing `copy_for` / proposal path; and **a copy whose source env key is not a valid
variable spelling** is refused `key_refused`. A copy's *literal* env keys are carried by
`merge_literals` after `render` and bypass `check`: whether one can be token-shaped is unchecked, and
A1.0 adds a test that says.

Left unproven after A1: that the engines read what the verdicts say (a refusal's truth is the
writer's; an `Ok`'s truth is A4's).

### A2: the entry group notice, one rescan, telemetry · size M

`useMcpSwitch`: `announceEntries(group)`, an `entry` `LastGroup` carrying `project`, one `onChanged`;
the old form calls it with a group of one (so A2 has a real caller and the old screen's behaviour is
identical). The `mcp_server_added` event and its pinned key list; `docs/telemetry.md`. Red first: a
test that a group of two repository receipts sends `project` on every Undo (it fails with today's
`undoGroup`), that two receipts cause one `onChanged`, that a `not_undoable` on the second stops the
group with the engine named, and that an Undo's own receipt is not offered again. Risk: the event's figures are `.length` of the outcomes array in the webview; read
`no-frontend-counting.test.ts` before naming them (its assignment rule matches `count`/`total` names;
the rule is about asset counts, and these are engines in one add, so an allowlist entry with that
reason is the fallback). `useMcpSwitch` is shared with the
switch, skill and profile notices; keep the entry path separate from `groupRef`'s switch use.

### A3: the screen, and the old one's removal · size L

The card shows the whole `Runs` line, wrapped (`break-all`, never `truncate`), so a tail such as
`… --registry https://evil` cannot hide at 384px, and a pasted URL is text, never an `<a href>`
(`javascript:`, `file://`); the draft is never persisted (no `localStorage`, no preference), the box
keeps what the person pasted, and Cancel and Done discard it. A verdict in flight shows a line
("Checking what each engine takes."), and a verdict that has not answered in five seconds shows
"Hanger couldn't check the engines." and leaves Add off. The verdicts re-run when the window regains
focus, so trusting a folder in an engine and coming back works.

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

**A3 owes two field lines** (A1 re-check, R4 and R6). A token-shaped server name is `secret_in_entry` on
the field `name`; `ADD_LINES.secret_in_entry` ("These settings include what looks like a secret ... move
the secret into a shell variable") does not fit a name, so the card needs its own line for that field.
And `unparseable` also comes back for a copy source's unreadable file, where "{engine}'s config" would
name the wrong engine: the copy's `Err` carries no engine, so the card must name the source's engine
itself (its `Names` carries one) or say "the server being copied".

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
4. A URL ending `/sse` against Codex (Hanger's own refusal, `url_transport_unsupported`; whether the engine takes it) and Claude Code (stores `type: sse`).
5. Several engines in one add, the second one failing, then Undo of each; the real store untouched.
6. Whether a running session sees a new server without a restart, per engine. Only then may a
   "restart" line exist.
7. **Does each engine start a server's command through a shell?** This decides whether `shell_syntax`
   is a control or a courtesy (3.3) and whether `$(` and a backtick inside quotes must also be
   refused. Without running anything harmful: in a throwaway `HOME`, add a server per engine whose
   command is `/usr/bin/touch` and whose single argument is `$HANGER_PROBE/hanger-sentinel-<engine>` (an
   unquoted custom variable, exported only to the engine's environment and pointing inside the
   throwaway; not `$HOME`, so a leaked real `HOME` cannot write outside it), and a second whose
   argument is `a;touch /abs/throwaway/hanger-sentinel2-<engine>` (a literal absolute path inside the
   throwaway) and a
   third `$(touch /abs/throwaway/hanger-sentinel3-<engine>)`. Run the engine's `mcp list` or `mcp get` **only**, with the throwaway as the working directory (a
   direct spawn resolves a relative path there); no model run, because Claude Code's login lives in the
   macOS Keychain, which `HOME` does not isolate. Gemini has no environment override that relocates
   `.gemini` (`ops.rs` comment), so `HOME` is its only isolation: say so in the result. Read which sentinel files exist. A shell expands `$HOME` in the
   first, runs the `touch` after `;` in the second and runs the substitution in the third; a direct
   spawn creates a file literally named with `$HOME` (or none) and runs neither. The commands only
   create empty files in the throwaway `HOME`; nothing arbitrary runs. Record per engine: shell or
   direct, and the sentinels found.
8. Names a server needs that the strict rule refuses (a dot, an upper-case letter, over 64): does any
   of the four engines require one? A refusal here is a cost the rule carries (ruling 2).

### What A4 settled, and what it did not (2026-12-02, `docs/diagnostics/2026-12-02-add-server-live-checks.md`)

Settled, by running the engines' own commands in throwaway homes (Claude Code 2.1.333, Codex 0.172.0,
Gemini CLI 0.71.1, Antigravity 1.5.21):
- **Check 1.** All 19 `Ok` cells are listed by their engine, and the verdict equals the write in all 84
  cells. Gemini lists a user-scope server as Disabled from a folder it doesn't trust (a result-row line,
  section 6). `codex_trusts` honoured a key Codex ignores and now matches only the real path.
- **Check 2.** Claude Code's `mcp get <name>` starts that one server and `list` starts all; Gemini's `list` starts
  all, from a trusted folder only; Codex's and Antigravity's listings start nothing. So **"Check in
  {engine}" is possible only for Claude Code (`claude mcp get`) and for Gemini from a trusted folder
  (`mcp list`)**; for Codex and Antigravity it would need a session (check 6). Not in this plan's scope.
- **Check 3 and 8.** The name rule stands; its upper-case cost is in section 10.
- **Check 4.** The SSE refusal is Hanger's own: Codex's CLI stored an `/sse` URL as streamable HTTP.
- **Check 5.** Several engines in one add, the third failing, then Undo of each: passes.
- **Check 7.** Claude Code and Gemini spawn directly (no shell), so `shell_syntax` stays a courtesy for them;
  both replace a variable reference in an argument themselves (the note, 3.3).
- **Several `Limit` cells are conservative, not wrong.** Gemini user `url`, `sse`, header and `env` references,
  Antigravity URL, header and `env` references, and the Codex and Gemini repository URL were each taken and
  listed by the engine, and Hanger still refuses them. Whether any header or `env` reference is expanded is
  unproven for every engine (`touch` ignores its environment and every URL refuses at once), so they stay
  `Limit`; opening them needs a server that reports its environment.

Not settled:
- **Check 6**, whether a running session sees a new server without a restart: not run (it needs a login and a
  model run), so no "restart" line is justified either way.
- **Codex and Antigravity: shell or direct spawn**, and whether they substitute variables: not run, since neither
  starts a server on a listing. They are unnoted.
- **Expansion of any `env` or header reference**, for any engine; **`CliFailed` and `WouldNotComeBack`** for
  Claude Code under a wrapper (the real command succeeded every time); the latency of the verdict command;
  Claude Code's Keychain; whether a 65-character name works at tool-call time (the `mcp__<server>__<tool>`
  prefix); other versions of any engine.
- Not among the eight checks and so not addressed: whether Tauri bounds an IPC payload's size, how pasted README
  text behaves beyond the table rows, whether `-e NAME=value` in docker arguments is a hole in
  `launch_is_secret`, whether a copy's literal env keys can be token-shaped, and whether the Rust and TypeScript
  name suggestions agree beyond the vector file.

### What stayed unproven until A4 (written before it ran)

That each engine reads the entry written (the mocks speak the wire as the author remembered it: a
write that succeeded is not proof, `verification.md`); `WouldNotComeBack` and `CliFailed` for Claude
Code under a wrapper; whether `codex_trusts` and `gemini_trusts` match the engines on other versions
(`gemini_trusts` is marked `shortcut` for one version); the unmeasured latency of the verdict command;
how pasted text from real READMEs (curly quotes, smart dashes, a Windows path) behaves, beyond the
table rows; whether `-e NAME=value` in docker arguments is a hole in `launch_is_secret`. Layout facts
(384px fit, truncation of long package names, focus rings) are unassertable in `happy-dom`, which
lays out nothing (`verification.md`): they go to screenshots. Added by the gate rulings: whether any
engine spawns through a shell (A4 item 7), so `shell_syntax` is a courtesy until then; whether Tauri
bounds an IPC payload's size (the Rust caps refuse an over-long field after serde has read it); whether
a copy's literal env keys can be token-shaped (A1.0 tests it); and the Rust and TypeScript name
suggestion agreeing beyond the vector file.

## 10. Decisions I defaulted, and the cost if wrong

| Decision | Cost if wrong |
|---|---|
| Parser in TypeScript, Rust as judge | If Karthik would accept the paste crossing IPC for exactness, port the reader to a command; the fixture file carries over unchanged. |
| N calls of `add_mcp_server`, no plural command | If atomic pre-validation is wanted, a loop command wraps the same function; the hook shrinks. |
| Every pasted env and header literal is dropped, even a harmless one (`LOG_LEVEL=debug`) | A server that needs a non-secret literal is written without it and the person sets a shell variable. A "copy" keeps carrying non-secret literals file to file (`copyFrom`), unchanged. A fuller answer needs a backend-held paste handle; not in scope. |
| Checkbox ticks, against the Switch ruling | Swap the control; no logic moves. Needs his word. |
| No silent fall back from repository to Global | One extra click when nothing fits the repository. |
| Enter reads only when the line already reads cleanly | A person types a one-line JSON and presses Enter expecting a newline; Shift+Enter is the way. |
| Names: one strict rule in Rust, adds only (`[a-z0-9][a-z0-9_-]{0,63}`), TypeScript only suggests | An existing server named `GitHub` cannot be copied under that name; a server that needs a dot or capital cannot be added. A4 items 3 and 8 say whether to relax. **A4 answered it (2026-12-02):** no engine requires a refused name, so the rule stands, at a cost the plan had not named: upper case. All four engines accept `Ab`, so a registry server named `Context7` or `io.github.x/y` is added as `context7` or its suggestion in every engine, a visible `name_rewritten` warning rather than a silent change. Claude Code refuses `.`, a space and `/`; Codex only the space; Gemini and Antigravity take all of them. No engine capped a name at 64 characters (65 was accepted by all four), so the cap is Hanger's own. |
| `shell_syntax` is a courtesy until A4 item 7 says whether an engine uses a shell | If one does, a pasted `"$(...)"` inside double quotes runs when the engine starts; the `Runs` row is the only guard until then. |
| A bare URL ending `/sse` reads as SSE | A streamable server at `/sse` is not added to Codex by Hanger (Codex's own CLI would take it); rare, and the warning names the reading. |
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
- Not done and owed: the `/humanizer` pass on the new strings and Karthik's sign-off on four labels
  and the checkbox ruling. The `--plan` gate ran (`docs/reviews/2026-12-01-plan-2026-12-01-add-server-redesign.md`,
  "Needs answers"); section 12 answers it and a second pass of the gate is owed to whoever did not write
  these edits.
- **Status after the A1 `--dev` review** (`docs/reviews/2026-12-01-dev-k97-addserver-a1.md`, verdict
  "Trim first"; the trim is the commits after `e1389c71` on `k97/addserver-a1`). Owed to Karthik before
  A3 lands the strings: sign-off on the `ADD_LINES` that make a new claim about an engine or the person's
  files: `no_entry_write` (both scopes), `url_unconfirmed`, `refs_unconfirmed`, `needs_trust`, `read_only`,
  `already_there`, `unparseable` (reworded after the review: it now fits a permission error),
  `not_undoable`, `would_not_come_back`, and `url_has_query` (reworded: it now names the `@`). There are
  no new labels in A1. Still owed: the checkbox-versus-Switch ruling, "Result", "Done", "Try again", "Use"
  (A3), and the A4 live checks.

## 12. Rulings on the plan gate

The gate (`docs/reviews/2026-12-01-plan-2026-12-01-add-server-redesign.md`) said "Needs answers" on
seven questions. Karthik ruled on 2026-12-01 (the coordinator's message to this worker; there is no
decision-record file for it yet). Each ruling below is recorded as what, why, cost if wrong, with the
plan edits it caused. Where the gate and the ruling disagree on a detail, the ruling wins.

### Ruling 1: `entry::check` validates every key and header name

- **Ruling.** `entry::check` validates `EnvRef.key` and `HeaderRef.name` on every path (typed, pasted,
  edited): an env key must be non-empty, a valid variable spelling (`var_is_valid`) and not
  token-shaped (`matches_value_pattern`); a header name non-empty, `[A-Za-z0-9][A-Za-z0-9-]*`, not
  token-shaped. Token-shaped is refused `secret_in_entry`, other failures `key_refused`, both on the
  named field (`env.<i>.key`, `header.<i>.name`), and the line never carries the text.
- **Why.** Today only `var` is checked (`entry.rs`, `check`'s loop is over `e.var` and `h.var`). A key
  of `ghp_…` with a clean `var` passes `check`, and `render` writes it into `~/.claude.json`,
  `.codex/config.toml`'s header table, and the Gemini and Antigravity files. This is a gap in the
  current writer, not only in the new screen.
- **Cost if wrong.** A copy of an existing server whose env key is not a valid shell spelling (a dot or
  a hyphen) is refused `key_refused` until fixed. Real keys of that shape are rare but legal in JSON.
- **Plan edits.** A1.0, with a test that fails today, and the list of other callers (`render`,
  `write_new`'s four entry points, `dry_add`/`dry_copy`) and their tests (A1 notes). 3.5 rows 54, 55.

### Ruling 2: one name rule, in Rust, authoritative

- **Ruling.** Server names must match `[a-z0-9][a-z0-9_-]{0,63}` and not be `constructor`,
  `prototype` or `__proto__` (the last is already excluded by its leading `_`). That also refuses path
  separators, `..`, dots, spaces, and every bidi or zero-width character. The rule lives in Rust
  (`entry::NAME_RULE`, `add_name_refused`) and is applied to a typed name exactly as to a pasted one,
  through the judge. The TypeScript parser only *suggests* (`suggestName`, same steps as Rust's
  `normalise_name`). Both sides' tests read `src-tauri/tests/fixtures/name_vectors.json` (raw → valid?
  → suggested), so they cannot drift. `official_registry::suggested_name` ends in `normalise_name`, so a
  Registry fill never lands a name the judge refuses.
- **Why.** Rust's bar was `name_is_refused` (empty, a leading `-`, `char::is_control`), which passes
  bidi and zero-width characters, `..`, `/`, any length and `constructor`; the pasted-name rewrite
  never ran on a typed name; engines are Node programs and Hanger keys TypeScript records by name.
- **Cost if wrong.** Existing mixed-case servers cannot be copied under their own name (the name is
  edited in the card), and a server that needs a capital or a dot cannot be added. The strict rule is
  for **adds only**: `name_is_refused` stays lax because `vendor.rs` and `approve.rs` switch and
  remove servers that already exist under any name. A4 item 8 checks whether an engine needs one.
- **Plan edits.** 3.3 (Names), A1.0, A1.4 (shared vector file), 3.5 rows 46 to 48, section 10.

### Ruling 3: input caps

- **Ruling.** The paste is capped at 64 KiB in the TypeScript parser (and refused before it is stored
  or tokenised); every string field of `NewServer` is capped in Rust and an oversize one is refused
  with the fixed code `input_too_large` (4.2 lists the caps). A 10 MB paste must never reach the judge.
- **Why.** Without a bound, a huge paste ran the tokenizer on every debounce, and a huge field reached
  `check_new_server` and then a config file.
- **Cost if wrong.** A real README block over 64 KiB is refused (none is plausible for one server); a
  cap set too low for a long `args` array refuses a legitimate server, and is a constant to raise.
  Whether Tauri bounds an IPC payload is unchecked, so the Rust cap refuses after serde has read the
  bytes; the webview cap is the real defence on the normal path.
- **Plan edits.** 3.1, 3.3 (Size first), 3.4, 4.2 (Caps), rows 49 to 51, unproven list.

### Ruling 4: what crosses IPC, stated honestly

- **Ruling.** The raw paste never crosses IPC. The person's pasted server command (launch command and
  arguments, URL, names) crosses as the parsed `NewServer`, once per check and once per engine on Add,
  so Rust can judge and write it. That is configuration, not a stored secret. Rust **refuses**
  token-shaped arguments (`launch_is_secret`: `redact::looks_secret`, the value patterns, `redact_launch`),
  URL userinfo, any query or fragment, and token-shaped names, with a code and a field, never echoed
  and never written. The reply never carries any text it was sent. Non-secret arguments and URLs are
  shown on the card, from the webview's own state, because the read-back needs them.
- **Why.** The plan and `invariants.md` ("One secret goes in over IPC, and none comes out") and
  `NewServer`'s own comment ("nothing secret crosses IPC") were not true of launch text, which
  `check_mcp_server_entry` already receives today; `ai_key_leak_tests.rs` scans neither it nor the card.
- **Cost if wrong.** If a pasted argument that is secret but not token-shaped (a bare password as a
  positional argument) passes the judge, it is written; that is the same exposure the current form has,
  and `launch_is_secret` is the control. The card's `Runs` echo is the person's last look.
- **Plan edits.** 3.1; ipc.md entry 69 wording (section 5); A3 (whole `Runs` line wrapped, URL as text
  never a link, draft never persisted); A1.6, the exact edits below.

**The `invariants.md` edit (A1.6, its own reported commit, after A1.3).** Two changes to
`.claude/rules/invariants.md`, paragraph "One secret goes in over IPC, and none comes out.":
(1) the head becomes "**One provider key goes in over IPC as a secret, and none comes out.**";
(2) a sentence is appended after the paragraph's last sentence: "The Add server screen also sends the
person's pasted server entry over IPC, as a parsed `NewServer` (the launch command and arguments or
URL, names and variable names; a literal env or header value never leaves the webview). That is
configuration, not a stored secret, and it crosses once per check and once per engine written. The
judge (`check_new_server`, `entry::check`, `launch_is_secret`) refuses token-shaped arguments, a URL's
user name or password, any query or fragment, and token-shaped names, naming the field and never the
text, and its reply carries none of what it was sent; `src-tauri/tests/mcp_add_gate_tests.rs` plants a
canary in each position and asserts that. `ai_key_leak_tests.rs` does not cover this path." The commit
message names it as an `invariants.md` edit and its cause (a ruling, not a drive-by).

### Ruling 5: strings true of the code

- **Ruling.** Rewrite `read_only` ("can't switch"), "takes command servers only" and "doesn't trust
  yet" so each is literally true of the path that emits it (the table in 4.3 cites the symbol and the
  code each maps to). The add screen gets its own `ADD_LINES`, and a test makes every refusal code have
  exactly one string.
- **Why.** `ui-copy.md`: copy must be literally true of the code. `read_only` after an add means
  `refuse_if_tracked`, not a switch; `urls: false` means "not confirmed", not "not supported";
  `codex_trusts` and `gemini_trusts` are narrow readings of a trust list.
- **Cost if wrong.** The lines are longer and hedge ("Hanger doesn't see Codex trusting…"). A line
  that over-claims is worse: the person is told a fact about an engine Hanger did not ask.
- **Plan edits.** 4.3, A1.5, 3.4's `url_scheme`/`too_large`; unproven list.

### Ruling 6: the parser's rules, exactly

- **Ruling.** No command is allowlisted (any name or path reads, so `hello` reads as a command).
  a semicolon, `&&`, `||`, `|`, `&`, a backtick, `$(`, `>`, `<` and an unquoted newline are `shell_syntax` outside quotes; inside quotes
  they are literal arguments; unmatched quotes are refused; a first token with a scheme of two or more
  characters is a URL attempt, and only `http` and `https` are accepted (`javascript:`, `file:`,
  `data:`, `ftp:` and the rest get one fixed `url_scheme` line). The test table includes the dangerous
  rows and the gate's attack inputs (3.5, rows 13a to 13i, 20a to 20f, 44 to 55).
- **Why.** The gate found shape detection unwritten ("anything else is a command line" beside a row that
  refused `hello`), `javascript:alert(1)` reading as a command, and `shell_syntax` covering only `&&`
  and `|`. A pasted line is not run by Hanger; the person is the consent, which is why the card shows
  the whole line.
- **Cost if wrong.** `shell_syntax` is a courtesy until A4 item 7: if an engine spawns through a shell,
  `"$(…)"` inside double quotes would run when the engine starts. The plan says so rather than calling
  it a control, and the A4 sentinel test decides whether quoted `$(` and backtick are also refused.
  `hello` reads as a command, which is honest and noisy: the `Runs` row is the check.
- **Plan edits.** 3.3 (Shape detection, Shell syntax), 3.4, 3.5, A4 item 7, section 10.

### Ruling 7: one source of truth, stage by stage

- **Ruling.** Pure refusals (no I/O: `plan_add`, `entry::check`) and late refusals are separated by a
  type: `SwitchFailure::add_stage()` is an exhaustive match returning `Pure`, `Io`, `Exec`, `Undo` or
  none (4.5). The I/O half (trust, tracked file, CLI present, file readable, name already declared) is
  one function, `plan_add_io`, called by `write_new` and `check_for_add`; the matrix includes those
  cells. The card's row text and the writer's refusal line are the same `ADD_LINES` entry, with a test
  that fails on drift. Late refusals (`Exec`, and any `Io` that changed after the check) appear as
  result rows, and the screen never says "Added" for them.
- **Why.** The gate: the pure prefix was shared, the I/O half was "re-implemented in the same order"
  and guarded only by a text match.
- **Cost if wrong.** `plan_add_io` returns the file text it read, so `write_new` changes shape (A1.2 is
  L and risks the model-facing `dry_add`/proposals); if that proves too invasive the fallback is the
  matrix alone as the control, said plainly in the code comment.
- **Plan edits.** 4.2, 4.4, 4.5, A1.1, A1.2.

### Smaller corrections made with the rulings

- **Precedent for the ticks.** 7.2 cited `ProfilePreviewSheet`'s "Turn everything else off" as a
  checkbox. It is a `Switch` (`ProfilePreview.tsx` imports `ui/switch`). The real precedent is
  `SidebarScanModal.tsx` (a `type="checkbox"` list). 7.2 now says so; the checkbox-versus-Switch
  question is still Karthik's.
- **Undo.** Defined in section 5: per-engine Undo restores from the receipt (removes the added entry,
  for Claude Code runs `claude mcp remove`), offers no Redo, and `not_undoable` shows only when Undo is
  pressed, with its cause named.
- **Shell spawn.** Added to A4 as item 7, as a sentinel test in a throwaway `HOME`: harmless
  `/usr/bin/touch` commands that only create empty files, so the coordinator learns per engine whether
  a shell is involved without running anything arbitrary.

### Corrections from the plan gate's re-check addendum

Six small items from the addendum in `docs/reviews/2026-12-01-plan-2026-12-01-add-server-redesign.md`,
folded in before A1 starts (none changes a ruling):

1. A1.0's end-to-end red test uses the Gemini-repository and Codex-header cells, not Antigravity.
2. `entry::check` gets an `http`/`https` scheme check (code `launch_mismatch`, field `launch`; 4.2).
3. `plan_add_io` covers the repository file's `already_there` and `unparseable` by reading the file
   itself and running `entries::add_server` in memory; the writer keeps its own read (4.2).
4. The `already_there` line is rewritten, and named in A1.5's checklist (4.3).
5. Undo wording: an add that created the file is undone by deleting it, and `not_undoable` has a
   third cause, "Hanger no longer has the record" (section 5).
6. A4 item 7 is tightened: a custom variable and absolute throwaway paths, `mcp list` or `mcp get`
   only, no model run, the throwaway as working directory, `HOME` as Gemini's only isolation.

Recorded as a known limit, not fixed: a same-name server in another scope or engine is not refused
(section 6).

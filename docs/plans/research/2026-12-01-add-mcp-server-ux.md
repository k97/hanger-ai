# How other products let a person add an MCP server

Research for round 62, answer 8 (the Add server screen). Written 2026-12-01.
Every page below was fetched on 2026-12-01 with `curl` (the harness's `WebFetch`
was not available to this worker) and read as text; the URL is the one fetched.
Quotes are verbatim from that fetch. Nothing here comes from running the
products: it is what their own pages say.

The decision record for round 62 is not in this tree (`git log --all` finds no
`docs/plans/2026-12-01-decisions-round-62.md`). Karthik's four answers are
cited as "Karthik, round 62, 2026-12-01, as given in the task brief". The
round that asked the question is `b2ebb3f3` (round 61, answer 8); the three
layouts it produced are `c79b6e62`, merged in `4996061c`.

## 0. What the web said that the brief did not expect

Recorded verbatim, because a design built on remembered labels would be wrong.

- **Cursor's docs now read as another product.** `cursor.com/docs/context/mcp`
  is branded "SpaceXSI Docs" and the text says "Grok Build" throughout, e.g.
  `Click "Add to Grok Build" on a marketplace entry to install it and authenticate with OAuth.`
  The deep link scheme is unchanged: `cursor://anysphere.cursor-deeplink/mcp/install?name=$NAME&config=$BASE64_ENCODED_CONFIG`.
  The brief's "Settings > MCP, Add new MCP server" did not appear on the page; it says
  "Install and manage MCP servers from the Customize page or configure them in `mcp.json`."
- **Windsurf's docs URL redirects to Devin.** `docs.windsurf.com/windsurf/cascade/mcp` resolved to
  `docs.devin.ai/desktop/devin-local/customizations`. Windsurf's own Cascade flow was not readable;
  the Devin Desktop page is what is cited below.
- **Smithery shut down its CLI and proxy.** `smithery.ai` shows: "On October 31, 2026, we're
  shutting down Smithery's connection management services. Smithery will remain as a public
  (non-proxied) MCP registry", and "The Smithery CLI and SDKs. We'll mark the current versions as deprecated."
  `smithery.ai/docs` returned 404.
- **T3 Code and Conductor have no add-a-server-to-the-app flow of their own.** T3 Code's
  `docs/user/outside-agents.md` is the reverse direction (T3 Code as a server other apps connect to), though its
  setup is a useful shape: the command palette entry **Use T3 Code in another app (MCP)** ("pick your app,
  and follow the prompts"). Conductor's MCP page says it "does not define a separate MCP config format"; in
  local organizations "you can also add HTTP MCP servers once in Settings → MCPs. Every agent gets them, in
  every repository"; "You can't view header values or client secrets after you save them."
- **Cline's "MCP Marketplace" was not on any page I could fetch** (three docs URLs returned the
  same MCP overview page, and the repo's raw docs path 404'd). It is listed as unverified.

## 1. Sources read

| Product | URL fetched | What it covered |
|---|---|---|
| Claude Code | https://code.claude.com/docs/en/mcp | `claude mcp add`, `add-json`, `add-from-claude-desktop`, `/mcp`, scopes, status lines, warnings |
| Claude custom connectors | https://support.claude.com/en/articles/11175166-get-started-with-custom-connectors-using-remote-mcp ; https://claude.com/docs/connectors/custom/add-unlisted.md ; https://claude.com/docs/connectors/building/directory-vs-custom.md | the Add custom connector dialog; the install link |
| Claude Desktop | https://support.claude.com/en/articles/10949351-getting-started-with-local-mcp-servers-on-claude-desktop ; https://modelcontextprotocol.io/docs/develop/connect-local-servers | Extensions directory, `.mcpb`, Edit Config |
| Cursor (now "Grok Build" in the docs) | https://cursor.com/docs/context/mcp ; https://cursor.com/docs/context/mcp/install-links | `mcp.json`, install links, interpolation |
| VS Code | https://code.visualstudio.com/docs/copilot/customization/mcp-servers ; https://code.visualstudio.com/docs/copilot/reference/mcp-configuration ; https://code.visualstudio.com/api/extension-guides/ai/mcp | MCP: Add Server, `code --add-mcp`, `vscode:mcp/install`, input variables |
| Windsurf (Devin Desktop) | https://docs.windsurf.com/windsurf/cascade/mcp → https://docs.devin.ai/desktop/devin-local/customizations | Customize > MCPs, scope selector |
| Zed | https://zed.dev/docs/ai/mcp | Settings → AI → MCP Servers, extensions, custom |
| Cline | https://docs.cline.bot/mcp/mcp-overview (the same page for three paths) | Remote Servers tab, `cline mcp add` |
| Continue | https://docs.continue.dev/customize/deep-dives/mcp | `.continue/mcpServers` files |
| Goose | https://goose-docs.ai/docs/getting-started/using-extensions | `goose configure`, deeplink |
| LM Studio | https://lmstudio.ai/docs/app/mcp ; https://lmstudio.ai/docs/app/mcp/deeplink | `mcp.json`, Add to LM Studio |
| Gemini CLI | https://raw.githubusercontent.com/google-gemini/gemini-cli/main/docs/tools/mcp-server.md | `gemini mcp add`, env sanitisation |
| Codex | https://developers.openai.com/codex/mcp | `codex mcp add`, app and IDE Add server |
| MCP registry | https://modelcontextprotocol.io/registry/about ; https://registry.modelcontextprotocol.io/v0.1/servers?limit=3&search=github ; https://raw.githubusercontent.com/modelcontextprotocol/registry/main/docs/reference/server-json/generic-server-json.md | `server.json`, live API |
| Docker MCP Toolkit | https://docs.docker.com/ai/mcp-catalog-and-toolkit/get-started/ ; .../toolkit/ | catalog, profiles |
| add-mcp | https://raw.githubusercontent.com/neondatabase/add-mcp/main/README.md | one command to many agents |
| install-mcp | https://raw.githubusercontent.com/supermemoryai/install-mcp/main/README.md | package, command or URL |
| mcp.so | https://mcp.so/ | directory only (browse and search); no add flow on the page |
| Smithery | https://smithery.ai/ (and the notice above) | shut down |
| T3 Code, Conductor | https://raw.githubusercontent.com/pingdotgg/t3code/main/docs/user/outside-agents.md ; https://docs.conductor.build/reference/mcp | see section 0 |

## 2. Product by product

Each block: (a) entry points, (b) input model, (c) target, (d) validation and
errors, (e) secrets, (f) after adding, (g) exact copy.

### Claude Code
- **(a)** CLI `claude mcp add`, `claude mcp add-json`, `claude mcp add-from-claude-desktop`; the `/mcp` panel
  for status, auth, toggles; hand-edited `.mcp.json`; claude.ai connectors appear automatically
  ("Add servers at claude.ai/customize/connectors").
- **(b)** Four options by transport: `claude mcp add --transport http <name> <url>`;
  `claude mcp add --transport sse ...` (deprecated); `claude mcp add [options] <name> -- <command> [args...]`
  (stdio); WebSocket via `add-json`. The docs open with a "find the shape you have" recipe: a URL, "A launch
  command such as `npx -y <MCP_SERVER_PACKAGE>`", or "An `mcpServers` JSON block". For a pasted block:
  "Pass `claude mcp add-json` the object inside `mcpServers`, not the wrapper."
- **(c)** Scope flag after the shape: "`local` (default): available only to you in the current project;
  `project`: shared with everyone in the project via the `.mcp.json` file; `user`: available to you across all projects."
  One client only (itself). The target is a flag, asked implicitly (defaulted) after the shape.
- **(d)** Validated when the command runs. Errors are specific: "`MCP server "<name>" has a "url" but no "type"; add "type": "http" (or "sse" / "ws") to this entry`";
  names only "letters, numbers, hyphens, and underscores"; a warning for pasted whitespace: "`Leading or trailing whitespace in: headers.Authorization`"
  (names the field, never the value). Same name in two scopes warns in `claude mcp list` and `/mcp`.
- **(e)** `--env KEY=value`, `--header "Authorization: Bearer ..."`; config values may be `${VAR}` or
  `${VAR:-default}`. A missing variable "warns in `claude mcp list` output and in `/mcp`, naming the variable".
  Values are written as typed on the command line (no refusal).
- **(f)** "Each `claude mcp add` ... command prints an `Added ...` line on success", which "means the
  configuration was written", not that it connected. Then `claude mcp get <name>` and `claude mcp list` show
  `✔ Connected`, `! Needs authentication`, `✘ Failed to connect`, `⏸ Pending approval (run `claude` to approve)`.
  `/mcp` shows tool counts. No Undo (`claude mcp remove <name>`).
- **(g)** `Added ...`; `Pending approval`; `Needs authentication`.

### Claude (claude.ai, Claude Desktop): custom connectors and extensions
- **(a)** Customize > Connectors > "+ Add" > "Add custom connector"; Organization settings > Connectors > Add >
  Custom > Web (admins); Settings > Desktop app > Extensions > "Browse extensions" or "Install Extension…" (`.mcpb`);
  Developer > "Edit Config" for the local JSON file. An install link prefills the dialog:
  `https://claude.ai/customize/connectors?modal=add-custom-connector&connectorName=NAME&connectorUrl=ENCODED_URL`.
- **(b)** A form: name, then the server URL "exactly as the provider documents it, including any path", then
  "Continue"; then authentication detected by Claude, shown for review ("Review the authentication settings Claude detected, and change them if your server needs something different").
- **(c)** Target is the account (not a file). On Team and Enterprise only owners add; members then "Connect".
  Per-conversation toggles via "+" > "Connectors". Target not chosen at all.
- **(d)** URL is checked at add by Claude's cloud ("Claude can't connect to a URL that specifies another port").
  Header names must be approved or "you'll see an error when you click "Add"". The install link "shows a notice that the
  values came from an external link. The user reviews the values and confirms before anything is added."
  "Install links only prefill the form."
- **(e)** Under Authentication: "Sign in now," "Sign in when needed," or "No sign in". OAuth client: "Use Claude's published identity (Recommended),"
  "Register automatically," or "Use your own OAuth client." Request headers: "Claude stores each header value securely, doesn't show it again after you save".
- **(f)** The connector appears in the list with "Connect"; no health check on the page. "If you're hoping to edit
  a custom connector, you'll need to remove it first, then re-add it."
- **(g)** "Add custom connector", "Continue", "Sign in now", "No sign in", "Use Claude's published identity (Recommended)", "Request headers", "Custom header".
- **Desktop extensions:** click "Install", then "Configure any required settings (like API keys) through the user-friendly interface."
  Local JSON route: Settings, Developer tab, "Edit Config", then hand edit and restart.

### Cursor (as the docs now describe it)
- **(a)** The Customize page; `mcp.json` (project `.cursor/mcp.json`, global `~/.cursor/mcp.json`); marketplace "one-click";
  install link `cursor://anysphere.cursor-deeplink/mcp/install?name=$NAME&config=$BASE64_ENCODED_CONFIG`; an Extension API (`registerServer`).
- **(b)** JSON in the `mcpServers` format, or the install link whose `config` is base64 JSON of `{ "<name>": { command... } }`.
  The link page has a generator: "Try this JSON in the MCP install link generator".
- **(c)** Project or global file, chosen by where you put the file. Install link flow ends with a prompt.
- **(d)** Not described beyond "prompts to install the server".
- **(e)** `${env:NAME}`, `${userHome}`, `${workspaceFolder}` in `command`, `args`, `env`, `url`, `headers`. "MCP servers use environment variables for authentication."
- **(f)** OAuth sign in for marketplace entries; no tool list on the page.
- **(g)** "Install server", "Add to Grok Build" (the docs' current brand).

### VS Code
- **(a)** Command Palette: `MCP: Add Server`, `MCP: Browse MCP Servers`, `MCP: Install Server from Manifest`, `MCP: List Servers`;
  Chat: Open Customizations > MCP Servers > "Add Server (+)"; `code --add-mcp '{"name":"playwright","type":"stdio","command":"npx","args":["-y","@playwright/mcp@latest"]}'`;
  `vscode:mcp/install?{json}` and `vscode:mcp/by-name/<registry-name>` links; "Customization Marketplace (Preview)" with "GitHub Feed", search `@type:mcp`, button "Install".
- **(b)** Guided: "Choose HTTP (HTTP or Server-Sent Events) and enter the server endpoint", or "Command (stdio)" and enter the launch command; "NPM Package, Pip Package, or Docker Image" (model-assisted, "Review its command, publisher, and credential requirements before accepting it"); "Add from another application".
- **(c)** Target comes **after** the shape: "Enter a unique server ID, such as `microsoftLearn`. Select Global, then Copilot Global."
  A table maps goals to destinations ("Use a server across your workspaces ... Global > Copilot Global"; "Share server configuration with teammates ... Workspace-root `.mcp.json`").
- **(d)** "Review any server trust requests before accepting them." The install link "opens the MCP server details editor in VS Code so the user can review the configuration before choosing to install."
- **(e)** `${input:variable-id}` with an `inputs` array: "`promptString`: opens an input box to ask the user for a free-text value", `password: true` "for API keys and passwords"; "VS Code prompts you for the value when the server starts for the first time. The value is then securely stored". "Do not commit tokens, passwords, or populated authentication headers."
- **(f)** The page insists on a real check: "Verify the first tool call ... A plausible answer without a tool call doesn't verify the connection." Manage: ellipsis menu "Disable or Uninstall".
- **(g)** "Add Server", "Choose HTTP", "Command (stdio)", "Global > Copilot Global", "Install".

### Windsurf (Devin Desktop docs)
- **(a)** Customize page > MCPs; **(b)** "Available lists the servers from your MCP registries. Click Install on a server to add it."; or config files.
- **(c)** **Target first:** "Pick the scope with the Install MCPs for selector at the top, for example This computer." Files by scope: project `.devin/mcp_config.json` (shared), local override `.devin/mcp_config.local.json` (gitignored), user `~/.config/devin/mcp_config.json`.
- **(e)** not covered. **(f)** "When a server's stored OAuth credentials expire, the server shows a Needs authentication state"; the button is "Authenticate". **(g)** "Install MCPs for", "This computer", "Available", "Install".

### Zed
- **(a)** Settings → AI → MCP Servers, "Add Server" in the page header, then "Add Local Server", "Add Remote Server" or "Install from Extensions"; the extensions list; `context_servers` in settings.
- **(b)** Form or extension. **(c)** Settings file (user); no project choice described.
- **(d)** None up front; **(e)** "Most MCP servers require configuration after installation... Zed will pop up a modal displaying what is required"; remote server with no Authorization header: "Zed will prompt you to authenticate yourself against the MCP server using the standard MCP OAuth flow."
- **(f)** An indicator dot per server: "If it's running correctly, the indicator will be green and its tooltip will say "Server is active"."

### Cline
- **(a)** MCP Servers icon > Configure tab > "Configure MCP Servers" (opens JSON); Remote Servers tab; CLI `cline mcp` wizard; `cline mcp add files --yes -- npx -y @modelcontextprotocol/server-filesystem .`
- **(b)** Remote Servers tab: "Enter Server Name (any unique label). Enter Server URL (full endpoint URL). Choose Transport Type: Streamable HTTP (recommended), SSE (Legacy). Click Add Server."
  CLI: "Without `--yes`, `cline mcp add` opens the add wizard with those fields filled in." — a command line that pre-fills a form.
- **(c)** Itself. **(d)/(e)** JSON `env` with literal values in the example. **(f)** "Verify tools appear and test one tool call." Troubleshooting table: "Auth errors: Re-check API keys/tokens and required headers; Timeout errors: Increase MCP timeout".

### Continue
- **(a)** Files: "Create a folder called `.continue/mcpServers`..." (YAML blocks). **(b)** "If you're coming from another tool that uses JSON MCP format ... you can copy those JSON config files directly into your `.continue/mcpServers/` directory ... and Continue will automatically pick them up." Secrets: `${{ secrets.NAME }}`.
- No add dialog on the page. Nothing about validation or after.

### Goose
- **(a)** Desktop Extensions page; CLI `goose configure` > "Add Extension"; `goose://extension?cmd=...&arg=...&id=...&name=...` deeplink; `goose session --with-extension "..."`.
- **(b)** Type first: "Built-In Extension", "Command-Line Extension", "Remote Extension (Streamable HTTP)"; then prompts: "What would you like to call this extension?", "What command should be run?", "Please set the timeout for this tool (in secs):", "Would you like to add environment variables?".
- **(e)** "the secret value itself never goes in the config file" for OAuth client secrets (`client_secret_key` names a key). **(f)** `Added Knowledge Graph Memory extension`. "goose automatically checks external extensions for known malware before activation."

### LM Studio
- **(a)** Program tab > "Install > Edit mcp.json"; "Add to LM Studio" button (deeplink `lmstudio://add_mcp?name=...&config=<base64>`); page generates the link from a JSON entry ("Enter your MCP JSON entry to generate a deeplink").
- **(d)** None; "When adding MCP servers manually, copy only the content after `"mcpServers": {` and before the closing `}`." **(g)** "Never install MCPs from untrusted sources."

### Gemini CLI
- **(a)** `gemini mcp add [options] <name> <commandOrUrl> [args...]`, `list`, `remove`; `/mcp` inside; `settings.json`.
- **(b)** One command line: "`<commandOrUrl>`: The command to execute (for `stdio`) or the URL (for `http`/`sse`)", `-t, --transport` default `stdio`, `-e`, `-H`, `--trust`.
- **(c)** `-s, --scope`: "Configuration scope (user or project). [default: "project"]". After the shape, defaulted.
- **(d)** "stdio MCP servers ... are only tested and displayed as "Connected" if the current folder is trusted. If the folder is untrusted, they will show as "Disconnected". Use `gemini trust`".
- **(e)** `$VAR`/`${VAR}` expansion in `env`; "Even when explicitly defined, you should avoid hardcoding secrets. Instead, use environment variable expansion"; variables matching `*TOKEN*`, `*SECRET*`, `*KEY*` etc. are redacted from the inherited environment unless set in `env`.
- **(f)** `list` prints `✓ stdio-server: command: python3 server.py (stdio) - Connected`.

### Codex
- **(a)** `codex mcp add <server-name> --env VAR1=VALUE1 -- <stdio server-command>`; `codex mcp add example --url https://mcp.example.com --oauth-client-id my-client`; the ChatGPT desktop app and IDE extension: "Open Settings, then select MCP servers. Select Add server. Enter a name, choose STDIO or Streamable HTTP, and provide the server's command or URL. Save the server, then select Restart."; `config.toml` (user, or ".codex/config.toml (trusted projects only)").
- **(c)** Itself; the same file for CLI, IDE and the desktop app ("Once you configure your MCP servers, you can switch among those clients without redoing setup"). **(e)** Names a variable: `env_vars`, `bearer_token_env_var`. **(f)** "Select Authenticate when an OAuth server requires sign-in"; `/mcp` lists active servers.

### The registry and directories
- **Official registry** (registry.modelcontextprotocol.io): metadata only. "The MCP Registry is not intended to be directly consumed by host applications." Live check on 2026-12-01: an entry carries `name` (reverse DNS), `version`, `remotes[]` with `type: streamable-http` and `url`; the schema reference adds `environmentVariables[]` with `isRequired` and `isSecret`, and URL `variables`.
- **mcp.so**: a browse and search page ("Discover useful MCP servers"); no add flow is described on the page.
- **Smithery**: shut down (section 0).
- **Docker MCP Toolkit**: Catalog tab > select servers > "Add to" an existing or new profile; "If a server requires configuration, a Configuration Required badge appears next to the server's name. You must complete the mandatory configuration before you can use the server." Then Clients tab > Connect. Target is a **profile**, chosen at add time.
- **add-mcp** (`npx add-mcp url | package name [options]`): the nearest analogue to Hanger's multi-engine add. One argument (URL, package or command), then agents: "Selects detected agents (have project config in the current directory) by default; Shows detected agents plus all other supported agents for selection". Scope `-g` global, default project. `--all` for all agents. Per-agent limits: "When you target an agent that does not support a field, `add-mcp` drops it from that agent's config and prints a warning (e.g. "request timeout is not supported by VS Code; dropped from that config.")." `${VAR}` placeholders: "interactive installs prompt for each variable (omit skipped optional keys so empty strings are not written to config)". Troubleshooting: "Some agents & editors like Claude Code require a restart to load the new MCP server. Otherwise, like Cursor, require you to navigate to the MCP settings page and toggle the new server as enabled."
- **install-mcp**: "Converts simple package names to `npx package-name`; Preserves full commands as-is; Infers server names from package names or URLs"; asks "Does this server use OAuth authentication? (Y/n)".

## 3. Patterns: who does what

| Pattern | Who | Notes |
|---|---|---|
| One input that takes what people actually hold (command, URL, JSON) | Claude Code docs recipe, add-mcp, install-mcp, Gemini `<commandOrUrl>`, VS Code Add Server (URL or command) | The docs of every CLI start from the same three things. None draws one box in an app. |
| Prefilled form from a link or command, user reviews, then confirms | Claude connector link, VS Code `vscode:mcp/install`, Cursor and LM Studio links, `cline mcp add` without `--yes` | "Install links only prefill the form." |
| Shape first, target after (defaulted) | Claude Code (`--scope`), Gemini (`-s`), VS Code (Global / Workspace), add-mcp (agents list), Claude connector (auth after URL) | The commonest order. |
| Target first | Devin/Windsurf "Install MCPs for", Docker "Add to" a profile, T3 "pick your app", Goose (type first) | The target frames the list; used where the catalog is the entrance. |
| Several clients at once | add-mcp (`--all`, a detected-agents default), Docker (one profile, many clients), Codex (one file, app + IDE + CLI), Conductor Settings → MCPs ("Every agent gets them") | Only add-mcp writes each client's own file. |
| A target's limits shown | add-mcp warns *after the fact* and drops the field | No product shows a client's limits live before writing. |
| Secrets as references or prompts at first use | VS Code `${input:}` with `password: true`, add-mcp `${VAR}` prompts, Claude/Cursor/Gemini `${VAR}`, Docker "Configuration Required" | Claude connectors store and hide header values. |
| A warning that names the field but not the value | Claude Code whitespace and missing-variable warnings | |
| "Written" kept apart from "working" | Claude Code (`Added` vs `✔ Connected`), VS Code ("verify the first tool call"), Gemini (untrusted folder reads Disconnected), Zed (green dot) | |
| A status dot or word after adding | Zed, Claude Code, Gemini `list`, Devin "Needs authentication" | |
| An Undo | none found | Claude Code, Gemini, Codex, add-mcp: `remove`. Claude connectors: "remove it first, then re-add it". |
| Trust gate before running | VS Code trust prompts, Gemini folder trust, Claude Code project approval, Codex "trusted projects only" | |

## 4. Five patterns that most reduce confusion for a first-time person

1. **Accept what they hold, in one place.** The three shapes (command, URL, JSON block) are the ones every vendor's README gives. Claude Code's docs spend a section converting among them; add-mcp and install-mcp are one argument. A first-timer should not have to know "transport" before typing.
2. **Show what was understood before anything is written, with the name editable.** VS Code opens a details editor for a link; Claude's connector dialog shows prefilled values with a notice. Reading back "a command server that runs `npx -y …`" is the cheapest way to catch a wrong paste.
3. **Ask where after what, and default it from where the person came from.** VS Code, Claude Code and add-mcp all order it that way, and add-mcp ticks the detected agents. Hanger's addition: default from the screen the add started on.
4. **Name the field, never echo the value.** Claude Code's warning names `headers.Authorization` without printing it; VS Code asks for the secret at the point of use. A refusal belongs under the field that caused it.
5. **Say "written", not "working".** Claude Code's `Added ...` means written; VS Code says a plausible answer "doesn't verify the connection"; Gemini shows an untrusted folder's server as Disconnected. Copy that claims a server runs when it was only declared is the most common false comfort.

## 5. Three that backfire

1. **Asking for transport or a `type` the person cannot know.** Claude Code treats a `url` entry with no `type` as stdio and fails ("`has a "url" but no "type"`"); Cline asks the transport before anything else; Goose asks the extension type first. The shape should be read, not asked.
2. **A format you must repair before pasting.** LM Studio: "copy only the content after `"mcpServers": {`"; Claude Code: pass "the object inside `mcpServers`, not the wrapper"; a name with a space cannot be imported from Claude Desktop. Several wrappers exist; a paste box that accepts only one of them sends people back to the docs.
3. **A success that is not usable, or a silent drop.** add-mcp drops an unsupported field with a warning after the write; Cursor needs the server toggled on and Claude Code a restart (add-mcp's troubleshooting); Gemini lists an untrusted folder's server as Disconnected; Claude Code leaves a project server at "Pending approval". The person sees "added" and meets the real state later. (Hanger's own "Add" button that only fills a form, from the first file's top box, is the same shape.)

## 6. What this means for Hanger

Constraints, each re-read in the code on 2026-12-01 (symbols, not lines):

- **One engine per call today.** `add_mcp_server` (`src-tauri/src/lib.rs`) takes one `engine_id`; `AddServerApi.add` in `AddServerForm.tsx` passes one `engineId`; `EntryAnnouncement` (`useMcpSwitch.ts`) names one `engineId`/`engineName`. Several engines need N calls, N receipts and a notice that names them. `useMcpSwitch`'s `undo` already "Undoes the last switch, or every receipt of the last group, last first", the precedent for one Undo over several writes. Per-engine Undo buttons are new.
- **"Save in" defaults to user.** `AddServerForm.tsx`: `useState<"user" | "repository">("user")`, shown only when `repository` is passed. Karthik's answer makes it default to the repository when the add starts from one (`App.tsx` already holds `addPane.repository.path`).
- **Limits depend on scope, so the ticked-by-default set must recompute when Save in flips.** From `ENTRY_WRITES` (`src-tauri/src/mcp/registry.rs`): Claude Code has only a user row; Codex user takes variables, headers and URLs, Codex project takes variables only; Gemini user takes none of them, Gemini project takes variables (`env_refs: true`) but no URL or headers; Antigravity has only a user row with none. So from a repository, Claude Code and Antigravity cannot be ticked at all, and a command server with variables fits Codex and Gemini there while Gemini is refused for it at user level. `AddEngine.refused` today carries only `no_entry_write` or `repo_file_tracked`; `needs_trust` arrives at submit. Showing these live needs `AddTarget` to carry what each engine takes, as the first file said.
- **Refusals that exist and can be reused:** `secret_in_entry`, `url_has_query`, `url_has_credentials`, `input_reference` (a VS Code `${input:…}` the engines cannot prompt for), `url_transport_unsupported`, `env_rename_unsupported`, `refs_unconfirmed`, `url_unconfirmed`, `needs_trust`, `repo_file_tracked`, `var_refused` (`src/utils/switchCopy.ts`). A token-shaped variable name is refused at submit as `secret_in_entry`, one generic line above the buttons; a per-field place for it is new.
- **"Added" is "written".** `entryLine` says "{server} is added to {engine}." The probe that lists tools is a separate action; the success copy must not claim the server connects (Gemini and Codex gate project servers on trust).

### Recommendation

One screen, in the order a person has things:

1. **A paste box** that reads a command, a URL or a JSON block (with or without the `mcpServers` wrapper), dropping pasted secret values and keeping their names.
2. **A read-back card**: "what Hanger understood", with Name, how it runs, and variables as one name each (a second "shell variable it reads" field only when it differs). Errors sit under the field that caused them; a token-shaped variable name is refused there, in the same place and words as the secret refusal.
3. **Save in**, defaulting to the repository when the add started from one, then **Add to** as ticks: the engines that can take this server at this scope are ticked, the others are unticked with the limit written beside them *before* Add.
4. **One Add**, whose caption says exactly what it will do ("Adds to Claude Code and Codex."). The result names each engine and gives each its own Undo; a refused engine does not stop the others, and says why.
5. The success line says written, not connected.

The Registry search stays as a quiet route into the same card. This is the paste-first layout of the first file with
the ordering the research supports (shape, then where), and the one thing no product does: limits shown per target
before writing, which add-mcp only warns about after.

**The choice worth offering** is target-first against shape-first. Devin's "Install MCPs for" selector and Docker's
"Add to" a profile lead with where; VS Code, Claude Code, Gemini and add-mcp lead with what. A target-first Hanger
screen would pick engines (and Save in) at the top and let the form shrink to what those engines accept. The second
design in `docs/design-ref-prototypes/2026-12-01-add-server-v2.html` draws that.

## 7. What I could not verify

- **Behaviour only visible by running the apps** (what the dialogs do on a bad paste; whether Cursor's or VS Code's flows validate as you type). Every claim above is from a vendor's page.
- **Cursor's real settings labels.** The page now carries another brand and calls the surface "Customize"; the "Add new MCP server" button the brief named is not on it.
- **Windsurf's own Cascade flow** (the URL now redirects to Devin docs).
- **Cline's MCP Marketplace** and **Continue's in-app flow** (no page described them).
- **Claude deep links beyond the connector link.** The web search found no `claude://` scheme; the claude.ai HTTPS link above is the only documented one. A claudeissues.com item asks for a Desktop deep link (not fetched).
- **mcp.so's add flow** (the page is a directory; its per-server install button was not on the fetched HTML).
- **Pages behind a login**: the claude.ai Customize dialogs themselves, Docker Desktop's UI, and the T3 Code or Conductor apps.
- **Dates.** Several pages say "Updated today"; the product behaviour may have changed since. Every figure here is as of 2026-12-01.

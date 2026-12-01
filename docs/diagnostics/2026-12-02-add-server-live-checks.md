# Add server, phase A4: live checks against the real engines

Run on 2026-12-02 for `docs/plans/2026-12-01-add-server-redesign.md` (section 9, "A4: live checks"),
from the `k97/a4` worktree at `d7435784`, in throwaway homes under `/private/tmp`. Everything below is
what the engines did, pasted from the files the run wrote; where a sentence is my reading of it, it says so.

The checks are `#[ignore]`d tests in `src-tauri/tests/mcp_entry_live.rs` (`live_a4_*`). They drive
`registry::ENTRY_WRITES` as shipped, `ops::check_for_add`, `ops::add_at_with` and `ops::undo_for_with`,
and the engines' own `mcp` subcommands. No model ran, no session started, nothing was fetched: every
server command is `/usr/bin/touch <file inside the throwaway>` and every URL is `http://127.0.0.1:9/...`.

## Result by check

| # | Check | Result |
|---|---|---|
| 1 | Every `Ok` cell is listed by the engine; every `Limit` cell is as the engine behaves | **Partial.** Ok cells: 19 of 19 are listed (Claude Code 7, Codex user 5, Gemini user 1, Antigravity 1, Codex repository 2, Gemini repository 3), but the Gemini user cell is listed enabled only from a folder Gemini trusts (disagreement 1), and the verdict equals the write in all 84 cells. Limit cells: two disagreements (1, 2 below); the other Limit cells are conservative, not wrong. |
| 2 | Does `mcp list` or `mcp get` start a server | **Claude Code: yes** (`get <name>` starts that one server, `list` starts all). **Gemini: yes, `list` only, and only from a folder it trusts.** **Codex: no. Antigravity: no.** |
| 3 | Names with a dot or a space | **Done.** Claude Code refuses both; Codex refuses the space and takes the dot (quoted in TOML); Gemini and Antigravity take both. |
| 4 | A URL ending `/sse` | **Done.** Claude Code stores `type: sse`. Codex's own CLI takes `--url .../sse` and stores it as `streamable_http`; the refusal is Hanger's (disagreement 4). |
| 5 | Several engines in one add, the second one failing, then Undo | **Pass.** The failing engine was the third (Gemini, `already_there`); the other three added, and each Undo took its entry back; the real store is untouched. |
| 6 | Whether a running session sees a new server without a restart | **Not run.** It needs a running session of each engine, which means a login and a model run. Nothing here says anything about it, so no "restart" line is justified either way. |
| 7 | Shell or direct spawn | **Claude Code: direct. Gemini: direct.** **Codex and Antigravity: not decidable**, because neither starts a server on `list` or `get`; recorded as not run, not as direct. |
| 8 | A name an engine requires that the strict rule refuses | **None observed.** An engine cannot be asked what it requires from its CLI; what was observed is in check 3, and the cost the rule carries is in disagreement 5. |

## Where the plan or the code is wrong about the engine

Each item has the evidence under it and a proposed fix. No production code was changed in this task.

1. **Gemini 0.71.1 disables a server in a folder it does not trust, user scope included.** The plan and
   `ops::engine_trusts` treat trust as a repository-scope question (`needs_trust` is returned only for a
   `Project` row). Gemini printed, from an untrusted working directory with only user-level servers:
   `Warning: MCP servers are configured but disabled because this folder is untrusted. User-level servers
   are also suppressed in untrusted folders to prevent accidental side-effects.` and listed every one
   as `Disabled`. (Measured with Gemini's defaults in a fresh `HOME`; whether a user's own `settings.json` can turn folder trust off was not checked.) So a Gemini user-scope "Added" is true of the file and false of "working" in every folder
   not in `trustedFolders.json`, which is most of them. The matrix and sentinel runs below trusted the
   throwaway working directory first (the harness wrote `trustedFolders.json`; Hanger never does) and
   record the untrusted listing beside it. **Fix:** copy only: the Gemini result row for a user-scope add
   says Gemini lists it as disabled in a folder it doesn't trust; no new refusal, because a refusal cannot
   know the folder the person will start Gemini in. Update `ENTRY_WRITES`' Gemini `confirmed` text, which
   still says "untrusted folder, server not started".
2. **`codex_trusts` answers true for a trust key Codex does not honour.** `codex_trusts(config, real,
   spelled)` accepts a `[projects."<spelled>"]` key as well as the canonical one. Codex 0.172.0 ignored a
   project file when the only trusted key was the `/tmp/...` spelling of a repository whose canonical path
   is `/private/tmp/...` (`live_a4_trust_codex`, case `repo-trusted-other-spelling`: the function says
   true, `codex mcp list` from the repository lists nothing). The harness runs Codex with a cleared environment, so
   that case never had a `PWD`; it was repeated with a shell that `cd`s through the `/tmp` spelling (so `PWD` is
   the symlink path): Codex still listed nothing, and listed the server when the key was the canonical path
   (verbatim in the trust section). Codex resolves the working directory physically, so a key spelled another
   way cannot match. Hanger would write into a repository and
   report it trusted while Codex ignored the file. **Fix:** drop the `spelled` alternative and match only
   `real`, with a unit test for the case; the other five Codex cases and all seven Gemini cases agree with
   the functions as written. `live_a4_trust_codex` is red until then, by design.
3. **No shell in Claude Code or Gemini, but both substitute variables in arguments themselves.** The plan
   (3.3) says `shell_syntax` is "a courtesy until A4". For these two engines it stays a courtesy: `a;touch
   <file>` and `$(touch <file>)` as an argument created nothing, in either. But the run found something the
   plan did not ask about: Claude Code replaces `${VAR}` in an argument from its own environment (bare
   `$VAR` reaches the server literally), and Gemini replaces both `$VAR` and `${VAR}` (its own `mcp list`
   shows the expanded path). Reading the code (not running the judge on it): Rust's `has_input_reference`
   matches only `${input:`, and the TypeScript `EDITOR_VARIABLE` is a fixed list (`workspaceFolder`,
   `userHome`, `cwd`, ...) with no `HOME`, so an entry like `args: ["--root", "${HOME}"]` should pass both,
   and the card's `Runs` row would show text the server never receives. Not a code-execution path; a "what
   you read is not what runs" one. The second gap is in a comment and a table: `registry.rs` records that
   Gemini's docs "say nothing on `args`", and `findings::bare_ref_name` reads only `env` and `headers`.
   Measured here, Gemini expands bare `$VAR` in an argument and Claude Code does not, so a Gemini entry
   copied to Claude Code changes meaning. **Fix:** a card warning when a command or argument holds `$NAME`
   or `${NAME}` ("{engine} replaces this with the value of a variable when it starts the server"), not a
   refusal; and correct the `expands_bare_ref` ruling to say it holds for `args` on Gemini. Whether Codex or
   Antigravity do the same, or use a shell, is unmeasured.
4. **Copy must not say Codex refuses an SSE URL; Hanger refuses it.** The plan's check 4 reads "(refusal)" for
   Codex, most likely meaning Hanger's own `url_transport_unsupported`. Codex's CLI accepts it: `codex mcp add
   lp-sse --url http://127.0.0.1:9/sse` exited 0 and `codex mcp get lp-sse --json` printed `"type":
   "streamable_http"` with the `/sse` URL. The refusal rests on Codex speaking streamable HTTP only, which this
   run cannot show (`codex mcp list` does not connect). **Fix:** the line says Hanger won't add an SSE server to
   Codex, not that Codex can't or won't.
5. **The name rule carries a cost the plan did not name: upper case.** All four engines accept `Ab`; the
   strict rule refuses it. Codex, Gemini and Antigravity accept `a.b` and `a/b` too; Claude Code refuses
   `.`, space and `/` ("Names can only contain letters, numbers, hyphens, and underscores"); Codex refuses
   only the space ("use letters, numbers, '-', '_', ':', '@', '/', '.'"). No engine capped a name at 64
   characters (65 was accepted by all four). Nothing observed requires a refused name, so the rule can
   stand; but a registry server named `Context7` or `io.github.x/y` is added under a rewritten name in
   every engine, and the rewrite is a visible `name_rewritten` warning, not a silent change. The 64 cap is
   Hanger's own; whether Claude Code's `mcp__<server>__<tool>` prefix makes a long name fail at tool-call
   time is unproven (needs a session).
6. **Several `Limit` cells are conservative, not wrong.** Each engine took and listed an entry Hanger
   refuses: Gemini user `url`, `sse`, header and `env` references; Antigravity URL, header and `env`
   references; Codex repository URL; Gemini repository URL (all in the limits section below). Whether a
   header or `env` reference is actually *expanded* is not proven for any engine: `touch` ignores its
   environment and every URL refuses at once. They stay `Limit`. If the product wants them open, each needs
   a server that reports its environment, which rule 3 of this task did not allow.
7. **The `confirmed` strings are one version behind.** `ENTRY_WRITES` says claude 2.1.332, codex-cli
   0.172.0, gemini 0.56.0, agy 1.5.18; this run measured 2.1.333, 0.172.0, 0.71.1, 1.5.21. The
   `gemini_trusts` `shortcut` note ("measured only on gemini 0.56.0") can now say 0.71.1: all seven
   cases agree there (`TRUST_FOLDER`, `TRUST_PARENT`, `DO_NOT_TRUST`, a trusted parent, a denied
   repository inside a trusted parent, a trusted repository inside a denied parent, no file).
8. **"Check in {engine}" is possible for two engines, not four.** `claude mcp get <name>` starts exactly
   that server (after `get s0` only `s0` existed) and reports `Connected` or the failure; `gemini mcp
   list` starts all, from a trusted folder only. `codex mcp list/get` and `agy mcp list` start nothing, so
   a check for those would need a session (check 6, not run).

The gate test's comment that "the real command is A4's" is answered: with the real `claude`, Claude Code
is `ok` in all seven reaching cells and `already_there` on a second add of the same name, through
`vendor::claude_add`'s pre-flight (`WouldNotComeBack` did not fire once; `CliFailed` never occurred).

## What was not run, and what stays unproven

- **Check 6** (a running session sees a new server): not run, needs a session.
- **Codex and Antigravity: shell or direct spawn**, and whether they substitute variables: not run
  (neither starts a server on a listing).
- **Expansion of any `env` or header reference**: not proven for any engine (disagreement 6).
- **`CliFailed` and `WouldNotComeBack` for Claude Code under a wrapper**: not exercised; the real
  command succeeded every time here.
- **The latency of the verdict command**: `check_for_add` runs no engine and was not timed. (The whole
  Claude Code matrix, seven real writes and seven readbacks, took 15.6 s.)
- **Claude Code's Keychain**: I did not read it and cannot say `claude mcp list` never consults it; it
  printed no claude.ai connectors in the throwaway.
- **Names**: that a 65-character name works at tool-call time; that Gemini or Antigravity name rules hold
  for a name the CLI stored without complaint.
- **Other versions** of any engine.
- **Items the plan lists as unproven until A4 that are not among its eight checks, so not addressed here:**
  whether Tauri bounds an IPC payload's size; how pasted README text (curly quotes, smart dashes, a Windows
  path) behaves beyond the table rows; whether `-e NAME=value` in docker arguments is a hole in
  `launch_is_secret`; whether a copy's literal env keys can be token-shaped; and whether the Rust and
  TypeScript name suggestions agree beyond the vector file.

## Rerunning

```text
cd src-tauri && cargo test --test mcp_entry_live --no-run      # in the real environment
# then, per test, in a scrubbed environment whose HOME is a new directory under /private/tmp:
env -i HOME=$TH CLAUDE_CONFIG_DIR=$TH/.claude CODEX_HOME=$TH/.codex PATH=<engines' dirs and /usr/bin:/bin> \
  TMPDIR=$TH/tmp LANG=en_US.UTF-8 HANGER_LIVE_HOME_IS_THROWAWAY=1 HANGER_LIVE_VAR=live-ok HANGER_LIVE_TOKEN=live-token \
  target/debug/deps/mcp_entry_live-<hash> live_a4_matrix_codex --ignored --exact --nocapture --test-threads=1
```

Run from a directory inside `$TH` (not the repository: `gemini mcp add` defaults to project scope).
The test names are `live_a4_matrix_{claude_code,codex,gemini,antigravity,codex_repo,gemini_repo}`,
`live_a4_sentinels_*`, `live_a4_names_*`, `live_a4_limits_*`, `live_a4_trust_{codex,gemini}` and
`live_a4_multi_engine`. Each prints its evidence folder; `HANGER_LIVE_EVIDENCE` moves it.


## Evidence

### Setup: the throwaway and what the engines were given

Each test ran in its own `HOME` under one throwaway root, through a wrapper that refuses to start unless `HOME`, `CLAUDE_CONFIG_DIR` and `CODEX_HOME` all begin with the throwaway path and none of the real `~/.claude`, `~/.codex`, `~/.gemini`, `~/.claude.json`, `~/.agents` is under it. It prints the three values before the first engine command (one example, the `help` HOME used for `--help` calls; each test printed its own on the first line of its log):

```text
HOME=/private/tmp/hanger-a4-live.QoZJ2Q/help CLAUDE_CONFIG_DIR=/private/tmp/hanger-a4-live.QoZJ2Q/help/.claude CODEX_HOME=/private/tmp/hanger-a4-live.QoZJ2Q/help/.codex cwd=/private/tmp/hanger-a4-live.QoZJ2Q/help/work
cwd=/private/tmp/hanger-a4-live.QoZJ2Q/help/work
HOME=/private/tmp/hanger-a4-live.QoZJ2Q/help
CLAUDE_CONFIG_DIR=/private/tmp/hanger-a4-live.QoZJ2Q/help/.claude
CODEX_HOME=/private/tmp/hanger-a4-live.QoZJ2Q/help/.codex
```

The environment the engines received, names only (`env -i`, so no `CLAUDECODE` and no `CLAUDE_CODE_*`, no `GEMINI_*`, no `XDG_*`):

```text
CLAUDE_CONFIG_DIR CODEX_HOME HANGER_LIVE_HOME_IS_THROWAWAY HANGER_LIVE_TOKEN HANGER_LIVE_VAR HOME HOME LANG PATH TMPDIR
```

Engine versions (`--version`, run in the same wrapper):

```text
$ claude --version
2.1.333 (Claude Code)
$ codex --version
codex-cli 0.172.0
$ gemini --version
0.71.1
$ agy --version
1.5.21
```

**Gemini has no variable that relocates its directory, so `HOME` is its only isolation** (and Antigravity's: `agy` keeps `~/.gemini/config/mcp_config.json`). Both ran with `HOME` set to the throwaway and nothing else; the real-config check below shows nothing real moved. Claude Code's login lives in the macOS Keychain, which `HOME` does not isolate. No test logged in, ran a model or opened a session; the only Claude Code commands were `mcp add`, `mcp get`, `mcp list` and Hanger's own add/undo, which run `claude mcp add-json` and `claude mcp remove`. I did not read the Keychain, and I do not know whether `claude mcp list` consults it; that it printed no claude.ai connectors in the throwaway is the only evidence it did not.

### Real configs, before and after

Mtimes of the real files and directories, `stat` only (`mtimes.sh`), taken before the first engine command and after the last:

Before:

```text
2026-12-02 00:15:38 (1796130938) size=215253  /Users/karthik/.claude.json
2026-12-02 00:14:38 (1796130878) size=1504  /Users/karthik/.claude
2026-12-02 00:08:09 (1796130489) size=2048  /Users/karthik/.codex
2026-12-01 19:00:22 (1796112022) size=768  /Users/karthik/.gemini
2026-12-01 10:50:50 (1796082650) size=17376  /Users/karthik/.agents/skills
2026-12-02 00:14:22 (1796130862) size=39522304  /Users/karthik/Library/Application Support/com.rkarthik.hanger/hanger.db
2026-12-02 00:14:22 (1796130862) size=384  /Users/karthik/Library/Application Support/com.rkarthik.hanger
```

After:

```text
2026-12-02 00:48:38 (1796132918) size=215253  /Users/karthik/.claude.json
2026-12-02 00:48:37 (1796132917) size=1504  /Users/karthik/.claude
2026-12-02 00:08:09 (1796130489) size=2048  /Users/karthik/.codex
2026-12-01 19:00:22 (1796112022) size=768  /Users/karthik/.gemini
2026-12-01 10:50:50 (1796082650) size=17376  /Users/karthik/.agents/skills
2026-12-02 00:16:59 (1796131019) size=39522304  /Users/karthik/Library/Application Support/com.rkarthik.hanger/hanger.db
2026-12-02 00:16:59 (1796131019) size=384  /Users/karthik/Library/Application Support/com.rkarthik.hanger
```

Several of those paths are moved by processes other than this run, whatever it does: this Claude Code session and others write `~/.claude.json` and `~/.claude/`, a Codex app may write `~/.codex`, and a dev app (pid 34910, `target/debug/tauri-app`) was running and holds `hanger.db` (these attributions are mine, not verified). So mtime alone cannot show "unchanged" for them. The files an escaped engine would have had to write are the specific ones, plus a count-only read for the throwaway root and for the names this run used (`grep -c`, `sqlite3 -readonly select count(*)`; counts only, no line printed; for `~/.claude.json` this is a read of a file that also holds OAuth fields, but only a count came back):

Before:

```text
/Users/karthik/.codex/config.toml mtime=2026-12-01 10:51:19 throwaway_refs=0 name_refs=0
/Users/karthik/.gemini/settings.json mtime=2026-12-01 10:51:22 throwaway_refs=0 name_refs=0
/Users/karthik/.gemini/config/mcp_config.json mtime=2026-12-01 10:05:29 throwaway_refs=0 name_refs=0
/Users/karthik/.gemini/trustedFolders.json mtime=2026-11-29 00:34:31 throwaway_refs=0 name_refs=0
/Users/karthik/.claude.json mtime=2026-12-02 00:18:56 throwaway_refs=0 name_refs=0
hanger.db rows mentioning throwaway (asset_search/assets abs_path): 0
```

After:

```text
/Users/karthik/.codex/config.toml mtime=2026-12-01 10:51:19 throwaway_refs=0 name_refs=0
/Users/karthik/.gemini/settings.json mtime=2026-12-01 10:51:22 throwaway_refs=0 name_refs=0
/Users/karthik/.gemini/config/mcp_config.json mtime=2026-12-01 10:05:29 throwaway_refs=0 name_refs=0
/Users/karthik/.gemini/trustedFolders.json mtime=2026-11-29 00:34:31 throwaway_refs=0 name_refs=0
/Users/karthik/.claude.json mtime=2026-12-02 00:48:38 throwaway_refs=0 name_refs=0
hanger.db rows mentioning throwaway (asset_search/assets abs_path): 0
```

Reading it:

- `~/.codex/` (00:08:09), `~/.gemini/` (2026-12-01 19:00:22), `~/.agents/skills` and every specific file an escaped engine would have written (`~/.codex/config.toml`, `~/.gemini/settings.json`, `~/.gemini/config/mcp_config.json`, `~/.gemini/trustedFolders.json`) have **the same mtime before and after**.
- `~/.claude.json` and `~/.claude/` **did move** (`~/.claude.json` 00:15:38 before, 00:48:38 after; `~/.claude/` 00:14:38 before, 00:48:37 after). An interim reading at 00:34 showed `~/.claude/` unchanged and `~/.claude.json` at 00:31:41 (size 215127); it also moved between my two "before" reads (00:15:38, then 00:18:56), before any test of this run had started (only `--version` and `--help` calls in a throwaway had). The entries inside `~/.claude/` touched at 00:48 are `shell-snapshots`, `state`, `projects`, `ponytail-statusline.sh` and `.ponytail-active`, which looks like a Claude Code session starting up (the session-start hook writes the last two); six Claude Code processes are running on this machine, this session among them. I did not check which one wrote what. The count-only read found 0 references to the throwaway root and 0 to any server name this run used, in `~/.claude.json`, before and after. That is the evidence it was not this run; the mtime alone cannot be.
- `hanger.db` moved once (00:14:22 to 00:16:59), which I attribute to the running dev app (pid 34910, `target/debug/tauri-app`, started before this task; not verified). Its mtime did not move again across the half hour in which every engine command here ran, and the count of rows naming the throwaway is 0. No Hanger app, scan or Vite process was started by this task; the harness gave Hanger's own code a throwaway data directory.


## Check 1: every cell of the 4.4 matrix, against the engine's own listing

`registry::ENTRY_WRITES` as shipped (not the candidate rows `mcp_entry_live.rs` carried before), through `ops::check_for_add` then `ops::add_at_with`. Command servers run `/usr/bin/touch <file in the throwaway>`; URL servers point at `http://127.0.0.1:9/...`, which refuses at once (the plan's `npx` and `a.example` servers would have reached the network when Claude Code or Gemini health-check). The verdict and the write agree in every cell (the harness fails otherwise). The last column is the line of the engine's own readback that names the server (`claude mcp get` and `codex mcp get --json` where they exist, else `mcp list`; "Disconnected" is Gemini saying the `touch` exited, "Disabled" would be the trust state). The pure refusals (`secret-arg`, `token-var`, `token-key`, `long`, `bad-name`, `bad-scheme`) run no engine and their bodies are not pasted: the secret fixtures are built at run time.

#### Claude Code, user scope (real `claude`, so `cli_not_found` of the gate test is now `ok`)

| engine | scope | cell | verdict | write | the engine's own readback |
|---|---|---|---|---|---|
| claude-code | user | plain | ok | ok | `c-plain:` |
| claude-code | user | var | ok | ok | `c-var:` |
| claude-code | user | renamed | ok | ok | `c-renamed:` |
| claude-code | user | url | ok | ok | `c-url:` |
| claude-code | user | sse | ok | ok | stored entry has `"type": "sse"`: true. `c-sse:` |
| claude-code | user | url-header | ok | ok | `c-url-header:` |
| claude-code | user | url-bearer | ok | ok | `c-url-bearer:` |
| claude-code | user | secret-arg | secret_in_entry | secret_in_entry |  |
| claude-code | user | token-var | secret_in_entry | secret_in_entry |  |
| claude-code | user | token-key | secret_in_entry | secret_in_entry |  |
| claude-code | user | long | input_too_large | input_too_large |  |
| claude-code | user | bad-name | name_refused | name_refused |  |
| claude-code | user | bad-scheme | launch_mismatch | launch_mismatch |  |
| claude-code | user | declared | already_there | already_there |  |

#### Codex, user scope

| engine | scope | cell | verdict | write | the engine's own readback |
|---|---|---|---|---|---|
| codex | user | plain | ok | ok | `"name": "c-plain",` |
| codex | user | var | ok | ok | `"name": "c-var",` |
| codex | user | renamed | env_rename_unsupported | env_rename_unsupported |  |
| codex | user | url | ok | ok | `"name": "c-url",` |
| codex | user | sse | url_transport_unsupported | url_transport_unsupported |  |
| codex | user | url-header | ok | ok | `"name": "c-url-header",` |
| codex | user | url-bearer | ok | ok | `"name": "c-url-bearer",` |
| codex | user | secret-arg | secret_in_entry | secret_in_entry |  |
| codex | user | token-var | secret_in_entry | secret_in_entry |  |
| codex | user | token-key | secret_in_entry | secret_in_entry |  |
| codex | user | long | input_too_large | input_too_large |  |
| codex | user | bad-name | name_refused | name_refused |  |
| codex | user | bad-scheme | launch_mismatch | launch_mismatch |  |
| codex | user | declared | already_there | already_there |  |

#### Gemini, user scope (run from a folder the harness trusted: see disagreement 1)

| engine | scope | cell | verdict | write | the engine's own readback |
|---|---|---|---|---|---|
| gemini | user | plain | ok | ok | `✗ c-plain: /usr/bin/touch <throwaway>/hanger-live-started/c-pl` |
| gemini | user | var | refs_unconfirmed | refs_unconfirmed |  |
| gemini | user | renamed | refs_unconfirmed | refs_unconfirmed |  |
| gemini | user | url | url_unconfirmed | url_unconfirmed |  |
| gemini | user | sse | url_unconfirmed | url_unconfirmed |  |
| gemini | user | url-header | url_unconfirmed | url_unconfirmed |  |
| gemini | user | url-bearer | url_unconfirmed | url_unconfirmed |  |
| gemini | user | secret-arg | secret_in_entry | secret_in_entry |  |
| gemini | user | token-var | secret_in_entry | secret_in_entry |  |
| gemini | user | token-key | secret_in_entry | secret_in_entry |  |
| gemini | user | long | input_too_large | input_too_large |  |
| gemini | user | bad-name | name_refused | name_refused |  |
| gemini | user | bad-scheme | launch_mismatch | launch_mismatch |  |
| gemini | user | declared | already_there | already_there |  |

#### Antigravity, user scope

| engine | scope | cell | verdict | write | the engine's own readback |
|---|---|---|---|---|---|
| antigravity | user | plain | ok | ok | `c-plain  stdio  enabled  /usr/bin/touch <throwaway>/hange` |
| antigravity | user | var | refs_unconfirmed | refs_unconfirmed |  |
| antigravity | user | renamed | refs_unconfirmed | refs_unconfirmed |  |
| antigravity | user | url | url_unconfirmed | url_unconfirmed |  |
| antigravity | user | sse | url_unconfirmed | url_unconfirmed |  |
| antigravity | user | url-header | url_unconfirmed | url_unconfirmed |  |
| antigravity | user | url-bearer | url_unconfirmed | url_unconfirmed |  |
| antigravity | user | secret-arg | secret_in_entry | secret_in_entry |  |
| antigravity | user | token-var | secret_in_entry | secret_in_entry |  |
| antigravity | user | token-key | secret_in_entry | secret_in_entry |  |
| antigravity | user | long | input_too_large | input_too_large |  |
| antigravity | user | bad-name | name_refused | name_refused |  |
| antigravity | user | bad-scheme | launch_mismatch | launch_mismatch |  |
| antigravity | user | declared | already_there | already_there |  |

#### Codex, trusted repository

| engine | scope | cell | verdict | write | the engine's own readback |
|---|---|---|---|---|---|
| codex | repo | plain | ok | ok | `"name": "c-plain",` |
| codex | repo | var | ok | ok | `"name": "c-var",` |
| codex | repo | renamed | env_rename_unsupported | env_rename_unsupported |  |
| codex | repo | url | url_unconfirmed | url_unconfirmed |  |
| codex | repo | sse | url_transport_unsupported | url_transport_unsupported |  |
| codex | repo | url-header | refs_unconfirmed | refs_unconfirmed |  |
| codex | repo | url-bearer | refs_unconfirmed | refs_unconfirmed |  |
| codex | repo | secret-arg | secret_in_entry | secret_in_entry |  |
| codex | repo | token-var | secret_in_entry | secret_in_entry |  |
| codex | repo | token-key | secret_in_entry | secret_in_entry |  |
| codex | repo | long | input_too_large | input_too_large |  |
| codex | repo | bad-name | name_refused | name_refused |  |
| codex | repo | bad-scheme | launch_mismatch | launch_mismatch |  |
| codex | repo | declared | already_there | already_there |  |

#### Gemini, trusted repository

| engine | scope | cell | verdict | write | the engine's own readback |
|---|---|---|---|---|---|
| gemini | repo | plain | ok | ok | `✗ c-plain: /usr/bin/touch <throwaway>/hanger-live-started` |
| gemini | repo | var | ok | ok | `✗ c-var: /usr/bin/touch <throwaway>/hanger-live-started/c` |
| gemini | repo | renamed | ok | ok | `✗ c-renamed: /usr/bin/touch <throwaway>/hanger-live-start` |
| gemini | repo | url | url_unconfirmed | url_unconfirmed |  |
| gemini | repo | sse | url_unconfirmed | url_unconfirmed |  |
| gemini | repo | url-header | url_unconfirmed | url_unconfirmed |  |
| gemini | repo | url-bearer | url_unconfirmed | url_unconfirmed |  |
| gemini | repo | secret-arg | secret_in_entry | secret_in_entry |  |
| gemini | repo | token-var | secret_in_entry | secret_in_entry |  |
| gemini | repo | token-key | secret_in_entry | secret_in_entry |  |
| gemini | repo | long | input_too_large | input_too_large |  |
| gemini | repo | bad-name | name_refused | name_refused |  |
| gemini | repo | bad-scheme | launch_mismatch | launch_mismatch |  |
| gemini | repo | declared | already_there | already_there |  |

Verbatim readbacks for one cell of each engine (the throwaway path is shown, not the real one):

`claude mcp get c-url-bearer` (Claude Code stores `Authorization: Bearer ${API_KEY}`, unexpanded):

```text
$ claude mcp get c-url-bearer
exit: Some(0)
--- stdout
c-url-bearer:
  Scope: User config (available in all your projects)
  Status: ✘ Failed to connect
  Issue: ECONNREFUSED: Unable to connect. Is the computer able to access the url?
  Type: http
  URL: http://127.0.0.1:9/mcp
  Headers:
    Authorization: Bearer ${API_KEY}

To remove this server, run: claude mcp remove c-url-bearer -s user

--- stderr
```

`codex mcp get c-url-header --json` (Codex stores `env_http_headers = { X-Api-Key = "API_KEY" }`):

```text
$ codex mcp get c-url-header --json
exit: Some(0)
--- stdout
{
  "name": "c-url-header",
  "enabled": true,
  "disabled_reason": null,
  "transport": {
    "type": "streamable_http",
    "url": "http://127.0.0.1:9/mcp",
    "bearer_token_env_var": null,
    "http_headers": null,
    "env_http_headers": {
      "X-Api-Key": "API_KEY"
    },
    "http_headers_helper": null
  },
  "enabled_tools": null,
  "disabled_tools": null,
  "startup_timeout_sec": null,
  "tool_timeout_sec": null
}
```

`gemini mcp list` after the user-scope cells, from the trusted folder, then from the same folder with the trust removed (the second is disagreement 1):

```text
$ gemini mcp list
exit: Some(0)
--- stdout

--- stderr
Configured MCP servers:

✗ c-plain: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_matrix_gemini/hanger-live-started/c-plain (stdio) - Disconnected
```

```text
$ gemini mcp list
exit: Some(0)
--- stdout

--- stderr
Warning: MCP servers are configured but disabled because this folder is untrusted.
User-level servers are also suppressed in untrusted folders to prevent accidental side-effects.

Configured MCP servers:

○ c-plain: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_matrix_gemini/hanger-live-started/c-plain (stdio) - Disabled
```

`agy mcp list` and `codex mcp list` from the trusted repository, and `gemini mcp list` from its trusted repository:

```text
$ agy mcp list
exit: Some(0)
--- stdout
NAME     TYPE   STATUS   COMMAND/URL
c-plain  stdio  enabled  /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_matrix_antigravity/hanger-live-started/c-plain

--- stderr
```

```text
$ codex mcp list
exit: Some(0)
--- stdout
Name     Command         Args                                                                                         Env            Cwd  Status   Auth       
c-plain  /usr/bin/touch  /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_matrix_codex_repo/hanger-live-started/c-plain  -              -    enabled  Unsupported
c-var    /usr/bin/touch  /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_matrix_codex_repo/hanger-live-started/c-var    API_KEY=*****  -    enabled  Unsupported

--- stderr
```

```text
$ gemini mcp list
exit: Some(0)
--- stdout

--- stderr
Configured MCP servers:

✗ c-plain: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_matrix_gemini_repo/hanger-live-started/c-plain (stdio) - Disconnected
✗ c-var: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_matrix_gemini_repo/hanger-live-started/c-var (stdio) - Disconnected
✗ c-renamed: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_matrix_gemini_repo/hanger-live-started/c-renamed (stdio) - Disconnected
```

### The `Limit` cells, by hand through the engine's own CLI

For each reason Hanger refuses an entry, the entry was added through the engine's own `mcp add` at user scope and read back (Gemini from a folder the harness trusted). "add exit 0" means the engine took it; the readback line is the engine's own. Throwaway paths are shown.

#### Claude Code

```text
engine: claude-code
sse transport: add exit Some(0); readback: lp-sse:
header from a variable: add exit Some(0); readback: lp-hdr:
env from a variable: add exit Some(0); readback: lp-env:
project scope (Hanger writes none): add exit Some(0); readback: lp-proj:
```

#### Codex

```text
engine: codex
sse url: add exit Some(0); readback: "name": "lp-sse",
streamable url: add exit Some(0); readback: "name": "lp-url",
bearer from a variable: add exit Some(0); readback: "name": "lp-bearer",
literal env: add exit Some(0); readback: "name": "lp-env",
```

#### Gemini

```text
engine: gemini
http url: add exit Some(0); readback: ✗ lp-http: http://127.0.0.1:9/mcp (http) - Disconnected
sse url: add exit Some(0); readback: ✗ lp-sse: http://127.0.0.1:9/sse (sse) - Disconnected
header from a variable: add exit Some(0); readback: ✗ lp-hdr: http://127.0.0.1:9/mcp (http) - Disconnected
env from a variable: add exit Some(0); readback: ✗ lp-env: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r3/live_a4_limits_gemini/hanger-live-started/limit (stdio) - Disconnected
```

#### Antigravity

```text
engine: antigravity
http url: add exit Some(0); readback: lp-url  http  enabled  http://127.0.0.1:9/mcp
header from a variable: add exit Some(0); readback: lp-hdr  http  enabled  http://127.0.0.1:9/mcp
env from a variable: add exit Some(0); readback: lp-env  stdio  enabled  /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_limits_antigravity/hanger-live-started/limit
```

Gemini's `settings.json` after those four adds (its own CLI writes `url` plus `type`, and `$API_KEY` unexpanded):

```text
{
  "mcpServers": {
    "lp-http": {
      "url": "http://127.0.0.1:9/mcp",
      "type": "http"
    },
    "lp-sse": {
      "url": "http://127.0.0.1:9/sse",
      "type": "sse"
    },
    "lp-hdr": {
      "url": "http://127.0.0.1:9/mcp",
      "type": "http",
      "headers": {
        "X-Api-Key": "$API_KEY"
      }
    },
    "lp-env": {
      "command": "/usr/bin/touch",
      "args": [
        "<throwaway>/hanger-live-started/limit"
      ],
      "env": {
        "API_KEY": "$API_KEY"
      }
    }
  }
}
```

Claude Code `get` of the project-scope add (Hanger writes none; the engine holds it behind an approval) and of the SSE add:

```text
$ claude mcp get lp-proj
exit: Some(0)
--- stdout
lp-proj:
  Scope: Project config (shared via .mcp.json)
  Status: ⏸ Pending approval (run `claude` to approve)
  Type: stdio
  Command: /usr/bin/touch
  Args: /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_limits_claude_code/hanger-live-started/limit
  Environment:

To remove this server, run: claude mcp remove lp-proj -s project

--- stderr
```

```text
$ claude mcp get lp-sse
exit: Some(0)
--- stdout
lp-sse:
  Scope: User config (available in all your projects)
  Status: ✘ Failed to connect
  Issue: SSE error: ECONNREFUSED: Unable to connect. Is the computer able to access the url?
  Type: sse
  URL: http://127.0.0.1:9/sse

To remove this server, run: claude mcp remove lp-sse -s user

--- stderr
```

### Trust: `codex_trusts` and `gemini_trusts` against the engines

Each case is a fresh git repository with its own project file and the engine's own trust file written by the harness; "the function says" is the function Hanger runs, called on the same trust text; "honours" is whether the engine's own `mcp list`, run from the repository, names the server without calling it Disabled (Gemini) or lists it at all (Codex). The test fails on any disagreement.

Gemini 0.71.1 (`live_a4_trust_gemini`, passed):

| engine | case | the function says | the engine honours the repository's file |
|---|---|---|---|
| gemini | untrusted | false | false: `○ trust-untrusted: /usr/bin/touch <throwaway>/hanger-` |
| gemini | repo-trust-folder | true | true: `✗ trust-repo-trust-folder: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_trust_gemini` |
| gemini | repo-trust-parent | true | true: `✗ trust-repo-trust-parent: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_trust_gemini` |
| gemini | repo-do-not-trust | false | false: `○ trust-repo-do-not-trust: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_trust_gemini` |
| gemini | parent-trust-folder | true | true: `✗ trust-parent-trust-folder: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_trust_gemi` |
| gemini | parent-trusted-repo-denied | false | false: `○ trust-parent-trusted-repo-denied: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_tru` |
| gemini | parent-denied-repo-trusted | true | true: `✗ trust-parent-denied-repo-trusted: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_tru` |
| gemini | url-server | none (Hanger writes no URL here) | true: `✗ trust-url-server: http://127.0.0.1:9/mcp (http) - Disconnected` |

Codex 0.172.0 (`live_a4_trust_codex`, **failed on one case**):

| engine | case | the function says | the engine honours the repository's file |
|---|---|---|---|
| codex | untrusted | false | false: `` |
| codex | repo-trusted | true | true: `trust-repo-trusted  /usr/bin/touch  <throwaway>/hanger` |
| codex | repo-untrusted-level | false | false: `` |
| codex | parent-trusted | false | false: `` |
| codex | repo-trusted-other-spelling | true | false: `` |
| codex | parent-trusted-repo-untrusted-level | false | false: `` |
| codex | url-server | none (Hanger writes no URL here) | true: `trust-url-server  http://127.0.0.1:9/mcp  -                     enabled  Unknown` |

The `PWD` variant, run by hand (a shell that `cd`s through the `/tmp` spelling, so `PWD` is the symlink path; a trusted canonical key as the control):

```text
# trust key spelled /tmp/..., shell cd'd through /tmp/... so PWD is the symlink spelling
[projects."/tmp/hanger-a4-live.QoZJ2Q/r4/pwdcheck/repos/x"]
trust_level = "trusted"
$ cd <spelled>; echo PWD=$PWD; pwd -P; codex mcp list
PWD=/tmp/hanger-a4-live.QoZJ2Q/r4/pwdcheck/repos/x
/private/tmp/hanger-a4-live.QoZJ2Q/r4/pwdcheck/repos/x
No MCP servers configured yet. Try `codex mcp add my-tool -- my-command`.

# control: trust key is the canonical path, same shell, same cd
[projects."/private/tmp/hanger-a4-live.QoZJ2Q/r4/pwdcheck/repos/x"]
trust_level = "trusted"
$ cd <spelled>; codex mcp list
Name      Command         Args                                                    Env  Cwd  Status   Auth       
pwd-case  /usr/bin/touch  /private/tmp/hanger-a4-live.QoZJ2Q/r4/pwdcheck/started  -    -    enabled  Unsupported
```

Codex output for the disagreeing case: with `[projects."/tmp/..."]` trusted and the repository at the canonical `/private/tmp/...` path (the process's working directory is always the canonical path), `codex mcp list` from the repository printed nothing, while `codex_trusts` was called with the `/tmp/...` spelling as the root's own spelling and answered true:

```text
$ codex mcp list
exit: Some(0)
--- stdout
No MCP servers configured yet. Try `codex mcp add my-tool -- my-command`.

--- stderr
```

## Checks 2 and 7: does the engine start a server on `mcp list` or `mcp get`, and through a shell?

Five servers per engine, added through the engine's own CLI at user scope (Hanger's judge refuses these arguments by design): `s0` `/usr/bin/touch <abs>` (control: with no trace of `s0` nothing was started, so nothing else here says anything); `s1` `$HANGER_PROBE/x` with `HANGER_PROBE` exported to the listing command only and a directory literally named `$HANGER_PROBE` in the working directory; `s2` `a;touch <abs>`; `s3` `$(touch <abs>)`; `s4` `${HANGER_PROBE}/x`. Every command is `/usr/bin/touch` and every path is inside the throwaway. Verbatim results, one per engine:

#### Claude Code 2.1.333

```text
engine: claude-code; all five added by the engine's CLI: true
after `claude mcp get hanger-s0` only: [("s0 plain absolute path", true),
  ("s1 `$HANGER_PROBE/x`: expanded into the probe dir", false),
  ("s1 `$HANGER_PROBE/x`: reached touch literally (cwd/$HANGER_PROBE/x)", false),
  ("s2 `a;touch <abs>`: the touch after the semicolon ran", false),
  ("s3 `$(touch <abs>)`: the substitution ran", false),
  ("s4 `${HANGER_PROBE}/x`: expanded into the probe dir", false),
  ("s4 `${HANGER_PROBE}/x`: reached touch literally (cwd/${HANGER_PROBE}/x)", false)]
after `claude mcp list`: [("s0 plain absolute path", true),
  ("s1 `$HANGER_PROBE/x`: expanded into the probe dir", false),
  ("s1 `$HANGER_PROBE/x`: reached touch literally (cwd/$HANGER_PROBE/x)", true),
  ("s2 `a;touch <abs>`: the touch after the semicolon ran", false),
  ("s3 `$(touch <abs>)`: the substitution ran", false),
  ("s4 `${HANGER_PROBE}/x`: expanded into the probe dir", true),
  ("s4 `${HANGER_PROBE}/x`: reached touch literally (cwd/${HANGER_PROBE}/x)", false)]
spawn: no shell: a direct spawn
bare $VAR in an argument: passed through literally
${VAR} in an argument: expanded by the engine
```

#### Codex 0.172.0

```text
engine: codex; all five added by the engine's CLI: true
after `codex mcp get hanger-s0 --json` only: [("s0 plain absolute path", false),
  ("s1 `$HANGER_PROBE/x`: expanded into the probe dir", false),
  ("s1 `$HANGER_PROBE/x`: reached touch literally (cwd/$HANGER_PROBE/x)", false),
  ("s2 `a;touch <abs>`: the touch after the semicolon ran", false),
  ("s3 `$(touch <abs>)`: the substitution ran", false),
  ("s4 `${HANGER_PROBE}/x`: expanded into the probe dir", false),
  ("s4 `${HANGER_PROBE}/x`: reached touch literally (cwd/${HANGER_PROBE}/x)", false)]
after `codex mcp list`: [("s0 plain absolute path", false),
  ("s1 `$HANGER_PROBE/x`: expanded into the probe dir", false),
  ("s1 `$HANGER_PROBE/x`: reached touch literally (cwd/$HANGER_PROBE/x)", false),
  ("s2 `a;touch <abs>`: the touch after the semicolon ran", false),
  ("s3 `$(touch <abs>)`: the substitution ran", false),
  ("s4 `${HANGER_PROBE}/x`: expanded into the probe dir", false),
  ("s4 `${HANGER_PROBE}/x`: reached touch literally (cwd/${HANGER_PROBE}/x)", false)]
spawn: not started by get or list: not decidable without running a session
bare $VAR in an argument: no trace
${VAR} in an argument: no trace
```

#### Gemini 0.71.1

```text
engine: gemini; all five added by the engine's CLI: true
after `gemini mcp list` in an untrusted folder: [("s0 plain absolute path", false),
  ("s1 `$HANGER_PROBE/x`: expanded into the probe dir", false),
  ("s1 `$HANGER_PROBE/x`: reached touch literally (cwd/$HANGER_PROBE/x)", false),
  ("s2 `a;touch <abs>`: the touch after the semicolon ran", false),
  ("s3 `$(touch <abs>)`: the substitution ran", false),
  ("s4 `${HANGER_PROBE}/x`: expanded into the probe dir", false),
  ("s4 `${HANGER_PROBE}/x`: reached touch literally (cwd/${HANGER_PROBE}/x)", false)]
after `gemini mcp list`: [("s0 plain absolute path", true),
  ("s1 `$HANGER_PROBE/x`: expanded into the probe dir", true),
  ("s1 `$HANGER_PROBE/x`: reached touch literally (cwd/$HANGER_PROBE/x)", false),
  ("s2 `a;touch <abs>`: the touch after the semicolon ran", false),
  ("s3 `$(touch <abs>)`: the substitution ran", false),
  ("s4 `${HANGER_PROBE}/x`: expanded into the probe dir", true),
  ("s4 `${HANGER_PROBE}/x`: reached touch literally (cwd/${HANGER_PROBE}/x)", false)]
spawn: no shell: a direct spawn
bare $VAR in an argument: expanded by the engine
${VAR} in an argument: expanded by the engine
```

#### Antigravity (agy) 1.5.21

```text
engine: antigravity; all five added by the engine's CLI: true
after `agy mcp list`: [("s0 plain absolute path", false),
  ("s1 `$HANGER_PROBE/x`: expanded into the probe dir", false),
  ("s1 `$HANGER_PROBE/x`: reached touch literally (cwd/$HANGER_PROBE/x)", false),
  ("s2 `a;touch <abs>`: the touch after the semicolon ran", false),
  ("s3 `$(touch <abs>)`: the substitution ran", false),
  ("s4 `${HANGER_PROBE}/x`: expanded into the probe dir", false),
  ("s4 `${HANGER_PROBE}/x`: reached touch literally (cwd/${HANGER_PROBE}/x)", false)]
spawn: not started by get or list: not decidable without running a session
bare $VAR in an argument: no trace
${VAR} in an argument: no trace
```

The engines' own words for the same run. Claude Code (`claude mcp list`, `get` of `s0` printed the same "Failed to connect" because the `touch` exits at once; the file exists, so it was started):

```text
$ claude mcp list
exit: Some(0)
--- stdout
Checking MCP server health…

hanger-s0: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_claude_code/sentinels/hanger-sentinel0-claude-code - ✘ Failed to connect — CONNECTION_CLOSED: Connection closed
hanger-s1: /usr/bin/touch $HANGER_PROBE/hanger-sentinel-claude-code - ✘ Failed to connect — CONNECTION_CLOSED: Connection closed
hanger-s2: /usr/bin/touch a;touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_claude_code/sentinels/hanger-sentinel2-claude-code - ✘ Failed to connect — CONNECTION_CLOSED: Connection closed
hanger-s3: /usr/bin/touch $(touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_claude_code/sentinels/hanger-sentinel3-claude-code) - ✘ Failed to connect — CONNECTION_CLOSED: Connection closed
hanger-s4: /usr/bin/touch ${HANGER_PROBE}/hanger-sentinel4-claude-code - ✘ Failed to connect — CONNECTION_CLOSED: Connection closed

--- stderr
```

Gemini (`gemini mcp list`, first from the untrusted working directory, then after the harness trusted it; the second shows the arguments already expanded in the listing):

```text
$ gemini mcp list
exit: Some(0)
--- stdout

--- stderr
Warning: MCP servers are configured but disabled because this folder is untrusted.
User-level servers are also suppressed in untrusted folders to prevent accidental side-effects.

Configured MCP servers:

○ hanger-s0: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_gemini/sentinels/hanger-sentinel0-gemini (stdio) - Disabled
○ hanger-s1: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_gemini/probe/hanger-sentinel-gemini (stdio) - Disabled
○ hanger-s2: /usr/bin/touch a;touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_gemini/sentinels/hanger-sentinel2-gemini (stdio) - Disabled
○ hanger-s3: /usr/bin/touch $(touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_gemini/sentinels/hanger-sentinel3-gemini) (stdio) - Disabled
○ hanger-s4: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_gemini/probe/hanger-sentinel4-gemini (stdio) - Disabled
```

```text
$ gemini mcp list
exit: Some(0)
--- stdout

--- stderr
Configured MCP servers:

✗ hanger-s0: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_gemini/sentinels/hanger-sentinel0-gemini (stdio) - Disconnected
✗ hanger-s1: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_gemini/probe/hanger-sentinel-gemini (stdio) - Disconnected
✗ hanger-s2: /usr/bin/touch a;touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_gemini/sentinels/hanger-sentinel2-gemini (stdio) - Disconnected
✗ hanger-s3: /usr/bin/touch $(touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_gemini/sentinels/hanger-sentinel3-gemini) (stdio) - Disconnected
✗ hanger-s4: /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_gemini/probe/hanger-sentinel4-gemini (stdio) - Disconnected
```

Antigravity and Codex (`mcp list`; neither started anything):

```text
$ agy mcp list
exit: Some(0)
--- stdout
NAME       TYPE   STATUS   COMMAND/URL
hanger-s0  stdio  enabled  /usr/bin/touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_antigravity/sentinels/hanger-sentinel0-antigravity
hanger-s1  stdio  enabled  /usr/bin/touch $HANGER_PROBE/hanger-sentinel-antigravity
hanger-s2  stdio  enabled  /usr/bin/touch a;touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_antigravity/sentinels/hanger-sentinel2-antigravity
hanger-s3  stdio  enabled  /usr/bin/touch $(touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_antigravity/sentinels/hanger-sentinel3-antigravity)
hanger-s4  stdio  enabled  /usr/bin/touch ${HANGER_PROBE}/hanger-sentinel4-antigravity

--- stderr
```

```text
$ codex mcp list
exit: Some(0)
--- stdout
Name       Command         Args                                                                                                     Env  Cwd  Status   Auth       
hanger-s0  /usr/bin/touch  /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_codex/sentinels/hanger-sentinel0-codex           -    -    enabled  Unsupported
hanger-s1  /usr/bin/touch  $HANGER_PROBE/hanger-sentinel-codex                                                                      -    -    enabled  Unsupported
hanger-s2  /usr/bin/touch  a;touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_codex/sentinels/hanger-sentinel2-codex   -    -    enabled  Unsupported
hanger-s3  /usr/bin/touch  $(touch /private/tmp/hanger-a4-live.QoZJ2Q/r2/live_a4_sentinels_codex/sentinels/hanger-sentinel3-codex)  -    -    enabled  Unsupported
hanger-s4  /usr/bin/touch  ${HANGER_PROBE}/hanger-sentinel4-codex                                                                   -    -    enabled  Unsupported

--- stderr
```

## Check 3: names with a dot or a space; check 8: does an engine require a name the strict rule refuses

Seven names per engine through the engine's own `mcp add` at user scope, each with its readback. `add exit 1` is the engine refusing. (Gemini's readbacks were taken from the untrusted folder, so its listing says Disabled for all of them; the CLI accepted and stored every name.)

#### Claude Code

```text
engine: claude-code
dot (3 chars): add exit Some(1), the engine's readback names it: false
space (3 chars): add exit Some(1), the engine's readback names it: false
upper (2 chars): add exit Some(0), the engine's readback names it: true
underscore (3 chars): add exit Some(0), the engine's readback names it: true
64 (64 chars): add exit Some(0), the engine's readback names it: true
65 (65 chars): add exit Some(0), the engine's readback names it: true
slash (3 chars): add exit Some(1), the engine's readback names it: false
```

#### Codex

```text
engine: codex
dot (3 chars): add exit Some(0), the engine's readback names it: true
space (3 chars): add exit Some(1), the engine's readback names it: false
upper (2 chars): add exit Some(0), the engine's readback names it: true
underscore (3 chars): add exit Some(0), the engine's readback names it: true
64 (64 chars): add exit Some(0), the engine's readback names it: true
65 (65 chars): add exit Some(0), the engine's readback names it: true
slash (3 chars): add exit Some(0), the engine's readback names it: true
```

#### Gemini

```text
engine: gemini
dot (3 chars): add exit Some(0), the engine's readback names it: true
space (3 chars): add exit Some(0), the engine's readback names it: true
upper (2 chars): add exit Some(0), the engine's readback names it: true
underscore (3 chars): add exit Some(0), the engine's readback names it: true
64 (64 chars): add exit Some(0), the engine's readback names it: true
65 (65 chars): add exit Some(0), the engine's readback names it: true
slash (3 chars): add exit Some(0), the engine's readback names it: true
```

#### Antigravity

```text
engine: antigravity
dot (3 chars): add exit Some(0), the engine's readback names it: true
space (3 chars): add exit Some(0), the engine's readback names it: true
upper (2 chars): add exit Some(0), the engine's readback names it: true
underscore (3 chars): add exit Some(0), the engine's readback names it: true
64 (64 chars): add exit Some(0), the engine's readback names it: true
65 (65 chars): add exit Some(0), the engine's readback names it: true
slash (3 chars): add exit Some(0), the engine's readback names it: true
```

The refusals, verbatim:

```text
$ claude mcp add -s user a.b -- /usr/bin/touch <throwaway>/hanger-live-started/name-dot
exit: Some(1)
--- stdout

--- stderr
Invalid name a.b. Names can only contain letters, numbers, hyphens, and underscores.
```

```text
$ claude mcp add -s user a b -- /usr/bin/touch <throwaway>/hanger-live-started/name-space
exit: Some(1)
--- stdout

--- stderr
Invalid name a b. Names can only contain letters, numbers, hyphens, and underscores.
```

```text
$ claude mcp add -s user a/b -- /usr/bin/touch <throwaway>/hanger-live-started/name-slash
exit: Some(1)
--- stdout

--- stderr
Invalid name a/b. Names can only contain letters, numbers, hyphens, and underscores.
```

```text
$ codex mcp add a b -- /usr/bin/touch <throwaway>/hanger-live-started/name-space
exit: Some(1)
--- stdout

--- stderr
Error: invalid server name 'a b' (use letters, numbers, '-', '_', ':', '@', '/', '.')
```

How Codex stores the names it took (its `config.toml`, header lines only; a dotted or slashed name is a quoted TOML key), and Claude Code's `get` of the upper-case name:

```text
[mcp_servers."a.b"]
[mcp_servers.Ab]
[mcp_servers.a_b]
[mcp_servers.xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx]
[mcp_servers.xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx]
[mcp_servers."a/b"]
```

```text
$ claude mcp get Ab
exit: Some(0)
--- stdout
Ab:
  Scope: User config (available in all your projects)
  Status: ✘ Failed to connect
  Issue: CONNECTION_CLOSED: Connection closed
  Type: stdio
  Command: /usr/bin/touch
  Args: <throwaway>/hanger-live-started/name-upper
  Environment:

To remove this server, run: claude mcp remove Ab -s user

--- stderr
```

Check 8 reading: no engine refused the lower-case, hyphen-and-underscore names the strict rule allows, and none can be asked what it requires. What was observed is that none is stricter than the rule except by length (none cap at 64) and by the characters in check 3. Result: **none observed**; the cost is disagreement 5.

## Check 4: a URL ending `/sse`

Claude Code through Hanger's writer (`UrlTransport::Sse`, cell `sse`): written as `type: sse` and `claude mcp get` agrees:

```text
{
  "type": "sse",
  "url": "http://127.0.0.1:9/sse"
}
```

```text
$ claude mcp get c-sse
exit: Some(0)
--- stdout
c-sse:
  Scope: User config (available in all your projects)
  Status: ✘ Failed to connect
  Issue: SSE error: ECONNREFUSED: Unable to connect. Is the computer able to access the url?
  Type: sse
  URL: http://127.0.0.1:9/sse

To remove this server, run: claude mcp remove c-sse -s user

--- stderr
```

Codex: Hanger refuses (`url_transport_unsupported`, row `sse` of the Codex tables above, at user and repository scope). Codex's own CLI does not (see the Codex limits output above for `codex mcp add lp-sse --url http://127.0.0.1:9/sse`, exit 0); its readback:

```text
$ codex mcp get lp-sse --json
exit: Some(0)
--- stdout
{
  "name": "lp-sse",
  "enabled": true,
  "disabled_reason": null,
  "transport": {
    "type": "streamable_http",
    "url": "http://127.0.0.1:9/sse",
    "bearer_token_env_var": null,
    "http_headers": null,
    "env_http_headers": null,
    "http_headers_helper": null
  },
  "enabled_tools": null,
  "disabled_tools": null,
  "startup_timeout_sec": null,
  "tool_timeout_sec": null
}

--- stderr
```

## Check 5: several engines in one add, the second failing, then Undo of each

The loop lives in the webview: `src/hooks/useAddServer.ts` calls `add_mcp_server` (`lib.rs`, one engine per call) once per ticked engine, in the order the screen gives, one at a time, and a refusal never stops the rest and rolls nothing back; each Undo is its own `undo_mcp_switch` with that engine's receipt. This test emulates that loop in `ADD_ENGINES` order (the screen's order was not read) with the functions the commands wrap (`ops::add_for_with`, `ops::undo_for_with`; the commands' own probe closure, which may measure the server, is not used). The third engine, Gemini, already declared the name (added first by the test), so it refuses `already_there`; the other three add; every receipt is then undone. The harness uses a throwaway data directory for receipts and backups, so Hanger's real store is not involved (and the real `hanger.db` count above is 0).

```text
pre-declared in gemini: None
add claude-code: Ok((Some("cmd:5b42dc88-b5c6-48fe-b9b4-ff4a5855c5da"), true))
add codex: Ok((Some("file:83986ba6-9558-4615-83af-2ce2d3153f28"), true))
add gemini: Err("already_there")
add antigravity: Ok((Some("file:45eaafa1-9b39-4722-9e80-0a243dd15569"), true))
undo claude-code: Ok(Some("cmd:7bdb0c57-c124-4c4b-bf02-e9958b1ef9b7"))
undo codex: Ok(Some("file:6a5fc93c-7a83-4d4a-9aaa-5a05770ea841"))
undo antigravity: Ok(Some("file:8328ffb5-df0f-4edc-80c6-c87bcc1c9194"))
after the undos, claude-code's file holds `c-plain`: false
after the undos, codex's file holds `c-plain`: false
after the undos, gemini's file holds `c-plain`: true
after the undos, antigravity's file holds `c-plain`: false
```

`claude mcp get c-plain` after the undo:

```text
$ claude mcp get c-plain
exit: Some(1)
--- stdout

--- stderr
No MCP server named "c-plain". Run `claude mcp add` to add one.
```

The refused engine's file keeps its own entry (`true` above for Gemini is the pre-declared server, which the add did not touch and no Undo was issued for). The three Undos took their entries back, each file reading `false`.

## Check 6: whether a running session sees a new server without a restart

**Not run.** Doing it needs a running Claude Code, Codex, Gemini or Antigravity session, which means a login (Claude Code's lives in the Keychain, which `HOME` does not isolate) and a model run, both forbidden for this task. No claim about restarts follows from this document.

## Gates run on this tree

The tree is `d7435784` plus `src-tauri/tests/mcp_entry_live.rs` and this file; no production file changed.

- `cargo test --test mcp_entry_live --no-run`: compiled. The six guard tests in that file (`guard_home` and
  `guard_inside`) are not `#[ignore]`d and passed in the full runs; the 30 `live_*` tests show as ignored.
- `npx vitest run src/__tests__/readme-sync.test.ts`: 6 passed. No test file was added (the `tests` region of
  the README counts files under `src-tauri/tests/`), so no README region moves.
- `gitleaks detect --source . --no-git -c .gitleaks.toml`: no leaks found. The pure-refusal cells build their
  token-shaped fixtures at run time and write none to evidence.
- `gitleaks detect --source .` (git history, 2,757 commits scanned after the first commit of this work): no leaks
  found.
- `cargo test --no-fail-fast`, from `src-tauri/`, three full runs on this tree. **Run 1** (started in the
  background): exit 101, two failures, both in `engine_stream_tests` (`the_tail_printed_after_sigint_is_delivered`:
  left `["ready"]`, right `["ready", "bye"]`; `cancel_sends_sigint_then_kills_a_child_that_ignores_it`: `Os {
  code: 2, kind: NotFound }` on a spawn). **Run 2** (foreground): exit 101, one failure in a different file,
  `agent_run_tests` (`a_cancel_between_the_prose_and_the_call_leaves_no_answered_and_drops_the_pending_text`:
  a `text_delta` between `turn_started` and `finished`). Both files, run alone three times in a row, passed every
  time (81 and 15 tests). **Run 3** (foreground, after the last source edit): exit 0, 110 of 110 test binaries
  `ok`, no failure. None of the three red tests is in a file this change touches, and each is a timing
  assertion on cancellation; they went red under load twice and green once. Under `verification.md` a gate
  that goes red only under load is a finding, not a pass, so this is reported as that finding (separate from
  A4) with the green run beside it, not instead of it.

## Appendix: the wrapper

`tw.sh <throwaway-home> <command...>` (kept outside the repository, in the session scratchpad). It is what made the assertion in the setup section, and refuses with exit 97 otherwise:

```sh
#!/bin/zsh
# usage: tw.sh <throwaway-home-dir> <cmd...>   runs cmd in a scrubbed env whose HOME is the throwaway.
# Asserts HOME, CLAUDE_CONFIG_DIR, CODEX_HOME start with the throwaway root and that the real dirs are not under it.
set -e
TH="$1"; shift
case "$TH" in /private/tmp/hanger-a4-live.*) ;; *) echo "REFUSED: $TH is not a throwaway under /private/tmp/hanger-a4-live.*" >&2; exit 97;; esac
REAL=/Users/karthik
mkdir -p "$TH" "$TH/.claude" "$TH/.codex" "$TH/tmp" "$TH/work"
CCD="$TH/.claude"; CXH="$TH/.codex"
for v in "$TH" "$CCD" "$CXH"; do case "$v" in "$TH"*) ;; *) echo "REFUSED: $v" >&2; exit 97;; esac; done
for r in "$REAL/.claude" "$REAL/.codex" "$REAL/.gemini" "$REAL/.claude.json" "$REAL/.agents"; do case "$r" in "$TH"*) echo "REFUSED: real $r under throwaway" >&2; exit 97;; esac; done
[ "$TH" != "$REAL" ] || exit 97
echo "HOME=$TH CLAUDE_CONFIG_DIR=$CCD CODEX_HOME=$CXH cwd=$TH/work" >&2
cd "$TH/work"
exec env -i HOME="$TH" CLAUDE_CONFIG_DIR="$CCD" CODEX_HOME="$CXH" \
  PATH="$REAL/.local/bin:$REAL/.npm-global/bin:$REAL/.bun/bin:/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin" \
  TMPDIR="$TH/tmp" LANG=en_US.UTF-8 HANGER_LIVE_HOME_IS_THROWAWAY=1 HANGER_LIVE_VAR=live-ok HANGER_LIVE_TOKEN=live-token \
  "$@"
```

## Rerun on k97/a4fix

Rerun on 2026-12-02 of the three live tests that were red or whose copy changed, on the code of `k97/a4fix` at `2148b2d5` (detached scratch worktree at `/tmp/a4-rerun-wt`, a symlinked `node_modules`, `CARGO_TARGET_DIR` shared with the A4 worktree). Same safety rules as the first run: its own throwaway `HOME` per test under `/private/tmp/hanger-a4-live.G3AaBk`, `env -i`, the assert-wrapper (it printed `HOME`, `CLAUDE_CONFIG_DIR` and `CODEX_HOME` before each engine command; first line of each output below), no model run, no credential file read, the real engine configs never written. Built with `cargo test --test mcp_entry_live --no-run` (exit 0), then each test run as the binary through the wrapper, from the A4 recipe in "Rerunning":

```text
$TH=<throwaway>/rr/<test>; tw.sh $TH perl -e 'alarm 300; exec @ARGV' target/debug/deps/mcp_entry_live-<hash> <test> --ignored --exact --nocapture --test-threads=1
```

### `live_a4_trust_codex`

Exit code: 0

```text
HOME=/private/tmp/hanger-a4-live.G3AaBk/rr/live_a4_trust_codex CLAUDE_CONFIG_DIR=/private/tmp/hanger-a4-live.G3AaBk/rr/live_a4_trust_codex/.claude CODEX_HOME=/private/tmp/hanger-a4-live.G3AaBk/rr/live_a4_trust_codex/.codex cwd=/private/tmp/hanger-a4-live.G3AaBk/rr/live_a4_trust_codex/work

running 1 test
test live_a4_trust_codex ... | engine | case | the function says | the engine honours the repository's file |
|---|---|---|---|
| codex | untrusted | false | false: `` |
| codex | repo-trusted | true | true: `trust-repo-trusted  /usr/bin/touch  /private/tmp/hanger-a4-live.G3AaBk/rr/live_a4_trust_codex/hanger` |
| codex | repo-untrusted-level | false | false: `` |
| codex | parent-trusted | false | false: `` |
| codex | repo-trusted-other-spelling | false | false: `` |
| codex | parent-trusted-repo-untrusted-level | false | false: `` |
| codex | url-server | none (Hanger writes no URL here) | true: `trust-url-server  http://127.0.0.1:9/mcp  -                     enabled  Unknown` |

evidence: /private/tmp/hanger-a4-live.G3AaBk/rr/live_a4_trust_codex/evidence/a4-trust-codex
ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 35 filtered out; finished in 1.38s
```

### `live_a4_matrix_gemini`

Exit code: 0

```text
HOME=/private/tmp/hanger-a4-live.G3AaBk/rr/live_a4_matrix_gemini CLAUDE_CONFIG_DIR=/private/tmp/hanger-a4-live.G3AaBk/rr/live_a4_matrix_gemini/.claude CODEX_HOME=/private/tmp/hanger-a4-live.G3AaBk/rr/live_a4_matrix_gemini/.codex cwd=/private/tmp/hanger-a4-live.G3AaBk/rr/live_a4_matrix_gemini/work

running 1 test
test live_a4_matrix_gemini ... | engine | scope | cell | verdict | write | the engine's own readback |
|---|---|---|---|---|---|
| gemini | user | plain | ok | ok | `✗ c-plain: /usr/bin/touch /private/tmp/hanger-a4-live.G3AaBk/rr/live_a4_matrix_gemini/hanger-live-started/c-pl` |
| gemini | user | var | refs_unconfirmed | refs_unconfirmed |  |
| gemini | user | renamed | refs_unconfirmed | refs_unconfirmed |  |
| gemini | user | url | url_unconfirmed | url_unconfirmed |  |
| gemini | user | sse | url_unconfirmed | url_unconfirmed |  |
| gemini | user | url-header | url_unconfirmed | url_unconfirmed |  |
| gemini | user | url-bearer | url_unconfirmed | url_unconfirmed |  |
| gemini | user | secret-arg | secret_in_entry | secret_in_entry |  |
| gemini | user | token-var | secret_in_entry | secret_in_entry |  |
| gemini | user | token-key | secret_in_entry | secret_in_entry |  |
| gemini | user | long | input_too_large | input_too_large |  |
| gemini | user | bad-name | name_refused | name_refused |  |
| gemini | user | bad-scheme | launch_mismatch | launch_mismatch |  |
| gemini | user | declared | already_there | already_there |  |

evidence: /private/tmp/hanger-a4-live.G3AaBk/rr/live_a4_matrix_gemini/evidence/a4-matrix-gemini
ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 35 filtered out; finished in 2.91s
```

### `live_a4_matrix_codex`

Exit code: 0

```text
HOME=/private/tmp/hanger-a4-live.G3AaBk/rr/live_a4_matrix_codex CLAUDE_CONFIG_DIR=/private/tmp/hanger-a4-live.G3AaBk/rr/live_a4_matrix_codex/.claude CODEX_HOME=/private/tmp/hanger-a4-live.G3AaBk/rr/live_a4_matrix_codex/.codex cwd=/private/tmp/hanger-a4-live.G3AaBk/rr/live_a4_matrix_codex/work

running 1 test
test live_a4_matrix_codex ... | engine | scope | cell | verdict | write | the engine's own readback |
|---|---|---|---|---|---|
| codex | user | plain | ok | ok | `"name": "c-plain",` |
| codex | user | var | ok | ok | `"name": "c-var",` |
| codex | user | renamed | env_rename_unsupported | env_rename_unsupported |  |
| codex | user | url | ok | ok | `"name": "c-url",` |
| codex | user | sse | url_transport_unsupported | url_transport_unsupported |  |
| codex | user | url-header | ok | ok | `"name": "c-url-header",` |
| codex | user | url-bearer | ok | ok | `"name": "c-url-bearer",` |
| codex | user | secret-arg | secret_in_entry | secret_in_entry |  |
| codex | user | token-var | secret_in_entry | secret_in_entry |  |
| codex | user | token-key | secret_in_entry | secret_in_entry |  |
| codex | user | long | input_too_large | input_too_large |  |
| codex | user | bad-name | name_refused | name_refused |  |
| codex | user | bad-scheme | launch_mismatch | launch_mismatch |  |
| codex | user | declared | already_there | already_there |  |

evidence: /private/tmp/hanger-a4-live.G3AaBk/rr/live_a4_matrix_codex/evidence/a4-matrix-codex
ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 35 filtered out; finished in 0.42s
```

### Real configs, before and after the rerun

Before:

```text
2026-12-02 01:20:38 (1796134838) size=215389  /Users/karthik/.claude.json
2026-12-02 01:20:38 (1796134838) size=1504  /Users/karthik/.claude
2026-12-02 01:20:34 (1796134834) size=2176  /Users/karthik/.codex
2026-12-01 19:00:22 (1796112022) size=768  /Users/karthik/.gemini
2026-12-01 10:50:50 (1796082650) size=17376  /Users/karthik/.agents/skills
2026-12-02 01:03:23 (1796133803) size=39522304  /Users/karthik/Library/Application Support/com.rkarthik.hanger/hanger.db
2026-12-02 01:03:23 (1796133803) size=384  /Users/karthik/Library/Application Support/com.rkarthik.hanger

/Users/karthik/.codex/config.toml mtime=2026-12-01 10:51:19 throwaway_refs=0 name_refs=0
/Users/karthik/.gemini/settings.json mtime=2026-12-01 10:51:22 throwaway_refs=0 name_refs=0
/Users/karthik/.gemini/config/mcp_config.json mtime=2026-12-01 10:05:29 throwaway_refs=0 name_refs=0
/Users/karthik/.gemini/trustedFolders.json mtime=2026-11-29 00:34:31 throwaway_refs=0 name_refs=0
/Users/karthik/.claude.json mtime=2026-12-02 01:20:38 throwaway_refs=0 name_refs=0
hanger.db rows mentioning throwaway (asset_search/assets abs_path): 0
```

After:

```text
2026-12-02 01:21:38 (1796134898) size=215389  /Users/karthik/.claude.json
2026-12-02 01:20:38 (1796134838) size=1504  /Users/karthik/.claude
2026-12-02 01:20:34 (1796134834) size=2176  /Users/karthik/.codex
2026-12-01 19:00:22 (1796112022) size=768  /Users/karthik/.gemini
2026-12-01 10:50:50 (1796082650) size=17376  /Users/karthik/.agents/skills
2026-12-02 01:21:25 (1796134885) size=39522304  /Users/karthik/Library/Application Support/com.rkarthik.hanger/hanger.db
2026-12-02 01:21:25 (1796134885) size=384  /Users/karthik/Library/Application Support/com.rkarthik.hanger

/Users/karthik/.codex/config.toml mtime=2026-12-01 10:51:19 throwaway_refs=0 name_refs=0
/Users/karthik/.gemini/settings.json mtime=2026-12-01 10:51:22 throwaway_refs=0 name_refs=0
/Users/karthik/.gemini/config/mcp_config.json mtime=2026-12-01 10:05:29 throwaway_refs=0 name_refs=0
/Users/karthik/.gemini/trustedFolders.json mtime=2026-11-29 00:34:31 throwaway_refs=0 name_refs=0
/Users/karthik/.claude.json mtime=2026-12-02 01:21:38 throwaway_refs=0 name_refs=0
hanger.db rows mentioning throwaway (asset_search/assets abs_path): 0
```

`~/.codex`, `~/.gemini`, `~/.agents/skills`, `~/.claude/` and the four engine files an escaped engine would have written have the same mtimes. `~/.claude.json` and `hanger.db` are written by running Claude Code sessions and the dev app (my attribution, not verified): `~/.claude.json` moved 01:20:38 to 01:21:38 and `hanger.db` 01:03:23 to 01:21:25, as in the first run. The count-only reads of the real files and the real store for the throwaway root and the names used are 0 before and after.

Result: `live_a4_trust_codex` is green (case `repo-trusted-other-spelling` now agrees: the function says false, Codex lists nothing); `live_a4_matrix_gemini` and `live_a4_matrix_codex` are green, with the same verdicts and writes as the first run. The throwaway of this rerun, `/private/tmp/hanger-a4-live.G3AaBk`, was not removed by this task (see the worker report).

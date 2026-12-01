# Diff gate: Add server phase A1 (`k97/addserver-a1`)

- **Artifact:** `git diff main...k97/addserver-a1` as `main` stood at `6480c958` (merge base); 24 commits, 23 files, +5516/-82. Pinned at `e1389c7112193e42bd9d0ec2595e9f1f4a4bc309`. `main` has since moved to `dee865f2` (see finding 12).
- **Reviewer path:** independent. A fresh session that did not write the code. It changed no branch code; every plant ran in scratch worktrees under `/tmp` and was reverted.
- **Standards brought:** `invariants.md` (secrets over IPC, the two redactors, IPC contract), `verification.md`, `shared-asset-machinery.md`, `ui-copy.md`, `docs/ipc.md` entry 69, the plan sections 3, 4, 5, 8 (A1) and 12 with both gate reviews, the author's report.
- **Not run (by instruction):** the dev app, Vite, any `#[ignore]` test, `claude`/`codex`/`gemini`, anything keyed. The red commits were not rebuilt one by one; the author's red-first claim is unverified here.

## Verdict: **Trim first**

The judge is well built. `entry::check` closes the A1.0 gaps, every caller goes through it, the verdict and the writer share `plan_add` and `plan_add_io`, and nothing the person sent comes back in the reply. The blockers are four sentences, in `invariants.md`, `ipc.md`, the parser's header and a test comment, that the code does not make true (findings 1 to 4). Findings 1 and 2 are real paths, not only wording. Anything about an engine reading what is written is **unproven**, not wrong.

## Gate results (run in `/tmp/a1-verify` at `e1389c71`, own command each)

| Gate | Result | Load (1-min average, `uptime`) |
|---|---|---|
| `cargo test --no-fail-fast` (from `src-tauri/`), first run | exit 101: two failures in `engine_stream_tests` (`the_tail_printed_after_sigint_is_delivered`: `["ready"]` vs `["ready","bye"]`; `cancel_sends_sigint_then_kills_a_child_that_ignores_it`: `NotFound`). Nothing in the diff touches `engine_status`. | 53.8 at start, 20.3 at end |
| `cargo test --test engine_stream_tests`, alone | exit 0, 15 passed | 16.6 |
| `cargo test --no-fail-fast`, full rerun on the settled tree | **exit 0**, 96 binaries, 2044 passed, 0 failed, 30 ignored | 14.7 start, 13.8 end |
| `npx vitest run` | **exit 0**, 284 files, 3086 tests (`pasteServer.test.ts` 128, `addLines.test.ts` 7) | 18.2 |
| `bunx tsc --noEmit` | **exit 0** | 19.1 |
| `gitleaks detect --source .` | **exit 0**, no leaks, 2548 commits | 22.3 |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | **exit 0**, no leaks | 22.3 |

The two `engine_stream_tests` failures are load-only (they pass alone, and in the full rerun on the settled tree); reported, not counted as a pass. `tsc` and `vitest` ran while the first `cargo test` was still running, on the same tree. `readmeCounts.ts` says "README counts already current" (98 commands, 284/93 test files).

## What I checked and what held

- **Shared fixtures.** `paste_cases.json` has 110 rows: 66 carry an `expect`, 44 a `refusal`, 3 are generated (`49`, `50`, `51`; the report says 2). Vitest runs all 110 (`it.each`) through `parsePaste`. The Rust half (`mcp_paste_cases_tests.rs`) `include_str!`s the same file and judges the 66 `expect.server` values through `check` and `plan_add` for four engines; it skips the 44 refusal rows by design, so no Rust assertion covers what the parser refuses. `name_vectors.json` is read by `mcp_entry_tests.rs` and `pasteServer.test.ts` alike, and the Rust test also holds `NAME_RULE` as a regex against `add_name_refused` on every vector.
- **Every caller reaches `check`.** `render`, `write_new`, `dry_add` (so the model-facing proposals and `copy_for`), `add_copying`, `check_for_add` all go through `plan_add` or `render`. `merge_literals` runs after `render`; `literals_of` now refuses a credential-shaped literal key. `dry_add` moved from `entry_row` to `entry_row_for(…, None)`, which calls `entry_row`.
- **The end-to-end red test is the cell the plan names.** Gemini at repository scope (token-shaped env `key`) and Codex Global with a URL server (token-shaped header `name`); not Antigravity. Both asserted `SecretInEntry` and no token on disk. Both turned red under my plants (M1, R1 below).
- **`check_new_server` reply.** Fields are fixed spellings plus an index; engines are fixed ids; a finding's `key` is forced into `arg`, `userinfo`, `url-username`, a runner or `launch`; `pattern` is a fixed detector name. The raw paste never crosses (the command takes `server`, `project`, `copyFrom` only). The canary test plants 2 canaries in 17 positions at both scopes. Registered once in `generate_handler!`, counted in the README (98), numbered 69 in `ipc.md` (68 precedes it), and in the boundary guard's list.
- **`plan_add_io` is read-only I/O.** It reads trust lists and the target file, runs `git ls-files`, looks the CLI up. A file reached through a symlink is refused (`ReadOnly`) before `read_body` runs (`refused_files_with` → `resolves_to_itself`), and a tracked one too; it returns only codes, never file text. An unreadable path (folder in the file's place) is `unparseable`; an unparseable body is `unparseable`; a name already declared is `already_there`. The repository `already_there` and `unparseable` cells the re-check addendum asked for are in the pinned table (`mcp_add_gate_tests.rs` lines 158 to 176).
- **Forced edits.** `mcp_official_registry_tests` ("Repo" to "repo") is in `35c83663` with cause named (no ordering keeps it green); the `ipc_boundary` list edit is its own red commit `4e3e7ae0`; the two `no-launch-args-in-ipc` allowlist entries are in `9daedfbd` with cause named. Neither allowlist entry hides a violation: both lines read args of a `NewServer` the reader just built or of the pasted JSON, and the guard protects `Tool.args`. Nothing is weakened. (I count four forced edits in the diff, not five; no fifth existing assertion changed. The `mcp_entry_tests.rs` hunk at the top is an import list.) The test fn name `the_six_wrappers_…` now covers seven commands; the author notes it.
- **Shared machinery.** Production code touched: `entry.rs`, `ops.rs`, `lib.rs`, `official_registry.rs`. No change to `agents.rs`, `scanner.rs`, `registry.rs`, `vendor.rs` or `project.rs`. Other kinds (skill, rule, subagent) are out of reach by construction. The MCP-tool paths that do change: the strict name rule and key rules now apply to model-facing proposals and copies (disclosed in `35c83663`), and the Registry fill's `suggested_name` is lowercased. Store counts now (read-only): rule 3/19, skill 600/218, subagent 302/4, tool 80/2 (global/project); the author's report records no before-and-after capture (finding 11).

## Attack inputs: which layer refuses, and can they disagree

| Input | TypeScript parser | Rust (`check`, `plan_add`) | Wins / dependence |
|---|---|---|---|
| `;` `&&` `\|` backtick `$(…)` in a pasted line | `shell_syntax` (rows 13a to 13h); in quotes it is an argument | none: `command: "npx x; rm -rf ~"` is `ok` for all four engines (probe) | TS only, and the tokenizer says it is a courtesy; A4 item 7 decides |
| Token-shaped literal in args | passes through (rows 43, 43b) | `secret_in_entry` (`launch_is_secret`) | Rust |
| Token-shaped env key / header name | kept as given (row 23) | `secret_in_entry` on `env.<i>.key` / `header.<i>.name` | Rust |
| `${input:x}`, `${workspaceFolder}` | `input_reference`, `editor_variable` (rows 25, 35d) | **not refused** (probe: `check` ok, `plan_add` ok x4) | **TS only** (finding 5) |
| `${env:NAME}` / `${NAME:-d}` in env or header values | reference kept, default dropped | n/a | TS |
| URL with userinfo / query | read (rows 19, 19b) | `url_has_credentials`, `url_has_query` | Rust (they disagree, Rust wins, correctly) |
| `file:`, `javascript:`, `data:`, `ftp:`, `ws:` | `url_scheme` | `launch_mismatch` (backstop) | both |
| `__proto__`, `constructor` JSON keys | own-property reads only; `Object.prototype` untouched (test) | `name_refused` for `constructor`/`prototype` | both |
| Huge nesting / duplicate keys | depth limit 64 before `JSON.parse`; last duplicate wins (row 52) | n/a | TS |
| Name with `/`, `..`, `.`, space | suggestion rewrites to `-` with `name_rewritten` | `name_refused` (all vectors) | Rust |
| Cyrillic or bidi / zero-width in a name | mapped to `-` | `name_refused` (ASCII class by bytes) | Rust |
| Bidi, control chars, `${...}` in command or args | pass through | pass through (probe: `ok` x4) | neither |
| 10 MB paste | `too_large`, refused before encoding (`text.length` first), before tokenize and `JSON.parse` (spied) | per-field caps; 10 MB command is `input_too_large` | both |
| Empty command | `{"command":""}` reads, name stays empty | **`ok`** (probe) | TS only (finding 6) |

## Findings, ranked

### Blocking (Trim first)

**1. A plain secret after `docker -e NAME=value` in a JSON or CLI-JSON paste passes both layers and crosses IPC.**
File: `src/utils/pasteServer.ts:6-8, 421-448 (readEntry)`, `src-tauri/src/mcp/findings.rs:189 (launch_is_secret)`, `src-tauri/tests/mcp_entry_tests.rs` (last test), `.claude/rules/invariants.md` (new paragraph), `docs/ipc.md` entry 69.
Lens: Verification (and a security gap).
Why: the parser's header says "every literal env or header value … is dropped … so a value never leaves this module", and `invariants.md` / `ipc.md` say a literal env value never leaves the webview. `dockerEnv` runs only for command lines and CLI lines, not for `readEntry`. I ran `parsePaste('{"command":"docker","args":["run","-i","-e","POSTGRES_PASSWORD=hunter2plain","img"]}')`: ok, the value sits in `args`, `dropped: []`. `refuse_launch` on the same args returns `Ok` (probe P4a); only the joined `--env=NAME=value` form is caught (P4b). The author's test comment says "the screen cannot send one", which is false for any pasted JSON entry (the most common README shape). Ruling 4 accepted that a non-token-shaped argument may pass; it did not accept a literal env value passing as an argument while three documents say none leaves.
Suggested action: either run `dockerEnv` (or the same rewrite) over the JSON entry's args and drop the value, with a row; or have the judge refuse `NAME=value` after `-e`/`--env` with a secret-looking name; and correct the four sentences either way. The pinned test then moves to the new answer.

**2. A credential-shaped server name is accepted, though three documents say token-shaped names are refused.**
File: `src-tauri/src/mcp/switch/entry.rs:84-95 (add_name_refused)`, `.claude/rules/invariants.md`, `docs/ipc.md` entry 69, plan ruling 4.
Lens: Verification.
Why: `NAME_RULE` admits `ghp_` + 24 lowercase letters and `github_pat_…`; probe P1: `check` is `Ok` and `plan_add` is `ok` for all four engines. The canary test cannot see it: its name position is `"{c} x"`, which has a space, so it is refused as a bad name, not as a credential. Commit `758885d7` records that the canary's name first sat in a position "the rule accepts (lowercase letters and an underscore)" and was changed to one with a space so a field problem would be raised; the accepted token-shaped name was not followed up. A pasted JSON whose key is a token becomes the name, is written to the config and appears in `claude mcp add-json <name>`.
Suggested action: add `matches_value_pattern(name)` to `check_fields` (`secret_in_entry` on `name`) with a row and a test whose name canary is a valid name; or delete "token-shaped names" from the three claims.

**3. `docs/ipc.md` entry 69 says `Err` is `not_found` only; it is not.**
File: `docs/ipc.md` entry 69 (Response), `src-tauri/src/mcp/switch/ops.rs:1668-1673 (check_for_add)`.
Lens: Verification (`ui-copy.md`: copy true of the code).
Why: with `copyFrom`, `copy_source(places, key)?` returns `Unparseable`, `ReadOnly`, `SecretInEntry`, `InputReference`, `UrlHasCredentials`, `UrlHasQuery`, `LaunchMismatch` from `from_entry` and `literals_of`; each reaches the wrapper's `.code().to_string()`. The same entry says a copy's literals "count in the verdict (`secret_in_entry`)", which is also an `Err`, not a verdict. The success path of `copy_from` has no test; only the not-found case does (`a_copy_source_that_is_not_there_is_not_found`).
Suggested action: say `not_found` plus the copy source's own refusals, and add one test with a source holding a secret literal.

**4. `url_has_query` is worded "ends in a query string or a fragment", and a path with `@` earns it.**
File: `src/utils/switchCopy.ts` (`ADD_LINES.url_has_query`), `src-tauri/src/mcp/dialect.rs:87-105 (sanitise_url)`.
Lens: Verification.
Why: `launch_is_secret` returns `UrlQuery` when `sanitise_url(u) != u`, and `sanitise_url` cuts everything up to an `@` anywhere before the `?`/`#`. Probe P3: `https://host.example/@scope/x` gives `UrlHasQuery`. The line tells the person their URL ends in a query string. Pre-existing function, new claim (A1.5's job was to check each line against its emitter).
Suggested action: reword to what is refused ("This URL has a query, a fragment or an @ that Hanger would cut") or fix the emitter's `@` scan to the authority only; add a row either way.

### Non-blocking

**5. `${input:…}`, editor variables and shell syntax are refused by TypeScript only.**
File: `src-tauri/src/mcp/switch/entry.rs` (`check_fields`), plan A3's edit path.
Lens: Verification.
Why: probes P6, P6b, P6c: Rust `ok` for `${input:token}`, `${workspaceFolder}/srv`, `npx x; rm -rf ~`. `input_reference` is in `ADD_CODES` as a *Pure* refusal and has a string, but no add path emits it (`has_input_reference` is used only by `from_entry`/`pairs`). A command edited in the card after the read (A3) is not re-parsed, so the typed path would skip the refusal. Not secret exposure; a written reference the engines will not expand. Say so in the plan, or add the check to `check_fields`.

**6. An empty command passes `check`.** Probe P2: `command: ""` is `ok` for all four engines and would be written. TypeScript yields an empty name (Add off), but typing a name over an empty command reaches the writer. Suggested: `launch_mismatch` on `launch` for an empty command (a URL already fails on parse).

**7. "Writes nothing" for the verdict is guarded only indirectly.** Plant R2 (a stray `fs::write` into the data dir at the top of `plan_add_io`) left all 11 tests in `mcp_add_gate_tests.rs` green. A write to the target file would be caught (the following write answers `already_there`), a write anywhere else would not. Suggested: snapshot the whole bench tree around `check_for_add`.

**8. `check_for_add` runs `check_entry` before any cap.** `cap_problems` says nothing else is read when a field is over its cap, true inside `check_fields`; `check_for_add` calls `check_entry` (`launch_pairs`, regexes, URL parse) on the same entry first. Over-cap input is already allocated by serde (ruling 3 says so), and the regex crate is linear; a self-inflicted cost only. Reorder or reword the comment.

**9. `ipc.md` entry 69 omits the login shell.** `claude_cli_for("claude-code")` calls `search_path()`, which on first use runs `$SHELL -l -i -c` (5 s timeout, cached) to learn PATH. "Resolves the engine command's path … starts no engine" is true; "starts nothing" would not be. Say it, since the check runs before any click. Also unbounded: `read_body` reads a target file of any size (a tracked one is refused first; an untracked repository file is the person's own).

**10. Strings and sign-off.**
 - All 27 codes have exactly one `ADD_LINES` string (`addLines.test.ts`: keys equal `ADD_CODES`, the table does not read `FAILURE_LINES`, the import guard fails on a planted `failureLine`, a planted code in a string fails). No string interpolates sent text; `n.server` and `n.engine` come from webview state. `name_refused` is true of the Rust rule (lowercase, digits, `-`, `_`, 64, leading letter or digit, not `constructor`/`prototype`); `var_refused`, `key_refused`, `bearer_not_authorization`, `launch_mismatch`, `url_has_credentials`, `refs_unconfirmed`, `env_rename_unsupported`, `url_transport_unsupported`, `needs_trust`, `cli_not_found`, `already_there`, `not_found` read true of their emitters. `url_has_query` does not (finding 4). `unparseable` says "Fix it in an editor", which does not fit a permission error.
 - Karthik's sign-off is still owed for the lines that make a new claim about an engine or the person's files: `no_entry_write` (both scopes), `url_unconfirmed`, `refs_unconfirmed`, `needs_trust`, `read_only`, `already_there`, `unparseable`, `not_undoable`, `would_not_come_back`. There are no new labels in A1.
 - `launch_is_secret` after `docker -e NAME=value`: judged as finding 1. The `--env=` joined form is caught, a credential-shaped value is caught, the separate-argument plain value is not.

**11. No per-kind count capture.** `shared-asset-machinery.md` asks for before and after counts from the real store; the report says "no real config or store touched" and gives no counts. A1 touches no scanner, agents or registry code, so I expect no move, but the rule says reasoning is not evidence. Current counts are above; there is nothing to compare them with.

**12. Merge state and small items.**
 - `main` moved (`dee865f2`); `git merge-tree` shows conflicts in `README.md` and `docs/ipc.md`. Per `shared-checkout.md`, merge `main` into the branch in its own worktree, regenerate the README figures (do not hand-resolve), keep `main`'s `ipc.md` entries and re-grep entry 69's number; rerun the gates there.
 - The fixture floors (`>= 60` expect rows, `>= 100` rows, `>= 60` seen in Rust) sit a few below the real 66 / 110 / 66: losing six rows goes unnoticed.
 - The plan's rows 27 and 46 still contradict the fixture. Row 27 (`Context-7`) contradicts ruling 2 and row 48; the fixture's `context-7` is right. Row 46 expects an empty suggestion for `__proto__`; the shared rule (cut leading `-` and `_`) gives `proto__`, which is a valid, harmless name, with `name_rewritten`. I judge both fixtures correct and the plan text stale.
 - The report counts 2 generated rows; there are 3.
 - Pre-existing and not new: `refuse_if_tracked` runs `git ls-files` in the person's repository, which can run a `core.fsmonitor` hook the repository configures. The check now runs it before any click.

## Mutation results (scratch worktrees under `/tmp`, none on the branch)

| # | Plant | Red | Stayed green |
|---|---|---|---|
| M1 | `key_name` no longer judges credential shape | `an_env_key_is_judged_…`, `a_token_shaped_env_key_is_not_written_into_a_repository_file` (the Gemini cell) | |
| R1 | `header_name` no longer judges credential shape | `a_header_name_is_judged_…`, `a_token_shaped_header_name_is_not_written_into_codex_config` (the Codex cell) | |
| M2 | drop the http/https backstop in `check_fields` | `a_url_is_http_or_https_and_nothing_else` | `mcp_paste_cases_tests` (no Rust row covers a refused paste) |
| M4 | drop the whole-entry `MAX_TOTAL` cap | `every_field_has_a_cap_and_a_refusal_that_says_so` | |
| M6 | name rule accepts any non-ASCII | `a_name_is_judged_by_the_strict_rule_…`, `the_name_vectors_hold_…`, `each_refusal_is_named_…`, `a_name_that_breaks_the_rule_is_not_added_…` | |
| M3 | `safe_finding` returns the finding unchanged | `a_finding_names_what_kind_of_place_…`, `nothing_the_person_sent_comes_back` | |
| R3 | `plan_add_io` skips the trust check | `the_verdict_equals_the_write_…`, `the_two_halves_split_…`, `the_writer_answers_the_pinned_table` | |
| R2 | `plan_add_io` writes a stray file | | **all 11 `mcp_add_gate_tests`** (finding 7) |
| M7 | drop the 64 KiB cap | rows 49 and 50, `refuses over 64 KiB…`, `counts bytes, not characters` | |
| M8 | `suggestName` keeps U+202E | row 47a, the shared vectors | |
| M9 | `;` removed from the shell-syntax set | rows 13a, 13h | |
| M10 | JSON depth limit off | row 51b | row 51 (invalid JSON, so `JSON.parse` refuses it anyway) |
| M11 | `input_reference` check off | row 25 | |
| M12 | any scheme accepted by `urlLaunch` | rows 20e1, 20e2 | |
| M13 | `failureLine` planted in `pasteServer.ts`; a code echoed inside an `ADD_LINES` string | the import guard; the "answers a line for every code" test | |

## Table

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | Plain value after `docker -e` in a JSON paste passes both layers; four sentences claim otherwise | Verification | **Yes** |
| 2 | Token-shaped server name accepted; three documents say refused; canary masks it | Verification | **Yes** |
| 3 | `ipc.md` 69 "not_found only" is false for a copy source; copy success path untested | Verification | **Yes** |
| 4 | `url_has_query` line false for an `@` in the path | Verification | **Yes** |
| 5 | Input references, editor variables, shell syntax: TypeScript only | Verification | No |
| 6 | Empty command passes `check` | Verification | No |
| 7 | "Writes nothing" for the verdict guarded only through the target file | Verification | No |
| 8 | `check_entry` runs before the caps | Simplicity | No |
| 9 | `ipc.md` omits the login shell; `read_body` unbounded | Verification | No |
| 10 | Strings: one wrong, one loose, sign-off list | Verification | No |
| 11 | No per-kind count capture | Verification | No |
| 12 | `main` moved (conflicts), floors, stale plan rows, a miscount, `git ls-files` hook | Surgical / Verification | No |

Repeat offenders for the release gate: a claim in `invariants.md`, `ipc.md` or a comment that outruns its code (findings 1 to 4, and the same shape as `verification.md`'s "an assertion of absence is decoration when its input cannot occur": the name canary could not exercise a token-shaped name).

# Diff gate re-check: the Add server A1 fixes (`k97/addserver-a1`)

- **Artifact:** the 19 fix commits `58e9fc4a` to `bd95e404` on `k97/addserver-a1` (`git diff e1389c71 bd95e404`: 14 files, +646/-43), read as their own diffs, plus the branch tip they sit under. Pinned at `bef3ada835d4a724b25b1b34f30cbeb4b1fe40e3` (the merge of `main` at `8b9042ff`; it is complete, not in progress, and README and `ipc.md` were already resolved there: entry 69 still follows 68, `readme-sync` passes).
- **Reviewer path:** independent. A fresh session that did not write the code and is not the first reviewer. No subagent. It changed no branch code; every plant ran in `/tmp/a1-probe` and was reverted by inverse edit (`git diff` empty, then `git status` shows only my three probe files).
- **First review:** `git show k97/a1-review:docs/reviews/2026-12-01-dev-k97-addserver-a1.md`, findings 1 to 12, verdict Trim first.
- **Not run (by instruction):** the dev app, Vite, any `#[ignore]` test, `claude`/`codex`/`gemini`, `gh`; `.env.local` not read (the scratch worktree has none); no engine config touched; the store was opened `-readonly`. The red commits were not rebuilt one by one: the author's red-first claim is unverified, but plants B, C and D below show each fix's test turning red when the fix is taken out.

## Verdict: **Trim first**

Eleven of the twelve findings are closed or closed in substance, and the new tests are real (every plant turned red). One is only half closed, and it is the one that matters: finding 1, the docker `-e NAME=value`. The judge now refuses the four common spellings, but it stops reading at the first word that is not a flag, and its list of value-taking flags is short, so one extra flag in front (`--cap-add SYS_ADMIN`, `--security-opt …`, `--device …`, `-h host`) lets a plain `-e A=value` through the parser and the judge, across IPC and into the config. The documents now say "a `NAME=value` after docker's or podman's `-e` or `--env` (whatever the value)" is refused, and the code comment explains a case it does not handle. That is the same shape as the first review's blockers: a sentence the code does not make true, on a path that carries a secret. Everything else below is non-blocking.

## Gate results (branch tip in `/tmp/a1-recheck`, own command each, 1-minute load from `uptime`)

| Gate | Result | Load start → end |
|---|---|---|
| `cargo test --no-fail-fast` (from `src-tauri/`), first run, cold build | **exit 101**: 2190 passed, 4 failed, 30 ignored. `engine_stream_tests` (2: `the_tail_printed_after_sigint_is_delivered`, `cancel_sends_sigint_then_kills_a_child_that_ignores_it`) and `ipc_boundary_tests` (2: `engine_status_never_carries_an_email_or_key_fragment`, `…_stderr_text_beyond_the_state`, "the fakes did not run"). All four spawn engine-status child fakes; nothing in the diff touches `engine_status`. | 26.8 → 49.7 (a peer was running its own cargo) |
| `cargo test --test ipc_boundary_tests`, alone | exit 0, 14 passed, 1 ignored | 45.0 |
| `cargo test --test engine_stream_tests`, alone | exit 0, 15 passed | 45.0 → 42.3 |
| `cargo test --no-fail-fast`, full rerun | **exit 0**, 100 result lines, 2194 passed, 0 failed, 30 ignored | 39.9 → 26.6 |
| `npx vitest run`, first run (cargo still running) | **exit 1**: 2 failed, 3114 passed of 3116 (289 files). `icon_rail.test.tsx` "Design system: a dev-build entry beside Settings that opens the page whole" and `window_chrome_sheet.test.tsx` "design: the sheet leads with the corner when the source list is collapsed…" | 71.7 → 82.1 |
| the two files, alone | exit 0, 37 passed | 77.1 → 72.2 |
| `npx vitest run`, full rerun | **exit 1**, the same two tests | 27.1 → 53.8 |
| `npx vitest run` on `main` (`8b9042ff`, a clean worktree) | **exit 1**, the same two tests, 2970 passed of 2972 | 49.6 → 68.9 |
| `bunx tsc --noEmit` | **exit 0** | 72.2 → 64.0 |
| `gitleaks detect --source .` | **exit 0**, no leaks, 2588 commits | 64.0 → 65.3 |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | **exit 0**, no leaks | 60.9 → 56.6 |

The vitest suite is **not green**: two Design system page tests fail in the full run, twice here and once on `main` at `8b9042ff`, and pass alone. They fail identically without this branch, so I do not count them against it, but I do not count the suite as a pass either. Both are Design system page tests; a settled-machine run is owed. The four cargo failures are load-only (alone and on the full rerun they pass). `tsc` and the two `gitleaks` runs ran while cargo was still running on the same tree.

Per-kind counts (read-only, `shared-asset-machinery.md`), taken at 19:5x, store mtime 19:54:

| category | scope | now | first review |
|---|---|---|---|
| rule | global / project | 3 / 19 | 3 / 19 |
| skill | global / project | 600 / 218 | 600 / 218 |
| subagent | global / project | 302 / 4 | 302 / 4 |
| tool | global / project | **81** / 2 | 80 / 2 |

Tool global moved by one. The fix commits touch no `scanner.rs`, `agents.rs`, `registry.rs`, `annotations.rs`; their production files are `findings.rs`, `switch/entry.rs`, `switch/ops.rs` only, so a peer's scan or a real config change is the cause, not this diff. The author's before/after capture is not in the tree or the commit messages, and the plan schedules the proof "before A1's first commit and after A3's last" (section 8), so none is owed yet; finding 11 is closed as "nothing in the diff can move a count", compared with the first review's capture, not with the author's.

## The twelve findings

| # | First review | Status | Evidence |
|---|---|---|---|
| 1 | docker `-e NAME=value` in a JSON or CLI-JSON paste | **changed, half closed (blocking, see R1)** | `3668b9d9` (`findings::container_env_literal`, called from `launch_is_secret` and `launch_secrets`), `6469660d` (`dockerEnv` in `readEntry`), tests `58e9fc4a`/`b3be6230`. Plants C and D red. Open forms below. |
| 2 | credential-shaped valid name | **closed** (with notes R4) | `de5096d7` `server_name` calls `matches_value_pattern`; test `c4f77c80` uses a valid name (`ghp_` + 36 `q`) and fails on the field `name` for all four engines and on the write. Plant B red in 3 tests. |
| 3 | `ipc.md` 69 "`not_found` only" | **closed** | `234ec9f4`; both directions pinned in `658e2b0c` (plain literal source gives a verdict and the write agrees; secret literal source is `Err(SecretInEntry)`, same as `add_copying`). Both directions checked: every listed `Err` code is reachable from `copy_source`, and nothing unlisted is (`entry_of` gives `NotFound`, `Unparseable`, `ReadOnly` only; `split` gives `UnsupportedHost`, `LaunchMismatch`, `VarRefused`; `read_launch` the secret, URL and input codes). |
| 4 | `url_has_query` line | **closed** | `471a0534`; "has a query, a fragment or an @ that Hanger would cut" is true of `sanitise_url` (`https://host.example/@scope/x` earns it); `addLines.test.ts` pins `query`, `fragment`, `@` and no "ends in". Sign-off owed (below). |
| 5 | `${input:…}` TypeScript only | **closed, with `shell_syntax` and `editor_variable` kept TypeScript-only** | `cf9222f4` `check_fields` refuses `${input:id}` in command, args and URL on field `launch`; `${input:-x}` is not a reference; tests `8d7c2f29` and the gate test. The TS-only limit for `shell_syntax` and `editor_variable` is said plainly in the plan (`e7f18089`, "a courtesy, not a boundary; the `Runs` row is the person's consent"). It is **not** said in `ipc.md` (R7). |
| 6 | empty command | **closed** | `cf9222f4`: a command that is empty or whitespace after `trim` is `launch_mismatch` on `launch`; a URL that does not parse already was. `an_input_reference_and_an_empty_command_stop_at_the_judge_and_the_writer` checks all four engines and `add_for`. |
| 7 | "writes nothing" guarded indirectly | **closed, with a limit** | `574b6994` snapshots the whole bench root (bytes and folders) around `check_for_add` for ten engine/scope/file cells. Plants A (a stray file in the home) and A2 (a file in the backups folder) both turn `a_verdict_writes_nothing_anywhere` red and nothing else. A write outside the bench root is not seen. |
| 8 | `check_entry` before the caps | **closed** | `970f6dc1`: findings are empty when a field is `input_too_large`; `an_entry_over_a_cap_is_not_read_for_findings` pins both sides; `ipc.md` says "none for an entry that is over a size cap". |
| 9 | `ipc.md` login shell and unbounded read | **closed** | `ipc.md` 69 now says the path lookup "may start the person's login shell to learn `PATH` (once it answers; asked again if it does not, with a time limit)" and "a target file is read whole". Both true of `search_path`/`cached_shell_path` (`resolve.rs`) and `read_body`. |
| 10 | strings and sign-off | **changed** | `url_has_query` and `unparseable` (both scopes) reworded and pinned. A residual in R6. The sign-off list moved into the plan's status paragraph (`e7f18089`). |
| 11 | no per-kind counts | **closed as stated above** | no count code in the diff; my capture; one tool row differs from the first review's, attributable to a peer. |
| 12 | merge state, floors, stale rows, miscount | **closed** | the merge is done at `bef3ada8`; the floors are the real numbers: 116 rows, 72 `expect` rows (Rust and TS), 3 generated rows (pinned with `toBe(3)`), 35 name vectors (I counted: 116 / 72 / 3 / 35). Plan rows 27 and 46 are annotated stale. The `git ls-files` fsmonitor note was pre-existing and not touched. |

## Findings, ranked

### Blocking

**R1. A plain `-e NAME=value` still passes the parser and the judge when any flag the code does not know sits before it. Documents and a code comment say otherwise.**
File: `src-tauri/src/mcp/findings.rs:200-229` (`CONTAINER_VALUE_FLAGS`, `container_env_literal`), `src/utils/pasteServer.ts:210-214, 522-552` (`DOCKER_VALUE_FLAGS`, `dockerEnv`), `.claude/rules/invariants.md` (the pasted-entry paragraph), `docs/ipc.md` entry 69.
Lens: Verification (and a security gap, the same one as first finding 1).
Why: both layers stop reading at the first word that is not a flag, and a flag that takes a value but is not in their short list leaves its value looking like the image. I ran the forms through `refuse_launch` (the judge) and `parsePaste`:

| form (command `docker` unless stated) | Rust judge | TypeScript parser |
|---|---|---|
| `run -e A=v img`, `--env A=v`, `--env=A=v`, `-eA=v` | refused `secret_in_entry` | value dropped, `A` kept as a variable |
| repeated `-e`, mixed case `DOCKER`, `C:\bin\Docker.exe`, `podman` | refused | dropped |
| `-e A` (no value), `-e A=`, `-e A=${B}`, `-e A=${env:B}` | ok (legitimate pass-through kept) | kept (`A=` and `${B}` become variable refs; the empty value is reported as dropped; `${env:B}` run: `{key:A,var:B}`) |
| `--env=GITHUB_TOKEN` (a legitimate name-only pass-through whose name holds a secret word) | **refused `secret_in_entry`**, by the older `redact_launch` `--flag=word` rule (`-e GITHUB_TOKEN` is ok) | kept as `--env=GITHUB_TOKEN`, name `GITHUB_TOKEN` as a variable: a false refusal and a disagreement, fails safe, predates this diff |
| `-e` as the last argument | ok | untouched |
| **`run --cap-add NET_ADMIN -e A=plainv img`** | **ok** | **value kept in `args`, `dropped: []`**, in a JSON entry, a command line and a CLI line |
| **`run --security-opt no-new-privileges -e …`, `--device /dev/x -e …`** | **ok** | **kept** (both run) |
| **`run -h myhost -e A=plainv img`** | **ok** (`-h` is in the TS table, not the Rust one) | dropped (run) |
| `run -ie A=plainv img` (combined short flags) | ok | kept |
| `container run -e A=v`, `--context x run -e A=v`, `compose run -e A=v` | **ok** (`container_env_literal` returns false) | dropped (it finds `run` anywhere; run for all three) |
| `-H host run -e A=v` | refused, but by `redact_launch`'s `-H` header rule: `container_env_literal` itself returns false | dropped |
| `nerdctl` `run -e A=v` (`finch` too, Rust only) | ok | kept |
| `exec -e A=v c sh` | refused (`exec` is the subcommand and `-e` is read) | **kept**: a disagreement, the judge wins |
| `-e=A=v` | refused | mis-rewritten: the value goes, the entry gets `env: [{key:"",var:""}]` and `args` become `-e img` (fails safe; `key_refused` follows) |

The first review's scenario was `{"command":"docker","args":["run","-i","-e","POSTGRES_PASSWORD=hunter2plain","img"]}`. Add `"--cap-add","SYS_ADMIN"` before `-e` and it crosses IPC, passes `check` and `plan_add`, and is written. The shortcut comment says "`docker -H host run ...` reads `host` as the subcommand and the flags after it are still scanned"; that is false (`container_env_literal("docker", ["-H","host","run","-e","A=plainv","img"])` is `false`: the scan meets `run`, which does not start with `-`, and returns). `invariants.md` and `ipc.md` entry 69 say "a `NAME=value` after docker's or podman's `-e` or `--env` (whatever the value)" is refused and that the value "never leaves the webview", and the new test comment says the same. Ruling 4 accepted that a non-credential-shaped argument may pass; it did not accept this one, and the sentence "A secret that is not credential-shaped and sits in some other argument is not found" does not cover an argument that follows `-e`.
Suggested action: make the judge stop guessing the image. The simplest correct rule is to read **every** `-e`/`--env` pair (and `--env=`, `-eX=`) anywhere in a `docker` or `podman` launch and refuse a literal, accepting the rare false refusal after the image (`docker run img sh -e`); read the subcommand as "any word" rather than "the first word"; add `nerdctl` and `finch` or say the list is two names. Keep one flag table, or add a shared fixture of docker layouts that both the parser test and the Rust test read, as the name vectors are. Then either way fix the comment and the two documents to say what the rule reads. Rows for `--cap-add X -e A=v`, `container run`, `-h host -e A=v` go into `paste_cases.json` first (red).

### Non-blocking

**R2. A copy source with a docker `-e NAME=value` is now an `Err`, and nothing says so.**
File: `src-tauri/src/mcp/switch/entry.rs:484` (`read_launch` → `refuse_launch`), `ops.rs:1863` (`copy_source`).
Lens: Verification / Surgical (blast radius).
Why: `container_env_literal` is inside `launch_is_secret`, which `read_launch` calls for every entry that is read from an engine's file. I ran `from_entry` and `literals_of` on `{"command":"docker","args":["run","-i","--rm","-e","LOG_LEVEL=debug","img"]}`: both `Err(SecretInEntry)`; the same with `-e LOG_LEVEL` (bare) is `Ok`. So copying, filling the form from, or proposing from an existing docker server with a plain `-e` is refused with "These settings include what looks like a secret". That fits "a literal env value never crosses", but neither the commit message (`3668b9d9`) nor `ipc.md` entry 69's `secret_in_entry` description ("a secret literal in the source, a credential-shaped key or a credential in its launch") names it, and `LOG_LEVEL=debug` is not a credential. The person cannot fix it in the card.
Suggested action: add one sentence to the `Err` list in entry 69, and decide whether a copy should refuse an uncredentialed `-e` value or carry it as a literal the way `literals_of` carries env values.

**R3. Two copies of the docker flag table already differ, and the Rust one has no fixture beside it.**
File: `findings.rs:192-196` (26 flags) against `pasteServer.ts:210-214` (28 flags, adds `-h`; Rust has `--hostname` but not `-h`).
Lens: Simplicity.
Why: the first review praised the shared name vectors; this table is the same kind of rule held in two languages with nothing making them agree, and they disagree today (R1, `-h`). Suggested action: as in R1.

**R4. Name rule: what it refuses, what it does not, and one false positive.**
File: `src-tauri/src/mcp/switch/entry.rs:194-205` (`server_name`), `findings.rs:48-56` (`VALUE_PATTERNS`).
Lens: Verification.
Why: I ran each name through `entry::check` (Rust) and `suggestName` (TypeScript):

| name | `add_name_refused` | `check` | `suggestName` |
|---|---|---|---|
| `ghp_` + 24 lowercase; `github_pat_…`; `sk-` + 30; `glpat-…`; `xoxb-…`; `server-ghp_…` | false | **`SecretInEntry`** (field `name`) | returned unchanged |
| `AKIA` + 16 uppercase | **true** (uppercase) | `NameRefused` | lowercased to `akia…`, which then **passes** (the detector's `AKIA[0-9A-Z]{16}` is case-sensitive) |
| 40 hex characters | false | ok (no detector for it) | unchanged |
| `context-7`, `github`, `postgres-mcp`, `playwright-mcp-v2-server`, `a1b2c3d4e5f6a7b8c9d0e1f2`, `risk-assessment-tool`, `ghp_notes`, `xoxb-bot`, `github_pat_tool` | false | ok | unchanged |
| **`sk-learn-docs`, `sk-mcp-server`, `my-sk-tool-server`** | false | **`SecretInEntry`** (false positive) | unchanged |

The TypeScript side applies no credential rule to a name by design (the judge has the last word), so a pasted JSON key `ghp_…` is suggested as the name and Add is not disabled before the check answers. The false positive comes from `api-key-sk` (`\bsk-[A-Za-z0-9][A-Za-z0-9_-]{8,}\b`) and hits any name that starts with, or has a `-` before, `sk-` and then nine more characters. The line that field would show, if A3 draws the code's own line, is `secret_in_entry`'s "These settings include what looks like a secret … Move the secret into a shell variable", which does not fit a name; the plan's own field line ("looks like a secret, not a variable name") speaks of a variable, not a server name. A3 owes a field line for a token-shaped server name. A 40-hex name is accepted and the AKIA case is lowercased past its detector; neither is a regression (the detector has no such shapes), but "token-shaped names" in three documents means "the detector's shapes".

**R5. Forced and corrected test edits went into the fix commits, not their own.**
Lens: Verification (`verification.md`, "any edit to a test … forced by another change is reported … and committed separately").
- `3668b9d9` edits the red test it fixes: `--env=GITHUB_TOKEN` becomes `--env=LOG_LEVEL` in the "carries no value" list (the older `redact_launch` rule refuses a `--flag=word` holding "token"), and adds the after-the-image case. Cause named in the body. Not a weakening: the case moved to a name the new rule is about, and the old rule still refuses the original (the comment says so).
- `6469660d` fixes fixture row `11d` (`KEEP=` became `KEEP=${KEEP_IT}`; the shell had eaten the reference when the row was generated, so the red row did not test a reference). Cause named. Not a weakening.
- `cf9222f4` changes row `33b`'s Rust answer from `launch_mismatch` to `name_refused` (an empty command also gives an empty name, and `check` names the name first). The row no longer pins `launch_mismatch` in the shared fixture; the Rust test `an_input_reference_and_an_empty_command_are_refused_on_the_launch` and the gate test pin it on a valid name. Cause named. Coverage moved, not lost.
- `58e9fc4a` replaces the pinned test `a_docker_env_flag_with_a_plain_value_passes_the_launch_check`, whose own comment said "a change that closes this fails here"; that is the intended end of a pin, in the red commit.
- `bd95e404` (floors 116/72/3/35) is its own commit; each floor equals the real count. `>=` floors need a bump with every added row; that is the cost of the rule, not a weakening.
Rows `11d` and `33b` were both born in this cycle's red commits (`b3be6230`, `8d7c2f29`), so these edits correct tests that had no green life; the only pre-existing controls touched (the pinned docker test in `58e9fc4a`, and the floors in `bd95e404`) each sit in their own commit with the cause named. That is not a breach of the separate-commit rule, only a looser reading of it. One more thing about `33b`: pre-fix `check` already answered `name_refused` for an empty name, so after the expectation edit the row is green on both trees and no longer exercises finding 6; the Rust tests carry that finding. None of these weakens a control.

**R6. `unparseable` still names the target engine's file when the unreadable file is a copy source's.**
File: `ops.rs:1860` (`copy_source` reads the source's file), `src/utils/switchCopy.ts` (`ADD_LINES.unparseable`).
Lens: Verification (`ui-copy.md`).
Why: a copy whose source file cannot be read answers `Err(Unparseable)`; if A3 renders that with `ADD_LINES.unparseable` and the target engine's name (it does not exist yet), the line says "Hanger couldn't read {engine}'s config" of the wrong file. The reword fixed the permission-error case the first review named; this one is the same family. Suggested action: sign-off time, or `names` carries the source engine.

**R7. `ipc.md` does not say that `shell_syntax` and `editor_variable` are TypeScript-only.**
File: `docs/ipc.md` entry 69.
Lens: Verification.
Why: the plan says it plainly (`e7f18089`); entry 69 lists what the judge refuses and is silent on what only the reader refuses. A reader of the IPC contract learns that `npx x; rm -rf ~` is not refused only by reading the plan. Not a false claim, so not blocking. Suggested action: one sentence in entry 69.

**R8. A plain `-e A=$B` and the `exec` form disagree between the layers.**
Why: TypeScript reads `A=$B` as a reference to `B` (`{key:"A",var:"B"}`) while docker, which does no expansion, would pass the literal text `$B`; Rust refuses `A=$B` (not a braced reference). `exec -e A=v` is kept by TypeScript and refused by Rust. Both fail safe (the judge wins). Noted for A3's field lines.

### Answers to the probe questions

- **Is any name or value echoed?** No. The new finding is `key: "arg"`, `pattern: "container-env-value"` (fixed strings); `a_docker_env_literal_is_refused_and_never_echoed` asserts neither canary is in the serialised reply; `ADD_LINES.secret_in_entry` interpolates nothing; plant D reddened the three TypeScript canary positions. The reading keeps the variable's name in `dropped` (`env_value: NAME`), a name and never a value.
- **Do the layers read the same file and skip nothing?** Yes. `paste_cases.json` is read by `pasteServer.test.ts` (all 116 rows through `parsePaste`) and `include_str!`'d by `mcp_paste_cases_tests.rs`, which judges all 72 rows that carry an `expect` (it `continue`s only on the 44 refusal rows, and a second test asserts each row has a refusal or a reading, never both or neither). So no Rust assertion covers a refused paste, by design. The two halves can disagree only on a layout the fixture has no row for; R1 is that.
- **Does the judge refuse a legitimate `-e NAME`?** No (`-e NAME`, `-e A=`, `-e A=${B}`, `-e A=${env:B}` are ok), and the parser keeps it. The one legitimate form it refuses is `--env=<secret-word name>`, above.

### Strings changed by the fixes, and sign-off

| string | changed by | literally true of its emitter? | needs Karthik's sign-off |
|---|---|---|---|
| `ADD_LINES.url_has_query` ("This URL has a query, a fragment or an @ that Hanger would cut, and any of them can hold a secret…") | `471a0534` | yes: `launch_is_secret` answers `UrlQuery` when `sanitise_url(u) != u`, and `sanitise_url` cuts at a query, a fragment and an `@` | yes (new claim about the person's URL), listed in the plan's status |
| `ADD_LINES.unparseable`, user scope ("couldn't read {engine}'s config, or couldn't make sense of it. Check the file's permissions and contents…") | `471a0534` | yes for the target file's read failure and parse failure; see R6 for a copy source | yes |
| `ADD_LINES.unparseable`, repository scope ("…settings file in this repository…") | `471a0534` | same | yes |

The earlier list still stands: `no_entry_write` (both scopes), `url_unconfirmed`, `refs_unconfirmed`, `needs_trust`, `read_only`, `already_there`, `not_undoable`, `would_not_come_back`. The commit says the reword had a humanizer pass; I cannot verify that from the tree. No new labels in A1.

## Mutation results (scratch worktree `/tmp/a1-probe`, none on the branch, each reverted by inverse edit)

| # | Plant | Red | Stayed green |
|---|---|---|---|
| A | `check_for_add` writes `<home>/.stray-plant` | `a_verdict_writes_nothing_anywhere` ("changed [home/.stray-plant]") | the other 17 `mcp_add_gate_tests` |
| A2 | `check_for_add` writes `<backups>/stray-plant` | the same test ("changed [data, data/switch, data/switch/backups, …/stray-plant]") | the other 17 |
| B | `server_name` no longer judges credential shape | `a_valid_name_shaped_like_a_credential_is_refused_and_not_echoed`, `a_name_shaped_like_a_credential_is_refused_though_the_rule_allows_it`, `the_judge_answers_each_server_the_parser_is_expected_to_make` | |
| C | `container_env_literal` removed from `launch_is_secret` | `a_docker_env_literal_is_refused_and_never_echoed`, `a_docker_env_flag_with_a_literal_value_is_refused` | `mcp_paste_cases_tests` (its rows hold the name-only `-e A`, so a value passing the judge is invisible there) |
| D | `dockerEnv` removed from `readEntry` (TypeScript) | rows `11b`, `11c`, `11d`, and the three new canary positions | |
| not planted | a write outside the bench root | | cannot be seen by `tree(&b.root)` |

Plant C's survivor is expected, not a gap: the shared rows pin what the parser emits, and the judge's half is pinned in `mcp_entry_tests.rs`. The one thing no plant can reach is R1: the rows that would catch it do not exist (`paste_cases.json` has no docker row with a flag the table does not list, no `container run`, no `-h`).

## Table

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| R1 | A plain `-e NAME=value` passes both layers after an unlisted flag, `container run`, `-h`, `-ie`; the comment and two documents claim otherwise | Verification | **Yes** |
| R2 | A copy source with a plain docker `-e` is now an `Err`; undisclosed | Verification | No |
| R3 | Two docker flag tables, already different, no shared fixture | Simplicity | No |
| R4 | `sk-` names are false positives; 40-hex and lowercased AKIA are not caught; the line does not fit a name | Verification | No |
| R5 | Corrected and forced test edits sit inside fix commits (named, none weakens a control) | Verification | No |
| R6 | `unparseable` names the target engine for a copy source's file | Verification | No |
| R7 | `ipc.md` silent on the TypeScript-only checks | Verification | No |
| R8 | `A=$B` and `exec -e` disagree between the layers (fail safe) | Verification | No |

Repeat offender for the release gate: a sentence in `invariants.md`, `ipc.md` or a code comment that outruns the rule it describes (first review findings 1 to 4; here R1 and its comment). The remedy that worked for the name rule, a shared fixture both languages read, has not been applied to the docker flag table.

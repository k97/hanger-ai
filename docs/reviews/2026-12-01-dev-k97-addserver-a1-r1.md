# Diff gate, R1 check: the docker `-e` fix of Add server A1 (`k97/addserver-a1`)

- **Artifact:** the six fix commits after `bef3ada8` (`c329fb34` red tests, `fb95bf67` judge, `54eb5902` reader, `82272aa5` ipc.md and the reader header, `597fd9f1` invariants.md, `66672096` plan notes; `git log --oneline bef3ada8..k97/addserver-a1` also lists the merge `cb92d008` of `main`, which brings agent work that is not in scope), against finding R1 of `git show k97/a1-recheck:docs/reviews/2026-12-01-dev-k97-addserver-a1-recheck.md`. Pinned at `cb92d008eabf75bec94fceeeaab84dc08c5a52a7`.
- **Reviewer path:** independent. A fresh session that did not write the code and is not either earlier reviewer. No subagent. It changed no branch code: every probe and plant ran in the detached scratch worktree `/tmp/a1-r1` and was reverted by inverse edit (`git diff` empty afterwards; one inverse edit swallowed a newline and was fixed the same way, then `git status` showed only my two probe files).
- **Not run (by instruction):** the dev app, Vite, `#[ignore]` tests, `claude`/`codex`/`gemini`, `gh`, any docker command; `.env.local` not read (the scratch tree has none).

## Verdict: **Ship**

R1 is closed. The claim holds as worded: a plain `NAME=value` after `-e` or `--env` in a docker, podman, nerdctl or finch launch is refused by the Rust judge and dropped by the TypeScript reader in every layout I tried, and the two layers read one fixture. I wrote 113 layouts of my own on top of the fixture's 37 and found no layout of those four commands in which the value survives the reader and the judge passes it. Everything below is non-blocking.

## Gate results (tip, scratch worktree `/tmp/a1-r1`, each its own command, 1-minute load from `uptime`)

| Gate | Result | Load start → end |
|---|---|---|
| `cargo test --no-fail-fast` (from `src-tauri/`), first run, cold build | **exit 101**: 2205 passed, 3 failed, 31 ignored. `agent_run_tests` (1: `a_cancel_between_the_prose_and_the_call_leaves_no_answered_and_drops_the_pending_text`) and `engine_stream_tests` (2: `the_tail_printed_after_sigint_is_delivered`, `cancel_sends_sigint_then_kills_a_child_that_ignores_it`). None is in or near the diff; the build ran while the 1-minute load went 20 → 75 | 20.5 → 75.4 (peak) → 7.9 |
| `cargo test --test agent_run_tests --test engine_stream_tests`, alone | both result lines `ok` (81 passed; 15 passed). The exit code was lost to a pipe through `grep`; the full rerun below covers it | 7.2 → 6.7 |
| `cargo test --no-fail-fast`, full rerun | **exit 0**, 100 result lines, 2208 passed, 0 failed, 31 ignored | 6.9 → 15.3 |
| `npx vitest run` | **exit 0**, 289 files, 3154 tests passed | 15.0 → 29.7 |
| `bunx tsc --noEmit` (`~/.bun/bin/bunx`, TypeScript 5.6.3) | **exit 0** | 27.9 → 26.1 |
| `gitleaks detect --source .` | **exit 0**, no leaks, 2607 commits | 26.1 → 23.2 |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | **exit 0**, no leaks | 21.5 → 20.2 |

The first cargo run is a load-only red (the three tests pass alone and on the settled rerun) and is reported as such, not rounded up. Per-kind counts were not captured: the diff touches `findings.rs` (launch refusal only) and `pasteServer.ts`, and no scanner, agent-config or registry code, so none of the shared asset machinery moves; the plan schedules that proof after A3.

## The claim, attacked

I wrote 113 layouts (a generator of mine, scratch, not kept) and ran each through `findings::container_env_literal`, `entry::refuse_launch`, `entry::check` and `ops::check_entry` (a scratch Rust test) and through `parsePaste` in three input shapes: a JSON entry, a shell command line, and a `claude mcp add n -- …` CLI line (a scratch Vitest). The value in each is `Zq9plainvalue` (not credential-shaped), the name `MYVAR`. Result of the 113: 68 refused by `container_env_literal` (and 69 by `refuse_launch`, the extra one being `--env=GITHUB_TOKEN`, refused by the older `redact_launch` rule); for each of those 68 the reader dropped the value in all three shapes and none kept a marker; for the remaining 45, see "Still passes".

| Group | Layouts | Judge | Reader (JSON, line, CLI) |
|---|---|---|---|
| value flags before `-e`: `--cap-add SYS_ADMIN`, `--cap-drop`, `--security-opt=…`, `--device`, `-v`, `-p`, `--network`, `--name`, `-u`, `-w`, `--entrypoint`, `--platform`, `-l`, `--add-host`, `--ulimit`, `--mount`, `--shm-size`, `--memory-swap`, `--env-file x`, `--env-file=x`, a nine-flag stack | 21 | all refused | all dropped, all three shapes |
| `-e` after the image: `img --env v`, `img --env=v`, `img node -e …`, `img --env=MODE=prod`, `img -e https://…?a=b` | 5 | refused | dropped |
| spellings: `-it -e`, `-ite`, `-PieA=v`, `--env=A=a=b=c`, `-e A=a=b=c`, repeated `-e`, name then literal, literal then name, `-e =v`, lowercase name, `-e --env=A=v` | 10 | refused | dropped |
| values: spaces, double and single quotes, a URL with `user:pw@` and a plain URL, `$OTHER`, `${OTHER:-fallback}`, `pre${OTHER}`, ` ${OTHER}`, `API_KEY=…` | 10 | refused | dropped (`$OTHER` and ` ${OTHER}` become references to `OTHER`, as the reader's `refOf` says) |
| subcommand first: `-H h run`, `--host=h run`, `--context c run`, `--tls -H h run`, `compose run`, `compose -f x run`, `compose exec`, `exec`, `exec -i`, `container run`, `create`, `run -a stdin`, `podman pod create --env`, `nerdctl compose run`, `finch run` | 15 | all refused | all dropped |
| command spelling: `docker.exe`, `DOCKER.EXE`, `C:\Program Files\Docker\Docker\resources\bin\docker.exe`, `/usr/local/bin/DOCKER`, `/opt/homebrew/bin/podman`, `nerdctl.exe`, `/usr/local/bin/finch` | 7 | all refused | all dropped |
| must pass: `-e A`, `-e A=`, `-e A=${B}`, `${env:B}`, `${B:-}`, `-e GITHUB_TOKEN`, `-e GITHUB_TOKEN=${GITHUB_TOKEN}`, `node -e x=1`, `python3 -e`, `--env-file ./secrets.env` alone, `img -e` last, `-env`, `--rm -i` | 14 | all pass | kept (references keep their variable, empty value reported dropped) |

**Does each layer agree?** Refused rows: the reader dropped the value in all three shapes (113 rows; the three shapes differ on one row only, `cmd-is-whole-line`, below). A value never reaches the judge from the reader in these four commands, and the judge refuses the value if it does arrive (a copy source, a hand-built entry).

**Legitimate pass-through wrongly refused?** `-e A`, `-e A=`, `-e A=${B}`, `-e A=${env:B}`, `-e A=${B:-}`, `-e GITHUB_TOKEN`, `-e GITHUB_TOKEN=${GITHUB_TOKEN}` all pass the judge. One is refused: `--env=GITHUB_TOKEN` (a name with a secret word in the `--flag=word` form), by the older `redact_launch` rule, as the re-check already recorded (R1 table). It is unchanged by this diff and fails safe. `-e A=${B:-fallback}` and `-e A=$B` are refused by the judge if sent raw and become references through the reader, which is the pipeline the design intends.

**Echo.** None. Across all 113 layouts no judge result, `EntryError` Debug string or `check_entry` finding contains the name `MYVAR` or the value. `EntryError` is a `Copy` enum with no text; the finding for a refused docker launch is `{"check":"plaintext_secret","key":"arg","pattern":"container-env-value"}`, a fixed string, and is `[]` for a pass-through. The reader keeps a variable's name in `env` and in `dropped` (`env_value:MYVAR`), by design, and never a value.

## Still passes (and what the code does)

Everything below is outside the four commands the claim names, or is not an env flag; the comment, `invariants.md` and `ipc.md` entry 69 all scope the rule to "a docker, podman, nerdctl or finch launch", so none of it falsifies a sentence.

| Layout | Judge | Reader | Note |
|---|---|---|---|
| `bash -c "docker run -e A=v img"`, `sh -c …` | passes | value kept (in the string argument) | the judge reads the command's own words only. A string argument is not parsed; ruling 4 ("a secret that is not credential-shaped and sits in some other argument is not found") covers it |
| `docker run img sh -c "docker run -e A=v x"`, `--entrypoint sh img -c "…-e A=v"`, `sh -c "export A=v; srv"` | passes | kept | the same |
| `npx -y some-wrapper docker run -e A=v img` | passes | kept | `npx` is the command; a wrapped launch is not read. A credential-shaped value in it is still found by the detector |
| `sudo docker run …`, `env docker run …`, `wsl docker …`, `ssh host docker …`, `orb docker …`, `lima nerdctl …`, `colima nerdctl …` | passes | kept | a wrapper is the command |
| `docker-compose run -e A=v svc`, `podman-compose run …`, `podman-remote run …` | passes | kept | not one of the four names. `docker-compose` and `podman-compose` are the realistic misses |
| `buildah run --env A=v`, `ctr run --env A=v`, `apptainer run --env A=v` | passes | kept | other runtimes |
| `kubectl run x --env=A=v` (and `--env A=v`), `helm install --set env.A=v` | passes | kept | **out of scope**: no `-e` or `--env` of a container launch the judge claims to read |
| `docker buildx build --build-arg A=v`, `docker run --label A=v` | passes | kept | not env flags |
| `docker run -ei A=v` | passes | kept | `-e` takes the value `i` and `A=v` is the image: not an env pair, so correct |
| `docker run img sh -e` | passes | untouched | no `=`, so no pair |
| `docker run -e --env A=v img`, `docker run -e -e A=v img` | passes | dropped (it does not take a flag as the pair, then reads the next `-e`) | the judge takes the word after `-e` as its pair even when it is a flag, as docker does, so `A=v` is the image there. Harmless; the layers differ and the reader over-drops |
| `docker.cmd run -e A=v` | **passes** | **dropped** (the reader strips `.cmd`; the judge strips only `.exe`) | the one place the layers differ on a command spelling: harmless from the form (the reader drops it first) and a nit for a copy source |
| command `"docker "` (trailing space), or a command that is the whole line `docker run -e A=v img` | passes | the whole-line command: dropped when sent as JSON, kept in the line and CLI shapes | an engine cannot spawn either; not a real launch |
| `--env-file ./secrets.env` | passes | untouched | a path, not a literal; the file is never read. By design |

## The false refusal after the image

`docker run img sh -e` passes (no `=`). `docker run … img node -e "const a=1"`, `… img --env=MODE=prod` and `… img -e https://x.example/db?a=b` are **refused** by the judge (`secret_in_entry`), and the reader does worse than refuse: it rewrites the image's own arguments. The JSON shape gives `args: [docker run img node -e "const a"]` with an env entry named `const a`; `--env=MODE=prod` becomes `--env=MODE` with `MODE` passed from the environment; the URL becomes `…db?a` with a variable named after the whole URL. The person sees a dropped chip ("a value was dropped for `const a`"), not that a flag of the server was changed.

Does that make a real MCP server impossible to add? No for the servers that are published as docker images in practice: they take the database URL, a path or a subcommand after the image, and put credentials before it with `-e NAME`, which this rule leaves alone. It makes **a server whose own command line is `-e K=V` or `--env=K=V` after the image** impossible to add through Hanger, and a person who hits it gets "These settings include what looks like a secret" for a value that is not one. The false refusal is the ruling the author recorded and the documents now say so; I record the two consequences it did not: the reader rewrites rather than refuses, and the line is the secret line. Both are A3's to answer (a field line, or a way to keep the argument), not this fix's.

## The shared fixture, and the controls

- `docker_env_cases.json` has 37 layouts: 24 refused, 13 passing (counted from the file; ids unique).
- **Read by both, and every row asserted.** `pasteServer.test.ts` runs `it.each(layouts)` through `parsePaste` and checks `out_args`, `env` and `dropped` per row; `mcp_paste_cases_tests.rs::the_judge_reads_every_env_flag_of_every_docker_layout` loops every row and asserts `container_env_literal == literal`, then `refuse_launch` is `Err(SecretInEntry)` for a refused row and `Ok(())` for a passing one. The reader does not assert `literal`, and the judge does not assert `out_args`; each side asserts its own half, by design.
- **Floors** equal the real counts on both sides (37 / 24 / 13: `>= 37`, `>= 24`, `>= 13`); the commit that moved them (`54eb5902`) names the numbers.
- **A missing row fails both.** I removed the `exec` row from the fixture: Vitest `is not emptied` failed (`expected 36 to be greater than or equal to 37`) and the Rust test panicked at `the table must not be emptied`. The fixture was restored from a copy; the tree is clean.
- **Coverage limit:** the fixture drives the reader through a JSON entry only. The command-line and CLI-line shapes are not in it, but all 113 of my layouts agreed across the three shapes (one exception above), so nothing is missed today; a future divergence in `readCommandLine` or `readCli` would not be caught by the table.

## Plants (scratch worktree, each reverted by inverse edit, then `git diff` empty)

| Plant | Where | Result |
|---|---|---|
| **M1** the judge stops at the second non-flag word again (a `seen_sub` flag, return `false` on the second bare word) | `findings.rs` `container_env_literal` | **red**: `mcp_paste_cases_tests` panics at `layout cap-add: the rule` (left `false`, right `true`), and `mcp_entry_tests::a_docker_env_flag_with_a_literal_value_is_refused` fails on the after-the-image assertion (left `Ok(())`, right `Err(SecretInEntry)`) |
| **M2a** drop `finch` from the Rust list | `findings.rs` | **red**: `layout cmd-finch: the rule`; `mcp_entry_tests` stays green (only the fixture pins `finch`) |
| **M2b** drop `finch` from the TypeScript list (`CONTAINER_COMMANDS`) | `pasteServer.ts` | **red**: `layout 'cmd-finch'`, `expected [ 'run', '-e', 'A=v', 'img' ] to deeply equal [ 'run', '-e', 'A', 'img' ]` |
| **M3** the reader keeps a value once `--cap-add` has been seen (`if (out.slice(0, i).includes("--cap-add")) continue;`) | `dockerEnv` | **red**: `layout 'cap-add'`, 1 failed of 175 |
| **M4** a row removed from the fixture | `docker_env_cases.json` | **red** on both sides (above) |

## Do the documents say what the rule does?

Yes, with two wording nits (N1 and N7). The `container_env_literal` comment ("the rule does not look for the subcommand or the image … `docker run img sh -e A=v` is refused: the rare false refusal") is true of the code and replaces the shortcut comment the re-check found false. `invariants.md` and `ipc.md` entry 69 now say "anywhere in a docker, podman, nerdctl or finch launch (every word is read, no image is looked for, so a flag after the image is read too)", which the 113 layouts bear out; the `Err` list of entry 69 now names the copy source with a literal `-e NAME=value` (re-check R2, answered). The `pasteServer.ts` header says the same of the reader.

## Findings, ranked

None block.

**N1. "whatever the value" is not true of the empty value or a reference.** File: `docs/ipc.md` entry 69 (twice: the judge sentence and the `Err` list), `.claude/rules/invariants.md` ("a `NAME=value` after an `-e` or `--env`"). Lens: Verification (`ui-copy.md`, copy true of the code). `-e A=`, `-e A=${B}`, `-e A=${env:B}` and `-e A=${B:-}` pass the judge and are in the fixture as passing rows. Suggested action: say "a literal `NAME=value` (not empty, not a reference)". Non-blocking: it predates the fix and the neighbouring clause says a pass-through stays.

**N2. The reader rewrites the image's own arguments after the image, and the judge's line for it is the secret line.** See "The false refusal after the image". Lens: Verification. Suggested action: A3's field line, or an exemption the person can see, in the plan; no change to this fix. It is the ruling's accepted cost; it is not in `ipc.md` that the reader changes the argument rather than only refusing it.

**N3. `docker.cmd` is read by the reader and not by the judge.** `pasteServer.ts` `baseName` strips `.cmd` where `container_env_literal` strips only `.exe`. Lens: Simplicity (two rules, one fixture, no row). Suggested action: one row in `docker_env_cases.json`, then align. Harmless from the form.

**N4. The fixture drives one input shape.** See above. Suggested action: one row's worth of a test that runs each layout through `readCommandLine` and `readCli` as well; not owed by R1.

**N5. Two wrapper layouts are the realistic misses.** `docker-compose` / `podman-compose` and `sudo docker` / `lima nerdctl` pass with the value kept. Not covered by any sentence, and not claimed. Worth one line in the plan's known limits next to the name check, so A3's copy does not promise more than four names.

**N6. Test hygiene of the red commit.** `c329fb34` changes `mcp_entry_tests.rs::a_docker_env_flag_with_a_literal_value_is_refused` (after the image: `Ok` becomes `Err`), a forced edit of an existing control, in the red commit with its cause in the body, not in the fix commit, so the separate-commit rule holds. `54eb5902` adds two fixture rows (`unknown-env-word`, `flag-then-flag`) and raises the floors in the fix commit, green from the start; they strengthen the table and the commit says so. I did not rebuild the red commits one by one: M1 and M3 above reproduce the old behaviour and go red, which is the same evidence for the two halves.

**N7. `entry::check` alone passes every docker literal; the refusal is in `refuse_new_launch`.** File: `.claude/rules/invariants.md` ("the judge (`check_new_server`, `entry::check`, `launch_is_secret`) refuses … a `NAME=value` after an `-e` or `--env`"). Lens: Verification. In my probe `entry::check` returned `Ok(())` for all 68 refused layouts: it judges the name, the env and header names and the caps, not the launch. The launch refusal is `entry::refuse_new_launch` → `refuse_launch` → `launch_is_secret`, called last in `ops::plan_add` (`ops.rs`, after `entry::check`, `literals_fit`, `entry::render` and the row's confirmations). I traced every way to a write on `k97/addserver-a1` (`git grep` of `refuse_new_launch`, `entry::render(` and `entry::check(`): `entry::check` and `entry::render` are called only from `plan_add`, and `plan_add` is called only from `check_for_add` (the `check_new_server` command), `write_new` (`add_mcp_server` through `add_copying`, `add_for`) and `dry_add` (and `dry_copy`); a copy source also passes `read_launch` → `refuse_launch` (`entry.rs`). So no path reaches a write without the refusal, and the sentence in `invariants.md` is true of the judge as a group and false of `entry::check` taken alone. Suggested action: name `refuse_new_launch` in that parenthesis. Non-blocking.

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| N1 | "whatever the value" is false for empty and references | Verification | no |
| N2 | after-image: reader rewrites the image's arguments; the line says "secret" | Verification | no |
| N3 | `.cmd` read by the reader, not the judge | Simplicity | no |
| N4 | fixture covers the JSON shape only | Verification | no |
| N5 | `docker-compose`, `sudo docker`, `lima nerdctl` pass | Verification | no |
| N6 | forced and added test edits sit in the red and fix commits, named | Verification | no |
| N7 | `entry::check` alone passes docker literals; the refusal is `refuse_new_launch`, which every add path calls | Verification | no |

**Repeat offenders for the hygiene pass:** a documented rule that outruns its code by one clause ("whatever the value", "writes nothing", "`not_found` only") has now come up in three reviews of this branch; the fix each time was to run the sentence against a table of layouts.

The 113 layouts are enumerated by group in the table under "The claim, attacked" and under "Still passes"; the probe files (a layout generator and the two scratch tests) were scratch, were not kept and are not cited as evidence. Anything quoted here as a result was read from their output while they ran.

# Gate 2 (`--dev`) addendum: k97/skills-s1, a re-check of the fixes to the first review

Addendum to `docs/reviews/2026-12-01-dev-k97-skills-s1.md` (on `k97/s1-review`; its findings 1 to 9 are quoted by number).

- **Artifact:** the fix commits `git log --oneline dee865f2..k97/skills-s1`, `8cf27f93`, `a746fd68`, `d02292cd`, `cf39f6c1`, `42006176`, `eb37f8cd`, `4b487e66`, `caba8734`, `931ba117`, the merge `6bce4a80` and `56d0d760`. The six S1 commits under them were the first review's. 54 files, +2,707 −103 for the whole branch since `dee865f2`; I read the hunks of the files named in the task.
- **Pinned ref:** `56d0d7601c5d5f2f756b9c91012f83abe3f35e65`, the branch tip. Gates and mutations ran in a detached scratch worktree at that SHA (`/tmp/s1-recheck`).
- **Reviewer path:** independent. A worker session that did not write the code and did not write the first review. Nothing on the branch was edited. Mutations were reverted by inverse edit; `git status` and `git diff` of the scratch tree were empty afterwards.
- **Not run:** `gh` (no network), the dev app or Vite, `#[ignore]` tests, `claude`/`codex`/`gemini`. No `.env.local` was read.

## Verdict: **Ship**

Nothing blocks a push. The two blockers of the first review (the unscrubbed child environment, the name rule) are closed and each now has a test that goes red when its fix is planted away. One new medium finding (the key net is bypassed by a key that contains separators) should be fixed or recorded next to plan scenario 17 before the branch merges to `main`, and the person-facing label still needs Karthik's sign-off before merge. Both are listed under "Before merge".

## The first review's findings, one by one

| # | First review | Closed? | Evidence |
|---|---|---|---|
| 1 | `gh`/`claude` children inherit the whole environment | **Closed for every model-reachable spawn**, with two costs (new findings 2 and 3) | `run_capture_scrubbed` removes every name `vendor_env_allows` does not name; `vendor_cli::run` and the five `mcp/switch/vendor.rs` spawns use it. Mutations below are red. |
| 2 | Name rule wider than plan 4.2; no "left out" line | **Closed** | `name_ok` is lowercase, digits and `-`, 40 characters, at most 4 parts. `left_out_names` is plan 4.2's line, in the plural and the singular. Widening `name_ok` to `.` and `_` turns 2 tests red. |
| 3 | Branch did not merge with `main` | **Closed** | `6bce4a80` re-derives `toolDetails` against the streaming reducer (below). |
| 4 | Key predicate caught four shapes | **Closed for the four shapes, not for a key with separators** (new finding 1) | Five shapes added to the test; removing the 20-with-a-digit net turns it red. |
| 5 | Boundary guard is a name match | **Closed as far as a name match can be**, and says so | Three words added, three planted routes tested, the comment names what it does not guard. |
| 6 | Strings landed unsigned | **Partly.** Humanizer pass done on three; the label still needs Karthik | New finding 5. |
| 7 | `path` added to the shared `gh skill search` fields | **Closed** | `run_search` sends `path` only when `limit` is set, i.e. from `search_limited`; `search_with` keeps the four fields. The coupling (path rides on limit) is implicit but commented. |
| 8 | Up to 90 s a call, stdout uncapped | **Closed by documentation** | `docs/telemetry.md` now says 90 s a call, 6 minutes for four, and that output is read whole. Matches the code and the 600 s run wall. |
| 9 | Orphan wrappers, loose phrase | **Closed, one residue** | `drive` and `prepare` say why they stay. "words the person used" is in `ipc.md`, `AskSteps.tsx`, `event.rs`, `host_tools.rs`; `agentCopy.ts:9` still says "the person's own" (finding 4). |

## Findings, ranked

### 1. A key with separators gets past the key net, because the net reads one word at a time (medium, security; fix or record before merge)
```
File: src-tauri/src/agent/host_tools.rs:check_query (the `redact_key_shapes` / KEYISH_LEN test)
Lens: Verification (security)
Guideline: verification.md "an assertion of absence is decoration when its input cannot occur"; plan 5.4 scenario 17 ("a key the person pasted into their question is refused when a word of it is shaped like one")
Why: the word rule treats `. _ -` as separators and offers each piece as a word of its own (`words_of`), so a pasted `xoxb-1234567890-abcdefghijklmnop` offers `xoxb`, `1234567890` and `abcdefghijklmnop`. Each is under 20 characters, so the net passes the query `xoxb 1234567890 abcdefghijklmnop`, and the secret goes to GitHub as separate words. The test feeds each key as one joined word, so it cannot see this.
Suggested action: run the same two checks over the query with `. _ -` removed (or over each maximal run of word characters joined), and add the three shapes below to the test; or, if left, say in plan row 17 and the module comment that a key with separators and short parts is not caught.
```
- **Verified, not reasoned.** A throwaway test in the scratch tree (deleted, tree clean afterwards) built each key's parts, joined them with spaces and called `HostTools::begin` on a run whose question held the key. All three came back as `Call::Search`, i.e. sent: `xoxb-1234567890-abcdefghijklmnop`, `AKIA_IOSFODNN7_EXAMPLE12345`, `abcd1234.efgh5678.ijkl9012.mnop3456`.
- **Bounds that still hold:** it needs the person to have pasted a secret into the question and a model to split it (an injected model, since a model has no reason to); at most 4 calls of 80 characters; the step line shows the query as it leaves. That is why this is medium and does not block a push, and why plan scenario 17's "bounded, not stopped" still reads true.
- **Cost of the net the other way (low).** A real search word of 20 or more characters with a digit (`typescript-eslint-parser-v8`, `claude-3-5-sonnet-latest`) is refused with the generic argument line, which does not say why, and the refusal uses one of the 4 calls. `python3.12-tooling` (18) and `sha256` pass. Acceptable for S1; the refusal line could say "a word that long can't be searched".

### 2. The allowlist drops `SSH_AUTH_SOCK` and `GIT_*`; the cost is named for `ANTHROPIC_*` only (low to medium; unproven either way)
```
File: src-tauri/src/engine_status/run.rs:vendor_env_allows; docs/findings.md "`gh` ran with Hanger's whole environment"
Lens: Verification
Guideline: verification.md "a write that succeeded is not proof the engine reads it"
Why: `vendor_env_allows` has no `SSH_AUTH_SOCK` (the test lists it as DENIED on purpose), no `GIT_*` and no `ANTHROPIC_*`. findings.md names only the last, and says it is unproven.
Suggested action: add one sentence to findings.md naming the SSH case, and the two commands it would hit, so a person who reports "plugin install failed" is not a mystery.
```
- **What is lost, by command.** `claude plugin marketplace add/update`, `plugin install/update` and `gh skill install/update`, when the source is an SSH remote or a private repository reached through the person's ssh-agent: a macOS Finder launch does carry `SSH_AUTH_SOCK`, so this was working and now has no agent. Unproven; no real `claude` or `gh` was run.
- **Is it silent?** It is a refusal, not a false "not signed in". `gh auth status` and `gh skill search` go to `api.github.com` over HTTPS with the keychain token, which the allowlist keeps (`HOME`, `GH_*`, `GITHUB_*`, `PATH`); so the status gate that decides `not_signed_in` is not affected by losing SSH. A failed write surfaces as `VendorFailure::CliRefused`, the same code as any other refusal.
- **Covered, not lost:** `GH_HOST` and `GH_ENTERPRISE_TOKEN` (the `GH_` prefix), `GITHUB_*`, `HTTP(S)_PROXY`, `NO_PROXY`, `ALL_PROXY` in both cases, `SSL_CERT_FILE`/`SSL_CERT_DIR`, `NODE_EXTRA_CA_CERTS`, `CLAUDE_CONFIG_DIR`, `LC_*`, `LANG`, `TERM`, `XDG_*`, `HOME`, `USER`, `TMPDIR`, and `__CF_USER_TEXT_ENCODING`.
- **Not covered, no known use here:** `REQUESTS_CA_BUNDLE`/`CURL_CA_BUNDLE` (neither CLI is Python or curl), `DISPLAY`/`DBUS_SESSION_BUS_ADDRESS` (Linux secret service; Hanger is macOS, the keychain needs no variable), `NO_COLOR` (Hanger sets it).
- **A key that is `gh`'s own passes by design:** `GH_TOKEN`, `GITHUB_TOKEN` and anything under `GH_`/`GITHUB_` reach the child. That is the person's `gh` credential and the test says so (`KEPT`); a provider key under a `GITHUB_` name would pass too, which no real provider uses.

### 3. `__CF_USER_TEXT_ENCODING` is in the list and in no description of it (nit)
```
File: src-tauri/src/engine_status/run.rs:101-107; docs/findings.md; tests/vendor_env_tests.rs
Lens: Surgical
Guideline: verification.md "a count you did not grep is a claim"
Why: the array has 22 names including `__CF_USER_TEXT_ENCODING`. The doc comment, the findings entry and both class tests omit it, so removing it turns nothing red.
Suggested action: add it to the doc comment and to `kept` in `the_allowlist_names_each_class_it_keeps_and_drops_the_rest`.
```

### 4. One comment still says "the person's own" (nit)
```
File: src/utils/agentCopy.ts:9
Lens: Surgical
Guideline: ui-copy.md "copy must be literally true of the code"; the author's own `4b487e66`
Why: `4b487e66` moved every comment to "words the person used", and missed this header ("A search's words (`stepLine`) are the person's own, checked in Rust"). The model chooses which words and in what order.
Suggested action: "words the person used".
```

### 5. Strings: what is true, what is clean, what still needs Karthik (before merge)
- **Needs Karthik's sign-off:** the label "Search for skills" (`TOOL_TITLES.search_skills`, and `strings.rs` `SEARCH_SKILLS.1`) and the step line shape "Search for skills · terraform" (the middle dot). The author left both for him on purpose and the commit says so. A first-time label, `ui-copy.md`.
- **Literally true of the code, checked:** the tool description ("up to 8 results, each with a result_id, name, short description, repository and star count" matches `Shown`; "each one a word the person used" matches `check_query`); `SEARCH_NOT_FROM_QUESTION` ("words from their question" is true, earlier turns' questions also count and are the person's questions); `SEARCH_SLOW_DOWN` (4, pinned by a test, and a refused call counts, so "searches" is a little generous but not false); `AGENT_SKILL_SEARCH_NOTE`.
- **True only prospectively:** `left_out_names` says "can't be installed here". S1 installs nothing (plan 4.2 wrote the line for S2's install). It is the plan's own wording and reads fine to the person; flag it for the S2 merge, not now.
- **Humanizer:** the three reworded lines are clean. "Strangers write the names and descriptions" is plainer than the draft. No new tell found.
- **Telemetry doc paragraph** is long but every figure checks (30 s, 90 s a call, 4 a run, 8 results, 600 s wall, "a cancel ends it at once" is `kill_on_drop`).

### 6. A host call's `ToolFinished` and `TurnEnded` are unproven under streaming; acceptable for S1 (low)
- The author is right: the host tests build `caps()` with `stream: false`, and the streaming tests use the child's tools. So no test streams a `search_skills` call.
- **What the code does** (`runner.rs:run_tool`): a refused or searched host call sends `ToolCalled` (with `detail` only for a call that went out) and, when `streaming`, `ToolFinished { ok: !is_error }` after it; `TurnEnded.calls` is `reply.calls.len()`, which counts a host call, so the narration rule ("tools ran, so the text was narration") is right for a search turn by construction. The runner test pins the wire JSON for the detail call (`agent_runner_tests.rs:1354`).
- **Why that is acceptable:** streaming runs only for Gemini and only where `Caps.stream` is set (a debug build on the mock provider until P2b-2, per `types/agent.ts`). The three lines are symmetrical with the child's branch directly under them. **What would change my mind:** the first real streaming run of a search. Add one Gemini-streaming test with a search call before streaming ships to a release; it is a copy of the existing `run_script` test with `search_skills` in the scripted reply.

### 7. The merge, `6bce4a80`: correct, with one claim worth knowing
- **Re-derived, not text-merged.** `useAgentRun.reduceRun`: `tool_called` appends the tool and, only when a detail appears or `toolDetails` already exists, the detail (null-padded by `toolCalls.map(() => null)`), so details line up with calls by position; `finished` keeps them; `answered` keeps the streaming change that drops `preview`; `turn_started`/`tool_finished` return state. `AskSteps` takes both `details` and `narration`, draws `stepLine(tool, details?.[i])` under each narration slot. `AskBarView` passes `details` and `narration` and the new `shown`/`caret` change. `types/agent.ts` keeps the streaming kinds and `detail?`, and `parseAgentEvent` drops a non-text or over-200 detail and keeps the call.
- **The line still shows the person's words, not model text.** `detail` is built in Rust only from the checked `Query`, which passed the word rule against the person's questions; a refused call carries none; a child tool carries none; `AskSteps` draws a text child (a test feeds `<img onerror>` and finds no element).
- **The wire fixtures still match Rust.** `agent_wire_shapes.test.ts` builds each frame from the Rust literals; `56d0d760` strips `detail: None` the way serde skips it. It pins the `None` shape. The `Some` shape (`"detail"` present) is pinned on the Rust side by `agent_runner_tests.rs:1354-1355` and on the webview side by `agentToolCalled.test.ts`; no one test holds both ends, which is acceptable because both assert the same literal key.
- **README, DESIGN.md:** `readme-sync.test.ts` and the design-system-coverage guard are green on the merged tree (full suite below).

## The unscrubbed spawns, and whether they are listed

**Every spawn a model-driven path reaches is scrubbed or runs under a cleared environment.** The Agent's only host tool, `search_skills`, reaches `gh` through `gh_skill::status` and `search_limited`, both through `vendor_cli::run`, which calls `run_capture_scrubbed`. The Agent's MCP child starts with `env_clear()` plus `HOME` and `PATH` (`agent/mcp_client.rs:85`), so a tool inside it inherits nothing. A write the model proposes runs only after the person approves it, through `mcp/switch/vendor.rs`, which is scrubbed.

**The remaining spawns, all in `docs/findings.md`'s "Follow-up, not changed" list**, which I checked against `grep -rn "run_capture\|Command::new" src`:
- `engine_status/status.rs:148,156` (the `claude`/`codex`/`gemini` probes and the `mcp list` checks), through `run_capture_inheriting` and `run_capture_both_inheriting`: listed.
- `engine_status/stream.rs:138` (the streaming `claude` run): listed.
- `mcp/probe.rs:514` (starts a user's server by its own launch): listed.
- `diagnostics.rs:270` and the editor opener (`editors.rs`, through the opener plugin): listed.
- `engine_status/resolve.rs:94`, `agent/key.rs:72,87` (login shell, needs the environment by design): listed.
- `mcp/switch/project.rs:94` (`/usr/bin/env` to unset git variables): listed.
No spawn found that is missing from the list.

## Can the sentinel test fail now? Yes. Planted, in a scratch worktree under `/tmp/s1-recheck`

The fake `gh` records every environment variable **name** (`env | cut -d= -f1`) and, as the word `present` or `absent`, whether the sentinel **value** is anywhere in `env`. The test holds the sentinel under 14 names (provider keys, `AWS_*`, `HF_TOKEN`, a `SECRET` name, an unlisted name, a lower-case name, `SSH_AUTH_SOCK`) and asserts the names absent and the word `absent`, after positive controls that the kept names and Hanger's three arrived.

| Planted (reverted by inverse edit each time) | Run | Result |
|---|---|---|
| `run_capture_scrubbed` passes `scrub = false` | `cargo test --test vendor_env_tests` | **red**: `a_vendor_cli_child_sees_no_sentinel_and_keeps_what_gh_needs`, "ANTHROPIC_API_KEY reached the child" (exit 101). The class test and the helper-name guard stay green, as they should: one input, one test |
| allowlist widened with `name.ends_with("_KEY")` and the `ANTHROPIC_` prefix | same | **red**, two tests: the child test and `the_allowlist_names_each_class_it_keeps_and_drops_the_rest`, "ANTHROPIC_API_KEY should be dropped" (exit 101) |
| the 20-characters-with-a-digit net removed from `check_query` | `cargo test --test agent_host_tools_tests` | **red**: `a_key_the_person_pasted_into_a_question_is_not_a_query` |
| `name_ok` widened to `.` and `_` | same run | **red**, two tests: `a_name_with_a_dot_or_an_underscore_is_dropped_and_the_note_says_how_many_names_were_left_out` and `only_name_drops_are_in_the_note_and_a_reply_with_none_keeps_the_plain_note` |

The scrub test is the real thing, not the sentinel-in-a-`MemoryStore` the first review called decoration: its input (a variable carrying the sentinel in the process environment) occurs, and it is observed from the child's side. One limit it shares with every fake: it proves the allowlist, not that a real `gh` or `claude` still works under it (finding 2).

## Gates, on the pinned tree `56d0d760`, each its own command

All green on the first run; no load-only failure to rerun. The machine was loaded (the app server, several builds) and I record the figures.

| Gate | Result | Load (`uptime`, 1/5/15 min) |
|---|---|---|
| `cargo test --no-fail-fast` (from `src-tauri/`, cold target) | **exit 0**; 98 result lines, 2157 passed, 0 failed, 30 ignored | start 24.0/28.7/40.4; end 12.3/27.5/36.7 |
| `npx vitest run` (root) | **exit 0**; 287 files, 2972 tests passed | start 13.2/27.4/36.6; end 58.5/36.6/39.6 |
| `bunx tsc --noEmit` | **exit 0** | start 58.5/36.6/39.6; end 51.4/35.8/39.3 |
| `gitleaks detect --source .` | **exit 0**, 2571 commits, no leaks | 40.1/35.2/40.7 |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | **exit 0**, no leaks | 49.3/36.4/41.3 |

The two mutation cargo runs were targeted (`--test vendor_env_tests`, `--test agent_host_tools_tests`), run after the gates above on a tree that I then restored; the gate figures are for the unmodified tree. The mutations were not run under a pinned load.

## Unproven (not wrong)

- Any real `gh`, `claude` or provider reply under the allowlist (finding 2); a real keyed run with a throwaway `ANTHROPIC_API_KEY` exported in the launching shell, capturing the real child's `env` (the first review's closing item) is still the one proof not made.
- A streaming run that calls `search_skills` (finding 6).
- The step line on screen (happy-dom lays out nothing; no dev app was run).
- Per-kind store counts: not re-captured; this range touches none of `scanner.rs`, `agents.rs`, `preferences.rs`, `annotations.rs` or `mcp/registry.rs`.

## Before merge

1. Fix or record finding 1 (the separator split) next to plan scenario 17 and in `host_tools.rs`'s module comment, and pin it with the three shapes above.
2. Karthik's sign-off on "Search for skills" and the step line shape (finding 5).
3. Optionally: the one-line SSH note in findings.md (finding 2), `__CF_USER_TEXT_ENCODING` in the doc and the class test (3), and `agentCopy.ts:9` (4).

| # | Finding | Lens | Blocks |
|---|---|---|---|
| 1 | Key net bypassed by a key with separators; test cannot see it (verified) | Verification (security) | merge, not push |
| 2 | Allowlist drops `SSH_AUTH_SOCK`/`GIT_*`; only `ANTHROPIC_*` named as a cost | Verification | no |
| 3 | `__CF_USER_TEXT_ENCODING` in the list, undocumented and unpinned | Surgical | no |
| 4 | `agentCopy.ts:9` still "the person's own" | Surgical | no |
| 5 | Label and step line need Karthik; "installed here" is prospective | Surgical | merge |
| 6 | Host call `ToolFinished`/`TurnEnded` untested under streaming | Verification | no (before streaming ships) |
| 7 | Merge re-derivation | none | none: correct |

**Verdict: Ship.** Repeat offender for the hygiene pass: a guard fed only the shapes it was written for (finding 1, as the first review's findings 1, 4 and 5).

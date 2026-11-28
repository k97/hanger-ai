# Phase B: Task 14 screenshots and Task 15 live run, exact steps

Written by track B's controller on 2026-11-28 for the agent (or Karthik) that takes the
screenshots and runs the live check. Track B never starts the app. Read
`.claude/rules/verifying-ui.md` and `.claude/rules/verification.md` first; this file only
adds what is specific to the Agent surface.

## Part A: Task 14 screenshots, no key, isolated HOME

Every non-keyed state can be shot with a **fake `claude`** on the PATH and a throwaway
`HOME`. No real key, no real credential file, no real engine config is touched. The frames
are evidence of how the surface draws each state, not evidence of what a keyed Claude does
(that is Part B). Say "fake claude" in every evidence file name.

### A0. Preconditions (stop if any fails; never stop someone else's process)

1. `lsof -nP -iTCP:8397 -sTCP:LISTEN` and `pgrep -f target/debug/tauri-app`. The Vite port
   is pinned (`strictPort`), so a second `tauri dev` cannot start beside a peer's or
   Karthik's. If either is occupied, stop and ask; do not kill it.
2. Work from the branch's worktree: `/Users/karthik/.config/superpowers/worktrees/hanger-ai/w3-phaseB`
   at the commit under test (`git rev-parse --short HEAD`, name it in the evidence).
3. Build tools need the real home: `export CARGO_HOME=$HOME/.cargo RUSTUP_HOME=$HOME/.rustup
   PATH=$HOME/.bun/bin:$HOME/.cargo/bin:$PATH` **before** switching `HOME`.

### A1. The throwaway home and fakes

```
ISO=$(mktemp -d)                       # throwaway HOME; keep the path
mkdir -p "$ISO/bin" "$ISO/Library/Application Support"
# state "needs an update": a claude older than 2.1.332
printf '#!/bin/sh\ncase "$1" in --version) echo "2.1.0 (Claude Code)";; auth) echo "{\"loggedIn\":false}";; esac\n' > "$ISO/bin/claude.old"
# state "ready / running / answered": a claude that is new enough and replays a fixture stream
printf '#!/bin/sh\ncase "$1" in --version) echo "2.1.332 (Claude Code)"; exit 0;; auth) echo "{\"loggedIn\":true,\"authMethod\":\"api_key\"}"; exit 0;; esac\ncat >/dev/null\ncat "<worktree>/src-tauri/tests/fixtures/agent/one_tool.jsonl"\n' > "$ISO/bin/claude.ready"
chmod +x "$ISO/bin/"claude.*
```

The shell Hanger asks for the key and the PATH is your login shell run with `HOME=$ISO`, so
`$ISO/.zshrc` / `$ISO/.zshenv` control both. For each state, write those two files, then
launch (A2):

For the answered frames, replay `src-tauri/tests/fixtures/agent/screenshot_answer.jsonl` instead of `one_tool.jsonl`: two real paragraphs (about 540 characters, one 109-character unbroken path word to exercise wrapping) and an asset, an engine (`claude-code`) and a proposal block. The asset id is made up, so on a machine run it draws "Not available now" unless the iso store holds it; the proposal block is dropped by the backend unless the run filed that proposal (the fake claude files none), so expect two paragraphs, the asset and the engine.

| State (the options page's strip) | `$ISO/.zshenv` | `$ISO/.zshrc` | `$ISO/bin` |
|---|---|---|---|
| engine not picked | any | none | none |
| not installed (pick Claude Code) | `PATH` without `$ISO/bin` | none | no `claude` |
| needs an update | `export PATH="$ISO/bin:$PATH"` | none | `claude` = `claude.old` copy |
| no key | same | none | `claude` = `claude.ready` copy with `auth` printing `{"loggedIn":false}` |
| no key, signed in with a subscription | same | none | `claude` as above but `auth` printing `{"loggedIn":true,"authMethod":"claude.ai"}` (the method token is unmeasured: Part B item 2) |
| ready, running, answered, cancelled, failed | same | `export ANTHROPIC_API_KEY=sk-ant-fake-not-a-key` (a **fake**; never a real one) | `claude.ready` (for running: a variant that `sleep`s after the first line) |

`one_tool.jsonl` is a sanitised stream (a `list_engines` call and a result with a
`structured_output`). For cancelled: use the sleeping variant and click Cancel. For failed:
a variant printing `not json` and exiting 1 (reads `unreadable_stream`). The proposal-waiting
states cannot be drawn by a fake claude (they need the agent-mode server): draw them by
writing a waiting proposal file into `$ISO/Library/Application Support/com.rkarthik.hanger/mcp/proposals/`
(shape: any existing proposal file in the tests' fixtures, `Ask::Read` or `Ask::Server`,
status `waiting`, a fresh `at_ms`) and say that is how it was staged.

### A2. Launch under the throwaway home

```
cd /Users/karthik/.config/superpowers/worktrees/hanger-ai/w3-phaseB
HOME="$ISO" bun run tauri dev          # CARGO_HOME / RUSTUP_HOME exported in A0
```

1. Confirm isolation first: after the app's first scan, `ls "$ISO/Library/Application Support/com.rkarthik.hanger/"`
   must show `hanger.db`. If the database appeared under the real home instead, STOP: the
   isolation failed and nothing below is safe.
2. Window identity, bounds, theme, focus, palette route and the mcp-bridge: follow
   `verifying-ui.md` (filter CGWindowList by the dev pid, owner `tauri-app`, width at least 900
   and height at least 600; `ps -o lstart= -p <pid>` younger than the binary; the title reads
   `Hanger AI (dev)`; read the `theme` preference from `$ISO`'s store and name it; take both
   themes).
3. Corroborate every frame with state, not with clicks: read `selected_sidebar_item` and
   `agent_engine` from `$ISO`'s `hanger.db` (`sqlite3 -readonly`), and read the DOM through the
   bridge (the panel's status region text).

### A3. The frames to take (both themes each)

1. Rail: the new **Agent** entry after Plugins, current state (`aria-current`) and not.
2. Agent screen (rail) for the machine: engine not picked; not installed; needs an update;
   no key; no key with subscription; ready; running; answered; cancelled; failed.
3. Inspector tab: open an asset (Cmd+K, type its name, Enter), the **Agent** tab beside
   Content/Details; the palette row "Ask about {name}" with its caption "Opens the Agent
   tab"; "Ask about my machine".
4. A waiting proposal (read and write variants) inside the panel, staged as in A1.
5. Geometry claims happy-dom could not test, to confirm or mark failed: panel fits 384px in
   the inspector and the 640px screen; sheet corners on the Agent screen; rail glyph weight
   against its neighbours; answer wrapping and name truncation; hidden-tab layout.

Save under `docs/evidence/phaseB/` (gitignored, local) as
`14-<state>-<theme>-fake-claude.png`, with a `README.txt` listing pid, window id, commit,
theme and the `$ISO` store reads. Then delete `$ISO`.

### A4. After

Close the app you started (only that pid). Per-kind counts are for the **real** store and
must be unchanged: run the Task 4 command against the real `hanger.db` read-only.

## Part B: Task 15, the live run (Karthik's key; stop for him)

A keyed run is Karthik's to start: his `ANTHROPIC_API_KEY` lives in his login shell, Hanger
reads it at spawn and never stores it. No agent reads, copies, prints or files it.

### B1. Steps (the plan's Task 15, with the facts below added)

1. Re-capture the per-kind counts to `docs/evidence/phaseB/counts-live-before.txt`; copy the
   target engine's config file aside.
2. In the dev app (real home, his key in his shell): Agent screen or the inspector tab, pick
   Claude Code, ask the agent to switch one named MCP server off. The proposal shows in the
   band; he approves it. Then ask for the Undo; he approves that.
3. Artefacts under `docs/evidence/phaseB/`: the config's `diff` after the approval and after
   the Undo (identical to the copy); both proposal files showing `Applied` with receipt ids;
   the run's `record.json` (`outcome: answered`; `grep -c` of a word from his question prints
   0; `grep -c sk-ant` prints 0); screenshots of the waiting band, the applied state and the
   answer, by dev pid, theme named.
4. Per-kind counts after the last commit and the run, to `counts-after.txt`; every category
   must equal `counts-live-before.txt`.
5. **B1.3 (key hygiene, the whole run folder).** The run folder is the child's `HOME` and is
   never pruned, so `claude` writes into it: `.claude.json`, `.claude/backups`,
   `Library/Caches`, and beside them Hanger's own `record.json` and `filed`
   (`scope.json` and `mcp-config.json` are removed once the record is written, by design:
   they hold no key, and the config holds the real home path). Search the whole folder recursively for the key and for a
   short suffix of it (the last 6 characters), without printing either: read the key into a
   shell variable with no `echo`, hand the patterns over a pipe so neither is in grep's argv
   (`grep -rIl -F -f <(printf '%s\n%s\n' "$KEY" "$SUFFIX") <runs>/<id>/`; `printf` is a
   builtin), and record only the file names it lists (expected: none) and the exit code.
   Run it again as `grep -rlaF -f ...` so binary files are searched too. Both patterns stay in variables and out of
   the transcript.
6. A fresh reviewer runs `stage-gate --dev` on phase B's own commits. Karthik alone closes
   the iteration.

### B2. Facts only a keyed run can settle (confirm or tighten; each is unmeasured today)

1. **A successful keyed result's `terminal_reason`.** `parse_line` keeps a run `Answered`
   unless `is_error` is true or `terminal_reason` is a known failure token (`api_error`,
   `authentication_failed`). Record the real value and tighten the rule.
2. **`claude auth status` `authMethod` values** for a subscription sign-in versus an API-key
   sign-in (names only, no account data). `signed_in_with_subscription` is true today for a
   signed-in method that is not `console` and does not contain `api`.
3. **Whether `ANTHROPIC_API_KEY` reaches the agent-mode server child.** The server never
   reads it; the fake server of Task 1 step (g) logs env var **names** (never values): run it
   under a throwaway home with a keyed run and record whether the name is present.
4. **The `StructuredOutput` tool name and the `structured_output` result field.** Today
   `parse_line` lets the exact name `StructuredOutput` through with no event, and the answer
   is read from `structured_output`. If either is wrong every run reads `unreadable_answer`
   (a loud failure). Confirm Claude accepts the schema (`--json-schema`).
5. **The 130 s `slow` call from Task 1 step 4(b)**: does a 130 s tool call complete, or time
   out, and does `MCP_TOOL_TIMEOUT=150000` change it? This decides whether `AGENT_WAIT` =
   120 s holds.
6. **Task 1 step 4(a)**: a tool call is made and not denied by Manual mode (no
   `permission_denied` event).
7. **Sanitised keyed streams** for fixtures (shapes only, text replaced by `"<text>"`),
   including a read-proposal wait that is approved inside the call.
8. **The key's visibility, stated plainly for his decision:** the key is in the child
   `claude`'s environment for the run (up to 600 s), readable by his own user via `ps eww`;
   it is not in argv. `docs/evidence`'s final-review package
   (`final-review-key-in-memory.md` in the ledger folder) lists every in-process copy.
9. **B2.9 (what the child wrote under its `HOME`).** The recursive search of B1.3 settles
   whether `claude` copied the key or its suffix into any file of the run folder
   (`.claude.json`, `.claude/backups`, `Library/Caches`). List the files the child created
   there (names and sizes only). If any holds the key, the folder needs removing or a
   prune at the end of a run (deferred today: run folders are never pruned).

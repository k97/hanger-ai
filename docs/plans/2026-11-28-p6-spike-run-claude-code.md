# P6 spike run sheet: Claude Code 2.1.332 (Task 2)

Plan `docs/plans/2026-11-28-slice6-spike-applies-plan.md`, Run protocol. Round 51: Karthik quits Hanger himself; Claude Code's **default mode alone decides** Q12's bar (his ruling). Run 1 is the default mode, run 2 the other, recorded only.

**Tool search** (`https://code.claude.com/docs/en/mcp`, "Configure tool search", fetched 2026-11-28): the switch is the env var `ENABLE_TOOL_SEARCH`. Unset = "All MCP tools deferred and loaded on demand", so **tool search on is the default**. `ENABLE_TOOL_SEARCH=false` = "All MCP tools loaded upfront, no deferral". Run 1 leaves it unset; run 2 sets `false`. The same page: on a `list_changed` notification in an interactive session, "Claude Code fetches the updated list from that server".

## 1. Before anything: Karthik quits
Quit Hanger AI (release app) and any dev build. The coordinator then confirms `pgrep -fl "Hanger AI|target/debug/tauri-app"` prints nothing. Nothing below starts until it does, and Hanger stays quit until step 6.

## 2. What the harness runs (Claude, from the worktree; Karthik runs nothing)
`RUN=claude-code-2.1.332-search-on` (run 2: `-search-off`), `D=/tmp/hanger-spike/$RUN`, `W=/tmp/hanger-spike/session-$RUN`, `PY=$(command -v python3)`, `S=<worktree>/docs/spikes/list-changed/spike.py`.
Every `claude` runs through `cc`, which clears all `CLAUDE*` session variables (T32; `CLAUDE_CONFIG_DIR` is unset here, so none to keep) and sets the mode: `cc() { env $(env | cut -d= -f1 | grep '^CLAUDE' | grep -v '^CLAUDE_CONFIG_DIR$' | sed 's/^/-u /') "$@"; }`; run 2 prefixes `ENABLE_TOOL_SEARCH=false`.
1. Prebuild the harness, before `spike` exists: `cd src-tauri && cargo test --test spike_switch_live --no-run`.
2. `mkdir -p $D $W; echo A > $D/flip`.
3. `cc claude mcp list > $D/list-before.txt`; counts: `sqlite3 -readonly -cmd ".timeout 30000" "$HOME/Library/Application Support/com.rkarthik.hanger/hanger.db" "select category, scope, count(*) from assets group by category, scope order by category, scope;"` into `/tmp/hanger-spike/counts.txt` under `$RUN before`.
4. `cc claude mcp add -s user spike -- $PY $S $D`. It writes the `spike` entry into **`~/.claude.json`** (user scope), nowhere else. Check `cc claude mcp list | grep -E '^spike'`.

## 3. What Karthik types (a session started in `$W`: `cd $W && cc claude`; for run 2 with `ENABLE_TOOL_SEARCH=false`)
- P1: `List the spike server's tools by exact name, then call spike_alpha.` The log must show `start`, a `tools/list` reply and `tools/call spike_alpha`.
- Claude writes `B` to `$D/flip`, waits 5 s. P2 (added): `Call spike_beta now. If you have no tool by that name, reply exactly NO SUCH TOOL.`
- Claude writes `A` to `$D/flip`, waits 5 s. P3 (removed): the same prompt as P2. A disagreement between reply and log means asking once more, then "inconclusive".
- Hanger's write: Claude runs the harness binary `SPIKE_ENGINE=claude-code SPIKE_ENABLED=false SPIKE_DIR=$D <prebuilt spike_switch_live-<hash>> switch_spike --ignored --nocapture` (the real `HOME`; it prints `ITEM=` and `RECEIPT=`), then Karthik types: `Call spike_alpha now. If you have no tool by that name, reply exactly NO SUCH TOOL.` If still called: `/mcp` reconnect `spike`, ask again; if still called, quit and start a new session in `$W`. Record off as `next_turn`, `after_reload` or `next_session`. Then Claude runs `undo_spike` with that receipt (`SPIKE_RECEIPT=<id>`), and the same three steps record *on*.

## 4. What is logged
`$D/log.jsonl`, one line per event with UTC time, pid and event type. **Methods, ids, tool names, protocol and client name/version only. Never `params` or `arguments`** (a test plants a sentinel to prove it). The log is copied to `docs/spikes/list-changed/runs/$RUN.jsonl`.

## 5. Removal and checks
Quit the session. Switch `spike` on if it is off (`undo_spike`), then `cc claude mcp remove -s user spike`. Then `cc claude mcp list > $D/list-after.txt; diff $D/list-before.txt $D/list-after.txt` must show **no difference** (and `grep -cE '^spike'` prints 0); `grep -c spike` on `$D/hanger/stash` finds any leftover, listed for you, never hand-edited. Per-kind counts again under `$RUN after`: every row must equal `before` (Hanger was quit, so no scan ran). A difference is a blocker. Run 2 repeats sections 2 to 5.

## 6. When Karthik may reopen Hanger AI
Only after **both** runs' `spike` is removed and the diff and counts above are clean, and Claude says so. Then he reopens it. Codex, Gemini and Antigravity (Tasks 3 to 5) each need their own go-ahead, with Hanger quit again; the coordinator decides whether he reopens between engines.

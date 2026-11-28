# Round 54: ready for the first spike run, on Claude Code

Everything else in waves 1 and 2 is merged, so P6's spike runs are what
P6 is waiting on now. The run sheet is open beside this file:
`2026-11-28-p6-spike-run-claude-code.md`.

In short, one sitting of about 15 minutes covers both Claude Code modes:

1. **You quit Hanger AI** and any dev build. I check that no Hanger process
   is running before anything starts.
2. **The harness adds a `spike` server to Claude Code at user scope**
   (`~/.claude.json`), with `claude mcp add`. That's the only file it touches
   outside a scratch folder in `/tmp/hanger-spike/`.
3. **You start a Claude Code session in the scratch folder and type three
   prompts** I give you. The harness swaps the spike's tool list between
   them. Then Hanger's own switch turns `spike` off and back on while you ask
   once more, which records whether the change applies on the next turn,
   after a reconnect, or only in a new session.
4. The spike logs method names, tool names and times only. It never logs
   arguments.
5. **The harness removes `spike`**, and the before and after `claude mcp
   list` must match by server name. Health lines like "Connected" can differ
   between runs, so I compare names. The per-kind counts must match too.
6. You reopen Hanger AI once I say both runs are clean.

The default mode, with tool search on, decides the bar, as you ruled. The run
with tool search off is recorded only.

:::question
Can we do the Claude Code spike runs now?

- [ ] Yes, now. I'll quit Hanger AI and tell you when it's quit
- [ ] Later. Ping me again after P8's surface is built

Recommended: Yes, now, if you're at the Mac. P6's applies line can then build in parallel with P8, and both land tonight. If you're not at the Mac, choose later, and nothing waits on it except P6.
:::

Codex, Gemini CLI and Antigravity CLI each get their own short run sheet and
go-ahead after this one.

## Answer (Karthik, 2026-11-28)

**Yes, now.** The run starts once Hanger AI is quit and `pgrep` confirms it.
At 21:24 the release app (pid 31593) was still running, so nothing has
started.

**Later the same night:** Karthik asked us to drive the sessions ourselves
("can you drive it yourself with a subagent"), and then, for the other
engines: "keep going, drive the other engines too". That is his go-ahead for
Tasks 3 to 5 (Codex, Gemini CLI, Antigravity CLI), each run driven by the P6
controller through Terminal AppleScript, with Hanger quit throughout.

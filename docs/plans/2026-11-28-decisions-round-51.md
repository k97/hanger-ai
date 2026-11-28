# Round 51: the list_changed spike needs you at the keyboard

P6 has built its spike: a tiny stdlib Python MCP server that swaps its tool
list when a file changes and logs only method names, never arguments. The
next step is the live runs. They tell us whether a running session notices a
tool list changing under it, which decides whether Hanger ever builds the
gateway shim, and what the overview card's "applies" line says per engine.

These runs can't use a throwaway home, because engines have to be signed in.
So they touch your real engine configs. For each engine the harness adds a
`spike` server at user scope, switches it on and off, and removes it at the
end. Every step is checked against a before copy and the counts.

## 1. Hanger has to be quit during the runs

With reaping off, any scan that runs while `spike` is registered leaves a
permanent row for it in your store. So Hanger has to be quit for every run:
the installed Hanger AI that's open now, and any dev build. I won't quit your
app for you.

:::question
How should Hanger be handled during the spike runs?

- [ ] I'll quit Hanger AI myself before the runs and reopen it after `spike` is removed
- [ ] Keep Hanger running, and delete any `spike` row from the store afterwards (with a backup first, as in round 49)

Recommended: I'll quit Hanger AI myself. It's one quit and one reopen, and the store never sees the server at all.
:::

## 2. Which Claude Code mode decides the bar (Q12)

Answer 12 says the shim gets built only if Claude Code and at least one other
engine drop a removed tool mid-session. Claude Code can be run in its default
mode or in other permission modes, and the result could differ between them.

:::question
Which Claude Code run decides whether it "drops a removed tool"?

- [ ] Default mode alone — that's how most people run it
- [ ] Both default mode and one other mode must agree

Recommended: Default mode alone. The bar exists to match what people actually see, and a second mode would double the runs without changing that.
:::

## 3. Go-ahead for the runs

Each engine is one sitting of about ten minutes. You open a session in the
engine, send a few prompts I give you while the harness flips the tool list,
and I read the spike's log. Every `claude` is run with the `CLAUDE*`
variables unset, so the T32 refusal can't bite.

:::question
When do you want to do the live runs?

- [ ] Now, Claude Code first, then Codex, Gemini CLI and Antigravity CLI, one go-ahead each
- [ ] Later today; ping me in the Inbox when everything else in wave 2 is waiting on it
- [ ] Only Claude Code and Codex now; the other two later

Recommended: Later today, when the rest of wave 2 is waiting on it. Nothing else depends on the runs until P6's applies line, and F's and K's live checks need the dev app in the meantime, which also has to be quit for these runs.
:::

## Answers (Karthik, 2026-11-28)

1. **He quits Hanger AI himself** before the runs and reopens it after `spike`
   is removed. No store cleanup is planned, because the store never sees it.
2. **Claude Code's default mode alone** decides Q12's bar.
3. **Later today**, when the rest of wave 2 is waiting on the runs. I ping
   him then, one engine at a time, Claude Code first.

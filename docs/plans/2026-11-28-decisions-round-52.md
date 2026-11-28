# Round 52: two things before P3 and P5c merge

P3 (add, remove, Registry) and P5c (Claude plugins) are built, reviewed and
live-checked. Two things need your word before they merge into `main`.

## 1. Clearing Claude Code's child-session guard

When Hanger is started from inside a Claude Code session (a dev build from a
terminal, or any launch from Claude Code's shell), it inherits
`CLAUDE_CODE_CHILD_SESSION`. With that set, `claude mcp add-json` refuses to
read a server from stdin, because Claude's own prompt wouldn't show you the
server. So adding a server to Claude Code failed with a wrong message ("wouldn't
give this server back unchanged"). The `${VAR}` references were fine.

Track F's fix clears that one variable for Hanger's own five `claude` calls.
Hanger's form and approval card show the full server before any add, so the
guard's reason is covered by Hanger's own screen. A Hanger opened from Finder
never has the variable.

:::question
How should Hanger handle Claude Code's child-session guard?

- [ ] Clear it for Hanger's own `claude` calls, as F built (Hanger's card already shows the server)
- [ ] Honour it: refuse Claude Code adds when Hanger was started from a Claude Code session, with a line saying so

Recommended: Clear it for Hanger's own calls. Every add already passes through a screen that shows the whole server, which is what the guard protects, and the refusal would hit only people who launch Hanger from a terminal inside Claude Code, with nothing gained.
:::

## 2. Frames for the last live checks

Your screen was locked or another app was in front during the last two runs,
so they were checked by reading the running app's page text and the engines'
own JSON lists, not by screenshots:

- P5c Task 18: install and Undo of `gopls-lsp`, a repeat install refused, an
  update with nothing newer, a marketplace added and undone, the Recent
  changes verbs. Every list diffed back to exactly what you had.
- P3's final surfaces: Copy's "Also carries…" line, the URL-with-a-query
  refusal, re-picking an engine in the form, and the Claude Code card's masked
  entry.

`verification.md` doesn't let a branch merge with an owed check unless you
accept the gap in writing.

:::question
Can P3 and P5c merge with those frames still owed?

- [ ] Yes — merge now on the page-text and JSON evidence; the frames are retaken when you're next at the Mac, before any push
- [ ] No — hold both merges until the frames are taken

Recommended: Yes, merge now and retake before any push. Nothing is pushed without your word anyway, and holding the merges also holds P8, which builds on both.
:::

## Answers (Karthik, 2026-11-28)

1. **Clear it for Hanger's own calls**, as F built: Hanger's approval card
   already shows the whole server, which is what the guard protects.
2. **Yes, merge now and retake the frames before any push.** This is his
   written acceptance of the gap under `verification.md`: P5c Task 18 and P3's
   final surfaces merge on page-text and JSON-list evidence; the frames are
   owed before any push.

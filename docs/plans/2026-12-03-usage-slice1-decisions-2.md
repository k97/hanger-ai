# Usage counting, slice 1: the updated plan

The plan (second file here) now carries your answers. Nothing is built yet.

**Approve with no notes means:** the plan as written, the strings below signed off, and building starts. On the first question, leaving it unanswered keeps your earlier pick (Claude Desktop stays counted). Closing without approving decides nothing.

## What changed

- **Counts live in the main database**, as you picked. After this is merged, the first dev run on this Mac leaves your installed v0.10.0's Ask and MCP server refusing the database until you install the next release.
- **Claude Desktop is counted**, as you picked. See the first question.
- Calls made while counting was off are counted, and Settings says so.
- Nothing is read until you press OK.
- The review's ten smaller notes are in, and a second fresh review of these changes found one open item (the first question) and some contradictory lines, now fixed.

## Questions

:::question
Keep counting Claude Desktop, knowing what turned up after you picked it?

- New Cowork tasks on Pro, Max and Ultra plans have run in the cloud since 6 October and leave no files on the Mac ([Anthropic's help page](https://support.claude.com/en/articles/15520349-use-claude-cowork-on-web-desktop-and-mobile)). Tasks started on the computer before then stay local. Team and Enterprise were not checked.
- Its chats are not counted: Hanger would read only the folder for tasks that run on the computer.
- On this Mac that folder holds no session files (I counted file types and nothing else), so it can't be tested against a real one. The layout comes from CodeBurn's code.
- Hanger lists only MCP servers for Claude Desktop, so only its server calls could ever sit beside something in your list.

The cost of keeping it is small: the same reader and one more folder. Either way it never causes anything to be marked unused.

- [ ] Leave it out of slice 1 — that folder is not read at all
- [ ] Keep it, labelled as only tasks that ran on this Mac

Recommended: Leave it out of slice 1
:::

## Strings

Select any line to comment on it. If you leave Claude Desktop out, the notice body and the switch description drop the words about it, and nothing else changes.

| Where | String |
|---|---|
| Settings section | Permissions |
| Group titles | From your engines · Only if you use them |
| Row labels | Session files · Engine folders · Repositories in protected folders · Keychain |
| Session files, description | Counts which skills, MCP servers and subagents are called. |
| Engine folders, description | Skills, rules, subagents and MCP server configs. |
| Repositories, description | Documents, Desktop and Downloads. |
| Keychain, description | Keys for Ask. |
| Row states | Reading · Turned off · Blocked by macOS · Blocked · Not readable · Allowed · Not checked yet · Nothing to read · Key saved · No saved key found |
| Row buttons | Turn on · System Settings · Reveal · Open AI keys |
| Footer | Hanger does not ask for Full Disk Access. |
| Warning banner | Hanger could not read some of these. |
| Notice, headline | Hanger now counts calls to your skills, MCP servers and subagents. |
| Notice, body | It reads Claude Code, Claude Desktop and Codex session files and keeps names, ids, times, whether a subagent made the call and the folder the session ran in. All of it stays on your Mac. Reading starts when you press OK. |
| Notice, buttons | OK · Turn off |
| Data switch | Count calls from session files |
| Data switch, description | Claude Code: skills, MCP servers and subagents. Claude Desktop: the same, but only for tasks that ran on this Mac, not chats or cloud tasks. Codex: MCP servers. Other engines are not counted. If you turn this back on, calls made while it was off are counted too, as long as the session files are still there. |
| Data clear | Clear call history |
| Data clear, description | Removes what Hanger has counted. Your session files are not changed. |
| Clear, confirm step | Button "Clear…", then "Calls made before now will not be counted again." with "Clear history" and "Cancel" |
| Clear, results | Call history cleared. · Call history could not be cleared. |

:::question
Are these strings signed off?

- [ ] Yes, as shown
- [ ] No, I've commented on the lines to change

Recommended: Yes, as shown
:::

:::question
Start building slice 1?

It happens in its own worktree. Nothing is pushed, and merging into main stays your call. The first task needs you for a few minutes: run a small probe app and say whether macOS asks for permission. The other early tasks do not wait for it.

- [ ] Yes, start
- [ ] Not yet

Recommended: Yes, start
:::

## Answers, 2026-12-03

Plannotator decision: `annotated`, 1 of 3 answered.

| # | Question | Answer |
|---|---|---|
| 1 | Keep counting Claude Desktop | Leave it out of slice 1. The strings table above drops its words; the plan has the current text |
| 2 | Strings signed off | Unanswered |
| 3 | Start building | Unanswered |

Then in chat, the same day: "string ok, go build". The strings are signed off and building started.

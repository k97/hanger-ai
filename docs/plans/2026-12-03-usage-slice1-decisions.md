# Usage counting, slice 1: your decisions

Slice 1 counts which skills, MCP servers and subagents get called, and adds Settings → Permissions. Nothing is built yet.

**Approve with no notes means:** every recommendation below is taken, the strings are signed off, and building starts. Anything you answer or annotate wins over the recommendation. Closing without approving decides nothing.

The plan still shows the main database, "No key" and its first-draft strings; it is rewritten to your answers before any code.

Three bugs the review found are already fixed in the plan (the second file here): names with spaces such as "Code Reviewer" were dropped, an unreadable MCP config showed as fine, and tests could read your real session files. The review itself is the third file. Its ten smaller notes are not in the plan yet; they go in before the code they touch.

## Decisions

:::question
Where should the counts be stored?

Putting them in Hanger's main database upgrades it. After any dev build has done that on this Mac, Ask and the MCP server in your installed v0.10.0 refuse the database until you install the next release.

- [ ] A separate usage.db — the main database is not touched
- [ ] The main database, as the plan has it now — the installed app breaks until the next release
- [ ] The main database, with a separate data folder for dev builds — protects this Mac, adds a second change

Recommended: A separate usage.db
:::

:::question
Counting is turned off, then back on later. Are the calls made in between counted?

They are still in the session files on disk. Clearing history is different: cleared calls stay cleared.

- [ ] Count them, and say so in Settings
- [ ] Don't count them; counting resumes from the moment it is turned back on

Recommended: Count them, and say so in Settings
:::

:::question
May Hanger keep a scrambled ID for each session?

The next slice shows "used in N sessions". Old session files get deleted, so this can't be added afterwards. The ID is made from where the file sits; no path is stored.

- [ ] Yes, keep it
- [ ] No, and drop the sessions figure

Recommended: Yes, keep it
:::

:::question
When may Hanger start reading session files?

Counting is on by default and a one-time notice says so, with OK and Turn off.

- [ ] Only after OK is pressed — Turn off means nothing is ever read
- [ ] As soon as the notice has been shown

Recommended: Only after OK is pressed
:::

:::question
What about Claude Desktop's session folder?

Only Claude Code and Codex are counted in the approved design.

- [ ] Check whether it can be read, but don't count it yet
- [ ] Leave it out completely
- [ ] Count it too — needs its file format researched first, so slice 1 grows

Recommended: Check whether it can be read, but don't count it yet
:::

:::question
What does the Keychain row say when Hanger finds no saved key?

A locked or refused Keychain looks the same as an empty one, so "No key" can be false.

- [ ] No saved key found
- [ ] No key

Recommended: No saved key found
:::

## Labels

General already has a switch called "Usage analytics", which sends anonymous app events. The new switch is about your session files and sends nothing.

:::question
What should the new switch in Settings → Data be called?

- [ ] Count calls from session files (with "Clear call history")
- [ ] Count usage from session files (with "Clear usage history")

Recommended: Count calls from session files (with "Clear call history")
:::

The strings, shown with the recommendations above. Select any line to comment on it.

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
| Notice, body | It reads Claude Code and Codex session files and keeps names, ids, times, whether a subagent made the call and the folder the session ran in. All of it stays on your Mac. Reading starts when you press OK. |
| Notice, buttons | OK · Turn off |
| Data switch | Count calls from session files |
| Data switch, description | Claude Code: skills, MCP servers and subagents. Codex: MCP servers. Other engines are not counted. If you turn this back on, calls made while it was off are counted too. |
| Data clear | Clear call history |
| Data clear, description | Removes what Hanger has counted. Your session files are not changed. |
| Clear, confirm step | Button "Clear…", then "Calls made before now will not be counted again." with "Clear history" and "Cancel" |
| Clear, results | Call history cleared. · Call history could not be cleared. |

:::question-text
Any string you want worded differently?
:::

## Going ahead

:::question
Start building slice 1 once the plan carries these answers?

Work happens in its own worktree. Nothing is pushed, and merging into main stays your call. The first task needs you for a few minutes: run a small probe app and say whether macOS asks for permission. The parsing, storage and sweeping tasks do not wait for it.

- [ ] Yes, start
- [ ] No, show me the updated plan first

Recommended: Yes, start
:::

## Answers, 2026-12-03

Plannotator decision on this sheet: `annotated`, 8 of 9 answered. The plan and the design carry them.

| # | Question | Answer |
|---|---|---|
| 1 | Where the counts are stored | The main database, as the plan had it (not the recommendation) |
| 2 | Calls made while counting was off | Counted, and Settings says so |
| 3 | A scrambled id per session | Yes |
| 4 | When reading may start | Only after OK |
| 5 | Claude Desktop's session folder | Count it too (not the recommendation) |
| 6 | Keychain row with no saved key | No saved key found |
| 7 | Data switch name | Count calls from session files, with "Clear call history" |
| 8 | Any string worded differently | Unanswered: the strings are not signed off |
| 9 | Start building | No, show me the updated plan first |


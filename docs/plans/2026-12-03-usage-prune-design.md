# Usage and pruning: design (for approval before the plan)

2026-12-03. Wireframe: `docs/design-ref-prototypes/2026-12-03-usage-ia-wireframe.html` (placement only; names invented). Background: the research report `docs/plans/research/2026-12-03-invocation-usage-telemetry.md` (its measured names replaced with placeholders) and a read of CodeBurn at `c69d5973` (MIT, AgentSeal).

## Goal

**Find what every session carries and never uses, switch it off, and remove it later.** Understanding what you do rely on comes with it. Cost and spend dashboards are not the goal.

## Decided (grill, 2026-12-03)

| # | Decision |
|---|---|
| 1 | Prune first, understanding along the way. Turn off and remove assets that cost a lot and are not useful. |
| 2 | Switch off first; remove later, to the macOS Trash. Nothing is deleted permanently. |
| 3 | Skills and MCP servers get the full loop first. Subagents are shown from the start and get their own switch and remove in a later slice. Rules are out: they load every session and are never "called". |
| 4 | "Unused" means no **counted** engine called it, and the engines not counted are always named. |
| 5 | Port CodeBurn's useful logic into Rust, with its MIT notice and the source file named on each ported module. Do not run or bundle CodeBurn. |
| 6 | Counting is **on by default**. If macOS or disk permissions are needed, a Permissions screen manages them and every blocked state is handled. |

## Where it appears (no new rail screen)

| Level | Place | What is new |
|---|---|---|
| System | Global list | A filter, "Unused in 30 days"; rows carry no figures (amended, slice 2) |
| System | Engines panel | One row, "Review unused assets · N", that opens the filter (amended, slice 2) |
| One asset | Inspector, Details tab | A Usage section, first: calls (by a model, typed), sessions, last call, per engine (amended, slice 2) |
| Repository | Repository card | "Its assets, called here": up to four of its own assets, calls recorded with a working folder inside it, a nested linked repository keeping its own (amended, slice 2) |
| Triage | Needs review | A new kind, "Unused": Switch off, Keep |
| Control | Settings → **Permissions** (new section) | What Hanger reads, its state, and how to fix it |
| Control | Settings → Data | Count usage on/off, Clear usage history |

## The unused rule

Flagged only when all hold: no counted call in 30 days; Hanger holds at least 30 days of history; the asset was added more than 30 days ago; the person has not pressed **Keep**. The card always names the engines that were not counted. An engine Hanger cannot read never shows 0: calls already held from it are shown with ", may be incomplete", a counted engine with none reads "No figure now", and an engine not counted for the kind reads "Not counted". A counted engine whose folder is read, with no history and no Clear, reads "No call data yet" (amended, slice 2).

## What is counted

| Engine | Skills (model) | Typed `/skill` | MCP calls | Subagents |
|---|---|---|---|---|
| Claude Code | yes | yes (separate figure) | yes | yes, by type |
| Codex | not counted | not counted | yes | not counted |
| Every other engine | not counted | | | |

Only `type:"assistant"` lines, de-duplicated by call id across files (resumed and forked sessions copy history; counting every block overstated calls by 57% on the measured machine). Subagent files are walked recursively.

## Ported from CodeBurn, and what is not

Ported: the skill, MCP and subagent recognisers; message-id and tool-id de-duplication; the Codex MCP matcher; MCP server name matching. Not ported: its caches, worker threads, large-line scanner and apply journal. Its unused rules are **rewritten** against Hanger's inventory, because its own skip some subagent folders, read only `~/.claude`, ignore typed use, give new items no grace and never flag a global MCP server.

## Reading, storing, privacy

- Backfill everything still on disk once, in the background, then follow new bytes (file watch plus a 60 s sweep). One SQLite row per call; a new `user_version` migration. Counts come from the backend.
- Kept: engine, call id, time, names, whether it ran in a subagent, the repository folder. Never message text, arguments or output. A test plants a marker string in every other field and asserts it is never stored.
- Nothing from these tables goes to analytics or crash reports.
- On by default means Hanger reads conversation files without being asked. So: a one-time notice (new installs and updates) saying what is read and kept, with **Turn off** on it; the switch and Clear usage history in Settings; README and telemetry docs updated.

## Permissions screen

Settings section, two groups, one row per thing Hanger reads, each with a state and one action.

| Row | States | Action when not fine |
|---|---|---|
| Session files (usage counting) | Reading · Turned off · Blocked by macOS · Not readable | Turn on / System Settings / Reveal |
| Engine folders | Reading · Blocked · Not readable | System Settings / Reveal |
| Repositories in protected folders (Documents, Desktop, Downloads) | Allowed · Blocked · Not checked yet | System Settings |
| Keychain (Ask keys) | Key saved · No key | Open AI keys |

A blocked source never shows as zero: its figures read "No figure now", or the calls already held with ", may be incomplete" (amended, slice 2), and one `DisclosureBanner` on the affected screen links here. Hanger does not ask for Full Disk Access.

**Not verified, and the first task of the plan:** whether any session folder needs a macOS permission at all (`~/.claude` and `~/.codex` should not; Claude Desktop's sessions sit under `~/Library/Application Support/Claude`), and whether a folder's permission state can be read without macOS prompting for it. A row only claims a state Hanger has actually observed.

## Slices

1. **Count:** parser port, store, backfill, follow, permission states, the notice. No new screens beyond Permissions.
2. **Show:** Usage section in Details, unused filter and its Engines panel row, repository card list, read progress (amended, slice 2).
3. **Prune:** Unused in Needs review, switch off, Keep, Remove to Trash for skills (new), remove for servers (exists).
4. **Subagents:** switch and remove, engine by engine, only after that engine's own command confirms the change works.

## Not in scope

A Usage rail screen, spend charts, model comparisons, a menu bar figure, hooks or OpenTelemetry, any engine beyond Claude Code and Codex, compressed Codex history, fixing the first-launch scan that waits on a macOS prompt.

## Open points for you

- **P1, existing installs.** Should reading wait until the one-time notice has been shown? Recommended: yes. Still on by default, but nothing is read before the person has seen the line.
- **P2, where Permissions lives.** Recommended: a Settings section, as in your Spades Audio screenshot, not a rail entry.
- **P3, older Codex history** (compressed files). Recommended: skip in the first version; it needs a new `zstd` dependency.
- **P4, the window.** Recommended: fixed at 30 days, no picker.
- **P5, Remove for MCP servers.** There is no file to bin. Recommended: today's remove (takes the entry out, with Undo).
- **Labels** ("Unused", "Keep", "Permissions", row states) need a naming pass and your sign-off before they land.

## Approval (2026-12-03)

Plannotator decision on this page: `approved`, 0 annotations. Read as: the design stands as written and every open point takes its recommendation (P1 reading waits for the one-time notice to have been shown; P2 Permissions is a Settings section; P3 compressed Codex history is skipped in v1; P4 the window is fixed at 30 days; P5 a server's Remove is today's remove with Undo). An empty approval gives no label sign-off beyond the words on this page, and no go-ahead to build: that follows the plan.

## Amendments (2026-12-03, slice 1 decisions)

Answers to `2026-12-03-usage-slice1-decisions.md`. Where they differ from the text above, these hold.

- **Claude Desktop stays uncounted and its session folder is not read in slice 1.** It was first picked in, then taken out in the second sheet once these turned up: new Cowork tasks on Pro, Max and Ultra plans run in the cloud from 2026-10-06 and leave no local files ([help page](https://support.claude.com/en/articles/15520349-use-claude-cowork-on-web-desktop-and-mobile)); the folder on the owner's Mac held no session files; Hanger lists only MCP servers for Claude Desktop. The counted engines are the ones in the table above.
- **The usage tables live in the main database** (migration 9), accepting that an installed older release refuses an upgraded store until it is updated.
- **Calls made while counting was off are counted** when it is turned back on. Cleared calls stay cleared.
- **Reading starts only on OK** on the notice (tightens P1).

## Amendments (2026-12-03, slice 2 decisions)

Answers in `2026-12-03-usage-slice2-decisions.md`; the plan is `2026-12-03-usage-slice2-show.md`. Where they differ from the text above, these hold.

- **Rows carry no usage.** It moves to the inspector's Details tab, as its own section first.
- **The "least used" sort is replaced by a strict filter.** It lists only assets that every loading engine is counted for. It stays off until Hanger holds 30 days of calls.
- **The Engines panel's per-engine unused count and token share are dropped.** It gets one row that opens the filter. Research found no request for usage per engine, and Claude Code now loads only server tool names until a tool is needed, so a token share would overstate servers.
- **The repository card lists the repository's own assets** and their calls here. The repository list's rows carry nothing new.
- **The 30 day grace is dated by kind.** Skills and subagents use the file's creation date where macOS gives one, otherwise when Hanger first saw them; servers use when Hanger first saw them.
- **Two assets with one name are counted by name on every row.**
- **A passive progress indicator** for any read still running after 1 second: foot line, Settings → Data and the Usage section, a percent, with a thin bar where there is room.

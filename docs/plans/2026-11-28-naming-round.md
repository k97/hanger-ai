# Naming round, 2026-11-28

This is the one file the batched naming round lives in (design §7). The orchestrator, the session coordinating the tracks, owns it: nobody else creates it or renames it. Each track's naming task appends that track's own section below: the new strings, a short researched brief for each first-time label (the app's nouns first, then what the engines, mcpick and macOS call the thing), and a `/humanizer` pass over every string. The track then stops for Karthik's sign-off, in Plannotator, on that section alone. Rounds run as tracks reach their naming task; they do not all happen before wave 1. Karthik's answers are recorded under the section they answer, and the plan's code takes them verbatim.


## P1, MCP phase 2 (track Q): proposals approved in Hanger

Gate N of `docs/plans/2026-11-28-mcp-phase2-plan.md`. Run by track Q's controller under Karthik's standing order of 2026-11-28 (decide at the gate, record the call, keep going). Every string below had a `/humanizer` pass. The app's nouns were checked first (`ui-copy.md`, `src/utils/prose.ts`, `src/utils/switchCopy.ts`): "engine", "MCP servers", "the global store", Hanger's "keep", "switch … on/off", "change", and the existing failure voice ("Hanger can't …", "Nothing was changed."). Model-facing text follows the five signed-off tools of 2026-11-27 (`strings.rs`): third person, one sentence per fact, ids named by the tool that returns them.

### Brief

- **The noun a model sees is "proposal"** (tool names `propose_*`, argument `proposal_id`). It is already the interface name in every sibling plan (`cross-plan-interfaces.md`), and it says the right thing: a model proposes, a person decides.
- **The noun a person sees is "change"**, never "proposal" or "request". The app already says "Hanger couldn't make that change", and the band shows a change to a file. Engines' own approval prompts (Claude Code's "Do you want to make this edit?", Codex's approval mode) also frame it as the action, not the paperwork.
- **The verbs are Approve and Decline.** "Allow/Deny" is macOS's permission vocabulary for granting access to a resource for good; this grants one change, once. "Approve" is the word Karthik's own rulings use (round 43, Q3; research §4).
- **Who asks:** "Claude Code asks…" when `clientInfo.name` maps through the fixed table, "An engine asks…" when it doesn't. The client's name is never shown raw.
- **State words a model reads back** are the wire codes themselves: `waiting`, `applied`, `undone`, `declined`, `expired`, `failed`. Plain English already, and a model matches on them.

### The four tools (name, title, description, argument line)

The working names stand: they follow the existing verb_noun shape (`list_engines`, `find_assets`) and three sibling plans already extend them.

- `propose_server_switch`
  - Title: Ask to switch a server on or off
  - Description: Asks Hanger to switch one MCP server on or off for one engine. Nothing changes yet. Hanger shows the change in its window, and the person using this Mac approves or declines it there. Takes engine_id from list_engines, key as engine_context returns it, and state, on or off. Returns a proposal_id for get_proposal.
  - Argument line: Those arguments don't fit propose_server_switch. It takes engine_id, an id from list_engines; key, as engine_context returns it; and state, on or off.
- `propose_skill_switch`
  - Title: Ask to switch a skill on or off
  - Description: Asks Hanger to switch one skill in the global store on or off for every engine. Off moves the skill into Hanger's keep, and on puts it back. Nothing changes until the person using this Mac approves it in Hanger's window. Takes asset_id as find_assets returns it, and state, on or off. Returns a proposal_id for get_proposal.
  - Argument line: Those arguments don't fit propose_skill_switch. It takes asset_id, an id as find_assets returns it, and state, on or off.
- `propose_undo`
  - Title: Ask to undo an approved change
  - Description: Asks Hanger to take back a change it made for an earlier proposal. Nothing changes until the person using this Mac approves it in Hanger's window. Takes the proposal_id of a proposal that get_proposal says is applied and undoable. Returns a proposal_id for get_proposal.
  - Argument line: Those arguments don't fit propose_undo. It takes proposal_id, an id a propose tool returned.
- `get_proposal`
  - Title: Where a proposal stands
  - Description: Says where a proposal stands: waiting, applied, undone, declined, expired or failed. A failed one carries Hanger's failure code. Also says whether the change can be undone. Takes a proposal_id from a propose tool.
  - Argument line: Those arguments don't fit get_proposal. It takes proposal_id, an id a propose tool returned.

### The filing note (every `propose_*` reply)

> Nothing has changed yet. The change is waiting in Hanger's window for the person using this Mac to approve or decline. If Hanger isn't open, ask them to open it. The proposal expires in 10 minutes.

### Refusals

- `ambiguous`: That id matches more than one item, so Hanger won't guess. Ask the person to make this change in Hanger.
- `read_only`: Hanger can't switch that one. The person can see why in Hanger.
- `already_so`: It's already that way. There's nothing to propose.
- `queue_full`: Five proposals are already waiting. Ask the person to approve or decline them in Hanger, then try again.
- `not_undoable`: That proposal can't be undone. Only an applied proposal that changed something can, and only once.
- `not_found` (reworded, shared by all nine tools): Hanger has nothing under that id or path. list_engines, engine_context and find_assets give the ones it knows. A proposal_id is kept for a day.

### `strings::INSTRUCTIONS`, rewritten

> Answers about the AI engines on this Mac and their skills, rules, subagents and MCP servers, from Hanger's store and the engines' config files. Most answers come from Hanger's last scan, and every reply carries as_of_ms, the time that scan finished. Paths start with ~/. The propose tools change nothing themselves. Each one files a proposal that the person using this Mac approves or declines in Hanger's window, and only then does Hanger make the change. Nothing here writes an engine's config.

### `docs/mcp-server.md`, what changes

- "Five tools" becomes "Nine tools: five that read and four that propose." The list gains the four descriptions above, verbatim.
- Every "never changes a file" becomes: "The server writes one kind of file: a proposal, under Hanger's data folder in `mcp/proposals`, readable only by you. It never writes an engine's config or moves a skill. Hanger's window does that, after you approve."
- A new short section, "Approving a change": the proposal waits in Hanger's window for 10 minutes, at most five wait at once, Approve applies it through the same switch the app uses (with a backup and an Undo), Decline writes nothing, and a proposal file is deleted a day after it was filed.

### The approval surface (strings only; the layout is Gate G3's)

- Pill, one waiting: `{Asker} asks to switch {name} {off|on} for {engine}` · **Review**. Skill: `{Asker} asks to switch {name} {off|on} for every engine` · **Review**. Undo: `{Asker} asks to switch {name} back on for {engine}` (or `off for {engine} again`), the same "back on" / "again" forms as `switchedLine`.
- Pill, more than one waiting (the backend's `count`): `{count} changes are waiting for you` · **Review**.
- Band head: the pill's line, then the buttons **Approve** and **Decline**.
- Change lines, one per `Change` kind:
  - `lines`: `Hanger will change {config_path}:` then the lines verbatim.
  - `withheld`: `Hanger will change {config_path}. The lines hold more than the switch, so they aren't shown.`
  - `command`: `Hanger will run:` then the argv joined by spaces.
  - `move_skill`: off reads `Hanger will move {name} out of the global store into its keep.`; on reads `Hanger will put {name} back in the global store.`
  - `nothing`: `It's already that way. Approving changes nothing.`
  - `unavailable`: `Hanger can't make this change now.` then `failureLine` / `skillFailureLine` for the code.
- ⌘K action, in the Switch group, only while `count > 0`: **Review waiting changes**.
- Decide failures, as words:
  - `not_waiting`: This change was already approved or declined.
  - `expired`: This change expired. Ask the engine again.
  - `not_undoable`: the existing "This can't be undone now." lines.
  - `not_found`: Hanger can't find that change any more.

### Answers (Gate N)

Ruled by track Q's controller under the standing order, 2026-11-28: every string above, as written. Why: each is literally true of the plan's code, uses the app's nouns, and keeps the signed-off 2026-11-27 voice. Cost if wrong: string edits in `strings.rs`, `docs/mcp-server.md` and the surface's copy module; no interface, wire code or tool name moves except by Karthik's word, since sibling plans extend the tool names. Karthik may overrule any line; the plan's code takes his answer verbatim.


## P7, T19 engine status (track S): Status rows on the overview card

Gate G1 of `docs/plans/2026-11-28-t19-engine-status-plan.md` (Task 3). Run by track S's controller under Karthik's standing order of 2026-11-28. Every string below had a `/humanizer` pass: plain verbs, sentence case, no dashes, nothing the code doesn't do. The app's nouns came first (`ui-copy.md`, `src/utils/overviewCopy.ts`, `src/utils/switchCopy.ts`, `src/utils/reviewIssues.ts`): "engine", "Needs review", "Not measured" (the card's existing word for a figure Hanger doesn't have), "Copy this command" (`DiscoveryPane`), "Copy path", the Settings rows' sentence-case labels (`EditorSetting`). `{Engine}` is `EngineStatus.engine_name` from the backend, never typed.

### Brief

- **"Sign in", not "log in".** Claude Code and Codex print "Logged in" and "Not logged in", but macOS, Apple's HIG and VS Code's Accounts menu say "sign in", and Hanger is a Mac app. The row shows Hanger's verdict, not the vendor's text, so it takes the Mac's word.
- **"Not signed in", not "Signed out".** "Signed out" reads as something that just happened. macOS's own Apple Account pane says "Not signed in" for the same state.
- **"Not found", not "Not installed".** Hanger looks only where the login shell looks (`resolve::search_path`). A CLI installed off that PATH is invisible to it, so "Not installed" would claim more than the code knows.
- **"available" for an update.** macOS Software Update, VS Code and Homebrew's `outdated` all frame it as a version that exists. Hanger shows the command and never runs it, so the line names the version and the command does the rest.
- **"Update checks"** for the preference: macOS uses "Check for updates" and "Automatically check for updates". The description has to say it is a daily request to the npm registry (plan Global Constraints, `docs/telemetry.md`).
- **The Needs review category is "Engines"**, the app's noun for the thing that has the problem. The four existing categories are asset kinds; this one is a fifth category, not a fifth kind (`docs/harness.md`, "Engines are managed, not a fifth kind").

### Row labels

- **Version** (alternatives: Installed, CLI). Recommended: the value is a version string, and the label says so.
- **Sign-in** (alternatives: Account, Login). Recommended: "Account" promises an identity Hanger deliberately never shows.
- **Settings** (alternatives: Settings file, Config). Recommended: the row lists files with paths, so "file" is redundant; "Config" is not a word the card uses.

### States

| State | String | True because |
|---|---|---|
| CLI not resolved | Version value: **Not found**. Tooltip: **Hanger looked where your terminal looks and didn't find `{bin}`.** | `installed=false` means `resolve_in(bin, search_path())` returned nothing. |
| Sign-in not reported | **Not reported**. Tooltip: **{Engine} has no command that says whether you're signed in.** | Gemini CLI and Antigravity CLI have no `auth` argv; OpenCode with `[]` lands here too, so the tooltip for OpenCode reads **{Engine} didn't say whether you're signed in.** (the probe ran; it had nothing to report). |
| Signed in, known method | **Signed in with ChatGPT**, **Signed in with an API key**, **Signed in with a Claude account** | Fixed map from the tokens `chatgpt`, `api_key`, `claude.ai`. |
| Signed in, any other method | **Signed in** | An unmapped `authMethod` token is never shown raw. Claude's other values are unmeasured. |
| Not signed in | **Not signed in** | `AuthState::SignedOut`, read from the CLI's own status command whatever its exit code. |
| Update available, command known | Line: **{latest} is available**, then the command as code with a copy button labelled **Copy this command** (the existing `DiscoveryPane` label). Stable channel: **{latest} is available on the stable channel**. | `update_available && update_command`. The stable form only when `channel === "stable"` (native or Homebrew Claude Code). |
| Update available, no command | **{latest} is available. Update it the way you installed it.** | `update_available && update_command === null` (an `Other` install). |
| Up to date | **Up to date**. Stable channel: **Up to date on the stable channel**. | `latest` known and `is_newer` false. No "checked today": the check time sits in the tooltip as **Checked {date, time}** from `checked_at_ms`, which stays true however old it is. |
| No update source | Nothing beside the version. Tooltip on the version: **Hanger can't check for {Engine} updates.** | `LatestSource::None` (Antigravity CLI). Absence of a check is not a finding. |
| Not checked yet | Nothing beside the version. | Pending is not a finding (`ui-copy.md`). |
| Checks off | **Update checks are off** | `checks_on=false`; no latest figure is drawn. |
| Settings file, opens | The path, with **Open in editor** (existing label). Tooltip: **Changed {date, time}** from `modified_ms`. | `SettingsHealth::Ok`. Content is never read. |
| Settings file, absent | The path, then **No file yet** | `Missing`: nothing at the path. Defaults apply, so it is not a problem. |
| Settings file, won't open | The path, then **Can't open** | `Unreadable`: it exists and `File::open` failed, or it is a folder. A syntax error is not this. |

The engine row's update mark: aria-label and tooltip **Update available**.

### Refresh control

- Label **Refresh**, in flight **Refreshing…** (alternatives: Check now / Checking…, Check again). Recommended because with checks off the control still re-reads each version and sign-in locally and asks npm nothing; "Check now" would be false then.
- Tooltip, checks on: **Reads each CLI's version and sign-in again, and asks npm for the newest versions.**
- Tooltip, checks off: **Reads each CLI's version and sign-in again. Update checks are off, so Hanger asks npm nothing.**

### The off preference (Settings, beside Editor)

- Label: **Update checks**. Choices, as pill buttons like Editor's: **On**, **Off**.
- Description: **Once a day, Hanger asks the npm registry for the newest version of each engine CLI it can check. The request carries nothing about your Mac; the registry sees your IP address, as any website does. Off means Hanger sends no request at all, even when you press Refresh.**

### Needs review

- Category: **Engines** (alternatives: Engine CLIs, Setup).
- `signed_out` finding line: **{Engine} isn't signed in.**
- `settings_unreadable` finding line: **Hanger can't open this settings file.** (The row's path column carries the file.)

### Answers (Gate G1)

Ruled by track S's controller under the standing order, 2026-11-28: every recommended string above, as written. Why: each is literally true of the plan's code (checked against `engine_status::{clis, install, auth, settings, latest}` as specified), uses the app's existing nouns and labels where one exists, and keeps the card's quiet voice for absences that are not findings. Cost if wrong: string edits in `src/utils/overviewCopy.ts` and `src/utils/reviewIssues.ts` only; no wire code, preference key or IPC field moves. Karthik may overrule any line; the code takes his answer verbatim.

## P1 addendum (track Q): a proposal that couldn't be saved

Added 2026-11-28 at the orchestrator's request, after Task 2's review: a failed write of the proposal file used to answer with `unreadable` ("Hanger couldn't read its store."), which isn't true of a write. New refusal code `not_saved`, model-facing, `/humanizer` pass applied:

- `not_saved`: Hanger couldn't save the proposal, so nothing was filed. Try again in a moment.

Answer: ruled by track Q's controller under the standing order, 2026-11-28, as written. Cost if wrong: one string and one code in `strings.rs`/`tools.rs`.

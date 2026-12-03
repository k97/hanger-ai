# Usage slice 2: naming brief

For the owner's sign-off (Task 9, Step 1). `Review unused assets · {n}` and `Unused in 30 days` are settled and left out. Strings are the ones in `src/utils/usageCopy.ts` that are new since `9f8972e2`. Quotes from outside pages are as the page fetch returned them. "Truth" was checked by reading the code, not by running the app.

## Drafts that are not true in every state

| Draft | When it is wrong | Proposed |
|---|---|---|
| `{n}, not read now` (engine line) | One session file that refuses to open marks its whole folder unreadable (`tail.rs`, `RootReport::note`), and `counted_now` then drops the engine, although the other files were read and counted. | `{n}, may be incomplete` |
| `Calls from {engines} are not read now.` (repository card) | Same cause. | `Calls from {engines} may be incomplete.` |
| `Not counted` (engine line) | Also drawn for an engine Hanger does count, when it is not read now and no matching call is held. That includes the one-bad-file case. The plan contradicts itself here: it says an engine Hanger cannot read shows `Not counted`, and also that a blocked folder is never worded as an engine Hanger does not count. The proposal follows the second, so signing it changes a constraint. | Keep it where Hanger does not count that kind. Where it does (`counts_kind`, already in the reply): `No figure now`. Needs a one-line UI change. |
| `Hanger can't read the session files.` (menu, disabled) | Shows when no engine is counted now and anything refused. One bad Claude Code file with no Codex folder is enough. | `Hanger can't read all the session files.` |
| `{c} waiting on 30 days of calls or a readable session folder` | The folder may be readable and one file in it not. | `{c} waiting on 30 days of calls or on session files Hanger cannot read` |
| `Show everything` (chip's close button) | It removes only the unused filter. The category tab stays, so on Skills it shows all skills. | `Remove filter` |
| `Started as a subagent of this type` | Hanger counts the request to start one and never reads the result, so a refused or failed start counts too. | `Requests for this subagent` |
| `{c} of its {n} tools called` | `{c}` is the tool names called in 30 days, `{n}` the last probe's tool count. The names are not compared, so a renamed or removed tool can be among the `{c}`. | `{c} tools called · {n} listed` (`1 tool called · {n} listed`) |
| `{engines} also load {names}.` | With two engines and two names, each engine may load only one of them. The card sends the two lists merged. | Say `some of these` whenever there is more than one engine and more than one name. |
| `Hanger counted no call to these from {engines} in 30 days.` | Reads oddly rather than false: also drawn above `Nothing to review.`, where "these" points at nothing. | Drop this sentence when the list is empty; keep `Not shown: …`. |

Three rows need code as well as words: `Not counted`, `also load` and the empty list. The two "may be incomplete" lines hold for one bad file, a fully blocked folder and a folder that is gone. They do not name the cause, and the plan asks an unread figure to "say so". If the cause matters more, `{n}, not all read` is the alternative; it reads oddly when the folder is simply gone. Everywhere above, "now" means as of the last read. `{n}, may be incomplete` is longer than the draft, so check its width in the captures.

## First-time labels

**`Usage`** (Details section head): the calls to one asset over up to 30 days.
Read: Claude Code's [`/usage`][cc-costs] attributes plan usage to skills, subagents, plugins and MCP servers; the [JetBrains Productivity Guide][jb] "shows usage statistics". **Keep.** Alternatives: `Activity`, `Calls`.

**`Calls`**: matching calls in the window, including typed commands and, for servers, typed MCP prompts. In Claude Code a refused or failed call counts too.
Read: [VS Code][vscode] says "Tool invocations"; a [third-party dashboard of Cursor data][coralogix] heads its column "Invocations"; [JetBrains][jb] says "Used". **Keep**: it matches the signed line under the count switch ("each call"). Alternatives: `Uses`, `Invocations`.

**`Sessions`**: distinct sessions with at least one of those calls. A Claude Code session includes its subagents' files; each Codex session file counts as one.
Read: [Claude Code][cc-otel] and [VS Code][vscode] both have a session count, but theirs counts sessions started. **Keep**, since it sits under `Calls`. Alternatives: `Sessions with a call`, `In sessions`.

**`Last call`**: day of the newest matching call, with the linked repository it was made in.
Read: `Last used` is the usual wording ([JetBrains][jb], [Datadog][datadog]; [Resend][resend] "last time you used"). **Keep**: "used" would claim more than a request that may have failed. Alternatives: `Last called`, `Last used`.

**`since {date}`**, **`Today`**, **`Yesterday`**, **`in {repo}`**: the date is where the earliest counted engine's window starts, never more than 30 days back. All true. **Keep.** No comparable sought.

**`Not counted`** (engine line): no figure for this engine.
Read: Google Analytics keeps two placeholders apart, ["(not set)"][ga-notset] (nothing received) and ["(data not available)"][ga-na] (unavailable or not processed). We have two cases as well. **Keep, for engines Hanger does not count only** (table above). Alternatives for the other case: `Not available now`, `No figure now` (recommended).

**`Nothing held yet`** (engine line): the engine is counted and read, and Hanger has never recorded a call from it or cleared its history.
No comparable found for this wording. **Recommend `No history yet`**: "held" is our word, and "No calls yet" would sound like a zero. Alternatives: keep the draft, `No data yet`. The sentence `Hanger holds no calls from {engines} yet.` is true and can stay.

**`Show`** (View menu group): holds the two choices below.
Read: [Linear][linear] calls its menu "Display options" and uses "Show …" on individual switches. **Keep**, beside `Rows` and `Sort`. Alternative: `Filter`.

**`Everything`**: the unfiltered choice. It does what the chip's button does and keeps the tab. As the menu choice beside `Unused in 30 days` under `Show` it reads as "not only unused", so it holds; on the chip, `Show everything` stands alone as a promise to show all. Choosing the filter had already cleared the other filters. No comparable found. **Keep.** Alternatives: `All assets`, `No filter`.

**`Show everything`**: see the table. Read: the [CMS design system][cms] says a filter chip's remove action needs its own label; it gives no wording. **`Remove filter`.** Alternative: `Remove the unused filter`.

**`Its assets, called here`** (repository card head): up to four of the repository's own skills, subagents and servers, most called first, counting calls made in its folder. Rules and global assets are left out.
No comparable found. **Keep.** Rows reading `No calls` sit a little oddly under "called here", but "here" is what keeps that zero true: the same server may be called from other folders. Alternatives: `Its assets: calls made here`; `Calls to its assets` reads better but drops "here", so a zero would look like a total.

**`{n} calls`**, **`1 call`**, **`No calls`**: a card row's figure. True. **Keep.**

**`Reading session files · {p}%`** (foot line), **`Reading session files`** + **`{p}%`** (Settings, Usage): a read that has run over a second, as a share of bytes, capped at 99.
Read: [CLion][clion] labels its equivalent "Scanning files". **Keep.** Alternative: `Scanning session files`, though "scan" already means the asset scan here.

**`Reading newer session files · {p}%`**: any read after the first. It also picks up new lines in old files, and old files that have become readable, so "newer" is loose. **Recommend `Catching up on session files · {p}%`.** Alternative: `Reading new session data · {p}%`.

## Other new strings

No comparable sought except where linked. "True" means true of the code as read.

| String | Verdict |
|---|---|
| `{m} by the model, {t} typed as a command` | True. [Claude Code's skills page][cc-skills] draws the same split (Claude invokes, or you type `/skill-name`). Keep. |
| `{c} tools called`, `1 tool called` (no tool count) | True. Keep. |
| `{n}`, `{n} since {date}` | True. Keep. |
| `No calls from {engines}` | True. Keep. |
| `{engine} loads this {noun}, and Hanger does not count {noun} calls in {engine}.` and the plural | True. Keep. |
| `A subagent preloads this skill, so it is not listed as unused.` | True. "Preload" is [Claude Code's word][cc-sub]. Keep. |
| `Counting is off` / `Turn it on in Settings → Data.` | True. Keep. |
| `Session files not read yet` | Loose: a first read may be partway through. `Session files not all read yet`. |
| `Counting is off.` (menu) | True. Keep. |
| `Waiting for the session files to be read` | True. The other reasons end in a full stop; add one. |
| `Needs 30 days of calls.` (and `Hanger's count goes back to {date}.`) | Loose in one state: with no session folder at all and nothing refused (neither engine installed, say), waiting alone will not help. The reply does not tell this apart from short history, so new words would need a backend change. Keep unless that is wanted. |
| `Hanger counted no call to these from {engines} in 30 days.` | True when rows are listed. Change only for the empty list (table above). It can also name Codex over a list of skills, whose calls Hanger never counts in Codex; literally true, left as is. |
| `{a} loaded where Hanger does not count these calls`, `{b} newer than 30 days` | True. Keep. |
| `Nothing to review.` | True. Keep. |
| `Hanger does not count rules.` | True. Keep. |
| `Calls recorded with a working folder in this repository, on this Mac.` | True. [`/usage`][cc-costs] carries a similar "this machine" limit. Keep. |
| `Calls in a repository linked inside it are counted there.` | True. Keep. |
| `Hanger holds {engine} calls only since {date}.` | True. Keep. |
| `{engine} also loads {names}. Hanger does not count those calls.` | True for one engine (plural case above). Keep. |
| `Figures appear when the first read finishes.` | True. Keep. |

## Not found or not read

No comparable was found for `Nothing held yet`, `Everything` or `Its assets, called here`. Claude Code's own nearby wording is "how often it gets used" and "never been invoked" ([`/skill-doctor`][cc-skills]) and a "Not used recently" header ([plugins][cc-plugins]). Cursor's own analytics docs redirected to another host and were not followed. GitHub's token list labels could not be confirmed from its docs.

[cc-costs]: https://code.claude.com/docs/en/costs.md
[cc-skills]: https://code.claude.com/docs/en/skills.md
[cc-sub]: https://code.claude.com/docs/en/sub-agents.md
[cc-plugins]: https://code.claude.com/docs/en/discover-plugins.md
[cc-otel]: https://code.claude.com/docs/en/monitoring-usage.md
[vscode]: https://code.visualstudio.com/docs/agents/guides/monitoring-agents.md
[coralogix]: https://coralogix.com/docs/user-guides/ai/code-agents/cursor/
[jb]: https://jetbrains.com/help/idea/2022.1/productivity-guide.html
[datadog]: https://docs.datadoghq.com/account_management/api-app-keys/
[resend]: https://resend.com/docs/dashboard/api-keys/introduction.md
[ga-notset]: https://support.google.com/analytics/answer/13504892?hl=en
[ga-na]: https://support.google.com/analytics/answer/15509398
[linear]: https://linear.app/docs/display-options.md
[cms]: https://design.cms.gov/components/filter-chip
[clion]: https://www.jetbrains.com/help/clion/indexing.html

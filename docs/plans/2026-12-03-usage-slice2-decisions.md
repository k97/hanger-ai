# Usage slice 2 (Show), decisions (2026-12-03)

Karthik's answers, given through Plannotator on 2026-12-03, quoted as given. This file is the record; the sheets were scratch. The plan that follows from them is `2026-12-03-usage-slice2-show.md`.

## Round 1

| Question | Answer |
| --- | --- |
| Row usage | "none of this, move this to the inspector panel, into the details pane. another round of design and then decide" |
| Engines panel | "none of this is adding value, can you rethink this frm an user pov. llike what would add value here showign this info, if not lets not add i guess. do the research online, looks what users are asking and then decide" |
| Repository card | "A · A \"Called here\" list", note "do the same research here as well." |
| 30-day grace date | "By kind" (skills and subagents use the file's creation date where macOS gives one, otherwise when Hanger first saw them; servers use when Hanger first saw them) |
| Two assets with one name | "Counted by name on every row" |

## Round 2

| Question | Answer |
| --- | --- |
| "Where in Details does usage go?" | "A · Its own section, first in Details" |
| "What replaces the \"Least used\" sort?" | "Filter, strict" |
| "Does the Engines panel get anything?" | "One row that opens the filter", note "this is good but rather than not called a date, lets say, review least used assets or something like that" |
| "What goes in the repository card's \"Called here\" list?" | "A2 · This repository's own assets" |

## Round 3: the row's words, building, merging

| Question | Answer |
| --- | --- |
| "What does the new row on the Engines panel say?" | "\"Review unused assets · 6\", and the filtered list's chip says \"Unused in 30 days\"" |
| Build | "lets do the go for both simulatensoutly" (finish slice 1 and build slice 2 at the same time; building starts once the plan has passed a fresh review) |
| Merge | "Yes, merge each slice into local main once its checks, review, screenshots, speed tests and your probe have all passed". Never push. |
| Permission probe | "proceed without this for now, we can do it later after the rest of the slices are done" (so merging waits for it) |

Both strings in the first row are signed off. The 6 is an example; the figure comes from the backend. Every other slice 2 string is still a draft.

He also allowed updating his preview window each time a slice's changes pass review.

After round 4 he said "start building".

## Round 4: progress while session files are read

His note that started it: "add a passive loading indicator a progress indicator somewhere to show the state of loading contextually. research how other apps do it".

| Question | Answer |
| --- | --- |
| "Where does the progress show?" | "A · Foot line, Settings and Usage" |
| "How much does it say?" | "A · Percent, with a thin bar where there's room" |
| "When does it appear?" | "A · Any read still running after 1 second" |

Accepted with option A: with the source list and the inspector open at 1024 px, the foot line is mostly cut off; the Usage section covers that while the Details tab is open. The percent is a share of bytes, with no time estimate. Wording is draft. Drawings: `docs/design-ref-prototypes/2026-12-03-usage-progress.html`. Apple's progress indicator guidance and Nielsen Norman's were the sources for preferring a percent and for showing nothing under about a second: https://developer.apple.com/design/human-interface-guidelines/progress-indicators, https://www.nngroup.com/articles/progress-indicators/.

## Round 5: wording and four open questions (2026-12-04)

Asked through Plannotator, with the naming brief (`2026-12-03-usage-slice2-naming.md`) as the second file. The sheet opened with: "**Approve** takes every option marked \"recommended\", and every string in the last section as written." The answer returned was `approved`, with no annotations, about 14 seconds after the review opened.

| Question | Taken (the recommended option) |
| --- | --- |
| 1. An engine with one unreadable session file | "{n}, may be incomplete" and "Calls from {engines} may be incomplete." Only the words change: that engine's assets stay off the unused list. |
| 2. A counted engine that is unread with no calls held | "No figure now". "Not counted" stays for an engine Hanger does not count for that kind. This changes the plan's rule on "Not counted". |
| 3. Other drafts | All taken; table below. |
| 4. "Nothing held yet" | "No call data yet" |
| 5. History counted per engine | Yes, per engine |
| 6. Age of a skill or subagent | The file's creation date, or when Hanger first saw it if macOS gives none |
| 7. An asset no engine loads | Left off the unused list |
| 8. Fresh 30 days before slice 3 can delete (server switched back on or added again; skill moved or installed with old file times) | Yes, it waits 30 days again. Decided now, built before slice 3; not part of slice 2. |

| Was | Is |
| --- | --- |
| "Hanger can't read the session files." | "Hanger can't read all the session files." |
| "… waiting on 30 days of calls or a readable session folder" | "… waiting on 30 days of calls or on session files Hanger can't read" |
| "Show everything" (the chip's close button) | "Remove filter" |
| "Started as a subagent of this type" | "Requests for this subagent" |
| "{c} of its {n} tools called" | "{c} tools called · {n} listed" ("1 tool called · {n} listed") |
| "{engines} also load {names}." with more than one engine and two names | "{engines} also load some of these." (whenever there is more than one engine and more than one name) |
| "Hanger counted no call to these from {engines} in 30 days." above an empty list | That sentence is left out; "Not shown: …" stays |
| "Hanger counted no call to these from {engines} in 30 days." | "Hanger counted no calls to these from {engines} in 30 days." |
| "Waiting for the session files to be read" | The same, with a full stop |
| "Session files not read yet" | "Session files not all read yet" |
| "Reading newer session files · {p}%" | "Catching up on session files · {p}%" |

Every other string in the plan's "Strings" tables and in `src/utils/usageCopy.ts` is taken as written, including "Usage", "Calls", "Sessions", "Last call", "Show", "Everything" and "Its assets, called here". Strings are seen again on the screenshots.

## Round 6: confirmation and open items (2026-12-04)

Karthik, in chat, after the round 5 answer: "ask /plannotator again if need anyythuing, sorry". A second sheet asked whether that answer stood and put the open items. It came back `approved` with no annotations, about three and a half minutes after it opened, which takes each recommended option.

| Question | Taken |
| --- | --- |
| Did the round 5 Approve stand? | Yes, all eight answers |
| When does the name probe run? | With the permission probe, after the slices are built. No slice merges before then. |
| A skill that a subagent preloads | Kept off the unused list, as built |
| A note on a server's panel about what its tools cost in context | A separate item for later, not in this slice |

## Round 7: after the final checks (2026-12-04)

A sheet asked about three things the final checks left open. It came back `approved` with no annotations, about a minute and a half after it opened, which takes each recommended option.

| Question | Taken |
| --- | --- |
| Only some screenshots could be taken, the dev window being covered | Wait until Karthik says the screen can be used. No focus is taken, and the slice is not merged without them. |
| One speed run was refused by a permission check | Karthik runs it. It counts as not passed until then. |
| Leftover build folders and scratch worktrees | Nothing deleted |

The same sheet gave notice of two fixes, made without an objection: the line under the "Unused in 30 days" chip counts and names engines for the shown tab (`476f769f`), and "Last call" stays on one line beside a long repository name (`9cd06c74`). The signed strings did not change.

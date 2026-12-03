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

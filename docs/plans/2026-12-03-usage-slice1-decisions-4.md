# Usage slice 1, decisions round 4 (2026-12-03)

The answers Karthik gave through Plannotator on 2026-12-03, after the round 3
`--dev` review. This file is the record; the sheets themselves were scratch.

## Reading, and saying what is kept

| # | Question | Answer |
| --- | --- | --- |
| 1 | On a new install, may Hanger read session files while onboarding is still on screen? | "Wait until onboarding is finished" |
| 2 | Should the app say on screen what counting keeps? | "One line under the switch", picking this exact draft: "Hanger keeps the name and time of each call and the session's folder, not what was said. None of it is sent anywhere." |

With answer 1 he added a note asking for a progress indicator. It is being
researched separately and none of it is in this round.

## Probe, merging, speed tests, preview

| Question | Answer |
| --- | --- |
| When will you run the permission probe? | "proceed without this for now, we can do it later after the rest of the slices are done" |
| Does your go include merging into main? | "Yes, merge each slice into local main once its checks, review, screenshots, speed tests and your probe have all passed" |
| May I run slice 1's speed tests? | "Yes, try once" |
| May I update your preview window to take the screenshots? | "Yes, update it each time a slice's changes pass review" |

The probe stays a precondition of merging, so read together, no slice merges
before it has run. The merge answer covers local main only: pushing and
releasing are not covered.

## What answer 1 changes

Round 3 made the counting switch the only gate on reading. Reading now also
needs the `onboarding_complete` preference to be `"true"`
(`src-tauri/src/usage/store.rs` → `reading_allowed`). Counting is still on
unless it is stored off.

An install that finished onboarding on an earlier version needs nothing: at
launch the app skips onboarding only when that value is `"true"` (`src/App.tsx`,
`onboardingFinished`), and Import settings does not touch preferences.

Writing that key does not wake the counting thread: the answer asked only that
reading wait. A new install is first read when the first scan finishes, which
wakes the thread, or when the thread's idle minute next runs out, whichever
comes first. The read therefore overlaps a first scan that is still running at
that point, and a scan longer than a minute always is. A wake on the write was
built and then taken out (`docs/reviews/2026-12-03-dev-k97-usage-count-round4.md`,
finding 1): it started the first read as the first scan started.

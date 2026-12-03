# Usage slice 1, decisions round 3 (2026-12-03)

Karthik's page feedback on the slice 1 dev build, and the four answers given
through Plannotator the same day. This file is the record; the sheet itself
was scratch.

> **Superseded in part** by [decisions round 4](2026-12-03-usage-slice1-decisions-4.md): reading also waits until onboarding is finished.

## The feedback

1. On the usage banner: "think this banner is not needed, no one is using the
   hanger app yet, its in early stages".
2. On "Reading" in Settings → Permissions: "show this as checked with proper
   label, this feels like it an active state, like loading, it should be
   rather granted or pending etc with appropirate colours".
3. "not seeing a single usage statistic across the app".

## The answers

| # | Question | Answer |
| --- | --- | --- |
| 1 | Once the banner is gone, when does reading start? | **On from first launch.** Counting starts by itself; Settings → Data controls turns it off. |
| 2 | How do the Permissions states look? | **A · Tinted pill**: icon and word on a tinted background. |
| 3 | Which word replaces "Reading"? | **Allowed**, already on the Repositories row. |
| 4 | Plan the statistics screen (slice 2) next? | **Plan it now.** Nothing is built until the plan has been seen. |

## What answer 1 replaces

Slice 1 was built to "reading starts only after OK" (`usage_notice_answered`
gated every read). That ruling no longer holds. The counting switch
(`usage_counting`, on unless stored off) is now the only gate, so with it off
nothing is read.

The question sheet also stated that the branch is held from merging until the
permission probe shows macOS raises no prompt for `~/.claude` or `~/.codex`:
with counting on by default, such a prompt would reach a new user unasked.

## Pill colours

The sheet's picture showed these: Allowed green with a check; Not readable
amber with a warning triangle; Not checked yet neutral with a clock; No saved
key found and Turned off neutral with a minus. Not in the picture, and decided
by the session: Blocked and Blocked by macOS amber like Not readable, to match
the warning banner above them; Nothing to read neutral with a minus; Key saved
green with a check.

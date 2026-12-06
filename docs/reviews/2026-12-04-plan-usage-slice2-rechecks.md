# `--plan` re-checks, usage slice 2 (Show)

- Artifact: `docs/plans/2026-12-03-usage-slice2-show.md`
- Follows: `docs/reviews/2026-12-03-plan-usage-slice2.md`
- Reviewers: two fresh Code Reviewer subagents, read-only

This is the controller's summary of the two reports, not their text.

## Re-check 1, at `d7101dec`: Needs answers (Task 1 may start)

Blocking: a server declared only in a repository could never match a call; Details and the repository card counted a shorter window than the unused list; the launch guard compared `HOME` as text; the string pass came after the captures; no naming brief. Answered in `b7a4bdd0` and `41dc9aa4`.

## Re-check 2, at `41dc9aa4`: Needs answers for Task 4 only (Task 2 may start)

The five fixes held. New findings, and the controller's ruling on each in `768a93fa`:

| Finding | Ruling |
| --- | --- |
| The disabled menu could state a history date that Details contradicts (blocks Task 4) | No date when an engine not counted now holds older history |
| `cd` without `-P` in the launch guard lets one crafted `HOME` spelling pass | `cd -P` |
| Three Task 2 tests could pass against wrong code | Rewritten so they can fail |
| "Nothing held yet" constraint disagreed with the behaviour text | Constraint and design amendment narrowed |
| A held figure from a blocked folder said nothing about newer calls being unread | New line field `unread`; the line ends `, not read now` (draft string) |
| Repository card ownership relied on `root_id` and `scope`; no existence check | Decided by the row's file; the file must exist |

Reviewer's disclosure: its `git diff` output was auto-saved under `~/.claude/projects/.../tool-results/`, and it read that one file, which held only the diff. It opened no session files.

Not re-reviewed: the edits in `768a93fa`. The task reviews of Tasks 2, 4 and 7 are their first outside read.

# Shared checkout

More than one Claude Code session can be working in this directory at the same
time, and they commit to the same branch. `ListAgents` shows the others.

- **A gate result is valid only for the tree at the moment it ran.** If files
  changed underneath you — including a file another session is mid-edit —
  rerun or say the result is stale. Reporting a green from a tree that has
  since moved is fabricated evidence under `verification.md`. A red gate in a file
  you did not touch: check its mtime and `git status` before blaming your
  change; a peer's half-edit is the usual cause and clears on rerun.
- **Check before you assume authorship.** `git log` and `git status` show
  commits and modifications that are not yours. Do not revert, stash, or
  "clean up" changes you did not make; confirm whose they are first. **The
  log cannot tell you who wrote a commit**: every commit here authors as
  Karthik, so there is no session identity in it at all. Adjacency in the log
  is not evidence — a session inferred a neighbouring commit was a peer's,
  thanked the wrong party, and cancelled a planned task on that basis. If you
  need to know who wrote something, ask on `SendMessage`.

- **The "Previous session summary" is not yours either, and it is the more
  convincing lie.** `~/.claude/session-data/<date>-<project>-session.tmp` is
  keyed by **date and project, not by session**: one file per day that every
  session here writes to and the SessionStart hook injects into the next one.
  So a session that starts fresh inherits whatever another *live* session has
  been writing all day — its user dialogue, its peer messages, its Files
  Modified list. The log at least invites a guess; this arrives looking like
  memory.

  It ran both ways on 2026-08-28. `hanger-ai-06` started at ~11:00, was handed
  the 10:38 snapshot, and told a peer that eight Reach-card commits were its
  own — they were `hanger-ai-11`'s. `hanger-ai-11` had itself opened holding a
  predecessor's Origin/provenance dialogue ("i dont think we need the underline
  for the link"), a conversation it never had. By 10:48 the file held a third
  session's turn.

  **The quickest tell needs no shell**: the injected block carries a
  `**Started:**` line inherited from whoever created the file that day, not
  from you — it read `Started: 00:02` for sessions that began at 11:00. If that
  timestamp predates this session, the summary is not yours. Corroborate with
  `stat` and the `from-name=` values in the file: an mtime after you started,
  or peer messages you never received, settles it.

  Treat the summary as *a* session's history, never as *this* session's. Own
  only what is in your own transcript, and ask on `SendMessage` rather than
  inferring.
- **Stage by hunk in shared files, then commit with no paths at all.**
  `git commit -- <file>` scopes by file, not hunk, and commits the *working
  tree* version — it once swept a peer's `DESIGN.md` edits into another
  session's commit. For a file both of you have touched (`src/App.tsx` is the
  usual one):

  ```
  git diff <file> > p.patch
  # delete the hunks that are not yours
  git apply --cached --recount p.patch   # full context, never --unidiff-zero
  git diff --cached | grep <their marker>  # must return nothing
  git commit                              # no paths, no -a
  ```

  The last line is the part that is easy to get backwards. "Always commit
  with explicit paths" is right for a file only you have touched, and exactly
  wrong here: passing the path re-adds the whole working-tree file and throws
  away the hunks you just staged. Once you have staged deliberately, a bare
  `git commit` is what preserves that. `-a` is never right in this repo.

  Read that paragraph twice before you commit. On 2026-08-27 a session that
  had quoted this very rule to two peers an hour earlier then ran
  `git commit -m "…" -- <paths>` on its own carefully split index, swept a
  peer's entire uncommitted inspector-resize change into its commit, and
  broke the branch tip. Knowing the rule is not the same as following it at
  the moment you type the command.

- **`--recount` is only for a hunk whose body you edited.** The recipe above
  passes it unconditionally and that is wrong: on whole hunks kept intact,
  whose counts are already correct, `git apply --cached --recount` fails with
  "patch does not apply" while the same patch applies cleanly without it.
  Use `--recount` when you have deleted lines from inside a hunk, fix the
  `@@ -a,b +c,d @@` counts yourself and drop the flag when you have not, and
  never `--unidiff-zero` either way.

- **The `grep <their marker>` check is a denylist, and a denylist cannot see
  what you have not met.** It confirms the thing you were watching for and
  says nothing about the thing you were not. The 2026-08-27 split above was
  classified with a marker list written by hand — and the peer's work
  included an import the list had never heard of, so the hunk holding it was
  read as "mine" and kept whole. The grep came back empty and the commit was
  still wrong, in both directions: a marker list cannot see what a split
  dropped *or* what it kept.

  **Build the committed tree in isolation instead**, before you call it done:

  ```
  git worktree add --detach /tmp/verify-<sha> <sha>
  ln -s "$PWD/node_modules" /tmp/verify-<sha>/node_modules
  cd /tmp/verify-<sha> && npx vitest run
  ```

  Foreign content that references an untracked file fails to resolve there
  immediately — that is how the broken tip was caught, with fifteen test
  files unable to collect while the shared working tree stayed green,
  because the file exists here and not in the commit. Note the limit
  (hanger-ai-cf, same day): isolation catches an unresolvable import at once
  and semantic contamination only if a test covers it. It is strictly better
  than the grep and still not a guarantee.

  The same check catches the mirror-image mistake: committing a file that
  imports a new module of your own you forgot to `git add`.

- **`git diff` is "changes since the index", not "my changes" — and the index
  may not be yours.** A peer staged fifteen files mid-classification on
  2026-08-27. The hunk classifier then reported every hunk as mine and none
  as theirs, which looked exactly like a clean split and was an artefact:
  their work had already been subtracted from the comparison. Staging on that
  would have committed their entire change set under someone else's message.

  The property that makes this dangerous is that **it degrades toward false
  confidence as you make progress** — the more of anyone's work sits in the
  index, the cleaner the classifier looks. It is at its most reassuring when
  it is most wrong.

  Say `git diff HEAD -- <file>` when you mean everything uncommitted, and
  re-read `git diff --cached --name-only` *immediately* before classifying,
  not once ten minutes earlier: an empty index is not a state that stays
  true here. Note that the verification grep is unaffected —
  `git diff --cached | grep <marker>` compares the index against HEAD and
  means what it says. It was only the classifier's *input* that lied.

  What caught it was not a check firing. It was three facts that could not
  all be true at once: a peer's test present in the working tree, absent at
  `HEAD`, and absent from `git diff`. Reconciling the contradiction is what
  found the staged index — so when two readings of the tree disagree, chase
  it rather than picking the one that lets you continue.
- Say so before touching a file a peer is mid-edit on (`SendMessage`).

- **A brief that lets a subagent build must name where its build output
  goes.** On 2026-12-07 a `--dev` reviewer set `CARGO_TARGET_DIR` inside the
  checkout (`src-tauri/target-review-unused/`): 1,330 untracked files, not
  gitignored, that `gitleaks --no-git` would walk; its own `rm -rf` was
  denied. Put `CARGO_TARGET_DIR` (and any scratch) under the scratchpad in
  the brief, and check `git status --untracked-files=all` when it returns.

- **Concurrent subagents share one git index, and that inverts the rule
  above.** Two agents working in the same worktree on *disjoint* files must
  commit with explicit paths — a bare `git commit` commits the whole index,
  including whatever the sibling had just `git add`ed. The no-paths rule is for
  a peer holding hunks in the *same file*; it is the wrong instruction for
  disjoint concurrent work. Say which hazard applies when dispatching, not just
  which command to run.
- **`git commit -- <path>` cannot commit an untracked file** (`pathspec … did
  not match any file(s) known to git`). New files need `git add` first; then
  check `git diff --cached --name-only` lists only yours before committing.
- **A computed range silently absorbs a peer's commits.** Misreading the log is
  one hazard; the other is never reading it. A review package built from
  `BASE..HEAD`, a `git diff` across a span, a changelog generated from
  `git log` — each takes whatever landed inside the range, and nothing in the
  output marks it foreign. On 2026-08-26 a peer nearly sent this session's
  Cargo.toml and docs commits to a reviewer as its own plan's work, and this
  session generated a 284-entry changelog from a 542-commit range with no way
  to tell which entries were its own. Bound the range to your own commits, or
  say in the report that it may not be only yours.

- Agents read unexpected commits as a peer's. If you commit while a subagent
  runs, expect its report to attribute your work to a stranger.

- **Never copy whole files out of a worktree.** A worktree pinned at an older
  commit holds pre-change versions of files you have since committed, so
  `cp <worktree>/<file> <file>` silently reverts committed work — it looks
  like a normal write and nothing goes red. This reverted a just-committed
  interface narrowing on 2026-08-25; it was caught only by reading
  `git diff` before staging. Apply the same targeted edit to both trees
  instead, or `git -C <worktree> diff -- <file> | git apply`. Either way,
  read the diff before you stage: the working tree is the only thing that
  tells you what you actually changed.

- **Stage a shared file as an exact blob, and make the marker check a hard
  stop.** On 2026-08-28 a patch split's assertion failed inside a heredoc'd
  python, the `set -e` chain did not stop, the unedited patch was applied,
  the foreign-marker grep printed 2 — and the commit was made anyway, with a
  peer's `DESIGN.md` §7 entries inside it. Two local commits were rewritten to
  fix it. Instead: build the file you mean to commit (working tree minus the
  peer's block) and stage it with `git hash-object -w <file>` +
  `git update-index --cacheinfo 100644,<blob>,<path>`; then
  `git diff --cached | grep -c <marker>` must print 0 and the chain must
  `|| exit` on anything else before `git commit` is reached. And read
  `git diff -U0 <file>` first: a block the peer has since committed is not
  theirs to subtract — subtracting it stages a deletion of their work. The
  same day, minutes later, that check caught exactly that.

- **Integrate from the main checkout, by name, and expect a dirty tracked
  file to refuse it.** `git merge --ff-only <branch>` run inside a worktree
  merges into *that worktree's* branch and prints "Already up to date" when
  it is the same branch — `main` has not moved and nothing says so. Run it
  as `git -C <main checkout> merge --ff-only <branch>` and read `git log -1
  main` afterwards. A fast-forward is also refused outright when a peer
  holds uncommitted edits in a tracked file the merge must update; it cannot
  sweep them (unlike `git commit -- <path>`), so the only move is to wait
  for the holder, never to stash their work.

- **`cargo test` compiles `#[ignore]` tests, so a merge from `main` can break
  one nobody runs.** `agent_live_gemini.rs` arrived written against the old
  `drive` signature and the branch's `drive` took the thread's earlier turns
  (`fa1d5ae6`, fixed in `9fc38600`). After any merge, a compile of the whole
  test tree is the first gate, before a count.
- **A branch that predates other merges merges `main` in its own worktree
  first.** Resolve the conflicts there and rerun the gates on that tree,
  never in the main checkout (`3f724c32` before `147d26e4`, 2026-11-28).
  README figures are regenerated, never hand-resolved (`readme.md`); two
  branches each moved the command count from 53 to 56 when the merged
  figure was 59. In `docs/ipc.md` keep `main`'s numbers, append the
  branch's entries after them, then grep for `ipc.md entr` (it catches
  "entry 44" and "entries 38-43") to repoint citations to the entries that
  moved — `DESIGN.md` and `src/types/` cite by number.

- **`git checkout -- <path>` reverts to HEAD, so it discards uncommitted work
  — including your own.** Reverting a planted mutation this way on 2026-08-30
  deleted a feature written minutes earlier and not yet committed. It was
  caught only because a guard stayed red through what looked like a clean
  revert; had the plant been reverted before the generated file was rewritten,
  both sides would have agreed at HEAD and the work would have vanished with
  nothing going red. During a mutation proof the file always holds uncommitted
  work — that is what is being tested — so revert a plant by inverse edit,
  never by `checkout`. The path-scoped form took one file; `git checkout .` or
  `-- src/` from the same reflex reaches every peer's uncommitted work.


# Skills: skip hidden folders, keep `.system`; tell same-name rows apart

Karthik, 2026-12-07. Global › Unused in 30 days drew `writing-great-skills`
twice. Traced: two real folders of one name (`~/.agents/skills/` and
`~/.agents/skills/synced/<id>/`), drawn as identical rows because Global
de-duplicates by path (`ProfilePane.tsx` → `globalSkills`), and the same
skills walk also takes `.staging/.replaced-*` and `.trash` leftovers as skills
(`.claude/rules/known-debt.md`, last entry). He chose, in order: "skip hidden
folders and label same-name rows"; then, told that a blanket skip drops
Codex's bundled skills, "skip hidden, keep `.system`".

**Tasks 1–2 do not fix the reported duplicate.** `writing-great-skills` is two
real folders and stays two rows until Task 3. They remove the 11 leftover rows
the same walk picked up.

## The rule, and where it comes from

Below an engine's global skills folder, a directory whose name starts with
`.` is not walked, except `.system` directly under that folder.

This is what Codex does (openai/codex at `66f3af35d5`):
- `codex-rs/ext/skills/src/loader/discovery.rs`: the walk takes
  `prune_hidden_directories` from `HiddenDirectoryPolicy`, and
  `has_hidden_ancestor_below_root` drops any entry with a `.`-named ancestor
  below the root; `loader/host.rs` passes `HiddenDirectoryPolicy::Skip`.
- `codex-rs/skills/src/lib.rs`: bundled skills are installed to
  `CODEX_HOME/skills/.system` (`SYSTEM_SKILLS_DIR_NAME`,
  `system_cache_root_dir`), which Codex reads as a root of its own.

No other engine's loader was read for this plan. The rule is Codex's, applied
to every engine's global skills folder; that is the ruling, not a claim about
the others.

## Scope

- **In:** the global skills walk in `scanner.rs` (the `WalkBuilder` over
  `skills_path`, "3. Global Skills under skills/ folder"), and the store rows
  that walk wrote under paths the rule now excludes.
- **Out, and why** (`shared-asset-machinery.md`: name the other kinds):
  - The global subagents walk (`subagents_path`, same `.hidden(false)`
    shape): no leftover found there; not asked for.
  - The project walk (`WalkBuilder::new(root)`): it must enter `.claude/`,
    `.agents/` and other dot-folders to find anything, so the rule cannot be
    applied there as stated.
  - Rules and MCP servers: neither is found by this walk.

## Tasks

### Task 1 — the walk skips hidden folders below the skills root, keeping `.system`

- One predicate, `scanner.rs` → `pub fn hidden_below_skills_root(root, path) -> bool`
  (public so `tests/` can call it): true when a component of `path` below
  `root` starts with `.`, unless the only such component is the first and it
  is `.system`. Components of `root` itself are never looked at.
- The global skills `WalkBuilder` gains `.filter_entry(...)` using it, so a
  hidden directory is not descended into. `.hidden(false)` stays (the ignore
  crate's own hidden check runs first and would drop `.system`); the closure
  owns a clone of the walked `skills_path`.
- **Red first** (`src-tauri/tests/scanner_tests.rs`, fake home in this
  machine's shape: `.claude/skills` a symlink to `.agents/skills`): a global
  skills folder holding `a/SKILL.md`, `.system/b/SKILL.md`,
  `synced/x/.staging/1/.replaced-1/SKILL.md` (name `c`) and
  `.trash/9/d/SKILL.md`. The inventory's global skills are exactly `a` and `b`.
  Fails today (it holds all four).
- Unit test for the predicate: `.system/x` kept; `.system/.y/x` dropped;
  `x/.system/y` dropped; `.trash/x` dropped; a root that is itself under a
  dot-folder (`~/.agents/skills`) kept.

### Task 2 — the rows the rule excludes leave the store

Reaping is off (`HANGER_ENABLE_REAP`), so rows the walk stops finding stay in
`assets` and keep counting (`count_assets` reads the table; the list reads
the live scan). A walk-only fix would make the list and the heads disagree.

- After the global skills walk, delete rows with `category = 'skill' AND
  scope = 'global'` whose `abs_path` is at or under the **canonical** skills
  folder (stored paths are canonical: `~/.claude/skills` etc. resolve to
  `~/.agents/skills`) and for which the Task 1 predicate, applied to the path
  below that folder, is true. Same predicate, so the walk and the cleanup
  cannot drift.
- Shape it on `preferences.rs` → `forget_moved_folder`: one `BEGIN IMMEDIATE`
  transaction, the rows' `links` deleted first (`links.asset_id` references
  `assets(id)` with no cascade and foreign keys are on, so a bare delete fails),
  prefix matched with `substr`, not `LIKE` (the synced id holds `_`). The
  error is not discarded with `let _`.
- This is not reaping: a row is deleted because the rule excludes its path,
  not because a walk failed to see it, so an interrupted walk or an unmounted
  volume cannot trigger it.
- **Red first:** seed the store with a row at an excluded path carrying a
  `links` row, and a `.system/x` row; scan; assert the excluded row and its
  link are gone and the `.system` row stays.
- The search index needs nothing: `search::index_inventory` rebuilds from the
  walk's inventory. The Unused reply does: `usage/show.rs` reads `assets`, so
  without this task its figures keep counting the 11 rows.
- The same commit moves `known-debt.md`'s last entry: the `.staging`/`.trash`
  half is fixed, the same-name half stays open until Task 3.

### Task 3 — same-name rows say which folder they are

After Tasks 1–2, `writing-great-skills` is still two real folders. Its two
rows need to differ. **Not built until Karthik picks a rendered option**
(`design-options-before-building`; a new label gets a naming brief,
`ui-copy.md`). Options to render at true width: the folder under the skills
root on the row's second line (`synced/73ef…`), middle-truncated; or the
`~`-folded path in a tooltip only.

**Picked 2026-12-07.** Three were rendered in the dev app
(`docs/evidence/2026-12-07-same-name-labels/`, local-only): A, the whole
`~` path as the line-1 chip, which cut off the part that differs; B, the
folder below the shared ones as the chip (`skills`, `skills/synced/73ef…`);
C, the same folder in front of the description. Karthik: "go with B, add
the tooltip". Built as `listRowCopy.ts` → `sameNameFolders` and
`ListRow`'s `chipTitle`, the `~`-folded path as the chip's `title`. Global's
Skills group only: the Not loaded, kept-skill and repository rows draw no
chip (`known-debt.md`).

## Exit criteria

1. Tasks 1 and 2 tests went red, then green; each production change has a
   planted mutation recorded in its commit body.
2. Per-kind counts from the real store after one dev-app scan, against the
   baseline taken 2026-12-07 before any change:

   | category | scope | before | expected after |
   |---|---|---|---|
   | rule | global | 3 | 3 |
   | rule | project | 19 | 19 |
   | skill | global | 606 | 595 |
   | skill | project | 218 | 218 |
   | subagent | global | 302 | 302 |
   | subagent | project | 4 | 4 |
   | tool | global | 81 | 81 |
   | tool | project | 2 | 2 |

   The 11 rows expected to go: 7 under
   `~/.agents/skills/synced/<id>/.staging/`, 4 under `~/.agents/skills/.trash/`.
   The 7 `.system` rows stay (6 on disk, plus `plugin-creator`, stale). Any
   other move is a blocker (a peer's scan can move these; re-capture before
   starting). Read the counts straight after the branch build's scan and name
   the processes running: the installed release app (`/Applications/Hanger
   AI.app`) shares the store and still walks hidden folders, so its next scan
   puts the 11 rows back until a release carries this fix. Do not quit it.
   The Unused reply's skills figure drops by the `.trash` `artifact-emulator`
   rows it held.
3. The four pinned gates on the final tree.
4. Task 3 only after Karthik's pick.

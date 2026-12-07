# `--plan` review: 2026-12-07-skills-hidden-folders

- Artifact: `docs/plans/2026-12-07-skills-hidden-folders.md`, as first written (untracked at review time; amended after this review)
- Pinned ref: working tree at `fddaad0f` (branch `k97/usage-unused-opencode`)
- Reviewer: independent (fresh `general-purpose` subagent, read-only)

---

# `--plan` gate: `docs/plans/2026-12-07-skills-hidden-folders.md`

**Verdict: Needs answers.** The plan has two gaps, and both have a clear fix. Task 2's delete can fail silently, and exit criterion 2 can be undone by the release app, which is running. Each blocker below comes with a proposed amendment, so one round of edits should be enough. Nothing here needs a new product ruling from Karthik.

## Blocking

**B1. Task 2's delete fails silently when an excluded row has a `links` row.**
- `links.asset_id INTEGER NOT NULL REFERENCES assets(id)` has no cascade (`preferences.rs:310`).
- Every store connection runs `PRAGMA foreign_keys = ON` (`preferences.rs:192`), including the scan's (`connect_for_scan` calls `connect()`, `preferences.rs:203-206`).
- So a plain `DELETE FROM assets` on a row that has a link fails with an FK error. The scanner's write sites use `let _ = store.…`, which discards the error and leaves the row in the store.
- Today's 11 rows have no links: my query of `links` for their ids returned nothing. Exit criterion 2 therefore cannot catch this, and the Task 2 red test as written would pass on a naive delete.
- A pattern for this already exists: `forget_moved_folder` (`preferences.rs`, beside `AT_OR_UNDER`). It deletes the links first, then the assets, in one `BEGIN IMMEDIATE` transaction, and matches by `substr` rather than `LIKE`. That matters here because the synced id contains `_`.
- **Proposed amendment:** Task 2 follows that shape. Its red test puts a `links` row on the excluded asset.

**B2. The release app can undo exit criterion 2.**
- `ps` shows `/Applications/Hanger AI.app` (pid 53719, started 12:54) running beside the dev app (pid 19480; `lsof` puts its working directory in this worktree's `src-tauri`, so it is this branch's build).
- Both use the same store (bundle id `com.rkarthik.hanger`). The release build still walks hidden folders, so any scan it runs puts the 11 rows back and 595 returns to 606.
- **Proposed amendment:** the criterion says to read the counts straight after the branch build's scan and to name which processes were running. It also records that until the update ships, a scan by an older build re-inserts the rows. Don't quit the release app (`verifying-ui.md`).

## Assumptions checked

| Assumption | Result | Evidence |
|---|---|---|
| Codex citations at `66f3af35d5` | Hold | The SHA resolves (2026-12-07). `discovery.rs:25,81-83,120-126,185`: `HiddenDirectoryPolicy`, `prune_hidden_directories`, `has_hidden_ancestor_below_root`. `host.rs:176`: `HiddenDirectoryPolicy::Skip`. `skills/src/lib.rs:63,69-75`: `SYSTEM_SKILLS_DIR_NAME = ".system"`, `system_cache_root_dir`. Codex both prunes and filters afterwards (`:126`); "prunes" is close enough. |
| `filter_entry` works with this `ignore` | Holds | `ignore 0.4.35` (Cargo.lock). `walk.rs:1072` defines `filter_entry` and documents that a failing directory is not descended into. `skip_entry` (`walk.rs:1175-1178`) returns early at depth 0, so the root is never filtered. The ignore check runs before the filter (`:1188`), so `.hidden(false)` must stay or `.system` would be lost before the filter sees it. The closure must be `'static + Send + Sync`, so it has to own a cloned `PathBuf`. |
| Rows the walk stops finding stay and are counted | Holds | `reap_stale_assets_on` does nothing unless `HANGER_ENABLE_REAP` is set (`preferences.rs:1630-1651`). `count_assets` reads the table. |
| How `abs_path` is stored | Canonical | `upsert_asset(..., &parent_dir_canon, ...)` (`scanner.rs`, global skills walk). `~/.claude/skills`, `~/.codex/skills` and `~/.gemini/skills` are all symlinks to `~/.agents/skills`, and all 11 rows are stored as `~/.agents/skills/...` under root 9480 (`~/.agents`, engine_global). Task 2's prefix must be the **canonical** skills root. Task 1's predicate gets the **walked** `skills_path`, and entry paths start with it. |
| Other engines' skills folders reach the same store root | Yes | When the folder is a symlink into `~/.agents`, `skills_shared` sends rows to the shared root. On a machine where they are real directories, rows sit under the engine's own root and the canonical prefix still matches. The sweep runs once per engine pass; that repeats but does no harm. |
| The search index needs the delete | No | `search::index_inventory` (`search.rs:96,114`) deletes every non-`mcp_tool` row and rebuilds from the walk's inventory (`lib.rs:1650`). Strike the "check whether" line in Task 2. |
| `unused_assets` reads `assets` | Yes | `show.rs:730` calls `asset_rows(conn, "WHERE a.category IN ('skill','subagent') …")` and skips a row only if its `SKILL.md` is missing (`:740`). All 11 `SKILL.md` files still exist (`find` under `~/.agents/skills`). So without Task 2, the Unused figures would keep counting them while the list (which uses the inventory) hides them. This is a second reason for Task 2 that the plan doesn't mention. |
| Subagent walk has no hidden leftovers | Holds | 0 global subagent rows with a dot-folder below `agents/`. |

## Non-blocking notes

1. **".system skills stay: six" is wrong for the store.** There are 6 folders on disk, but the store holds 7 `.system` rows. `plugin-creator` (id 11329, last seen 2026-10-23) is stale and no longer on disk. All 7 stay, so 595 is still correct; only the sentence needs fixing.
2. **Success-criteria figures check out.** Baseline right now is 606/218/302/4/81/2/3/19, matching the table. Global skill rows with a dot-folder below `~/.agents/skills` number 18: 7 `.staging/.replaced-*`, 4 `.trash`, 7 `.system`. So exactly 11 go, and 606 − 11 = 595.
3. **Make the sweep precise.** Use `category = 'skill' AND scope = 'global'`, find rows with `AT_OR_UNDER(canonical skills root)`, then apply the same Rust predicate to the path below that root.
   - The unit case "a root under a dot-folder is kept" protects Task 2, not Task 1, because the walk never filters depth 0 anyway.
   - Without it, a sweep that checks the full stored path would delete `~/.agents/skills/*` and `~/.gemini/config/skills/*`.
4. **Strengthen the Task 2 red test.** The kept row should be a `.system/x` row, not a plain one, so the `.system` exception in the sweep is actually tested. Add the links row from B1.
5. **Task 1 test fixture.** Build the fake home in the real machine's shape, with `~/.claude/skills` as a symlink to `~/.agents/skills`, so the shared-root path and the walked-versus-canonical difference are both exercised. Moving `HOME` to a throwaway applies (`verifying-ui.md`, fake home).
6. **Where the predicate lives.** The unit test needs the predicate to be visible: either a `pub(crate)` with an in-file `#[cfg(test)]` test, or `pub` for `tests/`. Pick one.
7. **Add an Unused check to the exit criteria.** The report started from Global › Unused. One check is cheap: the `.trash` `artifact-emulator` rows drop out of the Unused skill figure.
8. **Say plainly that Tasks 1–2 do not fix the reported duplicate.** `writing-great-skills` is two real rows (11396 at `~/.agents/skills/…`, 14390 at `…/synced/73ef…/…`). It stays doubled until Task 3. The plan says this in Task 3; the opening paragraph should too, so nobody reports "duplicate rows fixed" after Tasks 1–2.
9. **known-debt.md.** Its last entry covers both defects (the 7 `.staging` rows and the same-name rows). The plan should update it in the Task 2 commit: the `.staging`/`.trash` half is fixed and the same-name half stays open until Task 3.

## Scope

- Nothing the user asked for is dropped.
- Task 3 waits for a naming brief and a rendered pick. The user approved the direction ("show which folder each is from (e.g. 'synced')"), and `ui-copy.md` still requires a brief and sign-off for a first-time label, so waiting is right.
- The plan adds nothing that wasn't asked.
- The project walk and the subagent walk are excluded, each with a reason, as `shared-asset-machinery.md` requires.

## Simpler path

No smaller change fully works.
- A walk-only fix leaves both the heads and the Unused figures counting the 11 rows.
- A one-off `user_version` data migration would be undone by any older build's scan (B2) and would not cover other machines that get new leftovers later.
- Pruning in the walk plus a path-predicate sweep is the minimum. The sweep should reuse the `forget_moved_folder` shape rather than add a new delete helper.

---
Not checked: whether Claude Code or Gemini load `.system` or nested `synced/<id>/` skills. The plan applies Codex's rule to every engine as a ruling, not a claim, and I didn't build or run anything. Risk: the release app (pid 53719) will put the 11 rows back on its next scan until 0.12.x ships with the fix.

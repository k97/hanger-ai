# Known debt

Carried from `AGENTS.md` (archived 2026-08-16); each item checked against the
tree that day. `docs/findings.md` holds the longer record of defects
deliberately left unfixed.

- `project_footprints` (the Agent type) still carries retired vocabulary
  across ten files in `src/`, `src-tauri/src/` and `src-tauri/tests/`.
  Rename to `project_paths`, or drop it with the Agent type, the next time
  that pane area is reworked. Not user-visible.
- Sixteen counting sites are enumerated in `docs/diagnostics/count-paths.md`.
  Consolidating them precedes building any new counting surface. The same
  diagnostic attributes a 1-asset delta to "client-side deduplication in
  RepoPane.tsx" with no line quoted — unproven; resolve alongside.
- Resolved: `get_inventory` once omitted rows with `parse_status = 'failed'`
  while `get_asset_counts` counted them. Failed assets are assets;
  `scanner_tests.rs::test_inventory_failed_assets_returned` and
  `::test_count_assets_failed_parse_rows_included` pin both sides.
- The scan warnings panel once showed 10 warnings for a root with 9 failed
  rows — a warning from another scope leaking into a project-scoped panel.
  Not re-verified since it was recorded.
- Non-blocking diagnostics use `DisclosureBanner`. Do not build a new banner,
  alert, or modal for warnings, parse errors, or status notices. The rule has
  no detector (`.claude/DESIGN.md`, "Not implemented"); the link map's notice
  card is a stated exception, and `docs/findings.md` discusses amending the
  rule.
- `transactional::write_transactional` keeps its backups in the relative
  path `.hanger/backups`, which resolves against the process's working
  directory, not the target's folder or the app's data directory. It has
  three call sites, all in `lib.rs`: two in `execute_deploy` (the symlink
  deploy and the copy deploy) and one in `execute_deploy_merged_rule`.
  Nothing under `src-tauri/src/` sets the working directory, so where a
  deploy's backup lands depends on how the app was started;
  `docs/plans/2026-11-24-context-control.md` (Task 4) gives that as `/` for
  an app opened from Finder, which was not measured for this entry.
  `docs/findings.md` F51 records the same path from the test side. Recorded
  2026-11-24 and not fixed: `transactional.rs` is unchanged. The config
  writer added that day, `mcp::switch::apply`, takes its backups folder as
  a parameter and refuses one that is not absolute.
- Found by a cold read of `src/` and the dev-app screenshots on 2026-11-25, while
  folding Engines into Global (`docs/plans/2026-11-25-ia-engines-into-global.md`,
  "Sorted" › Hygiene). None is fixed. Claims marked † come from the cold read
  and have not been checked against the code since:
  - Resolved by removal: `AssetRow` declared `onLink` and `onUnlink` but
    never rendered them, so RepoPane's "Unlink Asset" confirm modal could
    not be reached. Both went in Task 4 of
    `docs/plans/2026-11-26-global-list.md`, `AssetRow` retired and the dead
    modal with it; unlinking from a repository has no surface until one is
    designed. The backend's `remove_deployed_asset` is untouched.
  - The Agents category has no tab in `CategoryFilterCards`, so ProfilePane's
    Agents group renders only from a saved `global:Agents` preference. Checked.
  - A repo's MCP rows have no annotation and no tool count, so they draw no
    engine marks and no tool figure (the "Registered in" and "Tools" columns
    this once described went with Task 4 of
    `docs/plans/2026-11-26-global-list.md`). †
  - The internal category id "Tools" leaks into ReviewInspector
    ("Broken link · Tools"). †
  - "Link an asset from Global" on an empty repo stages the repo, but the
    cap's Link to… resets it to `undefined`. †
  - Config-problem rows on Global › MCP servers name a file but can't be
    clicked: no Reveal, no Open. †
  - In MCP mode, the strip's "Needs review" pill counts disagreeing servers,
    which are not Needs review issues, while the rail badge counts issues. †
  - One `stateFilter` in App is shared by Global and repos, so a legend filter
    set on Global stays on when a repo opens. †
  - The repo screen for `~/Work/Projects/rkarthik` showed "1 assets in
    rkarthik", "Skills · 0" with skills listed under it, and "Showing 124 of
    1". Seen in the dev app, not traced.
  - Dev only: after many Vite hot reloads, the dev app stayed on "Scanning
    your machine" with a growing queue until it was restarted.
- Claude.ai connectors carry no reach entry for Claude.ai in `get_asset_annotations`:
  every engine reads "cannot read this format", Claude Code included, although
  `claude mcp get` lists them among Claude Code's configured servers ("claude.ai
  Claude Docs", …). So with Claude.ai picked, its own tile cannot lead those rows,
  and the rows reach the Claude.ai lens only through its engine context. Seen in
  the dev app on 2026-11-25 after `get_engine_contexts` landed; not traced in
  `annotations.rs`. Whether Claude Code loads a connector depends on sign-in, so
  the fix needs a ruling on what "reached" means for vendor-hosted servers.
- The release build's first launch on 2026-11-26 (opened with `open`, as Finder
  does) stayed on "Scanning gemini-superpowers-antigravity · 1 queued" with 0
  assets shown for over 8 minutes. The process had no children, every thread was
  parked, and it used about 0.3 s of CPU in 4 minutes. The store already held
  1,158 asset rows. Killed and reopened, it scanned normally within seconds and
  switched a Claude Code server off and on. Evidence:
  `docs/evidence/2026-11-25-engines-ui/50-release-first-launch-stuck-scanning.png`.
  Traced 2026-11-27: not a scan defect. The root is
  `~/Documents/gemini-superpowers-antigravity`, and the first read of a
  `~/Documents` path from an app macOS has not seen raises the Documents
  permission prompt and holds the call until it is answered. A fresh local
  release build reproduced it: the prompt appeared, and `sample` showed the
  scan thread in `scanner::is_broad_root` → `std::fs::read_dir` →
  `__open_nocancel` (`project_pass`, called from `scan_targets`). Answering it
  let the scan finish. On 2026-11-26 the app was opened by a session driving
  the screen, so the prompt most likely sat unseen. A local build is ad-hoc
  signed under a new code identity each time, so it asks again; the CI-signed
  release asks once per install. Still open, and a product question rather than
  a defect: while the prompt waits, every asset stays hidden, because results
  land only on `scan://complete`.
- ProfilePane's group-header figures fall back to the rows on screen before
  `get_asset_counts` answers (and RepoPane's, the same way, hoisted into
  `skillsHeadFigure` and its siblings by Task 4 of
  `docs/plans/2026-11-26-global-list.md`; they read `assetCounts ? … :
  sorted*.length` inline before it): `skillsHeadFigure`, `toolsHeadFigure`,
  `rulesHeadFigure` and `subagentsHeadFigure` read `assetCounts ? … :
  sorted*.length`, and the headers and their GroupTicks ticks print that
  figure. This predates the overview card: the headers carried the same
  ternary inline before `feat(global): tick marks beside the list jump
  between its groups` (2026-11-26) hoisted it so header and tick share one
  source. `no-frontend-counting.test.ts` does not catch it. Its assignment
  rule matches only identifiers containing `count` or `total` (`const
  fooCount = rows.length`), and these are named `*HeadFigure`; its heading
  rule matches only a bare `· {xs.length}` / `· ${xs.length}`, which the
  inline ternary never was. Fix by drawing no figure until the backend
  answers, and widen the guard in a separate, reported commit.
- Left by the Agent-providers branch (0.9.2), found by its `--dev` gate and not
  fixed. `engine_status::stream::run_streaming` and `Ended` lost their only
  production caller when the `claude --bare` run was retired; about 98 lines are
  now kept alive by `engine_stream_tests.rs` alone, and `CancelToken` is public
  for `McpChild`. The mock-provider harness (`Step`, `Seen`, `Mock`, `serve`,
  `read_request`) is copied across `agent_runner_tests.rs`, `agent_run_tests.rs`
  and `ai_key_leak_tests.rs`, and `agent_dev_mock_tests.rs` has a fourth shape;
  `push_assistant` is identical in the three wires, `unreadable()` is defined in
  both `agent/run.rs` and `agent/models.rs`, and `get_ai_key_status` repeats
  `ai_key_states`' body. `Reply::text`, `mcp_client::pid()` and
  `KeyError::Refused` (the same code as `Unavailable`) are read only by tests or
  by nothing. A key shown as "No key saved." can also be a locked or denied
  Keychain with no shell key (`key::resolve_key` treats a Keychain error as
  absent). The Settings and Agent ready lines name the stored model, which a run
  replaces with the default when the stored one is no longer listed. Karthik's
  eyes still owe the screen geometry in `docs/plans/2026-11-30-agent-providers-screenshots.md`.
- `PromptInput`, `ConversationEmptyState` and `Conversation`'s default follow mode are drawn only by the Design system page since the Agent screen went (`9434c0c3`). They stay because `design-system-coverage` requires a specimen for each; delete them together with their specimens, tests and `DESIGN.md` paragraphs.
- Two skill folders with one name drew two identical rows in Global (the
  list removes duplicates by path, `ProfilePane.tsx` → `globalSkills`, since
  `325ed19b`). Traced 2026-12-07 from "Unused in 30 days" showing
  `writing-great-skills` twice: one copy in `~/.agents/skills/`, one in
  `~/.agents/skills/synced/<id>/`, a bucket another app syncs. Fixed for
  Global's Skills group by Task 3 of
  `docs/plans/2026-12-07-skills-hidden-folders.md`: each copy carries its
  folder as the row's chip (`listRowCopy.ts` → `sameNameFolders`), the whole
  path on hover. Still open: the Not loaded, kept-skill and repository rows
  draw no such chip, so two copies there still look alike; and two folders
  whose long names start with the same four characters share a chip
  (`73ef…`), told apart only by the hover path. The same walk also took the bucket's
  `.staging/.replaced-*` leftovers (7 rows) and `~/.agents/skills/.trash`
  (4) as skills. That half is fixed by Tasks 1–2: the global skills walk
  skips hidden folders except a top-level `.system`, and each scan deletes
  the rows an older walk wrote there. The installed release app shares the
  store and writes them back on its next scan until a release carries the
  fix.

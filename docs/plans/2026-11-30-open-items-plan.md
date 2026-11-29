# Open items, 2026-11-30

Karthik's order (2026-11-30): work through everything open in `docs/TODO.md`,
decide without waiting, finish what can be finished without a live sign-in or a
store migration. Branch `feat/open-items` from `79a171b0`, worktree
`v092-open`. Another track (`feat/agent-providers`) owns `AgentPanel.tsx`, the
Agent files, `SettingsPane.tsx`, `src-tauri/src/agent/` and the claude
readiness code; a third (`feat/settings-redesign`) owns the Settings screen's
layout. This plan stays out of all three.

Baseline per-kind counts, read-only from the real store before any work:
rule|global 3, rule|project 19, skill|global 573, skill|project 218,
subagent|global 302, subagent|project 4, tool|global 75, tool|project 2. The
app is never started here, so the store cannot move; the same query is rerun at
the end.

Outcomes: DONE (already, with the commit), NOW (this branch), WAIT (needs
Karthik, a live sign-in, a running build, or a design ruling), SUPERSEDED or
WONTFIX (with the reason), LARGE (bigger than a small fix; left open).
The Outcome column is the plan; the Result column is filled in as items land.

| Entry | Outcome | Why |
|---|---|---|
| T1 findings cite AGENTS.md | NOW | Four citations, still present; docs only. |
| T2, T4, T5, T6, T22 | DONE | Already marked CLOSED in TODO. |
| T3 Needs review asserts 0 during the first scan | NOW | `review-total` and the foot line still print totals before `scannedAt`. |
| T7, T8, T9 Discovery icons | SUPERSEDED | The Discovery page was removed in `5d6acc98`; `DISCOVERY_ICONS` is gone. |
| T10 MCP redesign leftovers | WAIT | Karthik's eye on eight items and a spec-vs-code ruling. |
| T11 MCP strings unsigned | WAIT | A signing pass over about thirty strings; his. |
| T12 v4 hardening | DONE | Every sub-item is struck through with its commit. |
| T13 three never-iconed states | WAIT | Needs a ruling on screen. |
| T14 gel meter snaps | NOW (low) | Decide what animates; screenshot owed. |
| T15 splash screen | WAIT | Window-vs-webview ruling and a cold launch. |
| T16 Link2Icon blink | WAIT | Needs a running build and a real link write. |
| T17 review kinds | LARGE | Fifth to seventh `IssueKind`, sidebar, legend, inspector; Karthik deferred it on 2026-11-28. |
| T18 context control slices 2-6 | LARGE | Features, absorbed by the T20 plan. |
| T19 engine status | DONE for the CLIs (`a9bcf2db`); the apps are LARGE | Remainder is a new surface. |
| T20 harness research and plan | DONE | `e673e207`, approved in round 43. |
| T21 PostHog vs GA4 and Sentry | WAIT | A product decision. |
| T23 ask about A2UI | DONE for phase B (`80dda22e`); stays a standing trigger | |
| T24 Gemini CLI detected by `~/.gemini` | NOW, measured | Throwaway-HOME runs of `agy` and `gemini` first; stop if the footprints do not separate. |
| T25 nested-paths list keyboard scroll | NOW | `tabIndex` and an accessible name; the string goes in the naming addendum. |
| T26 window drag follow-ups | NOW for 2 and 3; WAIT for 1 | Clamp to `visibleFrame`; remove the unused capability in its own commit; the double-click glitch needs real presses. |
| T27 approval band | NOW for the stacking notice; WAIT for the Decline | The first-click Decline has no found cause and needs a running build. |
| T28 Gemini per-project write live | WAIT | Needs a trusted folder and Gemini signed in. |
| T29 duplicate-looking rows, tooltips | NOW, small | Name the source file on each row; tooltips clear of the next row. Screenshot owed. |
| T30 flaky probe and stream tests | NOW | Find the timing assumption and make it deterministic. |
| T31 Status rows below the fold | NOW | The popover form has no max height; screenshot owed. |
| T32 `CLAUDE_CODE_CHILD_SESSION` | DONE | `495898e1`, pinned by `mcp_entry_live.rs`. TODO entry marked. |
| T33 Codex on-switch writes `enabled = true` | NOW | |
| T34 kinds rows overflow | DONE | `ed6965dd`. |
| T35 card headline counts MCP only | NOW | Backend sum with the skills estimate; screenshot owed. |
| T36 kept skill offers Install | DONE | `51eec15e`. |
| T37 "This repository" when git tracks the file | NOW | |
| T38 Remove on repository rows | NOW if the write path allows; the live check per engine is WAIT | |
| T39 wording for three approval cards | NOW | Through the naming addendum, with tests. |
| T40 Gemini user-scope variable references | WAIT | Needs a live run from a trusted folder. |
| T41 failed "Add to" read | DONE | `7379f26a`. |
| T42 bare `$NAME` secret vs reference | NOW, opus review | Per engine, from its docs. |
| T43 repository header and URL flags | WAIT | Needs live runs per engine. |
| T44 plugin pre-check races the lock | NOW | |
| T45 Engines have no Agent tab | WAIT | Needs an engine inspector, which does not exist; also in the Agent track's files. |
| T46 interrupted run files | WAIT | The whole sweep lives in `src-tauri/src/agent/`, which the other track is rewriting. Reported, not built. |
| T47 Gemini list_changed | WAIT | Needs a signed-in Gemini. |
| T48 Reach picks CLAUDE.md as `via_root` | NOW | `reach_iso_layout_tests.rs`. |
| T49 keyed live run | WAIT | Needs a real API key. |
| T50 "Not measured" on Codex | NOW | Wording through the naming round; screenshot owed. |

## Groups

Each group has one sonnet implementer and one scoped sonnet review. T42 gets
one opus review as well. Implementers commit by explicit path, red first, and
return their strings; the naming addendum is written once, by the controller.

- R1 Reach and tests: T48, T30, T24.
- R2 Switch writes: T33, T44.
- R3 Secrets: T42.
- R4 Add and remove: T37, T38, T39.
- U1 Overview card: T31, T35, T50.
- U2 Small UI: T3, T25, T26, T27, T29, T14.
- Docs: T1, and every TODO entry marked as it lands.

## Rulings

Made by the controller under Karthik's order of 2026-11-30; the two that touch
behaviour are also in the naming round's "0.9.2 open items" section
(`docs/plans/2026-11-28-naming-round.md`, main checkout).

- **O1 (T42).** A bare `$NAME` is a reference only where the engine's own docs
  say it expands: Gemini CLI. Claude Code (`${VAR}` only), Codex (named
  variables, no inline expansion) and Antigravity (undocumented) read it as a
  literal; the other 13 scanned hosts were not researched and read it as a
  literal. One table, `registry::expands_bare_ref`, serves the scan and the
  copy. A Gemini reference must be upper case (`$GITHUB_TOKEN`); a lowercase
  `$ecret123` is judged as a possible secret.
- **O2 (T24).** Gemini CLI's root counts only when `settings.json` or
  `projects.json` sits in `~/.gemini`, from measurements in throwaway homes. The
  fixture home gained an empty `projects.json`, a forced edit named in
  `c5b813e9`.
- **O3 (T33).** An on switch straight after Hanger's own off, with the file
  untouched since, gives back the bytes the off replaced; after any other edit
  it writes the key as before. No store migration.
- **O4 (T35).** The headline sums MCP servers and the skills estimate in Rust
  (`EngineContext.with_skills`); the "at most" case reads only in the tooltip.
- **O5 (T37).** An unlinked repository path reads as not tracked; the write still
  refuses with its own reason.
- **O6 (T39).** Already done by P3 addendum 2 (`fbb751b9`, `dc130642`); no change.
- **O7 (T46).** Skipped: the whole sweep is in `src-tauri/src/agent/`, which the
  other track is rewriting.

## Results

| Entry | Outcome | Commit |
|---|---|---|
| T1 | Done | `0a85abd0` |
| T3 | Done, summary and chips | `03ee82c0`, `61a0b263` |
| T14 | Done, class contract; screenshot owed | `cf587efa` |
| T24 | Done | `c5b813e9` |
| T25 | Done; screenshot owed | `1e11e1ba` |
| T26 | Items 2 and 3 done (clamp, capability); item 1 open | `64e8f9ae`, `3477c1c2`, `47ade2b3` |
| T27 | Stacking done; first-click Decline left open, no cause found | `a83554e5` |
| T29 | Row source done; tooltip placement left open | `4f144cc5`, `5a40fd66` |
| T30 | Cause named (syspolicyd kills a binary whose hard link was removed mid-scan); fixed; the SIGINT tail test still flakes once in 30 | `7fd173fd`, `b06b7375` |
| T31 | Popover now scrolls; screenshot and built-app checks owed | `2e1f07cb` |
| T33 | Done | `6d732580`, `c790eb52`, `0b2db921` |
| T35 | Done; screenshot owed | `0dfbc5c7`, `b97f61b6`, `3194a2e8` |
| T37 | Done; screenshot owed | `a84599ec`, `2ed43488`, `b6f836a7` |
| T38 | Done for Codex and Gemini CLI (the only engines with a project-scope remove); screenshot owed | `23e0f021`, `bb116a64` |
| T39 | Already done | `fbb751b9`, `dc130642` |
| T42 | Done; no live engine run | `061cafe7`, `8899312a`, `db3ed4e5`, `13494c37` |
| T44 | Done | `2a7a1fbe` |
| T48 | Done | `a602db50`, `076f3e99` |
| T50 | Done; screenshot owed | `65546748`, `cfe78194` |

Everything marked WAIT in the table above stays open, with the reason given
there. The `--dev` review of this branch is `docs/reviews/`.

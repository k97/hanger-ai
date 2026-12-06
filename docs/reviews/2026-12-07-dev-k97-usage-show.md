# `--dev` re-review: k97/usage-show

- Artifact: `git diff 346d0ccf..0bbd9ee6 -- . ':!docs/reviews'`, merge commit `67f62ec6` (`main` at `13ff4e61`), and 35 running-app screenshots under `docs/evidence/2026-12-06-usage-slice2/`
- Pinned ref: `67f62ec6a8ce5d36441d69dc8ed53f9484c14e87`
- Prior review: `docs/reviews/2026-12-04-dev-k97-usage-show.md` (`346d0ccf`, **Trim first** on Findings 1 and 2)
- Reviewer: independent (fresh `Code Reviewer` subagent, read-only)

---

**Verdict: Ship.** Both blocking findings from `346d0ccf` (Findings 1 and 2) and the documentation nit (Finding 6) are resolved, the four pinned gates pass on `67f62ec6` (including `cargo test`, which had flaked under load on `346d0ccf`), and the owner's merge conditions (checks, review, screenshots, speed tests, Task 8 name probe, and session-folder permission probe) are all satisfied. No new code was introduced in `346d0ccf..0bbd9ee6`.

### Prior blockers & conditions verified

1. **Finding 1 (screenshots of the tip) — Resolved.**
   Inspected all 35 PNGs in `/Users/karthik/Work/Labs/hanger-ai/.worktrees/usage-show/docs/evidence/2026-12-06-usage-slice2/` captured on `67f62ec6`:
   - `01`–`05` (dark/light): Details → Usage first in tab for called skill, uncounted-loader skill (`Codex` / `Not counted`, no `0`), subagent (`Requests for this subagent`), server (`2 tools called`), and two-engine server (`since 7 Nov` head, `Claude Code 10`, `Codex 15 since 27 Nov`). `9cd06c74` ("Last call" stays on one line beside truncated `in harbor-app-with-a-rather-long-repositor...`) is confirmed in `01`, `03`, and `04`.
   - `06`–`07` (dark/light): View menu enabled (`Everything` / `Unused in 30 days`) and disabled (`Waiting for the session files to be read.`).
   - `08`–`10` (dark/light): Filtered list at All, MCP per registration (`476f769f` engine-names line `"Hanger counted no calls to these from Claude Code in 30 days."` confirmed), and Rules (`"Hanger does not count rules."`).
   - `11`–`12` (dark/light): OverviewCard row `Review unused assets · 3` docked and in popover.
   - `13` (dark/light): Repository card `Its assets, called here` (`since 7 Nov`, 3 rows, `VS Code also loads tide-cache. Hanger does not count those calls.`, working-folder note, and nested-repo note).
   - `14`, `17`–`20`: Progress indicators in Usage + foot line during first read (`14` dark/light, `12%`/`13%`, `Figures appear when the first read finishes.`), Settings → Data (`17` dark/light, `7%`/`8%`, plus `20` light at `94%`), 1024 px cut-off (`18` dark/light, foot line clipped to `• R...` while Usage shows `14%`/`15%`), and later read in Usage + foot line (`19` dark/light, figures retained above `Catching up on session files · 87%`/`98%`).

2. **Finding 2 (Task 8 name probe & `USAGE_PERF_DIR` speed run, plus permission probe) — Resolved.**
   - `docs/plans/2026-12-03-usage-slice2-show.md:638-652` (`ef7831b6`): Task 8 run recorded (Claude Code 2.1.335, tree `86099554`); `usage_name_probe` passed with 2 session files, 6 calls, 0 unreadable lines, 0 rejected calls. All 6 observed forms match `src-tauri/src/usage/names.rs` and `src-tauri/tests/usage_name_probe.rs` (including `plugin_probe-plugin_kitbox_tools`, tool `probe_ping`).
   - `docs/spikes/2026-12-03-usage-speed.md:47-61` (`64e09efc`): `USAGE_PERF_DIR` sweep run on 2026-12-04 at `ef7831b6` (release build, load 3.62): 301 MB / 3676 rows in `173.091791ms`, `0.19 real`, peak memory footprint `94405208` B / max RSS `104071168` B (104 MB vs 150 MB budget), exit `0`.
   - `docs/spikes/2026-12-03-session-folder-permissions.md` (`0bbd9ee6`): Permission probe run on 2026-12-04 (macOS 27.2.1, minimal `.app` `local.spike.perm1`): `~/.claude/projects` and `~/.codex/sessions` both returned `errno 0` with no prompt on `stat` and `list`, while `~/Documents` control returned `EPERM` (`errno 1`) and a prompt.

3. **Prior non-blocking Finding 6 (`docs/plans/2026-12-03-usage-prune-design.md`) — Resolved.**
   `86099554` updated lines 34 and 68 to match the Round 5 signed strings (`", may be incomplete"`, `"No figure now"`, `"Not counted"`, `"No call data yet"`).

### Gates on `67f62ec6` (reported by caller)

| Check | Exit | Result |
|---|---|---|
| `npx vitest run` | 0 | 329 files, 3855 tests passed |
| `bunx tsc --noEmit` | 0 | clean |
| `gitleaks detect --source .` | 0 | 3115 commits scanned, no leaks |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | 0 | no leaks |
| `cargo test` | 0 | 131 binaries: 2717 passed, 0 failed, 61 ignored |

### Non-blocking observations

```
File: docs/evidence/2026-12-06-usage-slice2/14-first-launch-before-first-read-{dark,light}.png; 01-05, 08-09, 11-12, 14, 19, 20
Lens: Verification
Guideline: Task 9 Step 5 / Task 11 Step 6 screenshot coverage
Why: `14-first-launch-before-first-read-{dark,light}` captures the first launch while the first read is active past 1 s (`Reading session files · 12%/13%`, which also serves Task 11's first-read foot line and Usage progress frames, accounting for skipped numbers 15–16), rather than the pre-1s `Session files not all read yet` fallback; `20-progress-later-read-settings-light.png` has no dark counterpart (dark Settings progress is already covered by `17-progress-settings-first-read-dark.png`); and a lingering `View` tooltip appears in several frames without obscuring any Usage copy.
Suggested action: None required for merge (all states and strings are evidenced); note only if archiving screenshots.
```

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | `14` shows >1s first-read progress rather than pre-1s `Session files not all read yet`; `20` is light-only (`17` covers dark Settings); lingering `View` tooltip in several frames | Verification | No |

**Verdict: Ship** (no blocking findings; prior blockers Findings 1 and 2 and non-blocking Finding 6 from `2026-12-04-dev-k97-usage-show.md` are satisfied, and all four pinned gates pass on `67f62ec6`). Note that prior non-blocking slice-3 items from `2026-12-04-dev-k97-usage-show.md` (Findings 4 and 5 in `names.rs`, Finding 9 `usage_show_tests.rs` newer-server case) remain unchanged and still do not block slice 2.

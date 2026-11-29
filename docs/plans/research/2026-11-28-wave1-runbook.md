# Wave 1 runbook: pacing, and recovering from a usage limit, sleep or restart

This runbook is for the session that orchestrates wave 1. A fresh session,
after a restart or a context compaction, reads this first and then each
track's ledger. It is not a plan: the eight plans and the wave 1 track brief
(`2026-11-28-wave1-track-brief.md`) are.

## The tracks

| Track | Plan | Worktree | Branch |
|---|---|---|---|
| Q | P1 MCP phase 2 | `~/.config/superpowers/worktrees/hanger-ai/w1-mcp-phase2` | `feat/w1-mcp-phase2` |
| W | P2 per-project (head of the shared switch-code chain) | `…/w1-slice2` | `feat/w1-slice2` |
| S | P7 engine status | `…/w1-t19` | `feat/w1-t19` |
| K | P5a and P5b (`gh skill`, skill budget) | `…/w1-slice5` | `feat/w1-slice5` |
| R | P4 Recent changes and profiles | `…/w1-slice4` | `feat/w1-slice4` |
| F | P3 Part A (Registry client, detectors) | `…/w1-slice3a` | `feat/w1-slice3a` |

Every worktree has a `node_modules` symlink to the main checkout. The ledger
for each track is at `<worktree>/.superpowers/sdd/<plan>/progress.md`. The
ledger and `git log` are the truth, never the orchestrator's memory.

## Pacing, to stay clear of the usage limit

- **Start three tracks, not six:** W, Q and S. They hold the most other work
  behind them. Then start K, R and F as the first three reach a gate or
  finish. Never more than four run at once.
- **Model tiers, per the skill:** a cheap or mid model for implementers whose
  task text carries the full code; a mid model for most reviews; the top
  model only for the final whole-branch review and fix-loop escalation.
- **A controller returns a checkpoint every two completed tasks.** That's
  the orchestrator's moment to look at pace and either resume it or hold it.
- **Nothing launches when a limit warning is near.** That covers any
  `rate_limit` or 429 notice, or Karthik saying usage is high.

## When the usage limit hits

What it looks like: agents end with `failed: … hit your … limit · resets
<time>`, usually several at once.

1. **Stop dispatching.** Don't resend anything to a failed agent until the
   reset.
2. **Record the reset time** in this file's log, below.
3. **Schedule the resume:** a background `sleep` until five minutes after the
   reset, at most 7,000 seconds per command and chained if it's longer. Its
   completion wakes the orchestrator.
4. **At the resume, for each stopped track:**
   1. `git -C <worktree> status --short` and `git -C <worktree> log --oneline -3`;
   2. read the ledger's last line;
   3. if a task was mid-flight with uncommitted edits, tell the controller
      when resuming it to read the ledger and `git diff`, then finish that
      task, or redo it by **inverse edit**;
   4. **never `git checkout --` or `reset`**;
   5. resume through `SendMessage`, because transcripts survive.
5. **Restart in the pacing order above,** not all at once.

## When the Mac sleeps, or Orca restarts

What it looks like: on wake, agents report network errors (`ENOTFOUND`) or
"stopped: didn't finish before the previous session ended". A background
`sleep` pauses during system sleep, so the timer runs late; it doesn't fire
early.

1. **Check that the Mac is awake and online:** `pmset -g assertions` and a
   `git fetch -q origin`.
2. **For each track,** do step 4 of the usage-limit procedure.
3. **Check whether anyone is still waiting:** a background sleep stops on a
   restart, so re-create any pending wait.
4. **Check that no peer moved `main` underneath:** `git log --oneline -5`. A
   worktree branch picks up `main` only at merge time, so nothing to do
   until then.

## Merging (the orchestrator only)

- One merge at a time, from the main checkout, with `git -C
  /Users/karthik/Work/Labs/hanger-ai merge` and no fast-forward forcing.
- **Message the peer session (`ListAgents`) before each merge lands.**
- Run the four gates on the merged tree, each in its own call.
- `stage-gate --dev` runs before the merge, and `--release` after a wave.
- **No push, tag or release without Karthik's word.**

## Gate calls (standing order, 2026-11-28)

Make the call from the vision and the rulings. Record it in the ledger and in
`2026-11-28-naming-round.md` or a decisions file. A destructive or
irreversible step still stops for Karthik.

## Log

- 2026-11-28 02:37: runbook written. Karthik reported usage at 96%, with the reset about 3 hours
  away; the timer was reset to start wave 1 at 04:23.
- 2026-11-28 04:24: a restart killed the second wait. Wave 1 started at the reset time with tracks W (P2), Q (P1) and S (P7), each in its own worktree from 803491b. K, R and F start as these reach gates. R (P4) first, because W's Task 4 waits on it.
- 2026-11-28 05:20: track R landed the key-level Undo (2e881f0) and CommandReceipt (2ed72ae) on feat/w1-slice4. When K (P5) and F (P3) start, tell them CommandReceipt is at 2ed72ae and that they merge it from feat/w1-slice4. Track W merges 2e881f0 at its Task 4.
- 2026-11-28 05:40: Q and R each moved the README/ipc command figure from 53 to 56 on separate branches. The true merged figure is 59, plus window_drag if not already counted. At each merge, regenerate the README with readmeCounts.ts; never hand-resolve the number.
- 2026-11-28 06:10: waiting on Karthik: (1) W's Gemini write-half live check, which needs him to trust ~/Documents/Codex/2026-08-05/ih in Gemini CLI (cd there, run gemini, accept "Trust folder", quit); (2) W's leftovers in that folder (.git from git init, an empty .codex/) to delete or keep, since cleanup was refused by permissions. Also /tmp/t19-mut-target, left by S.
- 2026-11-28 09:20: usage limit hit; it resets at 09:20. Stopped mid-work: W (Task 9), R (Task 5 implementer, mid-hook), K (pre-flight ledger), Q's --dev reviewer (mutation check done and reverted clean; was on the flaky probe). S was not reported stopped. Resume at 09:25 per the runbook: check each worktree's git status and ledger, then SendMessage each stopped agent, in the order W, R, Q-review, S, K.
- 2026-11-28 09:30: an Orca restart stopped W, S, R and Q-review again. Resumed by SendMessage from what was on disk. K is held for a slot.
- 2026-11-28 09:32: the restart came as a NEW session, so the old agent ids were unreachable (no transcript). Fresh controllers were started for W, R and S, plus a fresh --dev reviewer for Q, each told to resume from the ledger and git diff. Lesson: after any Orca restart, assume old agent ids are dead and start fresh controllers with "resume from the ledger".
- 2026-11-28 09:35: CORRECTION to the 09:32 entry. The original orchestrator session ("Revive Tauri App as Coding Tool Harness [fedce7]") was still live and still held W, R and S. A second session, opened by the Orca restart, wrongly started duplicate controllers; they were stopped within about 2 minutes, with no commits. Rule: after a restart, run ListAgents and check whether another session is already orchestrating, before starting any controller.
- 2026-11-28 09:40: a second session had started duplicate controllers after the Orca restart, while this orchestrator was still live. I stopped mine for two minutes and it stood down; neither side lost any edits, and my W, S and R agents are resumed. Q merged into main as 4bb65a7: vitest 1815, cargo test 1072 passed and 0 failed, tsc 0, both gitleaks clean. G4 is running on main's dev app. K is held for a slot.
- 2026-11-28 11:05: P5 added a guard that no file under src-tauri/src/mcp_server/ may reference vendor_cli (Q10). P8, phase B, extends mcp_server, so its agent mode must not import vendor_cli or name install_gh_skill. The guard will catch it.
- 2026-11-28 12:37: usage limit hit, reset at 14:20. R, K, F and R's Task 8 reviewer stopped; S was idle before its Task 11 live check. Worktrees are clean except K (5 uncommitted files, Task 8 in flight). Resume at 14:25 in the order R, S, F, K. To stretch the window, controllers use sonnet for implementers and task reviewers, and opus only for final reviews and fix-loop escalation.
- 2026-11-28 12:47: Karthik reported the usage limit reset early; R, S, F and K resumed. Orchestrator and new controllers run on Sonnet 5.5.
- 2026-11-28 16:10: wave 1 merged except F (P3). K (P5a/5b) at 2ce23faa and R (P4, then vendor-row Undo and round 50) at ea55a7f2 and 74156e7f; gates green on each merged tree. The three test rows K's screenshot run left in the store were deleted on Karthik's word (round 49), with a backup beside the store. Wave 2 started: K resumed on P5c in w1-slice5; a new controller runs P6 in w2-slice6 (feat/w2-slice6 from d92e71f2). F continues P3 Tasks 16–19. Screenshot runs now move HOME itself to a throwaway, because HANGER_TEST_HOME or CLAUDE_CONFIG_DIR alone scans fake assets into the real store.
- 2026-11-28 19:00: P5c merged at b2ccaea5 and P3 at 147d26e4; gates green on each merged tree (latest: vitest 2051, cargo 1575, tsc 0, gitleaks clean ×2). Round 52: CLAUDE_CODE_CHILD_SESSION is cleared for Hanger's own claude calls, and P3/P5c merged with frames owed before any push. Wave 3 started: a controller runs P8 in w3-phaseB (feat/w3-phaseB from 147d26e4) and stops at Task 12's layout options. P6 waits for Karthik's live spike runs (Hanger AI quit first). Owed before any push: frames for P5c Task 18, P3's final surfaces, and stage-gate --release over the merged waves.
- 2026-11-29 ~05:30: everything but P8 is merged into local main (P6 at 1d42fb59; gates green: vitest 2060, cargo 1576, tsc 0, gitleaks clean ×2). P8 is ready at 83f72746 on feat/w3-phaseB, with gates green at its tip. It waits on round 57, the keyed run: Karthik's shell has no ANTHROPIC_API_KEY. The recommendation is to merge with the keyed run as a release blocker. Round 57's Plannotator session timed out twice unanswered and was not reopened a third time. Owed before any push: frames for P5c Task 18, P3's final surfaces and P8's retakes (the screen was locked), plus P8's keyed run. Nothing is pushed.
- 2026-11-29 11:30: all eight plans merged; main pushed at 53ee3d2a (0.9.0 release commit); v0.9.0 tagged, built (signed and notarised) and published as Latest, with latest.json notes from docs/release-notes/0.9.0.md. The pre-push frames are at https://claude.ai/artifact/JEmP83c2GFTj3MpHxF8bzn (local copy docs/evidence/2026-11-29-release-frames/). Shipped without P8's keyed run (T49), on Karthik's explicit word. 0.9.1 (round 58: home icon, Settings screen, contextual tabs) runs in worktree v091-nav.

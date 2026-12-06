# `--dev` review, k97/usage-count, round 3 (notice removed, state pills)

- Artifact: `git diff afab4a01..c03570ad -- . ':!docs/reviews'`
- Pinned ref: `c03570adb8694dfceca6e799efb584a7fe223c39`
- Reviewer: a fresh Code Reviewer subagent, read-only

The report below is the reviewer's, unedited.

---

# stage-gate --dev: usage slice 1, round 3 (k97/usage-count)

- **Artifact:** `git diff afab4a01..c03570ad -- . ':!docs/reviews'` in `/Users/karthik/Work/Labs/hanger-ai/.worktrees/usage-count`
- **Pinned ref:** `c03570adb8694dfceca6e799efb584a7fe223c39`. HEAD was re-checked after reading and had not moved, and the worktree was clean.
- **Saved report:** none. You asked for read-only, so nothing was written to `docs/reviews/`.

## Summary

The code is small, mostly deletion, and does what the answers asked. I found nothing to trim and no code defect that blocks. What blocks is that a visual change has no screenshot from a running build. There is also one behaviour the owner should know about before merge: on a new install, session files can be read while onboarding is still on screen.

### Gates

| Gate | Result |
|---|---|
| `npx vitest run` (repo root) | exit 0, 326 files and 3783 tests passed |
| `~/.bun/bin/bunx tsc --noEmit` | exit 0 |
| `gitleaks detect --source .` | exit 0, 3029 commits, no leaks |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | exit 0, no leaks |
| `cargo test` | Not rerun. Author reports exit 0, 2624 passed, 0 failed, 56 ignored |

Red-before-green and the planted mutations are as the commit bodies state them. I did not observe them.

### Checked and clean

- **Nothing reads session files while counting is off.**
  - `reading_allowed` is now the only gate. It is checked at sweep start, before each root, before each file, every 1 MB within a file, and again inside the `IMMEDIATE` commit.
  - A store that cannot be asked reads nothing. A stored value other than `"true"` is off.
  - A search of `src-tauri/src` outside `usage/` for session paths and `jsonl` found no other reader.
  - Import settings leaves the `preferences` table alone, so it cannot drop a stored "off" back to the default of on.
- **No live claim I found is false.** I checked the README, `docs/telemetry.md`, `docs/ipc.md` entry 74, `.claude/DESIGN.md`, the `lib.rs` comment and the onboarding strings.
- **No leftover references in code or live docs.** The old notice survives only in dated plans and the design-ref wireframe.
- **Deleted tests.** The two rules not specific to the notice (not asked during onboarding, a null reply is unknown) moved to `DataSection.test.tsx`.
- **No orphans.** `miniSetClass`, `quietLineClass`, and `DisclosureBanner`'s `wrap` and `defaultOpen` all still have callers.
- **Dark theme.** All four success and warning tint tokens have `.dark` values.

### The requests as success criteria

| Request or answer | State |
|---|---|
| Banner removed | Met in code; not seen running |
| Counting on from first launch, turned off in Settings → Data | Met, with backend tests |
| States shown as tinted pills with suitable colours | Met in class contracts; appearance unverified |
| "Reading" becomes "Allowed" | Met. Only the label changed |
| Usage statistics screens | Out of scope for this diff |

## Findings

### 1 (blocking)

```
File: src/components/settings/PermissionsSection.tsx:18-39, 44-60; src/App.tsx (banner removed)
Lens: Verification
Guideline: verification.md, "What is never evidence": a described UI outcome with no screenshot from a running build.
Why: Request 2 is entirely visual, the tests are class contracts (c03570ad says happy-dom lays nothing out), and I found no capture of this tree: nothing in the main checkout's docs/evidence is newer than 22:00 on 2026-12-03, and FRAMES.md stops at 9c7b2619.
Suggested action: Capture Permissions in light and dark showing Allowed, Turned off, a warning pill and the Keychain pill (both texts if reachable), plus one shell frame without the notice. Name the commit for each frame.
```

### 2 (not blocking the push; owner should rule before merge)

```
File: src-tauri/src/usage/worker.rs (run, IDLE = 60 s); src-tauri/src/lib.rs:3119-3120
Lens: Verification (behaviour against the request)
Guideline: coding-guardrails.md 1: surface a consequence that materially changes what the person gets.
Why: The thread is spawned unconditionally in setup and sweeps after 60 s idle, and reading_allowed asks only the counting switch, so someone who stays on Welcome or "Privacy & telemetry consent" for a minute has ~/.claude/projects and the Codex session folders read before finishing onboarding.
Suggested action: Ask Karthik. This fits "On from first launch" as worded, so I do not call it a defect. But the consent step never mentions counting, and the off switch in Settings cannot be reached yet.
```

Details for that ruling:

- If onboarding finishes sooner, the first read follows the first startup scan instead.
- If reading should wait, the gate would also require `onboarding_complete = "true"`, and writing that key would need to wake the thread.
- If it stays as it is, add one sentence to "When it reads" in `docs/telemetry.md` saying the first read can happen during onboarding. The text there is accurate but does not say so.
- Updating installs get no on-screen word either. They are read after the first startup scan on the new version, so the release notes would be the only announcement.

### 3 (not blocking the push; merge precondition)

```
File: docs/plans/2026-12-03-usage-slice1-decisions-3.md:31-34; docs/spikes/2026-12-03-session-folder-permissions.md (absent)
Lens: Verification
Guideline: verification.md, "Human-gated steps".
Why: The decisions file records that the branch is held from merging until the permission probe shows no macOS prompt for ~/.claude or ~/.codex, and that report does not exist; with finding 2, such a prompt could appear during onboarding.
Suggested action: Run the probe with Karthik before merge. Until then, do not describe the branch as mergeable.
```

### 4 (nit)

```
File: docs/plans/2026-12-03-usage-slice1-count.md (Architecture line, "Strings" table); .claude/DESIGN.md:1388-1390; src/utils/usageCopy.ts:1
Lens: Verification (documentation)
Guideline: documentation.md: the code is the fact; a cited document should not mislead.
Why: DESIGN.md and usageCopy.ts still send readers to a plan that says nothing is read until OK and lists "Reading" and the notice strings, and that plan does not point forward to decisions round 3.
Suggested action: Add one "superseded in part by decisions-3" line at the top of the plan.
```

### 5 (nit)

```
File: src/components/settings/PermissionsSection.tsx:19-23
Lens: Surgical (style drift)
Guideline: new code follows the existing idiom; DESIGN.md §2 gives filled badges --ink-3 and text-micro.
Why: The neutral pill uses text-ink-2 where that row and LinkPanel's neutral tag use ink-3, and pillClass omits the font-flex those two text-micro pills carry.
Suggested action: Judge it on the captures from finding 1. Either match the idiom or leave it as the picked mockup shows.
```

## Closing table

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | No running-build capture of the pills or the shell without the notice | Verification | **Yes** |
| 2 | A new install can be read during onboarding, with nothing on screen saying so | Verification (behaviour) | No (owner ruling before merge) |
| 3 | Permission probe not run | Verification | No (merge precondition) |
| 4 | Superseded plan is still cited without a forward pointer | Verification (docs) | No |
| 5 | Neutral pill ink and font differ from the badge idiom | Surgical | No |

## Verdict: **Trim first**

There is no code to trim. The one blocking item is evidence: capture the new states from a running build of `c03570ad` (finding 1). With those frames showing what the pills claim, this is **Ship** for push. Findings 2 and 3 should reach Karthik before any merge.

Not checked: I did not rerun `cargo test`, run the app or any `#[ignore]` test, or mutation-test anything; the 60 s onboarding read comes from reading the code, not from watching it. The main risk is that, with counting now on by default, any dev launch of this branch under the real HOME reads real session files without a click.

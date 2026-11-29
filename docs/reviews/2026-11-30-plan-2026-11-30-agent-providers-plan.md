# Plan gate: docs/plans/2026-11-30-agent-providers-plan.md at e98b82f3

Reviewer: independent (fresh sonnet subagent). Verdict: Needs answers. All five
blocking findings were ruled and folded into the plan the same day (decisions 10
to 14, and edits to Tasks 2, 3, 4, 5, 6, 7, 8, 9, 12); the non-blocking ones are
folded in where they change a task.

## Per-step table

| Step | Traceable? | Verifiable? | Notes |
|---|---|---|---|
| 1 Key store | yes | yes | Fine. |
| 2 States, commands, guards | yes | partly | `key_from_shell` signature change vs live callers; leak scan reach unspecified (F6). |
| 3 Wire formats | yes | yes | Redirect leak not covered (F4). |
| 4 MCP client | yes | yes | Group-kill reuse false as written (F3). |
| 5 Runner | yes | yes | Breaks the tree until Task 6 (F1). |
| 6 Prepare/run, retire claude | yes | no | Three unlisted files break (F1, F2). |
| 7 Models | yes | yes | Until Task 7 runs, every run returns `no_model`. |
| 8 Copy addendum | yes | no | Writes into the main checkout (F7). |
| 9 Settings | yes | partly | Screenshot deferred (F8). |
| 10 Conversation/Message | yes | partly | Scroll-follow is geometry. |
| 11 Agent screen | yes | partly | Same. |
| 12 Replace what dies | yes | partly | Guard list vague (F2). |

## Blocking findings

- F1. Task 5 reds `cargo test` until Task 6 (`ipc_boundary_tests.rs` pins `Finished` and `AgentReadiness`).
- F2. Task 6 breaks `agentCopy.test.ts`, `designSystemFixtures.ts`; Task 12 breaks `brand-coverage.test.ts`.
- F3. `CancelToken`'s group id is private, and `run_streaming` is one-shot; `McpChild` cannot use it as written.
- F4. reqwest forwards custom key headers on a cross-origin redirect.
- F5. Sentry may capture the IPC fetch body that carries the key; unverified.

## Non-blocking

F6 leak scan under-specified; F7 addendum lands in the main checkout; F8 UI
criteria are human-gated; F9 `docs/ipc.md` numbering and tombstones; F10 baseline
counts hard-coded; F11 documentation examples may trip gitleaks.

## Rulings

Recorded in the plan: decisions 9 to 14 and the per-task edits. Not checked by
the reviewer: the `keyring` API and flags, rmcp stdio framing, each provider's
current docs; each task fetches and cites them at build time.

# Dev gate: feat/agent-providers at 1af205f8

Diff: `git diff main..1af205f8 -- . ':!docs/reviews'`, 83 files. Reviewer: independent
(fresh opus subagent). Verdict as returned: **Trim first**, one blocking finding.

Reviewer's gate figures at 1af205f8 in a detached worktree: `bunx tsc --noEmit` exit 0;
`npx vitest run` 242 files, 2420 tests passed; `cargo test` exit 0, 1909 passed, 0 failed,
26 ignored. gitleaks not run by the reviewer. `no_mcp_server_file_reaches_vendor_cli` green.

| # | Finding | Lens | Blocks push? | Disposition |
|---|---|---|---|---|
| 1 | Screenshot steps: frames 1 and 6 cannot happen as written (shell key written first; default model stored on save) | Verification | Yes | Fixed in 2f4bc390 |
| 2 | `run_streaming` and `Ended` left with no production caller | Surgical | No | Recorded in known-debt.md |
| 3 | Stale `claude.rs` sentence in `event.rs` | Surgical | No | Fixed in 2f4bc390 |
| 4 | Mock-shell guard misnamed after W2-C | Verification | No | Renamed in 2f4bc390 |
| 5 | `list_ai_models` wrapper not under the text guard | Verification | No | Added in 2f4bc390 |
| 6 | Mock-provider test harness copied three times | Simplicity | No | Recorded in known-debt.md |
| 7 | Duplicated helpers (`push_assistant`, `unreadable`, key status) | Simplicity | No | Recorded in known-debt.md |
| 8 | Test-only or speculative fields and props | Simplicity | No | Recorded in known-debt.md |
| 9 | ipc.md entry 63 and DESIGN.md select wording | Verification | No | Fixed in 2f4bc390 |

Guard edits: none narrows what its guard protects (reviewer's judgement, per guard,
in the report text above the table); each is named in its commit body.

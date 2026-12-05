# --dev review: k97/release-prep-todos

- Artifact: `git diff main...df622f577ba60a887245ddf2a544f875f0bc15ca -- . ':!docs/reviews'`
- Pinned ref: `df622f577ba60a887245ddf2a544f875f0bc15ca`
- Reviewer: independent (fresh subagent)

---

Gate 2 diff review — `k97/release-prep-todos` (`df622f577ba60a887245ddf2a544f875f0bc15ca`) against `main` (`efc73d08`).

## Findings

File: src-tauri/tests/agent_runner_tests.rs:989-1117
Lens: Verification
Guideline: `CLAUDE.md` → Verification (`cargo test` from `src-tauri/` must pass) and `.claude/rules/verification.md` ("A gate that goes red only under load is a finding, not a pass")
Why: The pinned `cargo test` gate exited 101 in both full runs (`cargo test --no-fail-fast` at load 13.49 -> 4.75: 2519 passed, 4 failed, 52 ignored; `cargo test` at load 5.56 -> 4.77: stopped in `agent_runner_tests` with 114 passed, 4 failed) on the four tight-timeout streaming tests (`a_stream_that_goes_silent_after_a_delta_ends_unreachable_and_is_not_asked_again`, `a_stream_silent_from_the_start_is_retried_once_and_the_retry_is_not_a_turn`, `a_cancel_mid_stream_ends_the_run_and_closes_the_connection`, `a_body_that_stalls_after_its_headers_is_cut_at_the_request_bound_on_the_stream_path`), even though `cargo test --test agent_runner_tests` passes alone (118 passed in 10.22s).
Suggested action: Either re-run `cargo test` from `src-tauri/` on a settled machine until the full gate exits 0, or widen the timing allowances (e.g., `quiet_after_idle`, `short`, `request`/`wall` bounds) in `src-tauri/tests/agent_runner_tests.rs` without weakening assertions so `cargo test` passes reliably under parallel test load.

### Gate checks observed on `df622f577ba60a887245ddf2a544f875f0bc15ca`
- `npx vitest run` (repo root): exit 0 (`324` files, `3700` tests passed).
- `bunx tsc --noEmit` (repo root): exit 0.
- `gitleaks detect --source .`: exit 0 (`3106` commits scanned, no leaks found).
- `gitleaks detect --source . --no-git -c .gitleaks.toml`: exit 0 (no leaks found).
- `git cat-file -t` on cited SHAs in `docs/TODO.md`: `846526ff`, `500fa739`, `8cc36e2d`, `7527b71b` all resolve as `commit`.
- `cargo test --test skill_install_undo_tests`: exit 0 (`45` passed).
- `cargo test --test agent_runner_tests` (alone): exit 0 (`118` passed in `10.22s`).
- `cargo test` / `cargo test --no-fail-fast` (from `src-tauri/`): exit 101 (blocked on the 4 load-sensitive failures in `agent_runner_tests` above).

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | Pinned `cargo test` gate exits 101 under parallel load on 4 streaming timeout tests in `agent_runner_tests.rs` | Verification | Yes |

Verdict: **Trim first**
Blocking findings:
1. Resolve the red `cargo test` gate from `src-tauri/` (`src-tauri/tests/agent_runner_tests.rs:989-1117` failing 4 timing-sensitive tests under parallel `cargo test` load).

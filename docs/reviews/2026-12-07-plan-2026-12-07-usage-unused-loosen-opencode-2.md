# `--plan` re-review: 2026-12-07-usage-unused-loosen-opencode

- Artifact: `docs/plans/2026-12-07-usage-unused-loosen-opencode.md` (revision after the first review; uncommitted at review time, read from disk)
- Pinned ref: `870701db`
- Prior review: `docs/reviews/2026-12-07-plan-2026-12-07-usage-unused-loosen-opencode.md` (**Needs answers**, F1–F13)
- Reviewer: independent (fresh `general-purpose` subagent, read-only)

---

## 1. Per-step table

| Step | Traceable to request? | Verifiable? | Notes |
|---|---|---|---|
| Ruling | Yes (requests 1, 3, 4) | n/a | The store matches the plan: 593/604 global skills and 300/302 global subagents are under `.agents`; `usage_event` holds codex·mcp 6; 33 of 38 Codex rollouts are `.zst`. |
| Global Constraints (copy, deps) | Yes (request 5) | Partly | The two signed strings are recorded. Five other "session files" strings are not covered (B1). |
| Task 1: loosen the verdict, `UnusedTab.also` | Yes (request 1) | Yes | Mutation steps are runnable. The worktree step is missing how the new tests get into it (N8). |
| Task 2: the note under the chip | Yes (requests 1, 5) | Yes (vitest + tsc) | `DESIGN.md` is not in its Files (N6). |
| Task 3: parse an OpenCode part | Yes (requests 2, 3) | Yes | The shape matches the real DB (checked below). |
| Task 4: sweep OpenCode's DB | Yes (request 3) | Mostly | Three gaps: a cursor hole on out-of-order commits (N1), one test with no injection point (N2), and OpenCode's own subagents unnamed (N4). |
| Task 5: compressed Codex | Yes (request 4) | Mostly | Multi-frame `.zst` is untested (N9). |
| Task 6: copy and docs | Yes | Yes | It commits `src/utils/usageCopy.ts` under `docs(` (N5). |
| Task 7: CodeBurn gaps | Yes (request 3) | n/a | Answers F10. |
| Task 8: Antigravity (gated) | Yes (offered as optional, accepted) | n/a | Correctly gated on the owner's word. |
| Task 9: live proof and gates | Yes | Mostly | No step measures the watch wake rate that Task 4 says Task 9 measures (N7). |

## 2. Findings

**Blocking**

- **B1. Five other user-facing strings say "session files" and will now cover OpenCode's database** (plan :29-35, "Two strings change"). The plan dropped "as long as the session files are still there" because it "is not true of a database". The same reasoning applies to:
  - the switch's own label, "Count calls from session files" (`src/components/settings/DataSection.tsx:149`);
  - "Your session files are not changed." (`DataSection.tsx:175`);
  - "Hanger can't read all the session files." (`usageCopy.ts:96`) and "Waiting for the session files to be read." (`:94`);
  - `unusedLine`'s "…or on session files Hanger can't read" (`usageCopy.ts:111`);
  - `USAGE_READING` and `usageReadingNewer` (`usageCopy.ts:145`, `:148`);
  - the Permissions row label "Session files" (`PermissionsSection.tsx:176`). That row names `opencode.db` when it refuses (`permissions.rs:120-140`).

  Karthik signed two strings, not these.

**Non-blocking**

- **N1. Task 4's cursor still loses out-of-order commits** (plan :190-191).
  - `time_updated` is stamped by OpenCode before its write commits.
  - Two OpenCode processes share one WAL database and take its write lock in turn. A row stamped T1 can commit after a row stamped T2 > T1 has already been swept, and it is never read.
  - A lookback costs almost nothing, because `session_part` has no index on `time_updated` and every sweep scans the table anyway. Use `time_updated >= cursor - margin`; `INSERT OR IGNORE` already absorbs the repeats (`store.rs:119`, `preferences.rs:730`).
  - My read-only timing of the plan's query on the live database: 0.093 s from cursor 0 and 0.016 s from the latest cursor, with a warm cache. That makes Task 9's 250 ms budget plausible; it does not replace Task 9.
- **N2. `a_sweep_stopped_between_sessions_resumes_from_the_old_cursor` can't be written against the stated interface** (plan :177, :206).
  - `read_db(conn, root, report)` has no gate parameter, and an integration test can't shut the gate between two commits of one call.
  - The precedent is `Source.gate`, an injected function (`tail.rs:309-310`), used by an in-module unit test (`tail.rs:440`). Add the same, or move the test into `opencode.rs`.
- **N3. A transient `SQLITE_BUSY` or corruption error reports `NotReadable`** (plan :176). Permissions › Session files then shows a refusal (`permissions.rs:130-131`). This is the same false-refusal problem Review Focus 2 avoids for a missing table. Say whether BUSY keeps the last state instead.
- **N4. OpenCode's own subagents are now counting loaders, and the plan doesn't say so** (plan :179-183, :222).
  - `agents.rs` gives OpenCode `subagents: Some("agent")`.
  - With `counts(OpenCode, Subagent)`, an OpenCode-loaded subagent moves from Uncounted to Waiting, and later to Listed.
  - On a machine with no OpenCode skill or subagent call, it waits forever: `held_since` takes MIN(ts) per engine (`show.rs:409-425`), so OpenCode never gets a date. The waiting clause then reads falsely.
  - Line 222 says this only happens if `agents.rs` changes later. In fact it happens today. Name it and test it. There are 0 such rows on this Mac.
- **N5. Task 6 commits a production string under `docs(`** (plan :258, :270). `verification.md` says production source changes are never staged in a `test()` or `docs()` commit. Put `USAGE_SWITCH_DESCRIPTION` and its `DataSection.test.tsx:105` assertion in a `feat(` commit.
- **N6. `.claude/DESIGN.md:1044-1050` describes the chip line as `unusedLine` alone.** Task 2 appends a second sentence, so per `coding-guardrails.md` §3 that paragraph moves in the same commit. Add it to Task 2's Files.
- **N7. Task 4 says "Task 9 measures it" about the recursive watch** (plan :199). No Task 9 step does. `~/.local/share/opencode` holds `log/`, `snapshot/`, `worktree/`, `tool-output/` and `shell/`, while the `.db-wal` sits at the top level. Either measure sweeps per minute while OpenCode is active, or watch that root non-recursively.
- **N8. Task 1 Step 3's worktree is made at HEAD**, so it lacks Step 1's uncommitted tests. Bring them over with `git diff -- <file> | git -C <wt> apply`, never `cp` (`shared-checkout.md`).
- **N9. Multi-frame `.zst` is untested** (plan :235). All 33 files here have one frame (`zstd -l`). If ruzstd's `StreamingDecoder` stops after the first frame, the loss is silent. A fixture built with `cat a.zst b.zst` settles it.
- **N10. Fixtures and small rules left open.**
  - The OpenCode fixture databases should set `PRAGMA journal_mode=WAL`, because the real one is WAL.
  - The real `state` also has an `error` key, and the subagent input has `description` and `sessionID`. Plant `SECRET` in `error` too.
  - Say what offset a mid-file `.zst` batch stores (0 keeps resume and progress consistent).
  - A rusqlite open failure carries no `io::Error`, so `state_for_error` can't classify it; probe with `std::fs` first.
  - No test pins `tail::roots` gaining the OpenCode root, because the tests build roots by hand (`usage_sweep_tests.rs:4`).
  - Task 9 Step 3 should copy the database with `VACUUM INTO` or `.backup`, not a plain file copy, which drops the `-wal`.
- **N11. Nits.**
  - `also.names` is never read by Task 2's note: unused payload.
  - Task 2's "if the guard flags it, allowlist it" pre-authorises an allowlist edit (`verification.md` › Scope). The guard regex can't match `engines.length < 3` anyway (`no-frontend-counting.test.ts:133-151`), so drop the clause.
  - The `tail.rs` arms are at :176, :341 and :360. The `session_ref` match at :408 already has a `_` arm and needs no `unreachable!`.
  - Comments go stale and the plan doesn't list them: the `usage/mod.rs` header, `show.rs:23`, `tail.rs:6-8` and `:219`, and `THIRD-PARTY-NOTICES.md:286-287` ("reads every `.jsonl`").
  - `THIRD-PARTY-NOTICES.md` lists ported code only, no Cargo crates, so a ruzstd section would be a new convention.
  - ruzstd 0.9 also has an encoder, so "decode-only" is loose.
  - All 127 subagent calls here go to OpenCode's built-in agents `explore` and `general`. Name matching ignores the engine, so they would count for any Hanger subagent with those names.
  - The signed note "Hanger can't see calls there" will name OpenCode for MCP servers. There are 5 OpenCode global servers here, and Hanger reads OpenCode's database.

**Prior findings**

| Finding | Status | Notes |
|---|---|---|
| F1 | Answered | `>=` plus a same-millisecond test. N1 is a separate case. |
| F2 | Answered | Older spellings dropped (plan :139). |
| F3 | Partly | Surfaces named and the `server_hits` arm added. Details is tested; the repository card's OpenCode line is not. |
| F4 | Answered for the two strings | B1 covers the rest. |
| F5 | Answered | Mutation in Step 3, plus the Global Constraint. |
| F6 | Answered | Step 5 lists every failing test and keeps the `uncounted` bucket covered. |
| F7 | Partly | Read rules and timing added. The watch-rate measurement is missing (N7). |
| F8 | Answered | One commit per session, with the old cursor. |
| F9 | Answered | The `error` key is missed (N10). |
| F10 | Answered | Task 7. |
| F11 | Partly | The test uses the name-match path, but the stated assumption is wrong about OpenCode's own subagents (N4). |
| F12 | Answered | |
| F13 | Partly | See N4. |

**Checked against the tree and correct:**
- **OpenCode database:** the `session_part` and `session_v2` columns; `data.name`, `input.id`, `input.agent`; `data.id == call_id` (244/244); statuses 237 completed and 7 error; 117 skill calls over 52 skills; 43 of the 52 match a Hanger skill name exactly.
- **Codex:** the 59 MCP lines inside the `.zst` files will move Codex above 6.
- **Tooling:** ruzstd 0.9.1 is MIT with `rust-version` 1.87; rustc is 1.97.1; the `zstd` CLI is present.
- **Code and test citations:** `show.rs` 185-191, 206-209, 503-510, 612-616, 664-677 and 815; `worker.rs:23`; `ipc.md:1531`; every cited test name and line.
- **Doc citations:** the plan and doc lines it cites.
- **CodeBurn:** SHA `c69d5973…`, `session-message.ts:121-130`, `fs-utils.ts:28-37`, `codex.ts:683-686`, `opencode.ts:34-39`, `dsh.ts:67`.

## 3. Verdict

**Needs answers.**

1. Does "session files" still hold now that OpenCode's database is a source? This covers the switch label "Count calls from session files", `DataSection.tsx:175`, `usageCopy.ts:94`, `:96`, `:111`, `:145` and `:148`, and the Permissions row "Session files". If it doesn't, which replacements does Karthik sign?

The non-blocking findings can be folded into the plan without asking Karthik.

I didn't check ruzstd 0.9's multi-frame behaviour or `StreamingDecoder`'s module path in its docs, or OpenCode's own docs on which skill folders it reads. My timings were taken on a warm cache. The main risk is N1: Task 4's cursor can still lose a call that two OpenCode processes commit out of order.

# `--plan` review: 2026-12-07-usage-unused-loosen-opencode

- Artifact: `docs/plans/2026-12-07-usage-unused-loosen-opencode.md` (uncommitted at review time; read from disk)
- Pinned ref: `4cfd2e691ac0eaf3bca493726fbaba5a34e0049d`
- Reviewer: independent (fresh `general-purpose` subagent, read-only)

---

## 1. Per-step table

| Step | Traceable to request? | Verifiable? | Notes |
|---|---|---|---|
| Ruling | Yes (requests 1 and 3: "loosen the rule + OpenCode reader") | n/a | Store figures re-checked: 593 of 604 global skills and 300 of 302 global subagents sit under `.agents`. |
| Task 1: loosen the verdict, add `UnusedTab.also` | Yes (request 1) | Partly | The new verdict fixes the complaint by itself. Two of its tests cannot go red on logic (finding F5), and its list of flipped tests is incomplete (F6). |
| Task 2: the also-loads note under the chip | Yes (request 1) | Yes, as vitest + tsc | It reuses a string signed for a card of at most 4 rows on a new, much longer surface. That needs sign-off (F4). |
| Task 3: parse an OpenCode part | Yes (request 2/3) | Partly | The "older spellings" part is wrong and can never be reached (F2). The privacy fixture plants `SECRET` in the wrong field (F9). |
| Task 4: sweep OpenCode's DB | Yes (request 3) | Partly | The cursor can drop calls (F1). Effects of adding OpenCode to `ENGINES` are not named (F3). The lock test does not match the real WAL database (F7). |
| Task 5: copy, docs, notices | Yes | Yes (grep + gates; Step 1 waits on sign-off) | The "session files" wording is not literally true of a database (F4). |
| Task 6: Antigravity (gated) | Yes (offered as optional by the planner) | n/a | Correctly gated on the owner's word. |
| CodeBurn audit section | Yes (request 3: "what other things we are missing from codeburn") | n/a | It leaves out the very engines that cause the original complaint (F10). |
| Task 7: live proof and gates | Yes | Mostly | It has no performance criterion for the 140 MB database (F7). |

## 2. Findings

**Blocking**

- **F1. Task 4's cursor can skip calls** (read rules, "`p.time_updated > ?1`"). The query reads rows newer than the last saved timestamp, and that timestamp advances after each batch. In OpenCode's database 13 `time_updated` values are shared by more than one row (`select … group by time_updated having count(*)>1` returned 13). If a batch ends partway through rows that share a timestamp, the rest of those rows are never read. A write landing in the same millisecond after a read is lost the same way.
  - Fix: use `>=`. That is safe because `usage_event` ignores duplicates on `(engine, call_id)` (`preferences.rs:730`, `store.rs:119`). The other option is never to split rows with one timestamp across batches.
  - Add a test: two parts with the same `time_updated` and a batch size of 1.

- **F2. Task 3's "older spellings" use the wrong key and cannot be reached** (Interfaces, "Accept both").
  - CodeBurn reads the tool name from `p.tool`, not `name` (`codeburn/src/providers/session-message.ts:31`, `:96`, `:121-130`), and reads it `FROM part` (`sqlite-session-parser.ts:331`).
  - On this Mac `part` has 0 rows, and `session_part` has 0 rows with a `tool` key.
  - The plan's own query filters on `json_extract(p.data,'$.name') IN ('skill','subagent')`, so a `task` part never reaches the parser.
  - A database that has only `part` is reported `Missing` and never read.
  - So `the_older_opencode_spellings_are_read_too` tests a shape OpenCode never writes to the table being read. That is the "fixture built from the type, not the producer" case in `verification.md`. Either drop the older spellings (simplest; nothing here needs them) or fix the key, the table and the filter together.

- **F3. Adding OpenCode to `ENGINES` changes more than the unused list, and the plan does not say so** (Task 4, Files). `counted_now` (`show.rs:40`), `held_since` (`show.rs:409-425`), `repo_usage` (`dated`, `later`, `nothing_held`, `unread`) and Details' per-engine tally all go through `ENGINES`.
  - Details and the repository card will start showing OpenCode lines, for example "Hanger holds OpenCode calls only since …".
  - `server_hits`' `match engine` (`show.rs:206-209`) also needs an arm, and so do the `match`es in `tail.rs` at `:342`, `:361` and `:413`, not only `list()` and the line filter at `:177`. Without a catch-all arm these become `unreachable!()` arms. Say whether that is accepted.
  - Name each surface that changes and test at least the Details and repository-card lines.

- **F4. Copy needs sign-off before Task 2 commits** (Global Constraints, "reuses `usageAlsoLoads`, already signed").
  - That string was signed for the repository card, which shows at most 4 rows. Under the Global chip, with hundreds of listed `~/.agents` skills, it reads roughly "Gemini CLI, Antigravity CLI, Amp, Zed and Roo Code also load some of these. Hanger does not count those calls." That is a new surface and a new length (`usageCopy.ts:137-141`; `joinNames` does not shorten the engine list).
  - The draft switch text in Task 5 keeps "as long as the session files are still there", which is not literally true of OpenCode's database (`ui-copy.md`, "Copy must be literally true").

**Non-blocking**

- **F5. Two Task 1 tests can only fail by not compiling.** Under the current verdict (`show.rs:664-677`), "only uncounted loaders" already gives `Uncounted`, and "a counted loader that is not ready" already gives `Waiting`. So `an_asset_only_uncounted_engines_load_is_uncounted_not_listed` and `a_listed_kind_waits_while_any_counting_loader_is_not_ready` go red only because the `also` field is missing. Require one planted mutation per test in a detached worktree, for example deleting rule 2 or moving rule 3 after rule 5.

- **F6. The list of tests that will flip is a guess.** Task 1 Step 4 says "at least" two. `each_tab_counts_only_its_own_kind_as_not_shown` (`usage_show_tests.rs:919`, `:941-944`) also flips: its "elsewhere" skill becomes Newer instead of Uncounted. That leaves the per-tab `uncounted` bucket with no test, so the plan should add a Gemini-only asset to keep it covered. Grep for the full set before Step 4 (`verification.md`, "A count you did not grep is a claim").

- **F7. The lock test does not match the real database, and performance is unmeasured.**
  - Review Focus 1 holds `BEGIN EXCLUSIVE` on a non-WAL fixture. OpenCode's database is WAL (`opencode.db-wal` is present), where readers do not get BUSY from writers.
  - The real risk is a long read: `session_part` holds 140.9 MB of JSON, 123.6 MB of it in tool parts, with no index on `time_updated`. A long read also holds a snapshot open, which can starve OpenCode's checkpoints.
  - The recursive watch on `~/.local/share/opencode` also covers `log/` (30 MB) and `snapshot/` (48 MB). Every OpenCode write starts a full sweep, spaced 5 s apart (`worker.rs:23`, `:262`).
  - Add a timed sweep against the real database to Task 7, for example through the existing `usage_perf.rs`.

- **F8. Calls in `commit_batch` share one `session_ref`.** `commit_batch` takes a single `session_ref` for all its calls (`store.rs:102-108`). A batch ordered by `time_updated` mixes sessions. Batches must be grouped by session, or Details' session counts will be wrong. The plan does not say which.

- **F9. Two parsing rules are unstated.**
  - The privacy fixture plants `SECRET` in `state.output`, but the real `state` keys are `status, input, content, metadata`. Plant it in `content` and `metadata`.
  - 7 of the 117 skill parts have status `error`. Say whether error and pending parts count as calls.

- **F10. The CodeBurn audit leaves out the engines behind the original complaint.** The ones that read `~/.agents` and go uncounted are Gemini CLI, Amp, Zed and Roo Code.
  - CodeBurn's `gemini.ts` maps tool names but has no skill or subagent mapping (`:10-28`), and `amp.ts` / `zed.ts` record `tools: []`.
  - `~/.gemini/tmp` has 0 `activate_skill` calls.
  - One line saying this answers request 3 for those engines. As written, the user could read the audit as complete.

- **F11. One of Task 4's test fixtures describes something that cannot happen.** `agents.rs:204-214` gives OpenCode `skills: None` and `reads_agents_dir: false`, and the store has 0 global OpenCode skills or subagents. So "OpenCode ready and a loader" in `an_opencode_skill_call_keeps_a_skill_off_the_list` never occurs. OpenCode calls keep a skill off the list through the name match, which ignores the engine (`show.rs:185-191`). Point the test at that path. State the assumption too: if `agents.rs` is later corrected so OpenCode reads `~/.agents`, every shared skill waits on OpenCode's 30 days.

- **F12. The ported root drops CodeBurn behaviour without saying so.** CodeBurn honours `OPENCODE_DATA_DIR` and `XDG_DATA_HOME` and reads `opencode*.db` (`opencode.ts:34-39`, `:82`). The plan hard-codes `home.join(".local/share/opencode")/opencode.db`. Not covering these is acceptable if the plan says so (`shared-asset-machinery.md`).

- **F13. The "subagent" signal is undercounted for OpenCode.** OpenCode's history date comes from the first skill or subagent call (`held_since`, `show.rs:412`), not the first session. A machine that uses OpenCode but never makes such a call has no date, so any asset OpenCode counts for waits indefinitely. On this Mac the effect is nil, but the plan's line "OpenCode-loaded assets read 'waiting'" (Task 7) should say this.

**Citations checked and correct:** `show.rs` verdict at 664-677, `UnusedTab` at 612-616, `AlsoLoads` at 815, `ENGINES` and `counts`; `get_engine_key("opencode")`; the test helpers, the cited test names and line numbers; `ipc.md` entry 79 (line 1531); `ProfilePane.tsx:1342`; `usageCopy.ts:5-6` and `:137`; `types/usage.ts:98`; the test assertion at line 219; `slice2-decisions.md:20`; `slice2-show.md:112` and `:160`; `README.md:78`; `telemetry.md:270` and `:331`; the `session_part` and `session_v2` columns; `data.id == call_id`; and 117 skill calls covering 52 skills since 2026-11-24.

## 3. Verdict

**Needs answers.** Blocking questions, in the order they block:

1. Task 2: does Karthik sign off on `usageAlsoLoads` under the Global chip, at Global's length, and on the Task 5 switch text without "session files"?
2. Task 3: drop the older OpenCode spellings, or read `part` with the `tool` key and widen the SQL filter?
3. Task 4: switch the cursor to `>=` (or never split rows sharing a timestamp), and add the batch-size-1 test for rows sharing one?
4. Task 4: which Details and repository-card lines change once OpenCode is in `ENGINES`, how are they tested, and how is `session_ref` handled across a batch that spans sessions?

Not checked: OpenCode's own docs on which skill directories it reads, and how long a sweep takes against the real 220 MB database. Risk: as written, Task 4 can silently drop calls that share a timestamp, and it re-scans about 124 MB of JSON every 5 s while OpenCode is active.

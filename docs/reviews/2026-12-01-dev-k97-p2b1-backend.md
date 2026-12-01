# `--dev` review: Ask streaming P2b-1 backend (`k97/p2b1-backend`)

- **Artifact:** `git diff main...k97/p2b1-backend`, 16 commits (`e27e2c4e` to `1309963c`), 40 files, +2,299/-131. The merge-base is `10708e5e`; `main` has since moved to `6480c958`, and the three-dot range leaves that out.
- **Pinned ref:** `1309963cdd8a84070893e9b920ea298ce20f563e`. Every gate below ran on a detached worktree at that SHA (`/tmp/p2b1-verify`); `git status` there was clean before and after.
- **Reviewer path:** independent. A fresh worker session that did not write the code and spawned no helpers. It read every hunk of `src-tauri/src/agent/{sse,run,runner,event,answer,thread}.rs` and `wire/{mod,gemini}.rs`, the new tests and fixtures, and checked them against the plan (`docs/plans/2026-12-01-ask-streaming-and-ai-elements.md`, rulings 1 to 15, sections 4 to 6 and 8), its two plan-gate reviews, `invariants.md`, `verification.md` and `docs/ipc.md` (entry 57, 68 and the new events).
- **Not run:** the `#[ignore]` live tests, the dev app, Vite, any UI. The branch has no `src/` change, so there is nothing to screenshot.
- **Scope note:** the plan's P2b-1 also lists the webview, the dev mock (`scripts/dev-mock-provider.mjs`) and the TS types. None is in this branch. I treated that as "left", not as a finding.

## Verdict: **Trim first**

Two small blocking items (F1, F2), both cheap, neither reachable in production today because `streams()` is false for all three providers. Nothing found leaks a key, and nothing sends unvalidated text anywhere except as a cleaned, capped preview. Fix F1 and F2 and this ships. F3 to F5 are non-blocking; F3 proposes an amendment to ruling 12 for the coordinator.

## Findings, ranked

Where a finding is about behaviour no real provider has confirmed, it is marked **unproven**; only Gemini has had keyed runs.

### F1. The stream client drops the only time bound on a non-SSE body. Blocks push.

File: `src-tauri/src/agent/runner.rs` (`turns`: `client = stream_client()`, then the `read_body(res)` fall-through after the `is_event_stream` branch), `src-tauri/src/agent/wire/mod.rs` (`stream_client`).
Lens: Surgical / Verification.
Guideline: the non-streaming path bounds one request at `Caps::request` (120 s) through `http_client(caps.request)`; the plan says a stream is bounded by "the run's wall clock and the idle limit".
Why: `stream_client()` has no timeout at all. A 2xx reply that is not `text/event-stream` (the case the branch tests, "a gateway that ignored the request"), and every non-2xx reply (429, 500, 503, 401 bodies), is still read with `read_body`. That path has no per-chunk idle limit and no total timeout, so a body that stalls or dribbles holds the run until the 600 s wall (`RUN_TIMEOUT`), not 120 s. A cancel still works. The idle limit only exists inside `read_stream`.
Suggested action: wrap the fall-through `read_body` in `tokio::time::timeout(caps.request, ..)` when `streaming`, mapping elapsed to `TimedOut` the way `transport` does, and add one test with a mock that sends headers then stalls. `a_reply_that_is_not_an_event_stream_is_read_whole...` does not cover a stall.
Evidence: read from the diff. Not run as a stall test.

### F2. The 4 MiB cap on the streaming path is wired, but nothing pins the wiring. Blocks push.

File: `src-tauri/src/agent/runner.rs:352` (`SseReader::default()`); tests: `src/agent/sse.rs` unit test `a_stream_over_the_limit_is_too_long_however_it_is_cut_up`.
Lens: Verification.
Guideline: `verification.md` ("a guard ... is unverified until a planted violation is shown to fail", "what would make this fail?").
Why: the unit test pins the reader's own limit and its default (`SseReader::default().limit == MAX_BODY_BYTES`). No test sends an over-cap stream through the runner. **Mutation M1** below: `read_stream` built with `SseReader::with_limit(usize::MAX)` leaves all six targets green (from the log: `--lib` 119, `agent_run_tests` 76, `agent_runner_tests` 93, `agent_stream_fixture_tests` 15, `agent_wire_tests` 37, `ai_key_leak_tests` 8 tests passed, 0 failed). The cap on untrusted bytes can be removed from the runner without a red test.
Suggested action: one runner-level test, red first: a mock `Step::Sse` that streams more than `MAX_BODY_BYTES` (for example one frame padded with a long comment line, a few chunks) must end `failed("provider_error")` with no `Answered` and the mock count at 1. Then re-plant M1 and watch it fail.

### F3. In both committed F recordings the preview is the sentence twice; the validated answer holds it once. Non-blocking.

File: `src-tauri/tests/agent_stream_fixture_tests.rs` (`in_the_recorded_f_streams_the_prose_is_written_twice...`), `tests/fixtures/k1-F.sse`, `k2-F.sse`.
Lens: Verification.
What the person sees. During the stream the preview reads `S`, then a blank line, then `S` again (`k2-F`: event 2 is `" two AI engines ...Codex.\n\nI found two"`, event 3 finishes the second copy). The model restarted its own sentence. When `Answered` lands, the webview replaces the slot with V, which is `S` once plus the engine chips (the call's text block holds it once). The second copy vanishes at the moment the answer arrives: visible as a late shrink or jump. Nothing is appended and nothing is lost, so the answer itself is right.
Does the plan cover it? Mechanically yes. Ruling 8 says that in every case other than `P.trim_end() == V.trim_end()`, "V replaces P in the same state update ... V always wins", and its cost-of-wrong names "the swap shows". But it imagines a rephrase, a whitespace difference or a `TEXT_CAP` cut. A model repeating itself is a different and more visible failure than a swap, and ruling 12's pass bar makes P-equals-V "printed and counted but not a bar". With 2 of the 2 F recordings doubled, the flip could pass the bar while the preview is wrong on every run. One related effect: under ruling 13 a text-less call after a doubled preview promotes the doubled prose as the answer (`with_leading_text` inserts `reply.text` unchanged), so there it is the answer, not a flicker.
Caveat: `k1-F` and `k2-F` come from one fixed conversation (ruling 7) on one model, so n is 2 and not a rate. **Unproven** as a general behaviour.
Suggested action (not for this branch's code), as a proposed amendment for the coordinator to rule on, since ruling 12 locks P-equals-V as "printed and counted but not a bar": count "P equals V, or P is V repeated" in T2b.L, and consider a bar on it. Do not add a de-duplication heuristic to `with_leading_text` until a keyed run shows the repeat is common; if it is, a prompt line ("write the answer once, then the call repeats it") comes before any code.

### F4. Eleven intermediate commits do not compile the test tree. Non-blocking.

File: `src-tauri/tests/ipc_boundary_tests.rs`.
Lens: Surgical / Verification.
Why: `f0b02108` (T2b.3) added `ttft_ms` and `worked_ms` to `AgentEvent::Finished`, which makes the test's `Finished { outcome, turns, tokens }` literal a compile error (E0063). The fix only lands in `1309963c`, the last commit. From `f0b02108` through `f4984482` (`git log --oneline f0b02108^..f4984482 | wc -l` gives 11), `cargo test` cannot build, which breaks `git bisect` over the branch and the "compile the whole test tree" step the shared-checkout rules ask for. The tip is fine (gates below).
Evidence: at `f0b02108`, `git show f0b02108:src-tauri/tests/ipc_boundary_tests.rs | grep -n "Finished {"` gives line 668, `Finished { ..., turns: Some(1), tokens: Some(1200) }`, and `git show f0b02108:src-tauri/src/agent/event.rs | grep -n worked_ms` gives line 63, `Finished { outcome, turns, tokens, ttft_ms, worked_ms }`. A struct literal missing two fields is E0063 by construction; I did not rebuild each commit.
Suggested action: fold the `ipc_boundary_tests.rs` hunk into `f0b02108` (a fixup, no content change), or accept it and say so in the merge note.

### F5. The committed "real recordings" lost their CRLF line endings. Non-blocking.

File: `src-tauri/tests/fixtures/*.sse` (rewritten in `93a41a84`, T2b.R).
Lens: Verification.
Why: on `main` the recordings carry `\r\n` (10 CRs in `k2-F.sse`); after redaction there are none. Gemini's real stream is CRLF-framed, so `each_recording_assembles_to_its_golden_body` no longer exercises the reader on the provider's actual line endings. CRLF, lone CR, and a split CRLF are covered by `sse.rs`'s synthetic tests, split at every byte. So the reader is tested; the claim "real provider output" is weaker than the module header says.
Suggested action: have the redactor preserve bytes, or say in the fixture-test header that line endings were normalised.

### F6. Smaller items. Non-blocking, mostly **unproven**.

1. `SseReader`'s cap counts wire bytes, and each Gemini frame repeats a roughly 300-byte envelope (`usageMetadata`, `responseId`, `modelVersion`). The non-streaming cap applied to the merged body. The sse.rs header says "the same bound a whole reply has", which is not the same quantity. A very long answer streamed in tiny frames (over about 10,000 frames) would hit `provider_error` where the whole-reply path would not. No recording is near it (5 to 6 frames each). **Unproven.** Say it in the comment, or measure on a long keyed run in P2b-2.
2. `GeminiAssembler::push` merges adjacent text with `format!("{}{t}", last_text)`: quadratic in the text length. Bounded by the 4 MiB cap, and a frame costs at least about 60 bytes, so the worst case is roughly 70k frames of one character (about a second of copying). Not a real risk.
3. `ttft_ms` is stamped when the run loop receives the delta (`note_first_text`), not when the coalescer sends it, so it is up to 50 ms early. `ipc.md` says "to the first `text_delta`". Documentation nit.
4. `ipc.md` says text waiting in the coalescer when a run ends without an answer "is dropped, never sent". That is true of the remainder only: the 50 ms tick and any later event already flushed earlier text, so a failed or cancelled run can have sent previews. The next sentence ("the webview is to remove the preview") is the real contract. Worth one clause.
5. A leading UTF-8 BOM would make the first frame's `data` field name `\u{FEFF}data` and drop it silently (the SSE spec strips it). Gemini sends none. **Unproven.**
6. After a cancel, events already in the channel are drained through `deliver`, and a queued non-text event after a queued `TextDelta` would flush that text. Both would predate the cancel, so nothing arrives after it. I found no way to send text after cancel.

## What I checked and found sound

| Question | Result |
|---|---|
| `streams()` false for all three, and pinned | The trait default is `false` and nothing overrides it (`grep "fn streams"` gives one hit, `wire/mod.rs:220`). `Prepared::run` is the only production caller and reads `wire(provider).streams()`; `lib.rs` calls `prepared.run`. `Caps::stream` defaults to false. Pinned by `no_provider_streams_yet_and_one_that_does_needs_a_recording` (all three) and `agent_wire_tests.rs:603` (Anthropic and OpenAI have no assembler and no stream). `run_flushing(.., stream, ..)` is `pub`, so a caller could stream; none does. |
| Non-streaming path unchanged | The request and parse path is the same: `http_client(caps.request)`, `wire.request`, `read_body`, `parse` (diffed). `Wire::request`, `Prepared::run` and `system_prompt` keep their signatures (`request`'s body moved into `build`; `system_prompt` is not in the diff). `run_tool` gained a private `bool`. **Not literally byte-for-byte:** every run, streaming or not, now sends `finished` with `ttft_ms` and `worked_ms`, writes `worked_ms` into `turn.json`, and the run loop gains a 50 ms tick arm that flushes nothing. These are additive and pinned (`ipc_boundary_tests`, `agent_thread_tests`, `ipc.md`). |
| The three nudge tests | `text_twice_is_no_answer`, `a_nudge_can_still_get_an_answer` and `a_nudge_question_is_nudged_once_then_answers_in_one_reply_on_every_provider` are untouched (no hunk reaches them). The two narration-before-a-nudge tests were renamed in `e27e2c4e` with their assertions unchanged apart from comments, as the plan's T2b.F2 asked. |
| T2b.F2 | `with_leading_text` runs before `validate_in` in `run.rs`, so prose and a text-less call are combined only inside the validator: bidi and zero-width characters go, the 16,000-character cap and `shortened` apply (`prose_beside_a_text_less_call_is_cleaned_and_capped...`). `answer_text` is set only from the reply that carries `submit_answer`, so a nudged turn's narration cannot reach the answer (`an_earlier_nudged_replys_text_is_never_the_answer`, plus the runner-level twin on all three providers). A call with its own non-blank text block is used as written. `{"blocks": []}` plus prose becomes an answer where it used to be `unreadable_answer`; that is ruling 13's accepted cost. |
| SSE reader against a hostile server | Total cap: 4 MiB of fed bytes in all, including an unterminated line, so "no newline for megabytes", a single huge `data:` line and a flood of tiny frames are all bounded (a frame needs at least 7 bytes). `data:` lines without a closing blank line: `finish()` returns complete lines only, a half line is dropped. Invalid UTF-8 in `data:` or `event:` is `NotUtf8` and ends the run `provider_error`; in a comment or ignored field it is skipped. Split multi-byte characters: bytes are collected and decoded per whole line. `\r\n`, `\n`, `\r` and a CRLF split across chunks: tested at every cut. Comments, `id:`, `retry:` and a nameless event: ignored, and the name does not leak onto the next frame. The cap is enforced on the streaming path (F2 is about the test, not the code). |
| Gemini assembler | A `functionCall` split over several events: each arrives as its own part (observed whole in all 6 recordings; **unproven** for split args). A repeated call id: kept as separate parts, same as the non-streaming body. Args that are not an object: `run_tool` refuses them. A tool not offered: `unexpected_tool` before any tool event or child call (tested). Parts after `finishReason`: appended and previewed, and still checked by `offers`. An `error` object mid-stream: the whole frame goes to `provider_detail` as `Rejected.body`, with status 200, and `shown` removes the run key and key-shaped runs, applies `observe::redact`, then cuts to 200 characters. Redaction runs before the cut, so a key cannot straddle it. The key travels only in `x-goog-api-key` (`build` uses `auth(key)`; the URL is `endpoint(base_url, /v1beta/models/<model>:<action>)` with no key and a base URL that may not carry a query). A stream with no `finishReason` and no block is refused rather than read as `STOP`. |
| Cancel, idle, coalescer | `drive` selects on `cancel` and the wall around `turns`; dropping the future drops `res`, closing the connection (`a_cancel_mid_stream...` asserts the mock sees the hang-up). The idle limit is `timeout(caps.idle, res.chunk())`, reset by any byte (a keep-alive comment resets it too, bounded by the 600 s wall). One silent retry only when nothing was shown; a failure or silence after a delta is never retried. `drop_pending` discards text still waiting when a run ends; **M3** shows the test for it fails when it flushes. A failed run gets no `Answered` (`answer` is computed only for `Outcome::Answered`), so failed-run text can only have reached the webview as `text_delta` previews, which `ipc.md` tells the webview to remove. |
| `text_delta` content | Cleaned per character (`clean_text`, so per-frame cleaning equals whole-text cleaning), cut to what is left of 16,000 characters for the request, and flushed in frames of at most 4,096 bytes on a character boundary (tested with 2-, 3- and 4-byte characters). No print, log, breadcrumb or telemetry call in `sse.rs`, `run.rs`, `runner.rs` or `wire/gemini.rs`; `lib.rs` is `drop(on_event.send(event))`. `TurnFile` and `RunRecord` have no preview or delta field; `turn.json` gets only `worked_ms`. `worked_ms: u64` and `ttft_ms: Option<u64>` are integers only, and `ipc_boundary_tests` pins the wire keys (`ttft_ms` is `null`, never missing). |
| Fixtures and key leaks | All 18 `thoughtSignature` values are `SIGNATURE_1` and all 18 `id` values are `CALL_ID_1` across the recordings and goldens. `no_recording_holds_a_key_shaped_run` (at least 9 files) and its planted-run control are live. `a_sentinel_key_in_a_streamed_error_frame_reaches_no_event_error_file_or_log_line` passes and reads the redacted message. |

## Mutations planted (scratch worktree `/tmp/p2b1-mut`, now removed; never on the branch)

Each was planted and reverted by inverse edit with `sed`, never `git checkout`. Tests were run with a shared target dir.

| # | Plant | Result |
|---|---|---|
| M1 | `read_stream` builds `SseReader::with_limit(usize::MAX)` instead of the default | **All green**: six targets, 0 failed. This is F2. |
| M2 | `shown` cuts at `DETAIL_CHARS * 100` instead of 200 (an error frame's text comes out unclamped) | **Red, 4 tests**: `an_error_frame_after_a_delta_ends_failed_with_a_clamped_redacted_detail_and_no_retry` and `a_rejection_keeps_the_providers_words_without_the_key` on all three providers. |
| M3 | `run_flushing` flushes the pending text instead of `drop_pending()` when the run ends | **Red, 1 test**: `a_cancel_between_the_prose_and_the_call_leaves_no_answered_and_drops_the_pending_text`. |
| M4 | the reader's cap check disabled (`if false && self.fed > self.limit`) | **Red, 1 test**, the `sse.rs` unit test. I ran only `--lib agent::sse` plus filtered integration targets, so this shows the unit test bites and says nothing about the runner. |

## Gates on `1309963c` (each in its own command; load from `uptime`)

The machine was heavily loaded by other sessions throughout (load average 25 to 194).

| Gate | Command (from) | Exit | Result | Load (start to end) |
|---|---|---|---|---|
| cargo, run 1 | `cargo test --no-fail-fast` (`src-tauri/`) | **101** | 2077 passed, **2 failed**, 30 ignored. Failed: `engine_stream_tests::the_tail_printed_after_sigint_is_delivered` (left `["ready"]`, right `["ready","bye"]`) and `::cancel_sends_sigint_then_kills_a_child_that_ignores_it` (`ENOENT` on the temp script). | 59 to 63 |
| `engine_stream_tests` alone | `cargo test --test engine_stream_tests` | 0 | 15 passed | 75 to 70 |
| cargo, run 2 | `cargo test --no-fail-fast` | **0** | 2079 passed, 0 failed, 30 ignored | 65 to 36 |
| vitest | `npx vitest run` (root) | 0 | 277 files, 2888 tests passed | 175 to 96 |
| tsc | `bunx tsc --noEmit` | 0 | no output | 89 to 83 |
| gitleaks (history) | `gitleaks detect --source .` | 0 | 2525 commits, no leaks | about 83 |
| gitleaks (tree) | `gitleaks detect --source . --no-git -c .gitleaks.toml` | 0 | no leaks | 57 |

The two run-1 failures are the ones the branch author reported, in a binary this branch does not touch (`engine_stream_tests` covers `engine_status::stream`; no hunk reaches it). They passed alone and in run 2. Per `verification.md`, a gate that goes red only under load is a finding about the suite: it recurs here and is **not** caused by this change, but it is not a pass either. I did not see the author's `mcp_closed` runner failure. The `ipc_boundary_tests` compile fix is in the tip and green. The tree was not modified during any run.

## Closing table

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| F1 | Stream client has no timeout on non-SSE bodies (600 s, not 120 s) | Surgical / Verification | **Yes** |
| F2 | 4 MiB stream cap unpinned at runner level (M1 green) | Verification | **Yes** |
| F3 | F recordings: preview is the sentence twice, validated answer once | Verification | No (amendment to ruling 12 proposed) |
| F4 | Commits `f0b02108` to `f4984482` do not compile the test tree | Surgical | No |
| F5 | Recordings lost CRLF in redaction | Verification | No |
| F6 | Wire-byte cap vs body cap, quadratic merge, `ttft_ms` stamp, ipc.md "dropped" clause, BOM, post-cancel drain | Simplicity / docs | No |

Repeat offenders for the `--release` pass: a guard whose wiring is unpinned (this cycle's F2, the same family as the brand-coverage floors); a mock or recording that normalises the real provider's bytes (F5, as in "a fixture built from the type, not from the producer").

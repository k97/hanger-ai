# Plan gate: Ask streaming and AI elements

- **Artifact gated:** `docs/plans/2026-12-01-ask-streaming-and-ai-elements.md` (685 lines), re-read from disk.
- **Pinned ref:** `f3283b13` (branch `k97/plan-gate`, which contains the plan; the plan itself says it was written from `98aab194`, an ancestor).
- **Reviewer:** independent. A fresh worker that did not write the plan, given the plan, the repo and the project rules, not the author's reasoning.
- **Method:** the stage-gate `--plan` checklist, plus `.claude/rules/{invariants,verification,shared-asset-machinery,ui-copy}.md` and `docs/ipc.md` numbering. Claims were checked against the tree and against the vendor pages by fetching them on 2026-12-01. No code, test, dev app or Vite was run.

## Verdict: Needs answers

P1 is ready to build as written. P2a, P2b and P3 are not, for the four reasons under "Blocking questions". Nothing in the plan breaks a security invariant as designed. The defects are specification gaps that would surface as red tests or as a visibly wrong preview.

## Blocking questions

Each blocks the phase named. P1 is not blocked by any of them.

1. **P2a. What stops a narration-only reply from ending the run as the answer?** Today a reply with text and no tool call is nudged once (`runner.rs`, `NUDGE`, `text_twice_is_no_answer`). The plan's end rule makes "no tool call and non-empty text" the answer. A model that writes "Let me check the servers." and then stops (no call) would now end the run with that sentence as the validated `Answered`. Nothing in the plan names this, bounds it, or gives a mock case for it, and section 10 lists only "skips `submit_answer` when it should have attached references". Decide the rule before building: for example, treat a text-only reply as final only when `stop_reason`/`finishReason` is a natural stop and either a tool ran earlier or the text exceeds a floor. Or keep one nudge when no tool has run yet. Then add a mock case that fails without the rule.
2. **P2b. What exactly is the preview filter, and is the visible reflow acceptable?** The plan says the preview is filtered by `plain()` (section 4, section 5 table, T2b.7). `answer::plain` is private and drops every control character, and `\n` is a control character. `validate_in` keeps newlines (`*c == '\n' || plain(*c)`). Taken literally, the preview loses every line break, then the validated answer brings them back. Paragraphs, lists and the P4 fenced code would all jump when `answered` lands. Name the filter as `'\n' || plain(c)`, export it from `answer.rs` (it is not `pub` now), and add a red-first test that, for one input under the cap, the concatenated preview equals the validated text. Two further contradictions stay unnamed:
   - Over `TEXT_CAP`, `cut()` trims back to a paragraph or line break, so the preview's last words disappear when `answered` replaces it, with `shortened` set.
   - An old-shape `submit_answer` with its own text blocks (T2a.3) replaces the streamed prose wholesale.
   State whether Karthik accepts those two jumps or whether the preview stops at the last paragraph break before the cap.
3. **P3. Gemini streaming rests on documentation the plan's own citations no longer contain.** Section 3 cites `text-generation` for `streamGenerateContent?alt=sse` and `thinking` for `includeThoughts`. Fetched today, neither page mentions either. Both pages now teach the Interactions API (`/v1beta/interactions?alt=sse`, `step.delta` events, `partial_arguments`). The API reference lists `POST /v1beta/models/{model}:streamGenerateContent` with no `alt=sse`. `alt=sse` on `streamGenerateContent` may still work, but no cited page says so, and the plan's chunk shapes, `thoughtSignature` handling and usage rule are all "read from the reference" (its own words, section 8 P3). Gemini is also the only provider with a live run on record. Ask Karthik: build Gemini streaming on the legacy endpoint after capturing one real streamed response as a fixture, or defer Gemini streaming and ship P2b for Anthropic and OpenAI only?
4. **P2b/P3. The central equivalence tests have no real fixture behind them.** T2b.2, T3.1 and T3.3 compare an assembled stream with a non-streaming body, and both sides would be written by the implementer from the docs. A misreading of block order, `signature_delta` placement or Gemini `thoughtSignature` merging would be built into both and pass. This is exactly the failure `verification.md` records ("a mock that passes says nothing about the provider"; "a fixture of a provider's reply is a recording of the real one"). The plan names the 400-on-turn-2 risk as its biggest, then relies on tests that cannot see it. Either record one real stream per provider as the fixture (needs keys) or state in the phase report that the assembler is "unverified against the provider", and decide whether P2b and P3 may merge on that footing. The 0.9.0 and 0.9.1 waiver of T49 is the precedent.

## Plan claims found wrong or unverifiable

Wrong:
- **`tests/common/sse.rs` "imported by each".** The mock harness is three private `enum Step` copies (`agent_run_tests.rs:43`, `agent_runner_tests.rs:55`, `ai_key_leak_tests.rs:506`) plus a fourth shape in `agent_dev_mock_tests.rs`. A shared module cannot add a variant to three enums. Each copy needs the variant and the serving code, or the new module must be a separate SSE server the tests start. There is no `src-tauri/tests/common/` today.
- **`plain()` as the preview filter**: see blocking question 2.
- **Gemini citations** (`text-generation` for `streamGenerateContent?alt=sse`, `thinking` for `includeThoughts`): see blocking question 3.
- **T2a.1 under-lists the tests that encode "text is not an answer".** Besides `text_twice_is_no_answer`, `a_nudge_can_still_get_an_answer` and the 4 MiB case (its comment says "under the cap it would be a nudge") also change. `agent_live_gemini.rs:95` calls `result.answer_raw.as_ref().unwrap()` on `Answered`, which panics when a text-only reply gives `answer_raw == None`. The plan flags the compatibility question but not this line.

Unverifiable without a key, and the plan says so: Gemini `usageMetadata` per chunk and `thoughtSignature` across merged chunks; the exact `response.completed.output` frames; 30 s idle against OpenAI reasoning models; how often models skip `submit_answer`; render cost at about 20 re-parses a second.

Verified correct (more than the ten asked; each grepped or fetched):
- SHAs `98aab194`, `79a171b0`, `fa1d5ae6`, `9fc38600`, `1922afc8`, `743c27af`, `6bf8f2c1` all resolve (`git cat-file -t`, commit).
- `Caps` fields and defaults (request 120 s, first_byte 30 s, `RUN_TIMEOUT` 600 s), `MAX_BODY_BYTES` 4 MiB, `RETRIED` = 429/500/503, `TURN_CAP` 12, `TOKEN_CAP` 200,000, `MAX_CALLS_PER_REPLY` 8, `ANTHROPIC_MAX_OUTPUT_TOKENS` 16,000.
- No exhaustive `Caps { }` literal outside `Default`; every site uses `..`.
- `Reply.text` is read by nothing in `runner.rs`.
- `ENDING`, `NUDGE`, `SUBMIT_ANSWER_DESCRIPTION` and `ANSWER_SCHEMA` (in `answer.rs`) match the text quoted.
- `docs/ipc.md`: entry 57 `start_agent_run` with the `AgentEvent Schema` subsection, entry 68 `get_agent_thread` with `ThreadTurn Schema`, and 68 is the last entry. No new command is added, so the README command count is untouched.
- `TOOL_TITLES` has 13 entries. `AGENT_RUNNING`, `ASK_TRY_AGAIN`, `CANCELLED_LINE`, `ASK_SCROLL_BOTTOM_LABEL` and `UNAVAILABLE_LINE` exist as named.
- `Conversation` has `follow`, `anchorKey`, `scrollButton`, `AT_FOOT = 8`. `AskBarView` passes `scrollButton={!live}`.
- `tauri.conf.json` `csp` is `null`. `STRICT_WORDS` matches the plan's list.
- `no-markup-sinks-in-ask.test.ts` has a hand-listed `FILES`. `MarkdownDoc.tsx` and `skillDocument.ts` contain no sink strings today.
- `skillDocument.linkSpan` keeps only `http(s)` destinations and renders images as alt text.
- reqwest is 0.12.28 with features `json` and `blocking`. `ClientBuilder::read_timeout` exists with the quoted doc comment, and `res.chunk()` needs no `stream` feature.
- `dev-mock-provider.mjs` has `slow`, `long`, `shorten`, `busy` keywords and `HANGER_AI_MOCK_PROVIDER`.
- Telemetry: `docs/telemetry.md` says "eleven more"; `askTelemetry.ts` pins `KEYS` per event; `ask_sent.source` already has `retry`.
- T49 in `docs/TODO.md` and the seven Gemini attempts of 2026-11-30 are as described.

Provider claims, checked against the pages today:
- **Anthropic: confirmed.** `text_delta`; `input_json_delta` with "by default, the API buffers each key and value in `input` until it is complete"; `eager_input_streaming` and its "partial or invalid JSON" warning; `ping`; `event: error` inside a 200 stream with `overloaded_error`; `message_delta` usage "cumulative"; `signature_delta` just before `content_block_stop`; `redacted_thinking` arriving whole; `display` defaults to `"omitted"` on Claude 5 models and Hanger sends no `thinking` field, so signed empty thinking blocks will arrive and the assembler must keep them. Not mentioned by the plan: the docs say new event types may be added and must be ignored gracefully, and a `fallback` block can arrive at a server-side model boundary. Say the assembler skips unknown events and block types.
- **OpenAI: confirmed.** `response.output_text.delta`, `response.function_call_arguments.delta` and `.done`, `response.reasoning_summary_text.delta`, `response.completed`, `response.incomplete`, `response.failed`, `error` all exist in the events reference. Not mentioned: `response.refusal.delta` carries refusal text separately; the preview must not show it, and `Reply.refused` must still be set from the assembled body.
- **Gemini: partly stale.** See blocking question 3. The claim that `generateContent` does not stream function-call arguments is consistent with the reference (`args` is one object), and the Interactions API does document `partial_arguments`. The reference now also lists a `CONTINUATION` finish reason, which Hanger's "anything but STOP fails" rule treats as a failure, which is the safe default.

## Per-phase table

| Step | Traceable to the request? | Verifiable? | Notes |
|---|---|---|---|
| P1 shimmer, steps group, Copy, Try again | Yes ("loads like a traditional UI"; loading and message actions) | Yes, mostly. Tests are named and can fail; T1.1 is an honest class-contract only | Ships alone. Files list omits `useAgentRun.ts`, `askTelemetry.ts` (+ test) and `docs/telemetry.md`, which T1.3 and T1.6 need. A new test file also obliges a README `tests` region regeneration (`readme.md` rule); not mentioned in any phase |
| P1 "N steps" for a reopened turn | Yes | Partly | Derived from `toolCalls.length` in the webview. `invariants.md` forbids frontend counts; the guard misses it (no `count`/`total` identifier), so it passes silently. Either allowlist it with a reason as a display subset, as `visibleCount` is, or send the figure from Rust |
| P2a answer contract on the whole-reply path | Yes (precondition for streaming) | Partly | Blocking question 1. Gates pass alone, but it changes model-facing behaviour with no user-visible gain until P2b, and its main risk can only be measured by a keyed run. Do not release P2a without P2b or a keyed run |
| P2b protocol, SSE reader, Anthropic streaming, UI | Yes | Mostly | 13 tasks in one phase, "about 4 days". Splitting Rust (events, reader, assembler) from webview (reducer, caret, pill) would let each pass gates alone. T2b.9 ("fewer than 10 events in 100 ms") and T2b.4 are wall-clock tests; run them on `tokio::time::pause` or they become the "red only under load" finding from `verification.md`. Blocking questions 2 and 4 |
| P3 OpenAI and Gemini | Yes (all three providers) | Weak for Gemini | Blocking questions 3 and 4 |
| P4 markdown and code | Yes ("other AI elements") | Yes. T4.1 hostile corpus is strong; T4.4 plants and removes a sink by inverse edit | Sink guard `FILES` is a hand list: a new file that draws an answer passes unscanned until someone adds it. The plan relies on a note in the plan to add each one ("a ruling recorded is not a ruling executed"). Add a guard that fails when a new `Ask*.tsx` is not in `FILES`, or glob it |
| P5 chips, follow-ups | Weak. "Clickable reference chips" and follow-up chips were not asked for | Yes | Reasonable, but it is scope beyond the order; Karthik should confirm it belongs in this plan or in the roadmap |
| P6 reasoning | Not requested | n/a | Correctly parked |

## Findings

**Preview versus final answer: the scenarios.** The plan keeps `validate_in` authoritative, keeps the preview out of `record.json` and `turn.json`, and drops it on every non-answered outcome. That holds. The preview can still contradict the final answer in these cases, and only the first is named:
1. Text over `TEXT_CAP` is cut back to a break, so the tail vanishes (named in the plan only as "the preview stops growing").
2. Newlines (blocking question 2).
3. A reply with prose and an old-shape `submit_answer` with its own text blocks: the prose is replaced, not extended.
4. A reply with prose plus a Hanger tool call: the prose appears in the answer slot until `turn_ended { calls > 0 }` arrives, because a tool block follows the text in the stream and the UI cannot know sooner. Every tool-using turn therefore flashes narration in the answer slot and moves it to the steps group. T2b.11 covers the state change; no screenshot item covers the flicker, and "narration streams into the group first, promoted on the last turn" is the alternative.
5. A reference whose id `validate_in` drops while the prose points at it. Pre-existing, but the reference chips now arrive only at the end, so the prose is on screen first.

**Security and privacy.** The design holds on the points asked:
- Model text still reaches markup only through React elements.
- No new key-bearing field names. `ttft_ms` and `worked_ms` avoid the scanner's words.
- Tool names are allowlisted by `offers()` before emission, and tool results never cross.
- Cancel drops the response future inside the existing `select!`.
- Mid-stream error text goes through `provider_detail`.
- Telemetry carries fixed values only.

Gaps:
- T2b.10's streamed sentinel test has no planted-violation step. Per `verification.md`, disable the redaction, watch it fail, then count the green.
- For an in-stream error, `ProviderDetail.http_status` would be 200 (the HTTP status of the stream). State what the UI shows for it.
- With streaming, `first_byte` bounds only the headers; whether an idle timeout before the first delta gets the one silent retry (as `first_byte` does today) is not stated. T2b.4 covers only the after-a-delta case.

`shared-asset-machinery.md` does not apply: no scanner, root, dedup set or asset count is touched, and the plan correctly names none. No per-kind store capture is needed.

**Decisions defaulted on Karthik's behalf.**

| Decision | Reversible? | Cost if wrong |
|---|---|---|
| 1 Answer contract (text first, references after) | Cheap before P2a is released. Expensive after: prompts, `ANSWER_SCHEMA`, tests and model behaviour move together | The plan says "each is reversible, none blocks"; this one is the expensive one. Needs the keyed run to know |
| 2 Reasoning off | Cheap | Low |
| 3 Preview removed on stop, failure or timeout | Cheap in code | Higher than the plan says. "As today" is misleading: today nothing was shown, so nothing vanished. With streaming the person reads text that then disappears on Stop or on a late failure. Keeping it needs a label and no persistence or replay. Karthik should rule on this one |
| 4 Links not clickable | One prop | Low |
| 5 Keep `Conversation`, pill shown while live, no auto-follow | Cheap | Low; geometry is a screenshot claim |
| 6 No new dependency, hand-written SSE reader | Cheap now | The reader is the only new parser on untrusted network bytes; its tests (T2b.1) are good |
| 7 `idle` 30 s, wall 600 s | A constant | No stricter than today's 30 s whole-reply bound; OpenAI reasoning models are the risk |
| 8, 9, 10, 12, 13 | Cheap | Low. `worked_ms` is an additive `#[serde(default)]` field in `turn.json`, with no SQLite migration |
| 11 Strings pending sign-off | Cheap | Low; "Worked for 12s", "3 steps", "Copy answer", "Copied", "Opens in the app" are all unsigned, and `ui-copy.md` wants a naming brief and `/humanizer` pass |

**What needs a real keyed run, said plainly.** Everything provider-facing in P2b and P3: the assembled replay (a wrong block order or signature is a 400 on turn 2), the idle limit, whether models still call `submit_answer` with references, Gemini chunk and usage shapes, and OpenAI `response.completed`. Only Gemini has ever had a live run, and it was for the non-streaming path. The plan says this in sections 8 and 10. It should add that the equivalence tests cannot substitute for it (blocking question 4).

**Simpler path.** The plan weighs three options and rejects the other two with reasons, and it keeps the recommendation to text-only streaming. One simpler cut is available and not discussed: ship P1 and P2a/P2b for Anthropic only, with a whole-body fallback already in the design for the others, and let Gemini and OpenAI follow after a keyed capture. That is blocking question 3 and 4 in another form.

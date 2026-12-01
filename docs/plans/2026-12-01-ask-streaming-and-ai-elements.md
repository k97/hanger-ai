# Ask streaming and AI elements: plan

Written 2026-12-01 on `k97/ask-streaming-plan`, from `main` at `98aab194`. Revised the
same day twice: after the independent plan gate
(`docs/reviews/2026-12-01-plan-2026-12-01-ask-streaming-and-ai-elements.md`, verdict
"Needs answers (P1 ready)"), and after the keyed Gemini probes K0, K1 and K2 (rulings 7 to
11), with `main` merged in. A plan, not code: nothing under `src/`
or `src-tauri/` changes in this commit. Every symbol, count and entry number below was
grepped against that tree. The vendor pages were read on 2026-12-01; their URLs are in
section 11.

**Rulings that closed the gate's blocking findings** (the coordinator's, under Karthik's
standing "decide, don't wait" order). Each is built into the sections it names.

1. **Ruling: a text-only reply is never the answer; the nudge stays.** A run still ends only
   on a valid `submit_answer`. A reply with prose and no such call gets the existing nudge
   and the same caps; its streamed text is a preview and is replaced by, or dropped for,
   the validated `Answered`. Why: "Let me check the servers." followed by a stop would
   otherwise become the answer, and three existing tests encode the rule. Cost if wrong: a
   model that habitually ends in prose pays one extra turn and writes its answer twice.
   Sections 4, 8 (P2a).
2. **Ruling: the preview uses the same text normalisation as `validate_in`, from one
   shared function.** Why: `plain()` alone drops newlines that `validate_in` keeps, so
   every paragraph break would jump when `answered` landed. Cost if wrong: layout jumps on
   the swap. Sections 4, 5, 8 (P2a, P2b).
3. **Ruling: Gemini streaming is UNPROVEN and gated on a keyed live probe.** The probe is
   the first task of P3, and the Gemini adapter's design is conditional on what it
   observes. Why: the pages the first draft cited now teach the Interactions API.
   Cost if wrong: Gemini stays whole-reply. Sections 3, 8 (P3). Done by rulings 7 to 11: the probes ran (K0 to K2) and
   the Gemini adapter moved into P2b.
4. **Ruling: every provider's assembler is checked against a real recording, not only
   a fixture the implementer wrote.** A keyed live test records one streamed run per
   provider into a committed, redacted fixture, and a normal test replays it. Anthropic
   and OpenAI stay UNPROVEN, and dark in production, until Karthik supplies keys. The
   mock stream tests are additional. Why: a hand-written fixture builds the author's
   misreading into both sides of the comparison. Cost if wrong: a provider's streaming
   waits for a key. Section 8 (recorded fixtures).
5. **Ruling: the factual slips are fixed.** The shared test piece is a frame writer, not a
   shared `Step` (section 8, P2b); the T2a.1 test list, the `agent_live_gemini.rs` unwrap,
   the Gemini citations and the other claims the gate marked wrong are corrected where
   they stood.

6. **Ruling: the prose-first contract is UNPROVEN against real models, and P2a ships as
   dormant plumbing (the coordinator's, after three keyed Gemini runs on 2026-12-01).** The
   P2a prompt asked for prose plus a references-only `submit_answer`. On
   `gemini-flash-lite-latest` all three runs answered with a references-only call and no
   prose (`answer_text` 0 characters, 2 turns, about 4,270 tokens); the mocks emit prose, so
   every test passed (`docs/TODO.md` T49). The model-facing strings (`ENDING`, `NUDGE`,
   `SUBMIT_ANSWER_DESCRIPTION`, `ANSWER_SCHEMA`, the last sentence of `AGENT_SYSTEM_PROMPT`)
   are back as before P2a, so a real model still writes text blocks inside `submit_answer`.
   What stays is `clean_text`, `RunResult.answer_text` and `answer::with_leading_text`: when
   a reply carries prose and a call with no text block, the prose leads the answer; when it
   carries none, nothing changes. The mocks keep the prose-first shape as the opt-in
   `contract` mode. Why: shipping the new prompt would show people an engine chip and no
   sentence. Cost if wrong: the plumbing is idle until a prompt variant is proven, so
   streaming's preview has nothing to show for a model that still writes text blocks inside
   the call. Sections 1, 4, 8 (P2a, P2b). Rulings 7 to 11 below supersede its "idle until a
   prompt variant is proven": K1 and K2 found one.

7. **Ruling: the Gemini facts are OBSERVED in keyed runs, on one model, one day, small
   samples. They are not proven.** (The first draft of this ruling said "proven"; the second
   plan gate called that too strong, and it was.) Probes K0, K1 and K2
   (`gemini-flash-lite-latest`, 2026-12-01; `docs/TODO.md` T49, commits `b2c87b68`,
   `10de35db`, `6d516fb4`; code and recordings on branch `k97/k0-probe`:
   `src-tauri/tests/agent_live_gemini_stream.rs` and `src-tauri/tests/fixtures/`
   `gemini-stream-{A,B,C}.sse`, `k1-{D,E,F,G}.sse`, `k2-{F,H}.sse`) showed, with the evidence
   each rests on: (a) `streamGenerateContent?alt=sse` with the key in `x-goog-api-key`
   returned HTTP 200 `text/event-stream` (T49; an existence result for one request); (b) a
   `functionCall`'s `args` arrived whole in one SSE event. K0's call was `list_engines` with
   empty args, which cannot arrive split and proves nothing by itself; the stronger evidence is
   the `submit_answer` calls in K1 variants D to G and K2's F and H, each with `args` of 94 to
   178 bytes holding `blocks`, each in ONE event (read from `k1-D`, `k1-E`, `k1-F`, `k1-G`,
   `k2-F`, `k2-H`: one `functionCall` each, in event 1 or, after prose, event 4). So
   partial-JSON streaming of `submit_answer` looks impossible on Gemini, and option 2 is struck
   for Gemini, on 6 recordings of one conversation; (c) text arrived as several events (7, 64
   and 48 characters in `k1-F` and `k2-F`; "I am" then " going to list the AI engines on this
   Mac." in B and C); (d) `includeThoughts` was accepted and produced no thought parts, on one
   run (variant C) of one model, so no reasoning stream was seen on it, and this says nothing
   of a model that does think; (e) final answer turn: with the production prompt the call
   came alone with a text block inside it (D); with a soft prose instruction and the text kind
   allowed there was no prose (E, 0 of 1); with the references-only schema and the strong
   instruction prose came in 1 of 3 runs (H) and the call carried no text block in any; with
   "write your whole answer in plain text, then call `submit_answer` with the references and
   the same text in a text block" (F) prose came before the call in 3 of 3 runs and the call
   carried references plus the text. **F's 3 of 3 came from one fixed conversation**: the same
   question, a replayed turn 1 from recording A (a call with no prose), and a stand-in
   two-engine result with invented paths. It is not a rate, not a multi-tool run, and not
   the 13 real tools. Only the first run of each K2 variant is recorded, so four of the six
   K2 runs exist only as T49's counts. `preview_matched` was never measured: the probe
   printed block kinds and lengths, not text. Why: these are the first observed streams.
   Cost if wrong: another model or a worse day can differ; the gate (ruling 10) and the
   runner-level exit (ruling 12) keep that from reaching production on any provider.
   Sections 3, 4.
8. **Ruling: the contract becomes F.** The model writes its whole answer as plain text first
   (this streams, as a preview), then calls `submit_answer` with the references **and the
   same text in a text block**. The validated text block remains the authoritative answer and
   replaces the preview, never appended. This needs no schema change (the text kind stays),
   so `answer::validate_in` is authoritative exactly as today. Comparison, defined once:
   let P be the preview (the deltas joined, each cleaned by `clean_text`) and V the validated
   answer's text blocks joined by a blank line. If `P.trim_end() == V.trim_end()` the slot
   already shows V and nothing changes on screen. In every other case (the model rephrased
   in the call, whitespace inside differs, `validate_in` cut V at `TEXT_CAP`) V replaces P in
   the same state update, in the same slot, in one render: no animation, no append, no second
   copy. V always wins. Why: F is the only variant the model followed 3 of 3 times, and it
   leaves the schema, the validator and the proposal flow alone. Cost if wrong: the model
   writes its answer twice, so one run's output tokens for the answer roughly double (bounded
   by `TEXT_CAP`, 16,000 characters each; the K2 answers were 116 to 128 characters); and if
   the two texts differ often, the swap shows. A keyed run counts how often (section 8,
   T2b.F). This reverses the first draft's rejection of "write it twice", on evidence. What
   happens to the P2a plumbing (`with_leading_text`, `RunResult.answer_text`) is ruling 13:
   it is promoted, not deleted. (Ruling 8 first said "delete"; ruling 13 reverses it.)
9. **Ruling: a model that does not narrate still works.** If no prose arrives before the
   call, there is no preview and the answer appears whole when the validated `Answered`
   arrives, as today. The preview is an enhancement and never a requirement; no code path
   waits for it. Why: the production prompt on Gemini produced the call alone, and any
   provider may do the same. Cost if wrong: none beyond no streaming for that run.
10. **Ruling: Anthropic and OpenAI stay UNPROVEN and behind the `streams()` gate.** F, their
    SSE assemblers and the F prompt sentence are untested on both (no keys). The F sentence is
    added to the system prompt only for a provider whose `streams()` is true, so an unproven
    provider keeps today's prompt. Section 8 lists exactly what a keyed run of each must show.
    Why: a wrong assembled history is a 400 on turn 2 and an unproven prompt can change what
    a model writes. Cost if wrong: those two providers show no streaming until keys arrive.
11. **Ruling: the phases are re-cut, Gemini first.** P2a is merged and its plumbing is
    promoted by P2b (ruling 13); P2b becomes the SSE reader, the event protocol and Gemini's streaming of
    F, behind the gate, with the F prompt as its own task whose exit criterion is a keyed
    re-run (a mock cannot prove it); the Anthropic and OpenAI adapters move to P3, written
    against mocks and enabled only by keyed runs. Why: Gemini is the only provider with
    evidence. Cost if wrong: Anthropic users wait longer for streaming. Section 1, 8.
    Ruling 15 splits P2b.
12. **Ruling: T2b.F's exit criterion runs the runner, not the probe.** The K0 to K2 probe
    builds its own request: stand-in tools (`list_engines` and `submit_answer`), a hand-built
    history, an invented engine result, and it prints block kinds and lengths, never text.
    Re-running it re-measures K2 and cannot show F through the product path. The exit
    criterion is `src-tauri/tests/agent_live_gemini.rs` (the existing runner-level live test:
    `#[ignore]`, key from the environment of one command, counts and codes only), extended so
    that, with the F sentence and `Caps.stream` set true by the test (the gate is still off),
    it drives the real runner end to end (13 real tools, the real MCP child, the assembler,
    the coalescer, the turn-2 replay) three times and prints, as counts and flags only, per
    run: the number of preview text events seen before the call and their total characters;
    the validated `Answered`'s text-block length; whether P and V were equal after the shared
    `clean_text` and `trim_end` (ruling 8's comparison); whether the run was nudged; the turns;
    the tokens; the outcome code. **Pass bar: prose preview before the call in 3 of 3 runs, and
    an `Answered` whose text is non-empty in 3 of 3.** P-equals-V is printed and counted but is
    not a bar: nothing has measured it yet, so a threshold would be a guess. The coordinator
    runs it from its own shell: `GEMINI_KEY=... cargo test --test agent_live_gemini --
    --ignored --nocapture`. It still proves one model on one day, with three runs; the second
    gate review asked for at least five. Three is the ruling, and the cost of that is a
    thinner sample. Why: a criterion the probe can meet is not evidence about the product.
    Cost if wrong: a pass on three runs may not hold on a worse day, and the F sentence is
    reverted if a later run fails (ruling 8).
13. **Ruling: when the call has no text block but the reply had prose, the prose leads the
    answer. The P2a plumbing is kept and promoted, not deleted.** `with_leading_text` and
    `RunResult.answer_text` stay; the prose of the reply that carried the call becomes the
    answer's leading text block, validated through `clean_text` and the caps by
    `answer::validate_in`. Why: the second gate review's blocking question 2 showed that
    deleting it makes a person watch a full answer stream and then see it replaced by chips
    alone, which is the common failure shape of the neighbouring variants (K2 H, K1 G: no text
    block). That is a visible defect traded for a hidden one. Cost if wrong: the first
    review's finding 1 stands. A final reply that says "I will submit the answer now" beside a
    text-less call shows that line as the answer, and `{"blocks": []}` plus prose becomes an
    answer where `main` before P2a ended `unreadable_answer`. The person sees what they
    already watched stream, so nothing is promoted that was not already on screen. Narration of
    an earlier, tool-using turn is still never carried (T2a.4 stands), and a prose-only reply
    with no call still gets the nudge (ruling 1). The UI: when the validated answer arrives,
    the preview is replaced by the validated blocks in place, in the same slot and render;
    the leading text is unchanged where equal and the chips appear under it. T2b.F2 changes
    from "delete" to "promote": it removes the claim that the plumbing is dead code (it is the
    defined fallback), rewrites the module docs and `docs/ipc.md` entry 57 to say so, and gives
    the tests that pinned it a contract's names (section 8).
14. **Ruling: ruling 7's wording is "observed", and the evidence is cited as above.** Why: the
    second review found "proven" too strong for (b) and (e). Cost if wrong: none; it is a
    word and a list of what each claim rests on.
15. **Ruling: T2b.F2 runs first in P2b, and P2b splits at the `streams()` flip.** F2 touches
    only code that is live on `main` today for all three providers, needs no streaming
    code, and the review found its file list short (`agent_run_tests.rs`, section 8).
    P2b-1 is the SSE reader, the Gemini assembler, the events, the coalescer and the webview,
    with the gate OFF: it ships dark and every test uses mocks. P2b-2 flips the gate for
    Gemini, adds the F sentence, and ends with the runner-level keyed run (ruling 12). Why: a
    phase with an open human-gated item does not merge without Karthik's written acceptance
    (`verification.md`), and P2b-1 has none. Cost if wrong: one more merge and one more report.

Karthik's order (2026-12-01): "I also need streaming and loading & other AI elements in
the response, at the moment, its loads like a traditional UI". This overrides the scope
of rulings 8 and 9 in `docs/plans/2026-11-30-agent-providers-decisions.md` (commit
`79a171b0`): Reasoning, Sources, Response and CodeBlock stay out; model text is never
rendered as markup. It does not override the security invariants. Section 6 says how each
one stays true.

## 1. Summary and recommendation

**Why nothing streams.** Every provider request is a plain request with no `stream`
flag. `runner::turns` waits for the whole reply (`read_body`), `wire.parse` turns it into
a `Reply`, and the run ends only when the model calls `submit_answer`. That call's
arguments are checked by `answer::validate_in` after `drive` returns, and one `Answered`
event carries the result. The only events that arrive during a run are `tool_called`,
sent after the whole provider reply has landed, and `proposal_filed`, polled once a
second. Plain assistant text is
never shown: `Reply.text` is read by nothing in `runner.rs`, and a reply with text and
no tool call is nudged once and then fails as `no_answer`.

**Recommendation.** Contract F (ruling 8): the model writes its whole answer as plain text,
then calls `submit_answer` with the references and the same text in a text block. The prose
streams as a preview; the validated text block in the call is the answer and replaces the
preview. `submit_answer` is still the only way a run ends, a reply without it is nudged as
today, and a model that writes no prose gets no preview and shows the answer whole
(ruling 9). Gemini goes first because it is the only provider with evidence: the key in a
header works, a call's arguments arrived whole in every recording (so partial-JSON streaming
looks out for Gemini), text streams in several events, and F produced prose before the call in
3 of 3 runs on one fixed conversation (one model, one day, small samples: observed, not proven). Anthropic and OpenAI document token-level text events but
have had no keyed run of F or of streaming, so they stay UNPROVEN and behind the `streams()`
gate. A reveal animation over a finished answer (option 3) is not streaming and is kept
only as an honest fallback for a reply that arrives whole.

**Phases, each shippable alone through the four pinned gates:**

| Phase | What | Size |
|---|---|---|
| P1 | UI only, on today's events: Working shimmer, collapsible "Worked for Ns" steps group, Copy and Try again actions | built (`AskSteps.tsx`, `AskActions.tsx` exist), about 1 day spent |
| P2a | Plumbing on the whole-reply path (merged): `clean_text`, and `with_leading_text` and `answer_text`, which P2b-1 promotes to the defined fallback (ruling 13) | built, about 1.5 days spent |
| K0 to K2 | Keyed Gemini probes (merged to `docs/TODO.md` T49, code on `k97/k0-probe`): found contract F | built, about 1 day spent |
| P2b-1 | T2b.F2 first (promote the plumbing), then the SSE reader, event protocol, preview normaliser, Gemini assembler, coalescer, the preview UI (caret, tool states, scroll pill) and the mocks, with `streams()` OFF: ships dark | L, about 3.5 days |
| P2b-2 | Flip `streams()` for Gemini, the F sentence, the redacted recorded fixture, the runner-level keyed run (ruling 12) as the exit | S to M, about 1.5 days including the keyed run. **Status 2026-12-01 (`k97/p2b2`): built, keyed run owed.** The F sentence (`a7f27bab`), the keyed harness with the F3 flags (`c5580a5f`), the dev-mock route (`cf1157e3`) and the flip (the branch's last commit) are in. The flip's recording is a copy of probe recording A, not a run through the runner. Ruling 12's run has not been made: the pass bar and the doubled-preview flag (review F3) are open, and the flip is reverted if the bar fails |
| P3 | Anthropic and OpenAI SSE adapters and prompt, written against mocks, enabled only by keyed runs (keys needed from Karthik) | M, about 3 days of code; the keyed runs wait for keys |
| P4 | Safe markdown and code blocks, reusing `skillDocument.toBlocks` and `MarkdownDoc.Blocks` | S, about 1.5 days |
| P5 | Clickable reference chips and deterministic follow-up chips | M, about 2 days |

Sizes are estimates of focused work with review loops, not measurements. Remaining work is
about 11.5 days (P2b 5, P3 3, P4 1.5, P5 2); with the 3.5 days already spent (P1 1, P2a 1.5, the
probes 1), about 15 days overall, half a day more than the last draft: P2b grew by the runner-level
live test, the nudge-through-the-runner test, the recording redaction task and the F2
promotion's tests. A provider streams in production only when its recorded fixture is
committed (section 8, "Recorded fixtures"). Until then it keeps today's whole-reply path and
today's prompt, and only the mock provider streams, in a debug build (the mock hook is
`#[cfg(debug_assertions)]`).

**Decisions I defaulted for Karthik** (full table with costs in section 9): contract F; reasoning summaries stay off (LATER); a stopped, failed or timed-out run
removes its preview (Karthik should rule on this one, section 9); links in answers are not clickable; Hanger's own
`Conversation` stays, not MessageScroller; no new dependency (hand-written SSE reader,
existing markdown subset); new strings proposed for sign-off (section 7.4).

## 2. What shadcn ships, and what Hanger does with it

Read: `ui.shadcn.com/docs/ai-elements` and the `.md` page of each pattern it lists (21
patterns), plus Message Scroller, Trace, Code Block, Shimmer and Typeset. The current
set is built on one primitive, Trace: a list of lines, each with an icon, a title and a
status, optionally expanding. Reasoning, Tool, Task, Plan, Queue, Sources and Subagent
are all Trace compositions.

Hanger's existing copies are Vercel AI Elements files, trimmed (headers in
`src/components/ui/`: `conversation.tsx`, `message.tsx`, `tool.tsx`,
`confirmation.tsx`, `prompt-input.tsx`), plus Base UI's `collapsible.tsx`.

| Pattern | Renders | Needs | Hanger has | Call |
|---|---|---|---|---|
| Chat / Message Scroller | The thread; question as scroll anchor, reply streams under it; `autoScroll` follows only at the live edge | per-turn ids | `Conversation` with its own pin, spacer and pill | KEEP own (section 7.3) |
| Message | One turn, reply as markdown, footer actions | reply text | `Message`, `MessageContent` | KEEP; add a footer row (P1) |
| Reasoning | "Thinking" while it streams, "Thought for 5s" after; text inside | reasoning text per provider opt-in | none | LATER (P6); default off |
| Chain of Thought | A summary that expands into steps | tool-call parts | none | ADOPT as the steps group, built on `Collapsible` |
| Task | Steps as they happen, with status | step list | none | folded into the steps group |
| Tool | A line per call: running, ran, failed; collapsible input and output | tool state, input, output | `Tool` and `ToolHeader`, no state | ADOPT state icon only; SKIP input and output |
| Sources | "Used 3 sources", opens into links | URLs | none | ADOPT in Hanger's form: reference chips (P5) |
| Inline Citation | A source in the sentence, on hover | per-sentence URL | none | SKIP: model text carries no citations |
| Suggestion | A one-click prompt | label | chips before the first question | ADOPT after an answer, deterministic only (P5) |
| Confirmation | Approve or deny before a tool runs | approval id | `Confirmation`, used by `ProposalBand` | KEEP |
| Prompt Input | Field, attachments, model menus, send | files, model | trimmed `PromptInput`, provider chip | KEEP; SKIP attachments and effort menu |
| Model Selector | Model menu and an effort menu | model list | provider chip in `AskBarView` | KEEP |
| Plan, Queue | Planned steps; a todo list | agent writes todos | none | SKIP: the Agent has no plan tool; faking steps misleads |
| Checkpoint | Restore to an earlier turn | turn ids | none | SKIP: threads are append-only run folders |
| Context | Context-window use | window size | the finished line shows turns and tokens | SKIP: Hanger does not know the window |
| Subagent, Terminal, Test Results, File Tree, Stack Trace | Their names | n/a | none | SKIP: nothing in the Agent maps to them |
| Code Block | Header, copy, optional Shiki highlighter | code text | `<pre><code>` in `MarkdownDoc` | ADOPT the copy button (P4); SKIP the highlighter |
| shimmer (utility) | Text with a moving highlight, pure CSS on `currentColor` | none | none | ADOPT as one token-only `@utility` with the reduced-motion kill |
| Typeset | Markdown typography | none | type roles in `typeRoles.ts` | SKIP: Hanger's roles rule |

Shadcn's own scroll guidance (Message Scroller page, "What Makes a Great Streaming Chat
Experience") is the checklist used in section 7.3: never move the reader against their
intent, start a turn near the top, let the answer grow into the screen, show what is
happening out of view, make it easy to return to the latest reply.

Licence: none of this plan copies a shadcn file. The steps group is built from
`Collapsible`. If a later task copies one, it gets an origin header and a
`THIRD-PARTY-NOTICES.md` entry as the existing copies have, after the licence is read.

## 3. What each provider streams

Hanger's wires speak Anthropic Messages, OpenAI Responses and Gemini `generateContent`
(`wire/{anthropic,openai,gemini}.rs`). Each is non-streaming today.

| | Visible text | Tool-call arguments | Reasoning | End and usage |
|---|---|---|---|---|
| Anthropic `stream: true` | `content_block_delta` with `text_delta`, token by token | `input_json_delta` with `partial_json`, but "by default, the API buffers each key and value in `input` until it is complete", so one long string value lands whole. `eager_input_streaming: true` on a tool removes the buffer and "you might receive partial or invalid JSON" | `thinking_delta` only with `thinking.display: "summarized"`. On Claude 5 models `display` defaults to `"omitted"`: an empty `thinking` field and one `signature_delta`. "omitted" gives "faster time-to-first-text-token" | `message_stop`. `message_delta.usage` is cumulative. `ping` events are interleaved. An `event: error` (for example `overloaded_error`) can arrive inside an HTTP 200 stream |
| OpenAI Responses `stream: true` | `response.output_text.delta` | `response.function_call_arguments.delta`, incremental, then `.done` with the whole string | `response.reasoning_summary_text.delta` only when `reasoning.summary` is requested, and only on models that support it | `response.completed` carries `response: Response`, the same object the non-streaming call returns. `response.failed`, `response.incomplete`, `error` also exist |
| Gemini `models.streamGenerateContent` (observed, ruling 7) | The reference documents `POST /v1beta/models/{model}:streamGenerateContent`. **Observed** in K0 to K2: `?alt=sse` with the key in the `x-goog-api-key` header returns HTTP 200 `text/event-stream`; each SSE event is a `GenerateContentResponse`; text arrives as several events (7, 64 and 48 characters in one turn; "I am" then " going to list the AI engines on this Mac." in recordings B and C) | **Observed**: a `functionCall`'s `args` arrived whole in one event in all 9 recorded calls we hold: the empty `list_engines` calls (A, B, C, which prove little) and six `submit_answer` calls of 94 to 178 bytes (`k1-D` to `k1-G`, `k2-F`, `k2-H`), which are the evidence that counts. Partial-JSON streaming of `submit_answer` looks impossible on Gemini | `includeThoughts` was accepted and produced **no thought parts** on this model | **Observed in recordings B and C**: `usageMetadata` is on every event and cumulative (`candidatesTokenCount` 2, 12, 22; `totalTokenCount` 414, 424, 434; `promptTokenCount` constant), so the last event's figure is the total. The `functionCall` event has no `finishReason`; a later, separate event carries `finishReason: "STOP"` and an empty text part `{"text": ""}`, which the assembler must drop. `thoughtSignature` sits on the same part as the `functionCall`; text parts carried none. The call has an `id` |

Everything observed above is from one model (`gemini-flash-lite-latest`), one day, a handful
of runs. Still UNPROVEN for Gemini: other models; whether the final-answer turn's events
look like the tool turn's beyond the one recording of each variant (`k1-D` to `k1-G`, `k2-F`
and `k2-H` on `k97/k0-probe` hold the answer turn's events for one run each; A, B and C hold
the tool-calling turn); how a signature
behaves when a text part is signed; the `CONTINUATION` finish reason; and a whole run through
Hanger's runner with streaming on, replayed to a second request that the provider accepts.

Gemini sources, read 2026-12-01: the REST reference for `models.streamGenerateContent`,
https://ai.google.dev/api/generate-content/stream-generate-content (curl examples use
`:streamGenerateContent?alt=sse`; response schema fields; `thinkingConfig.includeThoughts`;
`Part.thought`, `Part.thoughtSignature`; `FunctionCall.args`; the `CONTINUATION` finish
reason); the method list in https://ai.google.dev/api/generate-content; and the thinking
and text-generation guides at https://ai.google.dev/gemini-api/docs/thinking and
https://ai.google.dev/gemini-api/docs/text-generation, which now teach the Interactions
API (`/v1beta/interactions`, `step.delta`, partial arguments) and are not used as evidence
for `generateContent`. The probes in ruling 7 are
evidence for the `streamGenerateContent` behaviour; these pages are not.

Consequences used below. Text streaming is documented for Anthropic and OpenAI and observed
for Gemini. Argument streaming is real on OpenAI, conditional on Anthropic, and observed to
be whole on Gemini. Anthropic usage must be read as a total, not
summed across `message_delta` events. The assemblers skip event and block types they do
not know (Anthropic's page says new event types can be added, and a `fallback` block can
arrive at a server-side model boundary). On OpenAI, `response.refusal.delta` carries
refusal text: it never enters the preview, and `Reply.refused` is set from the assembled
body as today. With no `thinking` field sent, Claude 5 models still return signed thinking
blocks with an empty `thinking` field (`display` defaults to `"omitted"`), and the
assembler must keep them, signature included.

## 4. Question A: how the answer streams

### The three options

**Option 1, contract F: stream the prose, validate the call's text block (recommended).**
The model writes its whole answer as plain text, then calls `submit_answer` with the
references and the same text in a text block. The prose streams as a preview. The answer is
the validated text block in the call, through `validate_in` unchanged. A reply with prose and
no `submit_answer` is not the end (ruling 1): it is nudged, and its text stays a preview until
a later reply's text replaces it or `answered` does.

- Works wherever text streams: observed on Gemini, documented for the other two.
- The model writes its answer twice (ruling 8 and its cost). The first draft rejected that
  shape. The probes reversed it: it is the only variant the model followed 3 of 3 times.
  With the text kind allowed in the schema the model skips the prose (0 of 1); with the
  references-only schema prose came in 1 of 3. The schema keeps the text kind.
- Needs one model-facing change: a sentence in the system prompt, taken from the probe's
  variant F (`PLAIN_THEN_BOTH` in `agent_live_gemini_stream.rs` on `k97/k0-probe`): "Before
  you call submit_answer, write your whole answer in plain text, then call submit_answer
  with the references you used and put the same text in a text block." It is appended only
  for a provider whose `streams()` is true (ruling 10). No change to `ANSWER_SCHEMA`, `ENDING`,
  `NUDGE` or `SUBMIT_ANSWER_DESCRIPTION` is planned; the K2 result is for the sentence in
  the system prompt, so those stay as they are unless the keyed re-run says otherwise.
- References still arrive in the call, so chips appear when `answered` does, under the text.
  The block order is the model's, as today, because the call's blocks are used as written.
- Risk: a model that ends in prose without calling `submit_answer` is nudged and writes its
  answer again: one extra turn. Only keyed runs show how often.

**Option 2, parse `submit_answer`'s arguments as they stream, emit text as blocks
complete.** Struck for Gemini by ruling 7 (its arguments arrive whole), and not needed
anywhere while F works. Kept on paper for OpenAI, where arguments stream token by token, if
F fails there. Keeps the block order and the one authority. Cost and risk:

- A hand-written partial-JSON reader in Rust that decodes escapes and surrogate pairs in
  strings as they arrive.
- OpenAI streams token by token. Anthropic streams a whole string value at a time unless
  `eager_input_streaming` is on, and then invalid JSON is possible; the existing `Null`
  arguments path turns that into `unreadable_answer`, which the person sees as a failed
  run. Gemini delivers the arguments whole (observed), so it cannot stream this way at all, and
  the provider with the most evidence would not stream.
- Text shown early may later be changed by `validate_in`: a text block is dropped when it
  is empty or when the 16,000-character room is used up, and a reference block is dropped
  when its id does not resolve. The preview must handle both.

**Option 3, reveal animation over the finished answer.** Cosmetic. The person still waits
for the whole generation, then watches it type out, which is slower than showing it. It
is not streaming and the UI must not call it that. Kept only for a reply that arrives
whole (the content-type fallback below), where it shows the answer at once, with no fake
typing.

### What happens where a provider cannot stream

If a 2xx reply is not `text/event-stream`, the runner reads the body whole and parses it
as today. A provider or gateway that ignores `stream: true` therefore still works: no
preview, the answer appears whole. A reply that ends before its terminal event
(`message_stop`, `response.completed`, a chunk with `finishReason`) is a
`provider_error`, never an answer.

### How `validate_in` and the proposal flow stay authoritative

- The preview is not the answer. Only an `Answered` event is. It is built by calling
  `answer::validate_in` on the call's arguments as the model wrote them, the shape
  `submit_answer` gives today, with the prose of the reply that carried the call prepended only
  when the call holds no text block (ruling 13). The 16,000-character cut, the control and format character
  strip, the id mapping, the `filed` check for proposals and `shortened` are all that
  function's, untouched.
- Proposal ids are still accepted only if the run filed them (`emit_filed`, `sent`).
  Nothing in the stream path can add one.
- The preview goes through the same normalisation as the answer, from one function.
  `answer.rs` gains `pub(crate) fn clean_text(text: &str) -> String`, which keeps `\n`
  and every character `plain()` keeps and drops the rest (what `validate_in` does inline
  today with `.filter(|c| *c == '\n' || plain(*c))`); `validate_in` calls it, and so does
  the preview path, delta by delta. It is a per-character filter, so filtering each delta
  and joining equals filtering the whole. Using `plain()` alone would be wrong: it drops
  `\n`, which is a control character. The preview also stops growing at `TEXT_CAP`
  cleaned characters, with no `cut()`: `cut()` looks back for a paragraph break and cannot
  run on text still arriving.
- Where a preview and the final text can differ, and what the UI does. The UI keeps
  one answer slot per turn. `answered` replaces the slot's text in the same state update
  that clears the preview, so there is never an append and, when the two strings are
  equal, React changes nothing on screen.
  1. Equal, for any single text under the cap: P and V are `clean_text` of the same words,
     and the comparison in ruling 8 (`P.trim_end() == V.trim_end()`) holds. Nothing changes
     on screen. This is the case a red-first test pins (T2b.7), and a keyed run counts how
     often it holds (`preview_matched`, section 6).
  2. The model rephrased the text in the call, or whitespace inside differs: V replaces P in
     the same slot and the same render. One reflow, no animation, no append.
  3. Over `TEXT_CAP`: V is cut back to a paragraph, line or word break and `shortened` is
     set, so the preview's last words disappear and the shortened line appears. Accepted: it
     needs about 4,000 words and the system prompt asks for brief answers.
  4. The call holds no text block but the same reply had prose (the K2 H and K1 G shape):
     ruling 13. The preview prose becomes the answer's leading text block through
     `with_leading_text`, validated by `validate_in` with `clean_text` and the caps, so P and
     V's text are equal and the person never watches prose turn into chips alone. The chips
     appear under it. The cost, stated in ruling 13, is that narration beside a text-less
     call is shown as the answer.
  5. An earlier nudged reply's preview: dropped when a later reply's own text starts
     arriving, or replaced by `answered` if it sends none.
  6. No prose at all (ruling 9): no preview; the answer appears whole.
  7. References arrive only with `answered`, so chips appear under the text. A reference
     whose id does not resolve is dropped there while the text may still name it; that is
     true of answers today.
- The preview is never written to `record.json` or `turn.json`. It is dropped when the
  run ends in anything but `answered`: `unreadable_answer`, `cancelled`, `timed_out`,
  `failed`, `tokens_reached`, `turns_reached`. That is today's behaviour (a stopped run
  shows no answer), so nothing regresses.

## 5. Question B: event protocol

### Today's events (docs/ipc.md entry 57, "AgentEvent Schema")

`started`, `tool_called`, `proposal_filed`, `answered`, `finished`. Mirrored by
`parseAgentEvent` in `src/types/agent.ts`, which drops any kind it does not know.

### New and changed events

All additive. Field names avoid `key`, `token`, `secret`, `password` and `credential`,
because `ai_key_leak_tests.rs` scans every `Serialize` type under `src/agent/` for those
words (its `STRICT_WORDS`; only `tokens`, `max_tokens` and `max_output_tokens` are
allowed). So the time to first text is `ttft_ms`, not a name with "token" in it.

| Event | Shape | When |
|---|---|---|
| `turn_started` | `{ turn: u32 }` | A provider request begins (the nth reply). A retry is not a new turn. Drives the Working shimmer between tool steps |
| `text_delta` | `{ turn: u32, text: String }` | Coalesced preview text of that turn. Passed through `clean_text` (the function `validate_in` uses) and counted against `TEXT_CAP` |
| `tool_called` | `{ tool }` (unchanged) | The tool is now running on the MCP child |
| `tool_finished` | `{ tool: String, ok: bool, ms: u64 }` | The tool's result is back. `ok` is `!is_error`. No result text, ever |
| `turn_ended` | `{ turn: u32, calls: u32 }` | The reply is complete. `calls` counts the Hanger tools run for that reply and **not** `submit_answer`. `calls > 0` means that turn's text was narration. `calls == 0` means the text is a candidate answer: the answer if the same reply called `submit_answer`, a preview to be replaced if it did not (the run is then nudged) |
| `proposal_filed`, `answered` | unchanged | |
| `finished` | adds `ttft_ms: Option<u64>` and `worked_ms: u64` | `ttft_ms` is from `started` to the first `text_delta` of the last turn; `None` when nothing streamed |

Choices and why:

- **No partial tool arguments.** The brief asks for "tool-call start with partial args".
  The webview shows Hanger's own title for a tool (`TOOL_TITLES`, 13 entries, from
  `agentCopy.ts`), never the model's arguments, and the arguments are model-written ids.
  Streaming them would put model text in an event for no screen to draw. Not built.
- **Tool names stay allowlisted.** `run_tool` emits `tool_called` only after the reply
  has passed the `offers()` check. With streaming, a tool block is seen before the reply
  is complete. The streaming path must not emit a tool name that `offers()` rejects; the
  run then ends `unexpected_tool` at the end of the reply, as today.
- **Ordering.** One mpsc queue, one `forward`. Order within a run is the order of
  emission. The JS `Channel` also delivers by message index (`Channel` in
  `@tauri-apps/api/core`, `nextMessageIndex`), so a reordered delivery is held back until
  the gap fills.
- **Batching.** `run()` already selects over a 1 s tick. Add a 50 ms flush for text:
  deltas accumulate in `pending`, and flush on the tick, before any non-text event (so
  order holds) and at `turn_ended`, in frames of at most 4 KB. That bounds the Channel to
  about 20 text events a second whatever the provider's chunk rate. The webview then
  appends once per animation frame, not once per event.
- **Backpressure.** `drop(on_event.send(event))` ignores a send error, as today. The
  queue is unbounded but holds frames, not bytes, so a slow webview cannot grow it
  faster than 20 frames a second.
- **Cancel.** `drive` already selects over `cancelled()`. Dropping the `turns` future
  drops the response, which closes the connection. The preview is removed on
  `finished { cancelled }`. A test holds the stream open after two deltas, cancels,
  and asserts the connection closes and `finished { cancelled }` arrives.
- **One retry.** Unchanged for a status in `RETRIED` (429, 500, 503) and for no headers
  inside `first_byte`. The idle limit gets the same one silent retry when it fires before
  any frame has reached the sink; after one has, it ends the run `unreachable`. New rule:
  a retry is silent only if nothing from that request has reached the sink. An Anthropic `event: error` inside a 200 stream, an OpenAI `error` or
  `response.failed`, or a connection that drops after a delta ends the run as a failure.
  The error event's text goes through `provider_detail` (key and key-shaped strings
  removed, 200 characters). Anthropic's `{ type: "error", error: { type, message } }`
  already matches the fields `provider_detail` reads; OpenAI's top-level
  `{ type: "error", code, message }` needs a small adapter. An in-stream error has no
  HTTP status of its own: `ProviderDetail.http_status` is the stream's own 200, the
  provider's error type goes in `status` and its message in `message`. The UI shows
  `providerText` (message, else status), as for any failed run; the 429 and 503 busy
  lines, which key on `http_status`, do not apply. `ask_finished.http_status` then reads
  200 on a failed run, which is how an in-stream failure looks in analytics.
- **Timeouts change meaning.** Today `first_byte` (30 s) is also the longest a reply may
  take, because the reply starts when it is whole (entry 57 says so). With a stream,
  headers arrive at once, so `first_byte` bounds only the headers. And
  `http_client(caps.request)` sets reqwest's total `timeout` (120 s), which would cut a
  long answer mid-stream. Streaming uses an idle limit instead: `ClientBuilder::read_timeout`,
  which "applies to each read operation, and resets after a successful read" (reqwest
  0.12.28, `async_impl/client.rs`), set from a new `Caps.idle` (default 30 s, the number
  a whole reply already had to meet), plus the wall clock. `MAX_BODY_BYTES` (4 MiB)
  applies to the bytes the stream accumulates. A model that reasons silently for more
  than 30 s on OpenAI would trip the idle limit; the keyed run decides whether 30 s
  holds.
- **Caps.** `TURN_CAP` (12), `TOKEN_CAP` (200,000), `MAX_CALLS_PER_REPLY` (8) are
  unchanged. The token cap is still checked once per finished reply, so one reply can
  overshoot it by up to the per-reply output limit, as now. The per-reply limits
  (`ANTHROPIC_MAX_OUTPUT_TOKENS` 16,000 and the others) are not raised: the comment on
  the Anthropic one ties it to non-streaming requests, which is a reason to revisit it
  later, not to change it here.
- **Persisted.** `turn.json` keeps the final validated answer, the tool names and the
  outcome, as now. It gains `worked_ms: Option<u64>` with `#[serde(default)]` so a
  reopened turn can say "Worked for 12s" (without it `ThreadTurn` has no timing and the
  group can only show a step count). It never holds the preview, narration text or
  reasoning.
- **Mirror.** `src/types/agent.ts` gets the new kinds, parsed at the boundary. Narrow
  the type so it cannot say what the producer never sends (verification.md, "a fixture
  built from the type"): `text_delta.turn >= 1`, `ok` is a boolean, and
  `finished.ttft_ms` is a number or null, never undefined. Fixtures in tests are built
  from the Rust producer's real frames, recorded from the mock, not from the type.
- **P2b-1 backend decisions (2026-12-01, the backend worker; the webview mirror reads these).**
  Where this section was ambiguous the narrowest reading was taken. They are also in `docs/ipc.md`
  entry 57 ("The events of a streamed run") and entry 68.
  1. The four new events (`turn_started`, `text_delta`, `tool_finished`, `turn_ended`) are sent
     **only when the run streams**. A run that does not stream sends exactly today's events, which
     existing tests assert. Nothing streams yet, so nothing sends them until a later phase.
  2. Shapes, exactly: `turn_started {turn: u32}`, `text_delta {turn: u32, text: string}`,
     `tool_finished {tool: string, ok: bool, ms: u64}`, `turn_ended {turn: u32, calls: u32}`;
     `finished {outcome, turns, tokens, ttft_ms: u64 | null, worked_ms: u64}`. `ttft_ms` is always
     present (null, never missing); `worked_ms` is always a number. `turn` counts from 1.
  3. `turn_ended.calls` is the Hanger calls that will run (at most 8), never `submit_answer`, and 0
     for a reply that carries `submit_answer`. `turn_ended` is not sent for a reply that ends the run
     (`refused`, `unexpected_tool`, unreadable). `tool_finished` is sent only where `tool_called` was.
  4. The 16,000-character count is per turn, on cleaned characters. Coalescing: 50 ms tick, flush
     before any other event and when the next turn starts, frames of at most 4 KB; text still waiting
     when a run ends without an answer is **dropped**, not flushed.
  5. `ttft_ms` is to the first `text_delta` of the run's LAST turn (null if that turn showed no text).
     `worked_ms` is also on `turn.json` and on `ThreadTurn` (`number | null`; null for an old file).
  6. A stream that goes quiet gets one silent retry only if no text was shown; any other stream failure
     (error frame, cut stream) is not retried. An in-stream error's `detail.http_status` is the stream's own 2xx.
  7. **The tree disagrees with this section in four places.** (a) `Wire::request` keeps its signature:
     the stream request is `Wire::stream_request`, with `assembler()` and `streams()` as default methods.
     (b) `Prepared::run` keeps its signature: `run_flushing(sink, stream, flush)` carries the two knobs and `run`
     delegates with `Wire::streams()`. `system_prompt` keeps none (the F sentence is P2b-2). (c) `Caps.stream`
     is **not** true on the loopback mock origin in this phase: `scripts/dev-mock-provider.mjs` does not route
     `:streamGenerateContent`, so the dev app on the mock would break. A run streams only when the provider has
     a stream assembler (Gemini) and `Wire::streams()` is true (no provider). Exercising the preview UI in the
     dev app needs the mock script to serve SSE and a debug-only hook to set the flag; neither is built here.
     (d) T2b.9 (coalescer) landed after T2b.7, since T2b.7 first needed `run_flushing`.
  8. FINDING against ruling 8's premise: in both committed F recordings (`k1-F`, `k2-F`) the prose
     events join to the sentence **twice** while the call's text block holds it once, so P and V
     differ there (pinned in `agent_stream_fixture_tests.rs`). One fixed conversation of a stand-in; not a rate.
- **docs/ipc.md.** Edit entry 57 (the `AgentEvent Schema` paragraph, the first-byte
  sentence, the mock paragraph) and entry 68 (`ThreadTurn` gains `worked_ms`). No new
  command and no new entry number: the last entry is 68. `docs/ipc.md` and
  `src/types/agent.ts` cite each other by number, so the edit grep is `entry 57` and
  `entry 68`.

### The transport, in Rust

- `agent/sse.rs`: a frame reader over `res.chunk()`. `read_body` already reads that way,
  so reqwest's `stream` feature and an SSE crate are not needed. It joins `data:` lines,
  handles `\r\n`, comment lines and a multi-byte character split across chunks, and
  stops at `MAX_BODY_BYTES`.
- `Wire` gains a `stream` flag on `request` and an assembler. The assembler turns the
  frames into the same JSON the non-streaming call returns, and `wire.parse` then runs
  **unchanged**. That keeps the refusal and stop-reason logic, the exact `Reply.turn`
  replay, and the existing wire tests meaningful. The assembler must reproduce what the
  provider's own non-streaming reply would hold, because history is replayed and a
  mistake there is a 400 on the next turn. That is the largest correctness risk in P2b
  and P3, and a hand-written fixture cannot see it, because the same author writes both
  sides of the comparison. Section 8's recordings are the check. Per provider:
  - Anthropic: assemble `content` blocks from `content_block_start`, `_delta`, `_stop`,
    including `thinking` blocks with their `signature` (from `signature_delta`) and
    `redacted_thinking` blocks that arrive whole. Usage is `message_start`'s input
    figures plus the last `message_delta`'s cumulative output figure.
  - OpenAI: take the `response` object from `response.completed` (or `response.incomplete`)
    and feed it to `parse` as the body. Each output item arrives complete there.
  - Gemini (observed, ruling 7; the adapter is built from the recordings, not from the
    reference): accumulate text parts in order; drop the empty text part that rides on the
    final event; keep a `functionCall` part whole, with its `id` and the `thoughtSignature`
    on the same part; take `finishReason` from the last event that has one; take the usage
    figure from the last event (cumulative, observed); merge adjacent plain text parts that
    carry no signature; never move a signature. Send the key in `x-goog-api-key`, never
    in the URL (observed to work). The assembled body is a single candidate whose `content` is
    the merged parts with `role: "model"`, which `wire/gemini.rs`'s `parse` reads unchanged.
- `Wire` gains `fn streams(&self) -> bool`, false for every provider at the start and
  flipped to true in the commit that adds that provider's recorded fixture. Gemini is first.
  The F sentence is added to the system prompt when `Caps.stream` is true (ruling 10), so
  `system_prompt` takes that flag and an unproven provider keeps today's prompt. `Caps.stream`
  is `wire.streams()`, or true when the origin is the loopback mock, so the dev app on
  `HANGER_AI_MOCK_PROVIDER` streams while production does not until a recording exists.
  A test fails if `streams()` is true for a provider with no recording (section 8).
- `Caps` gains `stream: bool` and `idle: Duration`. Existing tests build
  `Caps` with `..Caps::default()` (grep: no exhaustive literal outside `Default`), so the
  new fields do not break them, and setting `stream: false` keeps today's whole-body path
  under test.

## 6. Question C: security and privacy

Model text is untrusted: a tool result can carry a skill name or description a stranger
wrote, and the model reads it. This is already true of the final answer; streaming adds
no new kind of text, only text earlier. Each invariant below, and what keeps it true.

| Invariant | What keeps it true after this plan |
|---|---|
| Model text is shown, never parsed into an action (`answer.rs` header) | The preview and the final text are drawn by React elements only. No handler is attached to text. Links are not clickable in answers (P4 default) |
| "No event but `answered` carries model text" (entry 57) | Rewritten to: no event but `answered` and `text_delta` carries model text; `text_delta` text has passed `clean_text` (the function `validate_in` uses) and the `TEXT_CAP` running count; `answered` replaces it. Entry 57 and `event.rs`'s doc comment change in the same commit as the variant |
| Markup sinks (`no-markup-sinks-in-ask.test.ts`) | Still no `dangerouslySetInnerHTML`, `innerHTML`, `insertAdjacentHTML`, `outerHTML`. The guard's `FILES` list gains each new file that draws an answer (`MarkdownDoc.tsx`, `skillDocument.ts`, and the new steps and actions components), in the same commit that adds them. Its "reads every file it names" test keeps it from scanning nothing |
| Markdown | The renderer is `skillDocument.toBlocks` and `MarkdownDoc.Blocks`, which "produce plain data that the renderer turns into React elements — no HTML string is ever built". Raw HTML survives as text. Links keep a destination only if it is `http(s)`; any other scheme keeps its label and loses its destination. An image is shown as its alt text; nothing is fetched. `McpServerDetail` already uses it on tool descriptions. No new renderer, and no `rehype-raw`, `react-markdown` or Streamdown |
| No remote fetch from model text | No `img`, no `iframe`, no `link`. Tauri's `csp` is `null` today (`tauri.conf.json`), so the webview has no second line of defence. A CSP is a separate, risky change and is out of scope here. It is named so nobody assumes one |
| Links as an exfiltration path | A model can put machine data into a URL and a click sends it. Default: in Ask, an `http(s)` link shows its text and its URL as plain, copyable text, with no click handler. Cost if wrong: the person copies the URL instead. Making it a click (with the host shown, through `openUrl` as `MarkdownDoc` does today) is a one-prop change |
| Code fences | Drawn as `<pre><code>` with text children. No highlighter (Shiki emits raw theme colours, against the tokens-only rule in `invariants.md`, and adds weight). A fence language label, if shown, must match `^[a-z0-9+#-]{1,20}$` |
| Tool names in events | Allowlisted by `offers()` before emission (section 5). The webview maps through `TOOL_TITLES`, with the generic "Reading Hanger" fallback, never a raw id |
| Tool results never reach the webview | `tool_finished` carries `ok` and `ms` only. Tool results hold file paths and server names; they stay on the Rust side |
| Provider text only as a clamped, redacted detail | Mid-stream error frames pass through `provider_detail` and `shown` (the run's key, key shapes, `observe::redact`'s rules, 200 characters). Same two redactors, same shared predicates (`SECRET_WORDS`, `looks_secret`, `HEADER_FLAGS`); no second copy is added |
| One secret in, none out (`set_ai_key`) | The SSE reader reads responses; the key still goes into one request header (`Wire::request`). No new event has a key-bearing field name. `ai_key_leak_tests.rs` gets a streamed run whose error frame carries the sentinel key, and asserts it appears in no event, error string or log line. If a provider's own field name (a synthetic body with `input_tokens`) trips the scanner, add an allowlist entry with its reason, as a separate reported commit |
| No machine path in any event | Hanger-originated fields hold names, counts, milliseconds and booleans only. Model text can contain `~/`-style ids from tool replies, as answers do today |
| Characters that reorder or hide text | `clean_text` (which applies `plain()` and `is_format()`) runs on every delta in Rust, before it leaves. The webview never sees bidi controls or zero-width characters |

**Telemetry** (`docs/telemetry.md`, `src/askTelemetry.ts`). Fixed values only; `CHECKS`
and `KEYS` pin what may ride. Proposed:

- `ask_finished` gains `ttft_bucket` (`under_1s`, `1_to_3s`, `3_to_10s`, `over_10s`; a
  `oneOf` check) and `streamed` (boolean: any `text_delta` arrived) and `preview_matched` (boolean: the ruling 8
  comparison held; sent only when `streamed`). Derived in the webview
  from `finished.ttft_ms`; the number itself is not sent.
- New `ask_answer_copied`, no properties. New `ask_source_opened` with `kind` (`asset` or
  `engine`), no ids (P5).
- `ask_sent.source` gains `followup` if follow-up chips ship (P5).
- Never sent: text, a delta, a name, an id, a path, a run or thread id. The doc's
  "eleven more" count changes with each new event; `askTelemetry.test.ts` pins the key
  list per event and gets a planted-violation check: a property named `text` must be
  dropped.

## 7. Question D: the UI, element by element

### 7.1 Table

| Element | Call | Needs backend streaming? | In Hanger's terms |
|---|---|---|---|
| (i) Loading shimmer | ADOPT NOW | No (P1). P2b refines it per turn | One shimmering "Working" line where the answer will appear, with the elapsed time. Reuses `AGENT_RUNNING`. Not "Thinking": the model may not be thinking visibly and Hanger cannot show it |
| (ii) Steps group, "Worked for Ns" | ADOPT NOW | No (P1). Narration and tool states need P2b | A `Collapsible` holding the tool lines and, from P2b, narration text. Open while working; collapses when the answer text starts unless the person toggled it |
| (iii) Streaming answer, caret | ADOPT | Yes: P2b (Gemini), P3 (Anthropic and OpenAI, key-gated) | The preview in the answer slot; a blinking caret on the last block while streaming; static under reduced motion |
| (iv) Tool cards | ADOPT status only | `tool_finished` needs P2b | The existing one-line `Tool` plus a state icon (running, done, refused). Input and output panes are SKIP: nothing to show, and results stay in Rust |
| (v) Sources | ADOPT, LATER | No: the blocks exist | Reference chips (asset, engine) become clickable and select the item in the app (P5). Inline citation and web sources SKIP |
| (vi) Message actions | ADOPT NOW | No | Copy answer; Try again on the last answer. Thumbs SKIP: no sink for the result |
| (vii) Follow-up suggestions | LATER | No | Deterministic chips derived from the answer's reference blocks (P5). Model-written follow-ups SKIP |
| (viii) Code blocks and lists | LATER | No for rendering; best after P2b | Reuse `Blocks`: lists, tables, quotes, rules and fenced code already render (P4). Copy button on a fence. Highlighter SKIP |
| Reasoning text | LATER | Yes, and provider opt-in | P6, off by default |

### 7.2 What "UI-only, ships first" means

P1 needs no backend change. It uses `tool_called`, `answered`, `finished` and the
`started` event's arrival time. Its limits are stated in the UI: without `tool_finished`
the group's header carries the spinner, not each tool line, because a tool is done
before the model's next reply starts and the UI cannot tell.

### 7.3 Scrolling

The Ask bar does not use `@shadcn/react`'s MessageScroller. It uses Hanger's own
`Conversation` with `follow={false}`: the question named by `anchorKey` is pinned a few
pixels below the top, a spacer under the answer keeps room for the pin, and a pill takes
the reader to the foot. MessageScroller is used by the list panes (`RepoPane`,
`ProfilePane`, `GroupTicks`, `DesignSystemPane`), and `.claude/rules/ui-primitives.md`
governs that use, including "do not pass `scrollAnchor`". Shadcn's Chat pattern is built
around `scrollAnchor` on the person's message, so adopting it for Ask would conflict with
that rule and replace code that has tests (`conversation.test.tsx`). Recommendation: keep
`Conversation`. Its existing behaviour already meets shadcn's list for the first screenful:
the turn starts near the top, the answer grows below it, nothing moves the reader.

Two changes for streaming:

1. `scrollButton={!live}` in `AskBarView` hides the pill while a run is live. That was
   chosen when "live" meant a few tool lines. With a long streamed answer growing below the
   fold, hiding the pill hides the only sign that more is arriving. Show it during a live
   run, with a small live dot. Shadcn's guidance is the same: "Show what's happening out of
   view."
2. No auto-follow by default. Shadcn's `autoScroll` follows once the reply fills the
   viewport and the reader is at the live edge. The header of `conversation.tsx` records why the old
   follow was dropped: it "left a long answer at scrollTop 0 with its tail unseen in the
   frame run". Default: no follow. If
   Karthik wants it, it is an opt-in at the foot only (the 8 px `AT_FOOT` rule), and the
   cost of adding it later is one condition.

The spacer effect in `Conversation` runs on every render and reads layout
(`getBoundingClientRect`, `scrollHeight`). Coalesced frames (about 20 a second) keep that
cheap. Happy-dom lays nothing out, so none of this is testable in vitest (verification.md);
it is a screenshot claim.

Accessibility: `role="log"` is a polite live region, so every appended word would be
announced. While streaming, set `aria-busy="true"` on the log and let the existing
`role="status"` line announce the finish once.

### 7.4 Strings for sign-off

`agentCopy.ts` says nothing there is invented, and `ui-copy.md` wants a naming brief for
a first-time label and a `/humanizer` pass for every string. These are proposals, not
decisions; none lands without Karthik's sign-off.

| Id | Proposed text | Where |
|---|---|---|
| reuse | "Working" (`AGENT_RUNNING`) | Shimmer line and the group header while live |
| new | "Worked for 12s" and "Worked for 1m 5s" | Group header when finished |
| new | "3 steps" / "1 step" | Header for a reopened turn with no duration (before `worked_ms` exists) |
| new | "Copy answer" | Action label and tooltip |
| new | "Copied" | Tooltip after a copy |
| reuse | "Try again" (`ASK_TRY_AGAIN`) | Action on the last answer |
| reuse | "Cancelled. Anything it filed stays waiting until you decide on it or it expires." (`CANCELLED_LINE`) | Stop |
| reuse | "Scroll to bottom" (`ASK_SCROLL_BOTTOM_LABEL`) | Pill |
| new, P5 | "Opens in the app" (tooltip on a clickable chip) | Reference chips |

Not proposed: "Thinking" (not literally true of what Hanger shows), a per-tool "Ran ..."
past tense (`TOOL_TITLES` are nouns; a state icon needs no new word).

## 8. Question E: the phased plan

Rules for every phase: red-first (the test fails, then passes, both runs committed); the
four pinned gates from the repo root, each in its own call, results valid only for the
tree they ran on; the stage-gate skill at each boundary (`--plan`, `--dev`, `--release`)
with a fresh reviewer; production source under `src-tauri/src/` gets its own red/green
cycle and diff; a change to a test, detector or allowlist forced by another change is
reported and committed separately. Rust-free phases still run all four gates, since a
gate result is a statement about the whole tree. No phase merges with a verification
item open without Karthik's written acceptance.

### P1: loading, steps and actions (UI only)

Files: `src/components/AskBarView.tsx`, new `src/components/AskSteps.tsx` (the group),
new `src/components/AskActions.tsx`, `src/utils/agentCopy.ts`,
`src/styles/index.css` (one `shimmer` utility), `src/components/DesignSystemPane.tsx`,
`.claude/DESIGN.md`.

| Task | Red-first test |
|---|---|
| T1.1 `shimmer` `@utility` in `index.css`, tokens only, killed by the file's reduced-motion rule | `no-off-token-styles.test.ts` stays green; a vitest class-contract test says so honestly (happy-dom cannot see animation) |
| T1.2 Steps group: `Collapsible`, header "Working" while live, "Worked for Ns" when finished, tool lines inside | `AskBarView.test.tsx`: a running turn with two tool calls shows the header and two lines; a finished one is collapsed and `aria-expanded` flips on click; fails before the component exists |
| T1.3 Timer from the `started` event's arrival to `finished` | `useAgentRun.test.ts`: fake timers; the elapsed figure is stored on the finished state |
| T1.4 Actions row under the last answered turn: Copy answer (text blocks joined by blank lines, via `navigator.clipboard`, as `AssetDetail` does) and Try again | Click Copy and assert `writeText` receives the text blocks and no reference names; Try again sends the same question with source `retry` |
| T1.5 Design system specimens and `DESIGN.md` paragraph moves | `design-system-coverage.test.ts` fails without a specimen for each new component |
| T1.6 `ask_answer_copied` | `askTelemetry.test.ts` pins its empty key list |

Mock: none needed; the existing `scripts/dev-mock-provider.mjs` (`slow`, `long`) shows
both states.
Gates: four pinned gates. Screenshots from the dev app on the mock provider, bridge-driven
(`verifying-ui.md`): running (shimmer, group open), finished (collapsed), expanded,
reopened thread, Copy tooltip, dark and light, in both the card and full screen.
Risk: low. The honest limit is the spinner on the header, not per tool.
Gate notes, no change of scope: T1.3 and T1.6 also touch `src/hooks/useAgentRun.ts`,
`src/askTelemetry.ts` with its test, and `docs/telemetry.md`. A commit that adds a test
file regenerates the README `tests` region in that commit (`readme.md` rule). The
"N steps" header for a reopened turn must not be a frontend count that the
`no-frontend-counting` guard misses by name: allowlist it with its reason as a display
subset, or have Rust send the figure.

### P2a: the answer contract, still whole-reply

**Status: merged as plumbing (commits `756fb9cd`, `33ad74cc`, `c6179f2e`, `c862e698` on
`main`). Rulings 7 to 15 supersede the rest of this section: the contract that works is F, not
the references-only call this section designs, and P2b promotes `with_leading_text` and
`answer_text` to the defined fallback (ruling 13). What stays from P2a is `clean_text`, the
plumbing and the nudge tests. Superseded text
follows, kept as the record of what was tried (ruling 6).**

**Status before F: built as dormant plumbing; the prose-first contract is UNPROVEN against real
models (ruling 6).** The prompt, tool description and schema changes this section lists
were built, run against the real Gemini three times, ignored by the model, and reverted;
what shipped is the tolerant reading below. The first task of any later phase that depends
on the contract is K0, a keyed probe of a prompt variant, run by the coordinator. T2a.7's
string edits and the tests that pinned them are reverted; the mocks' `contract` and `nudge`
modes stay as opt-in. Read the rest of this section as history: K1 and K2 found F instead.

The run still ends only on a valid `submit_answer`, and the nudge stays (ruling 1). What
changes is where the answer's text comes from.

Files: `src-tauri/src/agent/answer.rs` (the shared `clean_text`, which `validate_in` calls
instead of its inline filter; `ANSWER_SCHEMA`: `text` leaves the `kind` enum and the
`text` property goes, so the schema offers references only, because if text stayed in the
enum models would keep writing their prose inside `submit_answer` and nothing would
stream); `src-tauri/src/agent/runner.rs` (`RunResult` gains `answer_text: Option<String>`,
the text of the reply that carried the call; `answer_raw` is unchanged, still the
arguments as the model wrote them; `ENDING`; `NUDGE`; and `SUBMIT_ANSWER_DESCRIPTION`,
which today says "Write it as blocks. Use text blocks for sentences" and must say the
tool attaches references); `src-tauri/src/mcp_server/strings.rs` (`AGENT_SYSTEM_PROMPT`);
`src-tauri/src/agent/run.rs` (before `validate_in`: if the arguments hold no text block
and `answer_text` is non-empty, prepend it as a text block; otherwise use the arguments as
they are); `docs/ipc.md` entry 57.

New wording to write and sign off with the rest of the model-facing strings: `ENDING`
asks for the answer as prose followed, in the same reply, by `submit_answer` for
references (an empty `blocks` array is allowed). `NUDGE` says the previous text was not
an answer and asks for the answer and the call in one reply. A nudged reply that sends a
call with no text and no resolvable reference ends `failed { unreadable_answer }`, as an
unreadable answer does today.

| Task | Red-first test |
|---|---|
| T2a.1 The nudge stays | The three tests that encode it stay as they are and stay green: `text_twice_is_no_answer`, `a_nudge_can_still_get_an_answer` and `a_reply_body_over_4_mib_is_a_provider_error` (all in `agent_runner_tests.rs`, each over the three providers). If the nudge were removed, so that a text-only reply ended the run: `text_twice_is_no_answer` fails first at `assert_eq!(ran.result.outcome, failed("no_answer"))` (the run would be `Answered`), and its next assertions fail too: `(turns, answer_raw) == (2, None)` and `mock.count() == 2`, and the check that the second request contains "Call submit_answer" finds no second request; `a_nudge_can_still_get_an_answer` fails at `assert_eq!(ran.result.turns, 2)`, because the run would end at turn 1 with `answer_raw == None`. The 4 MiB test would still pass, but its comment ("under the cap it would be a nudge") would be false |
| T2a.2 `agent_live_gemini.rs` | It calls `result.answer_raw.as_ref().unwrap()` on `Answered`. Because `answer_raw` keeps its meaning and is `Some` whenever the run is `Answered`, the file compiles and passes unchanged. If a builder changes `answer_raw`, that line panics and the file must change in the same commit |
| T2a.3 The call's reply text leads the answer | New test over all three providers: a reply with prose and a references-only `submit_answer` gives `answer_text == prose`, and `validate_in` of the prepended arguments equals the text block plus the mapped references |
| T2a.4 Narration is not carried over | A mock script of "Let me check the servers." (no call), then a `submit_answer` reply with no text: `turns == 2`, the answer holds no "Let me check" text (here, no resolvable block, so `unreadable_answer`). Fails if the nudged reply's text were carried |
| T2a.5 Old shape still read | A `submit_answer` that still carries text blocks yields exactly today's answer, shown whole. A model that does this loses streaming on that run and nothing else breaks |
| T2a.6 `clean_text` | Unit test: keeps `\n`, drops `\r`, tabs, bidi controls and zero-width characters, equal to the old inline filter on a table of inputs; every existing `validate_in` test stays green (a pure refactor) |
| T2a.7 Prompt strings | Grep `AGENT_SYSTEM_PROMPT`, `ENDING` and `submit_answer` in `src-tauri/tests/` (found in `agent_dev_mock_tests.rs`, `agent_run_tests.rs`, `agent_runner_tests.rs`, `ai_key_leak_tests.rs` and `agent_live_gemini.rs`) and update what they pin |

Files that must be checked: `agent_runner_tests.rs`, `agent_run_tests.rs`,
`agent_dev_mock_tests.rs`, `ai_key_leak_tests.rs`, `agent_wire_tests.rs` (only if `Wire`
changes, which P2a avoids) and `agent_live_gemini.rs`, which compiles under `cargo test`
although it is `#[ignore]` (shared-checkout.md: `drive`'s signature change broke it once,
`fa1d5ae6`, fixed in `9fc38600`). P2a does not change `drive`'s signature.
Mock: `scripts/dev-mock-provider.mjs` answers `submit_answer` with a text block today.
Add a mode where the final reply is prose plus a references-only call, and a mode where
the first reply is prose alone, then the call. Keep the old mode for T2a.5.
Gates: four. Screenshot: an answered turn with prose and reference chips below it.
Risk: models that skip `submit_answer`, or that write their answer twice after a nudge.
Measured only by a keyed run (T49); the three runs so far showed the opposite failure, a
call with no prose at all. After ruling 6 P2a changes no model-facing string, so it
changes nothing a person sees until a prompt that real models follow is proven (K0); it
is safe to release alone.

### P2b: SSE reader, protocol and Gemini streaming of F

Rulings 7 to 15 bind this phase. Gemini goes first because it is the only provider with
evidence. The phase is cut in two at the `Wire::streams()` flip (ruling 15):

- **P2b-1 (ships dark, gate OFF):** T2b.F2 first, then T2b.1 to T2b.13, T2b.N and T2b.R. Every
  test uses mocks or a committed recording, no human-gated item is open, and production keeps
  the whole-reply path and today's prompt. The preview UI is built and exercised only by the
  debug-build mock.
- **P2b-2 (the flip):** T2b.L, T2b.F, and the commit that sets Gemini's `streams()` to true
  alongside its recording. Its exit is the runner-level keyed run of ruling 12, which the
  coordinator runs. It does not merge with that run open.

The preview works from whichever shape the model emits (ruling 9): prose when the reply has
any, otherwise nothing until the validated `Answered` arrives.

Files: new `src-tauri/src/agent/sse.rs`; `agent/wire/mod.rs` (the `stream` flag, the
assembler and `streams()`); `agent/wire/gemini.rs`; `agent/runner.rs` (`Caps.stream`,
`Caps.idle`, `turns`, `system_prompt` taking the flag; `answer_text` stays, ruling 13);
`agent/answer.rs` (`clean_text` and `with_leading_text` stay); `agent/event.rs`;
`agent/run.rs` (coalescer, preview filter, `worked_ms`, `ttft_ms`); `agent/thread.rs`
(`TurnFile`, `ThreadTurn`); `mcp_server/strings.rs` (the F sentence, from the probe); new
`tests/common/mod.rs`, `tests/agent_stream_fixture_tests.rs`, `tests/fixtures/stream/`;
`tests/agent_live_gemini.rs` (extended, T2b.L); `tests/agent_run_tests.rs`,
`tests/agent_runner_tests.rs` and `tests/agent_dev_mock_tests.rs` (T2b.F2);
`tests/agent_live_gemini_stream.rs` (brought from `k97/k0-probe` if its recorder is reused);
`src/types/agent.ts`; `src/hooks/useAgentRun.ts`; `AskBarView.tsx`; `conversation.tsx`;
`src/styles/index.css` (caret); `docs/ipc.md` entries 57 and 68; `docs/telemetry.md`;
`src/askTelemetry.ts`; `.claude/DESIGN.md`. If the preview gets its own component it joins
the sink guard's `FILES` in the same commit.

| Task | Red-first test |
|---|---|
| T2b.F2 Promote the P2a plumbing, first (ruling 13) | Keep `answer::with_leading_text`, `RunResult.answer_text` and `Progress.answer_text`. Remove the claim that they are dormant or dead: rewrite the `runner.rs` module doc and `docs/ipc.md` entry 57 ("no real model is known to produce yet") to state the contract: when the reply that carried the call had prose and the call holds no non-blank text block, the prose leads the answer; an earlier reply's text is never carried. Rename the tests that pinned it so they describe that contract, and add what the `--dev` review found missing: an end-to-end test (in `agent_run_tests.rs`) of prose with `\u{202e}` and an over-cap tail beside a text-less call, through `run` and `validate_in`; and the three reviewed cases (`{"blocks": []}` plus prose, references-only plus prose, a blank text block plus prose) pinned as `[prose]`, `[prose, engine]` and `[prose]`, with the reason in the test names. Files that mention the plumbing and must be checked: `agent_run_tests.rs` (the import at line 23 and the tests near lines 970 to 974), `agent_runner_tests.rs` (lines 728 and 740), `agent_dev_mock_tests.rs` (lines 186 to 202) and `agent_live_gemini.rs` (lines 87 to 90). It runs first because it needs no streaming code and the plumbing is live on `main` for all three providers today |
| T2b.1 SSE frame reader | Unit tests: `\r\n`, comments, split multi-byte character, multi-line `data:`, a stream over `MAX_BODY_BYTES` |
| T2b.2 Gemini assembler | Against the recorded fixture (section 8, "Recorded fixtures"): the assembled body equals the golden file and `wire.parse` gives the expected `Reply`. Cases from the recordings: text events then a `functionCall` event then a final event with `finishReason: "STOP"` and an empty text part (the empty part is dropped; the finish is read); `usageMetadata` read from the last event (a figure that sums events would fail); the `thoughtSignature` and `id` stay on the call part. A signature is never moved |
| T2b.3 Runner streaming path | `agent_runner_tests.rs` with a `Step::Sse` (frames and delays) added to the copy there, Gemini-shaped frames: text deltas reach the sink in order and before `Answered` |
| T2b.4 Idle limit | The mock sends two frames then goes silent; the run ends `unreachable` after `idle`; no second request is made after a delta. A mock that goes silent before any frame gets the one silent retry, then `unreachable`. The test sets `idle` to a few milliseconds and asserts on request counts and the outcome, never on elapsed time |
| T2b.5 Error mid-stream | A Gemini error object in an event after a delta ends the run `failed`; its detail is clamped and redacted; `mock.count() == 1` |
| T2b.6 Cancel mid-stream | Section 5's test |
| T2b.7 Preview and answer | For F-shaped frames (prose events, then a `submit_answer` call whose text block is the same text), P equals V by the ruling 8 comparison and the slot shows V; for a call whose text block differs, V replaces P; for a call with no text block after prose (ruling 13), V's leading block is the prose, equal to P, and the chips appear under it; for no prose, no `text_delta` and the answer appears whole. The comparison runs in the webview with `trimEnd`, and V is the text blocks joined by a blank line; a call of `[text, engine, text]` is not equal to one prose even when the words match, which the test names. The comparison only decides `preview_matched` and the reducer test: the UI always shows V. Newlines survive (fails if the preview used `plain()` alone). A delta with a bidi override and a zero-width space arrives without them. A preview past `TEXT_CAP` stops growing and differs from V as section 4 says |
| T2b.8 `unexpected_tool` | A streamed tool block with an unoffered name emits no tool event and ends `unexpected_tool` |
| T2b.9 Coalescer | The flush interval is a parameter of `run()`, set to a few milliseconds in the test. 200 one-character deltas fed in one burst yield fewer than 200 `text_delta` events whose concatenation equals the input; order against `tool_called` holds. The test counts events and checks order and does not read a clock (`tokio`'s `test-util` is not enabled in `Cargo.toml`, and no test pauses time today); a timing assertion would be the "red only under load" finding of `verification.md` |
| T2b.10 Leak test | `ai_key_leak_tests.rs`: a streamed error frame carrying the sentinel key appears nowhere. Planted violation: disable the redaction in `shown`, watch this test fail, restore it by inverse edit, then count the green |
| T2b.11 Webview reducer | `useAgentRun.test.ts`: deltas append once per frame; `answered` replaces the preview in the same state update, never appends; equal text changes nothing; a later turn's first `text_delta` replaces an earlier turn's preview; `finished { cancelled }` removes it; `turn_ended { calls > 0 }` moves that turn's text into the steps group. A final reply with prose and a `submit_answer` ends `turn_ended { calls: 0 }`, keeps its text as the preview and puts nothing in the steps group (without this case the answer would show twice, once as narration and once as `answered`) |
| T2b.12 View | `AskBarView.test.tsx`: caret class while streaming and absent after; `aria-busy` set; pill shown while live; tool line state icon follows `tool_finished` |
| T2b.13 `worked_ms` on `turn.json` | `agent_thread_tests.rs` round trip, and an old file without it still parses |
| T2b.N The nudge through the runner with streaming | A mock script of prose events, no call, then a nudged reply, then the call, run through the runner with `Caps.stream` true: the first preview is replaced by the nudged reply's text or by `answered`, the run is `Answered`, `turns == 2`, and a cancel between the prose and the call leaves no `answered` and drops the coalescer's pending text before `finished`. The mock gets a `nudge` keyword (P2a left one in it). Under F the model has already written the answer once, so a nudge means a third copy; the test only checks the shape |
| T2b.R Redact the recordings before they reach `main` | The probe recordings keep real `thoughtSignature` strings and redact only the model version and response id. A script (or the recorder) replaces ids, call ids and signatures with numbered placeholders, the same ones in the frames and the golden; the test fails on a key or a key-shaped run; both gitleaks commands pass. Red-first: plant a 40-character mixed-case string in a fixture and watch the check fail |
| T2b.L The runner-level keyed run (P2b-2) | Extend `agent_live_gemini.rs` as ruling 12 says: three runs through the real runner with `Caps.stream` true and the F sentence, printing counts and flags only. Red-first is not possible for a keyed run; the evidence is the printed output, pasted verbatim with its command and exit code. The tests that can fail without a key are the mock ones above |
| T2b.F The F prompt sentence (P2b-2) | One string change in `mcp_server/strings.rs`, taken verbatim from `PLAIN_THEN_BOTH` in the probe, appended when `Caps.stream` is true. Red-first tests (mocks): `system_prompt(false)` is byte-identical to today's and `system_prompt(true)` ends with the sentence; the mock's F mode (prose events, then a call with a text block) produces a preview that equals the answer. **A mock cannot prove the prompt, so the exit criterion is T2b.L's pass bar (ruling 12): prose preview before the call in 3 of 3 runs and an `Answered` whose text is non-empty in 3 of 3.** It still proves one model on one day. A run that fails the bar reverts the sentence and reopens ruling 8. The non-streaming control (`agent_live_gemini.rs` with `Caps.stream` false and the sentence absent, still `Answered`) is there to show the F2 change did not break today's path, not to prove F |

Mock changes (`scripts/dev-mock-provider.mjs`, `HANGER_AI_MOCK_PROVIDER`): honour streaming
for Gemini with `:streamGenerateContent?alt=sse` and the event shapes recorded in A, B and C
(text events, the call event, the final event with the empty text part), with a per-frame
delay; keywords on the question: `stream` (default), `midstream` (an error after N events),
`stall` (stop sending), `cut` (close with no `finishReason` event), `think` (a long gap
before the first event), `narrate` (text, a tool call, then F's final prose and call), `nudge` (prose and no call, then
the call), and
`silent` (the call alone, no prose, ruling 9). The mock still answers the model list and
whole-body requests, so P1 screenshots keep working. In the Rust tests there is no
`tests/common/` today, and the mock harness is three private `enum Step` copies
(`agent_run_tests.rs`, `agent_runner_tests.rs`, `ai_key_leak_tests.rs`) plus a fourth shape
in `agent_dev_mock_tests.rs`, so one module cannot add a variant to them. The shared piece
is a generic frame writer in a new `src-tauri/tests/common/mod.rs`: a `Frame` (delay, bytes),
an `sse_frame(event, data)` builder, and `write_sse(&mut TcpStream, &[Frame])`, which writes
the status line, `content-type: text/event-stream` and each pre-built frame after its delay,
and returns on a write error so a cancel is seen. Each of the three copies adds one
`Step::Sse(Vec<Frame>)` variant and one arm in its `serve` that calls `write_sse`, and a
`mod common;` line. Folding the copies into one is the open item in `known-debt.md` and stays
out of scope.
Gates: four. Screenshots: first frame (shimmer), mid-stream with caret, long answer with
the pill and live dot, narration folded into the group, tool states, stopped run (preview
removed, outcome line shown), error mid-stream, a silent run (no preview, answer whole).
Keyed run: Gemini, T2b.L, in P2b-2. Gemini is UNPROVEN on any other model.
Risks, in order: the assembled history replayed on turn 2 (a wrong part order or a moved
signature is a 400; the recording's replay check covers it); the model not following F on a
worse day; the idle limit against real latency; frame rate against React re-render cost
(not measurable in happy-dom).

### P3: Anthropic and OpenAI adapters, keyed-run-gated

Both providers are UNPROVEN (ruling 10): no keys. This phase writes the code against mocks
and enables nothing in production until a keyed run passes. The Gemini probe is done and its
adapter is built in P2b; this phase reuses the reader, the protocol and the gate.

Files: `wire/anthropic.rs`, `wire/openai.rs`, `wire/mod.rs`, new
`src-tauri/tests/agent_live_anthropic_stream.rs` and `agent_live_openai_stream.rs`,
`dev-mock-provider.mjs`, the same test files as P2b.

| Task | Red-first test |
|---|---|
| T3.1 Anthropic assembler | Against a `synthetic` fixture (labelled, proves nothing about the provider) until a recording exists. Cases: unknown event and block types are skipped, a `fallback` block does not break assembly, a signed empty `thinking` block is kept with its `signature`, `message_delta` usage is cumulative and is not summed, `input_json_delta` fragments join to a whole object, an `event: error` inside a 200 stream ends the run `failed` after a delta |
| T3.2 OpenAI: `stream: true`, take `response.completed.response` as the body | Synthetic fixture until a recording exists. The assembled body equals the golden. `response.refusal.delta` never enters the preview and `Reply.refused` is set. `error` and `response.failed` end the run, with the top-level shape adapter |
| T3.3 The F sentence per provider | The same `system_prompt(true)` test, run for each provider's wire; no change to the sentence without its own keyed result |
| T3.4 Mock routes for `/v1/messages` and `/v1/responses` streaming | `agent_dev_mock_tests.rs` drives both with the app's own wires. Additional to the recordings, not instead |

**What a keyed run of each must show before its `streams()` flips** (all of it, one run is
not enough for the third item):

- Anthropic (`agent_live_anthropic_stream.rs`, key `ANTHROPIC_API_KEY` in the environment of
  that one command): (1) HTTP 200 `text/event-stream` with `x-api-key`; (2) the T49 question
  runs end to end through the real runner with streaming on and ends `Answered`, which proves
  the assembled turn 1, thinking blocks and signatures included, was accepted on turn 2;
  (3) over at least three runs, prose before the `submit_answer` call in every run under the
  F sentence, the call carrying the text block, and `preview_matched` counted; also the
  nudge rate; (4) `input_json_delta` fragments join to the call's arguments without
  `eager_input_streaming`; (5) the token total equals the same request made without
  streaming, within the provider's own rounding; (6) no key in any frame, event or file of
  the recording; (7) the redacted recording and golden are committed and replay in
  `agent_stream_fixture_tests.rs`. An in-stream `error` frame and `ping` frames are covered
  by the mock only; a happy run does not show them.
- OpenAI (`agent_live_openai_stream.rs`, `OPENAI_API_KEY`): the same seven, with: the
  assembled body from `response.completed.response` equal to what the same request returns
  without streaming; turn 2 accepted with `store: false` and the reasoning items replayed;
  `response.output_text.delta` before the `function_call` item in the final turn; the
  longest silence between events, against the 30 s idle limit, on the default model.
- Neither provider's recording is a hand-written fixture. The `synthetic` ones are reported as
  such.

Gates and screenshots as P2b, with the provider chip switched, once a key exists.
Risk: both assemblers are unproven; the plan stops at the mocks until keys arrive.

### Recorded fixtures (P2b and P3)

A fixture the implementer writes from the docs builds the implementer's reading into both
the assembler and its test, so it cannot catch a replay 400 (`verification.md`: "a mock
that passes says nothing about the provider"). So, per provider:

1. **A keyed live recorder**, `#[ignore]`: `agent_live_gemini_stream.rs` (the K0 to K2 file,
   extended in P2b to drive the real runner), `agent_live_anthropic_stream.rs`,
   `agent_live_openai_stream.rs`. Same discipline as
   `agent_live_gemini.rs`: key from the environment of that one command, a throwaway HOME
   and `MemoryStore`, counts and codes only. It drives the real runner with streaming on
   and the T49 question ("Which engines does Hanger know about?"), through a loopback
   relay that copies each raw SSE frame (the existing `GEMINI_TAP` pattern). Two provider
   requests happen in that run: turn 1 (a tool call) and turn 2, which replays the
   assembled history. **That second request being accepted is the real replay check**: the
   run ending `Answered` proves the provider took the assembled history.
2. **A committed, redacted recording** per request, in `src-tauri/tests/fixtures/stream/`:
   `<provider>-turn1.sse` and `<provider>-turn2.sse` (the raw frames) and
   `<provider>-turn1.golden.json` (the body the assembler produced and the provider
   accepted on replay). Redaction replaces message and response ids, call ids, request ids,
   thinking `signature` and `encrypted_content` values with numbered placeholders, the same
   ones in the frames and in the golden, so the two stay consistent. The recorder refuses
   to write a file that holds the key or a key-shaped run (24 or more characters with an
   upper-case letter, a lower-case one and a digit), and both gitleaks commands from
   `CLAUDE.md` must pass before the commit. No `.gitleaks.toml` change is planned.
3. **A normal test**, `agent_stream_fixture_tests.rs`, in `cargo test`: reads each
   recording, runs it through the SSE reader and that provider's assembler, runs
   `wire.parse` on the result, and compares with the golden and with the expected `Reply`
   (call names and ids, text, tokens, `refused`). It also fails if `Wire::streams()` is true
   for a provider with no recording in that directory. That is the enforcement: a provider
   cannot be switched on without one.
4. **The mock stream tests stay**, as the other half: they cover errors, stalls, cuts,
   cancel and coalescing, which a happy-path recording does not. They are additional to
   the recordings, not instead of them.

Keys: Gemini's recording is possible now (P2b-2, and a key exists). The probe recordings on
`k97/k0-probe` (`gemini-stream-{A,B,C}.sse`, `k1-{D,E,F,G}.sse`, `k2-{F,H}.sse`) are single
requests recorded by the probe and not through the runner. The K1 and K2 ones were sent with
a hand-built history and stand-in tools. So they are evidence of the frame shapes and not the
replay check above. They also keep the real `thoughtSignature` strings and redact only the
model version and response id, so the redaction rule above (signatures to placeholders, the
key-shape and gitleaks checks) is a task (T2b.R), run before any of them is committed on
`main`. Anthropic and OpenAI recordings need keys from Karthik. Until then their recorder tests
exist, are `#[ignore]`, and have not been run; their assemblers are UNPROVEN against the
provider; `streams()` is false for them. Hand-written fixtures for those two live under
`fixtures/stream/synthetic/` and are named so; a phase report does not count them as
recordings.

### P4: markdown and code

Files: new `src/components/AskText.tsx` (calls `toBlocks` and `Blocks`, parses once per
coalesced frame and memoises finished blocks), `AskBarView.tsx`, `MarkdownDoc.tsx`
(a prop that renders a link as text plus its URL, no handler), the sink guard.

| Task | Red-first test |
|---|---|
| T4.1 Answer text goes through `toBlocks` | A hostile answer (`<script>`, `<img src=x onerror=…>`, `[a](javascript:alert(1))`, `![x](https://evil/p.png)`, a `data:` link, bidi text) renders no `script`, `img`, `iframe` or `a` with a `javascript:` or `data:` href |
| T4.2 Links in Ask are not clickable | A `[text](https://example.com)` renders its text and URL with no `button` or `a` |
| T4.3 Unfinished constructs while streaming | An open fence, an open `**` and half a link render as text, never throw |
| T4.4 The sink guard | Add the new files to `FILES` in `no-markup-sinks-in-ask.test.ts`. Plant `dangerouslySetInnerHTML` in `AskText.tsx`, watch it fail, remove it by inverse edit (never `git checkout`, shared-checkout.md) |
| T4.5 Fence copy button | Click copies the fence text only |
| T4.6 The list cannot go stale | `FILES` is a hand list, so a new file that draws an answer passes unscanned until someone adds it. Add a check that fails when any `src/components/Ask*.tsx`, or any file importing `MarkdownDoc`, is not in `FILES`; plant an unlisted file to see it fail |

Gates: four. Screenshots: lists, a table, a fence, a hostile answer drawn as text, light
and dark. Backend: none.
Risk: the parser is "not a Markdown implementation" (its header): it covers the census
of skill files, not everything a model writes. Anything it does not recognise survives as
text, which is the safe failure.

### P5: sources and follow-ups

Scope note from the gate: clickable chips and follow-up chips were not in Karthik's
order. They are here because they make Sources and Suggestion real; he should confirm
they belong in this plan and not in `docs/roadmap.md`.

Files: `AgentReference.tsx`, `AskBarView.tsx`, `src/App.tsx` (a host callback beside
`resolveAsset`), `askSuggestions.ts`.

- `Reference` draws a `ListRow` with `reach={null}` and no handler today. Add
  `onOpenAsset(id)` to `AskHost`; `App.tsx` resolves the id with the same lookup as
  `resolveAsset` and calls `handleSelectAsset(asset, screen, "search")`, the route the
  palette uses. An engine chip needs the host's engine-selection route; read how the palette's engine
  pick does it before building.
- Follow-ups: fixed templates already in `askSuggestions.ts`, chosen by the answer's
  reference blocks, with names from `resolveAsset` interpolated into text only (that
  file's header rule). No model-written follow-ups.
- Red-first: a click on a chip calls `onOpenAsset` with the id; a chip whose id the
  resolver does not know stays plain text (`UNAVAILABLE_LINE`); `ask_source_opened` fires
  with `kind` and no id.
Gates: four. Screenshots: click a chip, and the inspector opens on that asset (verify by
the store, `selected_sidebar_item`, and the frame, not by the click having been sent).

### P6, only if Karthik asks: reasoning summaries

Anthropic `thinking.display: "summarized"`, OpenAI `reasoning.summary`, Gemini
`includeThoughts`. Each is opt-in per provider and model, and adds untrusted text to an
event. A new `reasoning_delta` event and a collapsed block in the steps group. Anthropic's
own page says "omitted" gives a faster first text token, which is the reason this is off.

### What stays unproven, by provider

T49 (`docs/TODO.md`, "Release blocker: P8's keyed live run") is still open for the
Agent. Per `verification.md`, "a mock that passes says nothing about the provider": seven
keyed Gemini runs found a model that 404s, a newest model that 503s and a failure that
surfaced as a bare `provider_error` (`1922afc8`, `743c27af`, `6bf8f2c1`).

| Provider | Status |
|---|---|
| Gemini | **Observed** (one model, `gemini-flash-lite-latest`, one day, a handful of runs): header key works with `?alt=sse`; args whole; text in several events; no thought parts; cumulative usage on every event; `finishReason` on a later empty-text event; F gives prose before the call 3 of 3. **UNPROVEN**: other models; a whole streamed run replayed on turn 2 (the recorder in P2b); F over many runs and days; whether V equals P how often; the `CONTINUATION` finish reason; a signed text part |
| Anthropic | UNPROVEN: the stream shape as Hanger will read it, the assembled replay, F, the idle limit. No key (T49 notes his sign-in is a subscription). Assembler written against mocks in P3; no recording; `streams()` false |
| OpenAI | UNPROVEN, the same. `response.completed.response` as the body, `store: false` replay with reasoning items, F, and the longest silence against the 30 s idle limit |

Also unproven for every provider: how often the nudge fires under F, and how often the
call's text differs from the prose. A phase report names the providers with no keyed run. A
keyed run takes the key from the environment of that one command and prints counts and codes
only.

## 9. Decisions defaulted for Karthik

Each is reversible. Decision 3 is Karthik's to rule; the default stands until he does and it
blocks no phase.

| # | Decision | Default | Cost if wrong |
|---|---|---|---|
| 1 | Answer contract | F (rulings 8 and 9): prose first, then a call with references and the same text in a text block; the validated block is the answer and replaces the preview; no prose means no preview; the nudge stays | The model writes the answer twice (output tokens for the answer roughly double, bounded by `TEXT_CAP`). If he wants references between sentences streamed, option 2 is impossible on Gemini (arguments arrive whole) and conditional on the others. A model that ends in prose pays one extra turn |
| 1a | The P2a plumbing | Keep it, promoted to the defined fallback (ruling 13, T2b.F2): the final reply's prose leads the answer when the call has no text block | Narration beside a text-less call is shown as the answer, and `{"blocks": []}` plus prose becomes an answer instead of `unreadable_answer` (the `--dev` review's finding 1). The person has already watched that prose stream |
| 2 | Reasoning text | Off (P6 if asked) | No visible "thinking" text. The shimmer and elapsed time cover the wait. On Anthropic the default also gives a faster first token |
| 3 | Preview on stop, failure or timeout | Removed. **Karthik should rule on this one.** "As today" is misleading: today nothing was shown, so nothing vanished; with streaming the person reads text that disappears on Stop or on a late failure | A stop at 90% loses text the person was reading. Keeping it needs a "Stopped" label, no persistence and no replay (or `validate_in` on the preview and persistence, which replays it to the model in later turns) |
| 4 | Links in answers | Text plus URL, not clickable | A person copies instead of clicking. Clickable is one prop; the model could still hide data in a URL, so the host must stay visible |
| 5 | Scroller | Keep `Conversation`; show the pill during a live run; no auto-follow | Adopting MessageScroller conflicts with `ui-primitives.md` and throws away tested code. Follow later is one condition |
| 6 | Dependencies | None: hand-written SSE reader; existing markdown subset | An SSE crate or `react-markdown` saves some code and adds a surface to review. Highlighting would need Shiki and a theme of tokens |
| 7 | Timeouts | `idle` 30 s per read, wall clock 600 s, no 120 s total on streams; per-reply output limits unchanged | A silent reasoning model may trip 30 s. Raise it after the keyed run |
| 8 | Retry | Never after anything reached the sink | A rare transient mid-stream failure shows as a failed run; the person presses Try again |
| 9 | Narration text from tool turns | Folded into the steps group, not persisted | None persisted means a reopened turn shows tool names only |
| 10 | Duration | `worked_ms` added to `turn.json` | Without it a reopened turn can only say "3 steps" |
| 11 | Strings | Section 7.4, pending naming brief and `/humanizer` | Ship with existing strings only until signed |
| 12 | Telemetry | `ttft_bucket`, `streamed`, `preview_matched`, `ask_answer_copied`, `ask_source_opened` | Drop any; none is needed for the feature |
| 13 | Steps group state | Open while working, collapses when the answer starts, a manual toggle wins | Reopening takes one click |
| 14 | A provider streams in production, and gets the F sentence | Only with a committed recording (`streams()` gate, enforced by a test); the sentence rides the same gate | Anthropic and OpenAI show no streaming outside the mock, and keep today's prompt, until keys arrive. Flipping `streams()` without a recording risks a 400 on turn 2 of every tool-using run, shown as `provider_error`; the 0.9.0 and 0.9.1 waiver of T49 is the precedent for accepting that, and it is his to give |
| 15 | Narration in the answer slot | A tool-using turn's prose shows in the answer slot until `turn_ended { calls > 0 }` moves it into the steps group (the UI cannot know sooner, because a tool block follows the text in the stream) | A brief flash of narration. The alternative, narration streaming into the group first and promoted on the last turn, needs the model to say which turn is last; a screenshot item checks the flash |

## 10. What I could not verify

- Gemini beyond the probes (section 8): one model, one day, a handful of runs, and the tool
  turn's recordings and one run each of the answer-turn variants (`k1-D` to `k1-G`, `k2-F`,
  `k2-H`; the other K2 runs exist only as T49's counts). An earlier draft of this plan said
  the branch held only A, B and C; that was wrong, my file-name search missed the `k1-` and
  `k2-` names. The reference's curl examples show `?key=`, which Hanger does not send.
- Anthropic and OpenAI assemblers against the real provider: no keys, no recordings.
- The exact frames a real `response.completed` carries in `output` (I read the schema
  line `response: Response`, not a recorded example).
- Whether Claude and GPT models follow F at all, and how often any model's call text differs
  from its prose. Only keyed runs show it.
- Whether 30 s of idle holds for OpenAI reasoning models that stay silent.
- Render cost of re-parsing a growing answer 20 times a second, and the scroll behaviour
  under it. Happy-dom cannot lay out or time anything; these are screenshot and hands-on
  claims for Karthik.
- The shadcn licence terms. No file is copied, so none was needed.
- The mock provider and fixture tests I describe do not exist yet; none was written or
  run.
- I ran no code, no test and no gate: the task forbade the dev app, Vite and `cargo test`.
  Every claim about current behaviour is from reading source.

## 11. Read, and cited

Hanger, at `98aab194`: `src-tauri/src/agent/{runner,run,answer,event,thread}.rs`,
`agent/wire/{mod,anthropic,openai,gemini}.rs`, `src-tauri/src/lib.rs`
(`start_agent_run`, `cancel_agent_run`), `src-tauri/src/mcp_server/strings.rs`,
`src/hooks/useAgentRun.ts`, `src/types/agent.ts`, `src/utils/{agentCopy,agentClient,askSuggestions}.ts`,
`src/components/{AskBar,AskBarView,AgentReference,MarkdownDoc}.tsx`,
`src/components/ui/{conversation,message,tool,collapsible,confirmation,prompt-input}.tsx`,
`src/utils/skillDocument.ts`, `src/__tests__/no-markup-sinks-in-ask.test.ts`,
`src/askTelemetry.ts`, `scripts/dev-mock-provider.mjs`, `src-tauri/tests/ai_key_leak_tests.rs`,
`docs/ipc.md` entries 57, 58 and 68, `docs/telemetry.md`, `docs/TODO.md` T49,
`.claude/rules/*`, `.claude/DESIGN.md`, and reqwest 0.12.28's `ClientBuilder::read_timeout`.
Rulings 8 and 9: `79a171b0` (2026-11-30).

shadcn (read 2026-12-01):
- https://ui.shadcn.com/docs/ai-elements and its pages under `/docs/ai-elements/base/`:
  chat, message, reasoning, chain-of-thought, task, tool, sources, inline-citation,
  suggestion, queue, plan, subagent, checkpoint, confirmation, context, model-selector,
  prompt-input
- https://ui.shadcn.com/docs/components/base/message-scroller, `.../trace`, `.../code-block`
- https://ui.shadcn.com/docs/utils/shimmer, https://ui.shadcn.com/docs/typeset

Providers (read 2026-12-01):
- https://platform.claude.com/docs/en/build-with-claude/streaming
- https://platform.claude.com/docs/en/agents-and-tools/tool-use/fine-grained-tool-streaming
- https://platform.claude.com/docs/en/build-with-claude/thinking
- https://developers.openai.com/api/docs/guides/streaming-responses
- https://developers.openai.com/api/docs/guides/function-calling (section "Streaming")
- https://developers.openai.com/api/docs/guides/reasoning (reasoning summaries)
- https://developers.openai.com/api/reference/resources/responses/streaming-events
- https://ai.google.dev/api/generate-content/stream-generate-content (the REST reference for
  `models.streamGenerateContent`: the endpoint, the curl examples with `alt=sse`, the response
  schema, `thinkingConfig.includeThoughts`, `Part.thought`, `Part.thoughtSignature`,
  `FunctionCall.args`, the `CONTINUATION` finish reason)
- https://ai.google.dev/api/generate-content (the method list)
- https://ai.google.dev/gemini-api/docs/text-generation, https://ai.google.dev/gemini-api/docs/thinking
  and https://ai.google.dev/gemini-api/docs/function-calling: read, and they now teach the
  Interactions API; not used as evidence for `generateContent`

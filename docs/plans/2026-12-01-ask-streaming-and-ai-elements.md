# Ask streaming and AI elements: plan

Written 2026-12-01 on `k97/ask-streaming-plan`, from `main` at `98aab194`. Revised the
same day after the independent plan gate
(`docs/reviews/2026-12-01-plan-2026-12-01-ask-streaming-and-ai-elements.md`, verdict
"Needs answers (P1 ready)"), with `main` merged in. A plan, not code: nothing under `src/`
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
   Cost if wrong: Gemini stays whole-reply. Sections 3, 8 (P3).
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
   the call. Sections 1, 4, 8 (P2a, P2b).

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

**Recommendation.** Stream the model's ordinary assistant text on all three providers.
The intended contract, UNPROVEN against real models (ruling 6), is that the model writes
its answer as prose and, in the same reply, calls `submit_answer` to attach references
(asset, engine and proposal ids); until a keyed probe proves a prompt the models follow,
they write text blocks inside the call and Hanger reads both shapes.
`submit_answer` is still the only way a run ends, and a reply without it is nudged as today. The streamed text is a preview.
The final `Answered` event, built by `answer::validate_in`, replaces it. Anthropic and
OpenAI document token-level text events; Gemini's `streamGenerateContent` is documented
but its chunk behaviour is UNPROVEN until a keyed probe (section 3). Partial-JSON parsing
of `submit_answer` (option 2) is the runner-up: it keeps the block order but streams on
OpenAI only by default, and not on Gemini's `generateContent` as far as any page says.
A reveal animation over a finished answer (option 3) is not streaming and is kept only
as an honest fallback for a reply that arrives whole.

**Phases, each shippable alone through the four pinned gates:**

| Phase | What | Size |
|---|---|---|
| P1 | UI only, on today's events: Working shimmer, collapsible "Worked for Ns" steps group, Copy and Try again actions | S, about 1 day |
| P2a | Plumbing for the answer contract on the current non-streaming path, built and dormant: the call's own reply text leads the answer when the call holds none; prompts and schema unchanged (ruling 6); the nudge stays | built, about 1.5 days spent |
| K0 | Keyed probe of a prompt variant that makes real models write prose with the call, Gemini first, run by the coordinator; the first task of any phase that depends on the contract | S, about 0.5 day, new |
| P2b | Event protocol, SSE reader, shared preview normaliser, Anthropic streaming behind the mock, live caret, tool states, scroll pill, recorded-fixture harness | L, about 4.5 days |
| P3 | Gemini keyed probe first, then OpenAI and Gemini streaming with recorded fixtures | M, about 4 days |
| P4 | Safe markdown and code blocks, reusing `skillDocument.toBlocks` and `MarkdownDoc.Blocks` | S, about 1.5 days |
| P5 | Clickable reference chips and deterministic follow-up chips | M, about 2 days |

Sizes are estimates of focused work with review loops, not measurements. Total about
15 days (K0 added half a day, P2a is already spent, and P2b and P3 each grew half a day or
more for the recorded fixtures and the probe). A provider streams in production only when its recorded fixture is committed
(section 8, "Recorded fixtures"). Until then it keeps today's whole-reply path, and only
the mock provider streams in the dev app.

**Decisions I defaulted for Karthik** (full table with costs in section 9): the answer
contract above; reasoning summaries stay off (LATER); a stopped, failed or timed-out run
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
| Gemini `models.streamGenerateContent` (UNPROVEN) | The reference documents `POST /v1beta/models/{model}:streamGenerateContent` with the same request body as `generateContent`, and its response as a `GenerateContentResponse` (`candidates`, `promptFeedback`, `usageMetadata`). That text does not say how chunks split | `FunctionCall.args` is documented as one `object`. No partial-arguments field appears on this page; only the Interactions API pages document partial arguments, and Hanger does not use that API | `thinkingConfig.includeThoughts` ("thoughts are returned only when available"), `Part.thought` and `Part.thoughtSignature` are documented. Nothing says how a signature or a thought splits across chunks | Not documented: which chunk carries `finishReason` and `usageMetadata`, whether usage is cumulative per chunk, that `alt=sse` is a parameter (it appears only in the page's curl examples, with the key as `?key=`; Hanger sends the key in a header and never in a URL), and the `CONTINUATION` finish reason (listed, which Hanger's "anything but STOP fails" rule treats as failure) |

Gemini sources, read 2026-12-01: the REST reference for `models.streamGenerateContent`,
https://ai.google.dev/api/generate-content/stream-generate-content (curl examples use
`:streamGenerateContent?alt=sse`; response schema fields; `thinkingConfig.includeThoughts`;
`Part.thought`, `Part.thoughtSignature`; `FunctionCall.args`; the `CONTINUATION` finish
reason); the method list in https://ai.google.dev/api/generate-content; and the thinking
and text-generation guides at https://ai.google.dev/gemini-api/docs/thinking and
https://ai.google.dev/gemini-api/docs/text-generation, which now teach the Interactions
API (`/v1beta/interactions`, `step.delta`, partial arguments) and are not used as evidence
for `generateContent`. Everything in the last column and the key-in-header question is
UNPROVEN until the probe in P3 observes it.

Consequences used below. Text streaming is documented for Anthropic and OpenAI and
UNPROVEN for Gemini. Argument streaming is real on OpenAI, conditional on Anthropic, and
undocumented on Gemini's `generateContent`. Anthropic usage must be read as a total, not
summed across `message_delta` events. The assemblers skip event and block types they do
not know (Anthropic's page says new event types can be added, and a `fallback` block can
arrive at a server-side model boundary). On OpenAI, `response.refusal.delta` carries
refusal text: it never enters the preview, and `Reply.refused` is set from the assembled
body as today. With no `thinking` field sent, Claude 5 models still return signed thinking
blocks with an empty `thinking` field (`display` defaults to `"omitted"`), and the
assembler must keep them, signature included.

## 4. Question A: how the answer streams

### The three options

**Option 1, stream the model's ordinary text as the answer (recommended).** The reply
that ends the run is the one that calls `submit_answer`. Its text is streamed as a
preview. The final answer is that same reply's text plus the references in the call,
passed through `validate_in`. A reply with prose and no `submit_answer` is not the end
(ruling 1): it is nudged, its text stays a preview, and the nudged reply must carry its
own text and the call.

- Works on all three providers, because it only needs the text events every provider
  documents.
- Does not generate the answer twice. Two shapes were considered. Writing the answer as
  text and again inside `submit_answer` doubles output tokens and leaves two texts to
  reconcile; that shape is rejected. The recommended shape has one text, the reply's own,
  and `submit_answer` carries no text. A model that still sends text blocks inside
  `submit_answer` (the old shape) is accepted as today: those blocks are the final text
  and replace the preview. The answer's text comes only from the reply that carries the
  call. Text from an earlier, nudged reply is not carried over: the model cannot tell
  narration from an answer, and neither can Hanger.
- Cost: the answer's shape changes from interleaved blocks to text first, then
  references. A reference chip sits under the prose, not between sentences. The system
  prompt, `ENDING` and `NUDGE` in `runner.rs`, `SUBMIT_ANSWER_DESCRIPTION` and
  `AGENT_SYSTEM_PROMPT` in `mcp_server/strings.rs` change. The nudge tests do **not**
  change: the rule they pin ("plain text isn't an answer") stays (section 8, P2a).
- Status (ruling 6): UNPROVEN. Three keyed Gemini runs ignored the prompt and sent no
  prose. The streaming preview must therefore work from whichever shape the model emits:
  the reply's prose when there is any, and otherwise nothing until the validated `Answered`
  arrives. P2b does not depend on the contract; it gets its value from it only once K0
  proves a prompt.
- Risk: a model that ends in prose without calling `submit_answer` is nudged and writes
  its answer a second time inside the nudged reply: one extra turn and double output
  tokens for that run. Only a keyed run shows how often it happens, and the wording of
  `ENDING` is where it is fought.

**Option 2, parse `submit_answer`'s arguments as they stream, emit text as blocks
complete.** Keeps the block order and the one authority. Cost and risk:

- A hand-written partial-JSON reader in Rust that decodes escapes and surrogate pairs in
  strings as they arrive.
- OpenAI streams token by token. Anthropic streams a whole string value at a time unless
  `eager_input_streaming` is on, and then invalid JSON is possible; the existing `Null`
  arguments path turns that into `unreadable_answer`, which the person sees as a failed
  run. Gemini would deliver the arguments whole, so it falls back to option 3. The one
  provider with a live run on record (Gemini, T49 in `docs/TODO.md`) would not stream.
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
  `answer::validate_in` on `{ blocks: [text, ...references] }`, the same input shape
  `submit_answer` gives today. The 16,000-character cut, the control and format character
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
  1. Equal, for any single text under the cap: both are `clean_text` of the same text.
     This is the case a red-first test pins (T2b.7).
  2. Over `TEXT_CAP`: the final text is cut back to a paragraph, line or word break and
     `shortened` is set, so the preview's last words disappear and the shortened line
     appears. Accepted: it needs about 4,000 words and the system prompt asks for brief
     answers.
  3. The reply's call carries old-shape text blocks: those replace the streamed prose
     wholesale. Accepted: it loses streaming for that run only.
  4. An earlier nudged reply's preview: dropped when the nudged reply's own text starts
     arriving, or replaced by `answered` if it sends none.
  5. References arrive only with `answered`, so chips appear under unchanged prose. A
     reference whose id does not resolve is dropped there while the prose may still name
     it; that is true of answers today.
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
  - Gemini: UNPROVEN. The design is conditional on the P3 probe (section 8): the merge
    rule, the usage rule and the finish rule are written from what the probe observes,
    not from the reference. The constraints that hold whatever it finds: keep
    `thoughtSignature` on the exact part it arrived on (`wire/gemini.rs` records that it
    "must" be returned in the part where it was received), merge only adjacent plain text
    parts that carry no signature, and send the key in a header or do not stream.
- `Wire` gains `fn streams(&self) -> bool`, false for every provider at the start and
  flipped to true in the commit that adds that provider's recorded fixture. `Caps.stream`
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
  `oneOf` check) and `streamed` (boolean: any `text_delta` arrived). Derived in the webview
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
| (iii) Streaming answer, caret | ADOPT | Yes: P2b (Anthropic), P3 (others) | The preview in the answer slot; a blinking caret on the last block while streaming; static under reduced motion |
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

**Status: built as dormant plumbing; the prose-first contract is UNPROVEN against real
models (ruling 6).** The prompt, tool description and schema changes this section lists
were built, run against the real Gemini three times, ignored by the model, and reverted;
what shipped is the tolerant reading below. The first task of any later phase that depends
on the contract is K0, a keyed probe of a prompt variant, run by the coordinator. T2a.7's
string edits and the tests that pinned them are reverted; the mocks' `contract` and `nudge`
modes stay as opt-in. Read the rest of this section as the design K0 would re-enable.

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

### P2b: protocol, SSE reader, Anthropic streaming

Ruling 6 binds this phase: the preview works from whichever shape the model emits, prose
when the reply has any and otherwise nothing until the validated `Answered` arrives. A
reply that calls `submit_answer` with text blocks and no prose streams nothing and shows
the answer whole, which is today's behaviour; T2b.7 and T2b.11 gain that case.

Files: new `src-tauri/src/agent/sse.rs`; `agent/wire/mod.rs` (the `stream` flag, the
assembler and `streams()`); `answer.rs` (`clean_text` is already there from P2a); new `tests/common/mod.rs`, `tests/agent_stream_fixture_tests.rs`, `tests/agent_live_anthropic_stream.rs`, `tests/fixtures/stream/`; `agent/wire/anthropic.rs`; `agent/runner.rs` (`Caps.stream`, `Caps.idle`,
`turns`); `agent/event.rs`; `agent/run.rs` (coalescer, preview filter, `worked_ms`,
`ttft_ms`); `agent/thread.rs` (`TurnFile`, `ThreadTurn`); `src/types/agent.ts`;
`src/hooks/useAgentRun.ts`; `AskBarView.tsx`; `conversation.tsx`;
`src/styles/index.css` (caret); `docs/ipc.md` entries 57 and 68; `docs/telemetry.md`;
`src/askTelemetry.ts`; `.claude/DESIGN.md`.

| Task | Red-first test |
|---|---|
| T2b.1 SSE frame reader | Unit tests: `\r\n`, comments, split multi-byte character, multi-line `data:`, a stream over `MAX_BODY_BYTES` |
| T2b.2 Anthropic assembler | Against the recorded fixture when one exists (section 8, "Recorded fixtures"): the assembled body equals the golden file, and `wire.parse` gives the expected `Reply`, `turn` and thinking `signature` included. Until a keyed recording exists the test runs on a fixture labelled `synthetic`, which proves nothing about the provider and is reported as such. Fails until the assembler exists. Also: an unknown event type and an unknown block type are skipped, a `fallback` block does not break assembly, and a signed empty `thinking` block is kept |
| T2b.3 Runner streaming path | `agent_runner_tests.rs` with a `Step::Sse` (frames and delays) added to the copy there: text deltas reach the sink in order and before `Answered` |
| T2b.4 Idle limit | The mock sends two frames then goes silent; the run ends `unreachable` after `idle`; no second request is made after a delta. A mock that goes silent before any frame gets the one silent retry, then `unreachable`. The test sets `idle` to a few milliseconds and asserts on request counts and the outcome, never on elapsed time |
| T2b.5 Error mid-stream | An `event: error` after a delta ends the run `failed`; its detail is clamped and redacted; `mock.count() == 1` |
| T2b.6 Cancel mid-stream | Section 5's test |
| T2b.7 Preview equals the answer | For one input under the cap that holds `\n\n`, a list and a fence, the concatenated `text_delta` text equals the text of the validated `Answered` block, newlines included. Fails if the preview used `plain()` alone. A delta with a bidi override and a zero-width space arrives without them. A preview past `TEXT_CAP` stops growing, and for that input the preview and the answer differ exactly as section 4 says (the answer is shorter and `shortened` is set) |
| T2b.8 `unexpected_tool` | A streamed tool block with an unoffered name emits no tool event and ends `unexpected_tool` |
| T2b.9 Coalescer | The flush interval is a parameter of `run()`, set to a few milliseconds in the test. 200 one-character deltas fed in one burst yield fewer than 200 `text_delta` events whose concatenation equals the input; order against `tool_called` holds. The test counts events and checks order and does not read a clock (`tokio`'s `test-util` is not enabled in `Cargo.toml`, and no test pauses time today); a timing assertion would be the "red only under load" finding of `verification.md` |
| T2b.10 Leak test | `ai_key_leak_tests.rs`: a streamed error frame carrying the sentinel key appears nowhere. Planted violation: disable the redaction in `shown`, watch this test fail, restore it by inverse edit, then count the green |
| T2b.11 Webview reducer | `useAgentRun.test.ts`: deltas append once per frame; `answered` replaces the preview in the same state update, never appends; a later turn's first `text_delta` replaces an earlier turn's preview; `finished { cancelled }` removes it; `turn_ended { calls > 0 }` moves that turn's text into the steps group. A final reply with prose and a references-only `submit_answer` ends `turn_ended { calls: 0 }`, keeps its text as the answer and puts nothing in the steps group (without this case the answer would show twice, once as narration and once as `answered`) |
| T2b.12 View | `AskBarView.test.tsx`: caret class while streaming and absent after; `aria-busy` set; pill shown while live; tool line state icon follows `tool_finished` |
| T2b.13 `worked_ms` on `turn.json` | `agent_thread_tests.rs` round trip, and an old file without it still parses |

Mock changes (`scripts/dev-mock-provider.mjs`, `HANGER_AI_MOCK_PROVIDER`): honour
`stream: true` for Anthropic with real event names (`message_start`, `content_block_*`,
`ping`, `message_delta`, `message_stop`) and a per-frame delay; keywords on the question:
`stream` (default), `midstream` (an `event: error` after N frames), `stall` (stop sending),
`cut` (close without `message_stop`), `think` (a long gap before the first delta),
`narrate` (text, a tool call, then the final text). The mock still answers the model
list and whole-body requests, so P1 and P2a screenshots keep working. In the Rust tests,
there is no `tests/common/` today, and the mock harness is three private `enum Step`
copies (`agent_run_tests.rs`, `agent_runner_tests.rs`, `ai_key_leak_tests.rs`) plus a
fourth shape in `agent_dev_mock_tests.rs`, so one module cannot add a variant to them. The
shared piece is a generic frame writer in a new `src-tauri/tests/common/mod.rs`: a `Frame`
(delay, bytes), an `sse_frame(event, data)` builder, and `write_sse(&mut TcpStream,
&[Frame])`, which writes the status line, `content-type: text/event-stream` and each
pre-built frame after its delay, and returns on a write error so a cancel is seen. Each
of the three copies adds one `Step::Sse(Vec<Frame>)` variant and one arm in its `serve`
that calls `write_sse`, and a `mod common;` line. Folding the copies into one is the open
item in `known-debt.md` and stays out of scope.
Gates: four. Screenshots: first frame (shimmer), mid-stream with caret, long answer with
the pill and live dot, narration folded into the group, tool states, stopped run (preview
removed, outcome line shown), error mid-stream.
Keyed run: Anthropic (T49), UNPROVEN until Karthik supplies a key. Until then
`streams()` is false for Anthropic and production keeps the whole-reply path.
Risks, in order: the assembler's replayed history (a wrong `signature` or block order is
a 400 on turn 2); the idle limit against real latency; frame rate against React
re-render cost (not measurable in happy-dom).

### P3: Gemini probe, then OpenAI and Gemini streaming

Files: `wire/openai.rs`, `wire/gemini.rs`, `wire/mod.rs` (Gemini's path would become
`:streamGenerateContent`; `endpoint` already takes a path and query), new
`src-tauri/tests/agent_live_gemini_stream.rs` and `agent_live_openai_stream.rs`,
`dev-mock-provider.mjs`, the same test files as P2b.

**T3.0, first and alone: the Gemini keyed probe.** Nothing else in P3's Gemini work starts
before it runs. It follows the `agent_live_gemini.rs` pattern: `#[ignore]`, key from
`GEMINI_KEY` in the environment of that one command, held in a `MemoryStore`, a throwaway
HOME, and output of counts, names and codes only (never a header, a body, or the key).
It sends the wire's own request body to `:streamGenerateContent`, with the key in
`x-goog-api-key` as `generateContent` does, once with `?alt=sse` and once without, and
records:

- the HTTP status and `content-type` of each (does `alt=sse` work with a header key, or
  does the endpoint demand `?key=`?);
- the number of SSE `data:` frames; for each frame the kinds of part it holds (text,
  thought, `functionCall`, signed or not);
- which frame carries `finishReason` and which carries `usageMetadata`, and whether the
  usage totals grow, repeat or restate across frames;
- whether a `functionCall`'s `args` arrive whole in one frame;
- where `thoughtSignature` sits when the model calls a tool, and whether a text part is
  ever split across frames.

The design is conditional on the result:

| Probe finds | Then |
|---|---|
| 200 with `text/event-stream` and a header key, frames as the reference's schema | Build the adapter as the section 5 constraints say, with the merge, usage and finish rules the probe observed |
| Only `?key=` works | Do not stream Gemini. A key in a URL breaks the one-secret rule (`invariants.md`: the key goes into one header and nowhere else). Gemini stays whole-reply, and the plan says so in its report |
| Arguments split across frames | The adapter merges them; the run's tool call must still be a whole object before `parse` runs |
| Usage restated or per-delta | The usage rule is the observed one; it is pinned by the recording, not by a guess |
| Signature on a part other than the call | Replay keeps it on that part; the merge rule never moves it |
| Anything not in the table | Stop, record it in this plan as a finding, and ask before building |

The probe's output is one committed recording (below). Gemini is the only provider with a
live run on record (seven attempts on 2026-11-30, T49), and that run was non-streaming.

| Task | Red-first test |
|---|---|
| T3.1 OpenAI: `stream: true`, take `response.completed.response` as the body | The recorded fixture (section 8), when a key exists; otherwise a `synthetic` fixture, reported as such. The assembled body equals the golden. `response.refusal.delta` never enters the preview and `Reply.refused` is set |
| T3.2 OpenAI error frames: `error` and `response.failed` | As T2b.5, with the top-level shape adapter |
| T3.3 Gemini adapter, per the probe | Written after T3.0 from its recording: the recorded fixture replays to the golden; a `thoughtSignature` survives where it arrived |
| T3.4 Gemini's usage rule | Pinned by the recording, not by a guess |
| T3.5 Mock routes for `/v1/responses` and `streamGenerateContent` | `agent_dev_mock_tests.rs` drives both with the app's own wires. Additional to the recordings, not instead |

Keyed runs: Gemini first (key available), then OpenAI (UNPROVEN until a key is supplied).
Gates and screenshots as P2b, with the provider chip switched.
Risk: Gemini's chunk shapes are UNPROVEN until T3.0, and the plan stops there if they
differ from the table.

### Recorded fixtures (P2b and P3)

A fixture the implementer writes from the docs builds the implementer's reading into both
the assembler and its test, so it cannot catch a replay 400 (`verification.md`: "a mock
that passes says nothing about the provider"). So, per provider:

1. **A keyed live recorder**, `#[ignore]`: `agent_live_gemini_stream.rs`,
   `agent_live_anthropic_stream.rs`, `agent_live_openai_stream.rs`. Same discipline as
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

Keys: Gemini's recording is possible now. Anthropic and OpenAI recordings need keys from
Karthik. Until then their recorder tests exist, are `#[ignore]`, and have not been run;
their assemblers are UNPROVEN against the provider; `streams()` is false for them.
Hand-written fixtures for those two live under `fixtures/stream/synthetic/` and are named
so; a phase report does not count them as recordings.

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

| Provider | Streaming status after P3 |
|---|---|
| Gemini | UNPROVEN until T3.0 runs. If it passes: recording committed, `streams()` true, and the keyed streaming run asserts more than one `text_delta` before `finished`, a preview equal to the validated text, the key in no event, and the run `Answered` on turn 2 |
| Anthropic | UNPROVEN. No key on this machine's shell (T49 notes his sign-in is a subscription). Assembler written and mock-tested; no recording; `streams()` false; dark in production until Karthik supplies a key and `agent_live_anthropic_stream.rs` is run |
| OpenAI | UNPROVEN, same, `agent_live_openai_stream.rs` |

Also unproven for every provider: whether models, given the new prompt, call
`submit_answer` with references, and how often the nudge fires. A phase report names the
providers with no keyed run. A keyed run takes the key from the environment of that one
command and prints counts and codes only.

## 9. Decisions defaulted for Karthik

Each is reversible. None blocks the plan.

| # | Decision | Default | Cost if wrong |
|---|---|---|---|
| 1 | Answer contract | Option 1: stream the call's reply text; references attach after; the nudge stays (ruling 1) | If he wants references between sentences, add partial-JSON on top of the same transport (option 2). P2b and P3 are reused; only a parser is new. OpenAI streams it; Anthropic needs `eager_input_streaming`; Gemini falls back to a whole answer. A model that ends in prose pays one extra turn |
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
| 12 | Telemetry | `ttft_bucket`, `streamed`, `ask_answer_copied`, `ask_source_opened` | Drop any; none is needed for the feature |
| 13 | Steps group state | Open while working, collapses when the answer starts, a manual toggle wins | Reopening takes one click |
| 14 | A provider streams in production | Only with a committed recording (`streams()` gate, enforced by a test) | Anthropic and OpenAI show no streaming outside the mock until keys arrive. Flipping `streams()` without a recording risks a 400 on turn 2 of every tool-using run, shown as `provider_error`; the 0.9.0 and 0.9.1 waiver of T49 is the precedent for accepting that, and it is his to give |
| 15 | Narration in the answer slot | A tool-using turn's prose shows in the answer slot until `turn_ended { calls > 0 }` moves it into the steps group (the UI cannot know sooner, because a tool block follows the text in the stream) | A brief flash of narration. The alternative, narration streaming into the group first and promoted on the last turn, needs the model to say which turn is last; a screenshot item checks the flash |

## 10. What I could not verify

- Gemini streaming as a whole (UNPROVEN, gated on the T3.0 probe): that
  `streamGenerateContent` works with `alt=sse` and a header key; how chunks split; whether
  `args` arrive whole (the reference types them as one object); which chunk carries
  `finishReason` and `usageMetadata`; whether usage is cumulative; how `thoughtSignature`
  behaves across chunks. The reference's curl examples show `alt=sse` with `?key=`, which
  Hanger will not send.
- Anthropic and OpenAI assemblers against the real provider: no keys, no recordings.
- The exact frames a real `response.completed` carries in `output` (I read the schema
  line `response: Response`, not a recorded example).
- Whether Claude, GPT and Gemini models, given the new prompt, call `submit_answer` with
  references when they should. Only a keyed run shows it.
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

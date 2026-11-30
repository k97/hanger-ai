# Ask streaming and AI elements: plan

Written 2026-12-01 on `k97/ask-streaming-plan`, from `main` at `98aab194`. A plan, not
code: nothing under `src/` or `src-tauri/` changes in this commit. Every symbol, count
and entry number below was grepped against that tree. The vendor pages were read on
2026-12-01; their URLs are in section 11.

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

**Recommendation.** Stream the model's ordinary assistant text on all three providers,
and demote `submit_answer` to a short, optional call that attaches references (asset,
engine and proposal ids). The streamed text is a preview. The final `Answered` event,
built by the unchanged `answer::validate_in`, replaces it. Every provider documents
token-level text events, so every provider streams. Partial-JSON parsing of
`submit_answer` (option 2) is the runner-up: it keeps the block order but streams on
OpenAI only by default, and not on Gemini's `generateContent` as far as any page says.
A reveal animation over a finished answer (option 3) is not streaming and is kept only
as an honest fallback for a reply that arrives whole.

**Phases, each shippable alone through the four pinned gates:**

| Phase | What | Size |
|---|---|---|
| P1 | UI only, on today's events: Working shimmer, collapsible "Worked for Ns" steps group, Copy and Try again actions | S, about 1 day |
| P2a | Answer contract on the current non-streaming path: a final text reply is the answer; `submit_answer` attaches references | M, about 1.5 days |
| P2b | Event protocol, SSE reader, Anthropic streaming behind the mock, live caret, tool states, scroll pill | L, about 4 days |
| P3 | OpenAI and Gemini streaming | M, about 3 days |
| P4 | Safe markdown and code blocks, reusing `skillDocument.toBlocks` and `MarkdownDoc.Blocks` | S, about 1.5 days |
| P5 | Clickable reference chips and deterministic follow-up chips | M, about 2 days |

Sizes are estimates of focused work with review loops, not measurements. Total about 13
days. P2b and P3 are not done until each provider has one keyed streaming run (section
8, T49).

**Decisions I defaulted for Karthik** (full table with costs in section 9): the answer
contract above; reasoning summaries stay off (LATER); a stopped, failed or timed-out run
removes its preview, as today; links in answers are not clickable; Hanger's own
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
| Gemini `streamGenerateContent?alt=sse` | Each SSE chunk is a `GenerateContentResponse`; text arrives in parts | `FunctionCall.args` is documented as one `object`. No page I read says `generateContent` streams partial arguments. Only the Interactions API documents partial arguments | Thought summaries need `thinkingConfig.includeThoughts: true` | Hanger's non-streaming parse reads `finishReason` and `usageMetadata` from one reply. No page I read says which chunk carries them or whether `usageMetadata` is cumulative per chunk; the keyed run confirms it |

Consequences used below. Text streams on all three. Argument streaming is real on OpenAI,
conditional on Anthropic, and unproven on Gemini. Anthropic usage must be read as a
total, not summed across `message_delta` events.

## 4. Question A: how the answer streams

### The three options

**Option 1, stream the model's ordinary text as the answer (recommended).** The reply
that ends the run (no tool call, or one `submit_answer` with references only) has its
text streamed as a preview. The final answer is that text plus the references, passed
through `validate_in` unchanged.

- Works on all three providers, because it only needs the text events every provider
  documents.
- Does not generate the answer twice. Two shapes were considered. Writing the answer as
  text and again inside `submit_answer` doubles output tokens and leaves two texts to
  reconcile; that shape is rejected. The recommended shape has one text, the reply's own,
  and `submit_answer` carries no text. A model that still sends text blocks inside
  `submit_answer` (the old shape) is accepted as today: those blocks are the final text
  and replace the preview.
- Cost: the answer's shape changes from interleaved blocks to text first, then
  references. A reference chip sits under the prose, not between sentences. The system
  prompt, `ENDING` and `NUDGE` in `runner.rs`, and `AGENT_SYSTEM_PROMPT` in
  `mcp_server/strings.rs` change. Tests that encode "plain text is not an answer" change
  with them (`agent_runner_tests.rs`, `agent_run_tests.rs`).
- Risk: a model may skip `submit_answer` when it should have attached references. The
  answer is then text only. That degrades gracefully but only a keyed run shows how often
  it happens.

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
- The preview gets the same character filter (`plain()`) and a running cap of
  `TEXT_CAP` characters, so a preview never shows a character the answer would have
  removed.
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
| `text_delta` | `{ turn: u32, text: String }` | Coalesced preview text of that turn. Filtered by `plain()`, counted against `TEXT_CAP` |
| `tool_called` | `{ tool }` (unchanged) | The tool is now running on the MCP child |
| `tool_finished` | `{ tool: String, ok: bool, ms: u64 }` | The tool's result is back. `ok` is `!is_error`. No result text, ever |
| `turn_ended` | `{ turn: u32, calls: u32 }` | The reply is complete. `calls` counts the Hanger tools run for that reply and **not** `submit_answer`. `calls > 0` means that turn's text was narration. `calls == 0` means the text is the answer, including a final reply that only attaches references through `submit_answer` |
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
  inside `first_byte`. New rule: a retry is silent only if nothing from that request has
  reached the sink. An Anthropic `event: error` inside a 200 stream, an OpenAI `error` or
  `response.failed`, or a connection that drops after a delta ends the run as a failure.
  The error event's text goes through `provider_detail` (key and key-shaped strings
  removed, 200 characters). Anthropic's `{ type: "error", error: { type, message } }`
  already matches the fields `provider_detail` reads; OpenAI's top-level
  `{ type: "error", code, message }` needs a small adapter.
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
  and P3. Per provider:
  - Anthropic: assemble `content` blocks from `content_block_start`, `_delta`, `_stop`,
    including `thinking` blocks with their `signature` (from `signature_delta`) and
    `redacted_thinking` blocks that arrive whole. Usage is `message_start`'s input
    figures plus the last `message_delta`'s cumulative output figure.
  - OpenAI: take the `response` object from `response.completed` (or `response.incomplete`)
    and feed it to `parse` as the body. Each output item arrives complete there.
  - Gemini: merge chunks' parts. Keep `thoughtSignature` on the exact part it arrived on
    (`wire/gemini.rs` records that it "must" be returned in the part where it was
    received). Merge only adjacent plain text parts that carry no signature.
- `Caps` gains `stream: bool` (production true) and `idle: Duration`. Existing tests build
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
| "No event but `answered` carries model text" (entry 57) | Rewritten to: no event but `answered` and `text_delta` carries model text; `text_delta` text has passed `plain()` and the `TEXT_CAP` running count; `answered` replaces it. Entry 57 and `event.rs`'s doc comment change in the same commit as the variant |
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
| Characters that reorder or hide text | `plain()` and `is_format()` run on every delta in Rust, before it leaves. The webview never sees bidi controls or zero-width characters |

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

### P2a: the answer contract, still whole-reply

Files: `src-tauri/src/agent/runner.rs` (end rule, `ENDING`, `NUDGE`, and `SUBMIT_ANSWER_DESCRIPTION`, which today says "Write it as blocks. Use text blocks for sentences" and must say the tool attaches references),
`src-tauri/src/mcp_server/strings.rs` (`AGENT_SYSTEM_PROMPT`),
`src-tauri/src/agent/answer.rs` (`ANSWER_SCHEMA`: `text` leaves the `kind` enum and the
`text` property goes, so the schema offers references only; if text stayed in the enum,
models would keep writing their prose inside `submit_answer` and nothing would stream), `src-tauri/src/agent/run.rs` (build the raw answer from the reply's text and
references), `docs/ipc.md` entry 57.

End rule: a reply with no tool call and non-empty text ends the run as answered, with that
text. A reply with a `submit_answer` call ends it; if the call has no text block, the
reply's text becomes the leading block. An empty reply is nudged once, then `no_answer`.

| Task | Red-first test |
|---|---|
| T2a.1 Text-only final reply is the answer | `agent_runner_tests.rs`: the case that today expects a nudge and `no_answer` for a text reply now expects `Answered` with the text |
| T2a.2 `submit_answer` with references only gets the reply's text as its first block | New test over all three providers; `validate_in` output equals the text plus mapped references |
| T2a.3 Old shape still read | The reader stays tolerant: a `submit_answer` that still carries text blocks yields exactly today's answer, shown whole. A model that does this loses streaming on that run and nothing else breaks |
| T2a.4 Prompt strings | Grep `AGENT_SYSTEM_PROMPT`, `ENDING` and `submit_answer` in `src-tauri/tests/` (found in `agent_dev_mock_tests.rs`, `agent_run_tests.rs`, `agent_runner_tests.rs`, `ai_key_leak_tests.rs` and `agent_live_gemini.rs`) and update what they pin |

Files that break and must be updated or checked: `agent_runner_tests.rs`,
`agent_run_tests.rs`, `agent_dev_mock_tests.rs`, `ai_key_leak_tests.rs`, `agent_wire_tests.rs`
(only if `Wire` changes, which P2a avoids), and `agent_live_gemini.rs`, which compiles
under `cargo test` although it is `#[ignore]` (shared-checkout.md: `drive`'s signature
change broke it once, `fa1d5ae6`, fixed in `9fc38600`). P2a does not change `drive`'s
signature, but `agent_live_gemini.rs` reads `RunResult.answer_raw`, so its meaning must
stay compatible or the file changes in the same commit.
Mock: `scripts/dev-mock-provider.mjs` answers `submit_answer` with a text block today.
Add a mode where the final turn is plain text with an optional references-only call, and
keep the old mode for the old-shape test.
Gates: four. Screenshot: an answered turn with prose and reference chips below it.
Risk: models that skip `submit_answer`. Measured only by a keyed run (T49).

### P2b: protocol, SSE reader, Anthropic streaming

Files: new `src-tauri/src/agent/sse.rs`; `agent/wire/mod.rs` (the `stream` flag and the
assembler); `agent/wire/anthropic.rs`; `agent/runner.rs` (`Caps.stream`, `Caps.idle`,
`turns`); `agent/event.rs`; `agent/run.rs` (coalescer, preview filter, `worked_ms`,
`ttft_ms`); `agent/thread.rs` (`TurnFile`, `ThreadTurn`); `src/types/agent.ts`;
`src/hooks/useAgentRun.ts`; `AskBarView.tsx`; `conversation.tsx`;
`src/styles/index.css` (caret); `docs/ipc.md` entries 57 and 68; `docs/telemetry.md`;
`src/askTelemetry.ts`; `.claude/DESIGN.md`.

| Task | Red-first test |
|---|---|
| T2b.1 SSE frame reader | Unit tests: `\r\n`, comments, split multi-byte character, multi-line `data:`, a stream over `MAX_BODY_BYTES` |
| T2b.2 Anthropic assembler | The central test: feed a recorded stream and the same message as non-streaming JSON; assert the two `Reply` values are equal, including `turn` and the thinking `signature`. Fails until the assembler exists |
| T2b.3 Runner streaming path | `agent_runner_tests.rs` with a `Step::Sse` (frames and delays) added to the copy there: text deltas reach the sink in order and before `Answered` |
| T2b.4 Idle limit | The mock sends two frames then goes silent; the run ends `unreachable` after `idle`; no second request is made after a delta |
| T2b.5 Error mid-stream | An `event: error` after a delta ends the run `failed`; its detail is clamped and redacted; `mock.count() == 1` |
| T2b.6 Cancel mid-stream | Section 5's test |
| T2b.7 Preview filter and cap | A delta with a bidi override and a zero-width space arrives without them; a preview past `TEXT_CAP` stops growing |
| T2b.8 `unexpected_tool` | A streamed tool block with an unoffered name emits no tool event and ends `unexpected_tool` |
| T2b.9 Coalescer | 200 one-character deltas in 100 ms yield fewer than 10 `text_delta` events whose concatenation equals the input; order against `tool_called` holds |
| T2b.10 Leak test | `ai_key_leak_tests.rs`: a streamed error frame carrying the sentinel key appears nowhere |
| T2b.11 Webview reducer | `useAgentRun.test.ts`: deltas append once per frame; `answered` replaces the preview; `finished { cancelled }` removes it; `turn_ended { calls > 0 }` moves that turn's text into the steps group. A final reply with prose and a references-only `submit_answer` ends `turn_ended { calls: 0 }`, keeps its text as the answer and puts nothing in the steps group (without this case the answer would show twice, once as narration and once as `answered`) |
| T2b.12 View | `AskBarView.test.tsx`: caret class while streaming and absent after; `aria-busy` set; pill shown while live; tool line state icon follows `tool_finished` |
| T2b.13 `worked_ms` on `turn.json` | `agent_thread_tests.rs` round trip, and an old file without it still parses |

Mock changes (`scripts/dev-mock-provider.mjs`, `HANGER_AI_MOCK_PROVIDER`): honour
`stream: true` for Anthropic with real event names (`message_start`, `content_block_*`,
`ping`, `message_delta`, `message_stop`) and a per-frame delay; keywords on the question:
`stream` (default), `midstream` (an `event: error` after N frames), `stall` (stop sending),
`cut` (close without `message_stop`), `think` (a long gap before the first delta),
`narrate` (text, a tool call, then the final text). The mock still answers the model
list and whole-body requests, so P1 and P2a screenshots keep working. In the Rust tests,
the three copies of the mock harness (`Step`, `Mock`, `serve`, `read_request`) get the
new `Step::Sse` from one shared module (`tests/common/sse.rs`, imported by each) rather
than three more copies. Folding the copies into one is the open item in `known-debt.md`
and stays out of scope.
Gates: four. Screenshots: first frame (shimmer), mid-stream with caret, long answer with
the pill and live dot, narration folded into the group, tool states, stopped run (preview
removed, outcome line shown), error mid-stream.
Keyed run: Anthropic (T49).
Risks, in order: the assembler's replayed history (a wrong `signature` or block order is
a 400 on turn 2); the idle limit against real latency; frame rate against React
re-render cost (not measurable in happy-dom).

### P3: OpenAI and Gemini

Files: `wire/openai.rs`, `wire/gemini.rs`, `wire/mod.rs` (Gemini's path becomes
`:streamGenerateContent?alt=sse`; `endpoint` already takes a path and query),
`dev-mock-provider.mjs`, the same test files.

| Task | Red-first test |
|---|---|
| T3.1 OpenAI: `stream: true`, take `response.completed.response` as the body | The equivalence test again: the streamed and whole `Reply` match, `turn` included |
| T3.2 OpenAI error frames: `error` and `response.failed` | As T2b.5, with the top-level shape adapter |
| T3.3 Gemini assembler | Equivalence test; a `thoughtSignature` on a `functionCall` part survives; two text chunks merge, a signed part does not |
| T3.4 Gemini's usage figure | A test fixes the rule (last chunk) so a keyed run only has to confirm it |
| T3.5 Mock routes for `/v1/responses` and `streamGenerateContent` | `agent_dev_mock_tests.rs` drives both with the app's own wires |

Keyed runs: Gemini (the only provider with a live run on record, seven attempts on
2026-11-30, `agent_live_gemini.rs`), then OpenAI. Gates and screenshots as P2b, with the
provider chip switched.
Risk: Gemini's chunk shapes are read from the reference, not observed.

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

Gates: four. Screenshots: lists, a table, a fence, a hostile answer drawn as text, light
and dark. Backend: none.
Risk: the parser is "not a Markdown implementation" (its header): it covers the census
of skill files, not everything a model writes. Anything it does not recognise survives as
text, which is the safe failure.

### P5: sources and follow-ups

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
| Gemini | Mock-proven. Needs one keyed streaming run (`agent_live_gemini.rs` gains a streaming assertion: more than one `text_delta` before `finished`, preview equals the validated text up to trimming, key in no event) |
| Anthropic | Mock-proven only. No key on this machine's shell (T49 notes his sign-in is a subscription). Unproven until someone with a key runs a new `agent_live_anthropic.rs` |
| OpenAI | Mock-proven only. Same, `agent_live_openai.rs` |

A phase report names the providers with no keyed run. A keyed run takes the key from the
environment of that one command and prints counts and codes only.

## 9. Decisions defaulted for Karthik

Each is reversible. None blocks the plan.

| # | Decision | Default | Cost if wrong |
|---|---|---|---|
| 1 | Answer contract | Option 1: stream text; references attach after | If he wants references between sentences, add partial-JSON on top of the same transport (option 2). P2b and P3 are reused; only a parser is new. OpenAI streams it; Anthropic needs `eager_input_streaming`; Gemini falls back to a whole answer |
| 2 | Reasoning text | Off (P6 if asked) | No visible "thinking" text. The shimmer and elapsed time cover the wait. On Anthropic the default also gives a faster first token |
| 3 | Preview on stop, failure or timeout | Removed, as today | A stop at 90% loses the text. Keeping it means running `validate_in` on the preview and persisting it, and it is replayed to the model in later turns |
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

## 10. What I could not verify

- Gemini `generateContent` streaming of function-call arguments: no page I read says they
  stream, and the reference types `args` as one object. Treated as whole.
- Whether Gemini's `usageMetadata` is cumulative per chunk, and how `thoughtSignature`
  behaves across merged text chunks. Both need the keyed run.
- The exact frames a real `response.completed` carries in `output` (I read the schema
  line `response: Response`, not a recorded example).
- Whether Claude, GPT and Gemini models, given the new prompt, call `submit_answer` with
  references when they should. Only a keyed run shows it.
- Whether 30 s of idle holds for OpenAI reasoning models that stay silent.
- Render cost of re-parsing a growing answer 20 times a second, and the scroll behaviour
  under it. Happy-dom cannot lay out or time anything; these are screenshot and hands-on
  claims for Karthik.
- The shadcn licence terms. No file is copied, so none was needed.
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
- https://ai.google.dev/gemini-api/docs/text-generation (streaming, `streamGenerateContent?alt=sse`)
- https://ai.google.dev/gemini-api/docs/thinking (`includeThoughts`)
- https://ai.google.dev/api/generate-content (`FunctionCall`, `streamGenerateContent`)
- https://ai.google.dev/gemini-api/docs/function-calling (the Interactions API streams partial arguments)

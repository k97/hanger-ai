# `failed:provider_error` with HTTP 200 on the streaming path

Found 2026-12-01 in a keyed batch of `agent_live_gemini.rs` (the `once` prompt variant, run 2): `provider_error`, `(http 200)`,
11 text events, 0 validated blocks. Read from the code at `a4820c28` plus the commit that adds `RunResult::ended`; nothing was run
live for this note, and the keyed batch printed no class, so which path it was is not known.

The `(http 200)` in that line is `detail.http_status`, so `detail` was present. That already removes the paths that carry none.

| Path | Code | `detail` | `Ended` | Reachable after 11 text events? |
|---|---|---|---|---|
| An `error` object in a frame (`GeminiAssembler::push`) | `runner::rejected` | yes, status 200, error status and message | `StreamErrorFrame` | Yes. A provider's overload or quota error mid-stream. |
| `Wire::parse` refuses the assembled body (`gemini.rs` `parse`): `finishReason` other than STOP, FINISH_REASON_UNSPECIFIED or a decline (`MALFORMED_FUNCTION_CALL`, `MAX_TOKENS`, `OTHER`, `UNEXPECTED_TOOL_CALL`...), no `content` object, or no candidate | `turns`, after `Streamed::Body` | yes, status 200, `status` is the finish reason | `ReplyRejected` | Yes. The closing frame carries the reason; the 11 deltas were already sent. |
| A frame that is not JSON | `rejected`, body `None` | none | `StreamFrameRefused` | Possible, but `detail` would be absent: not this run. |
| No `finishReason` by end of stream | `assembler.finish` | none | `StreamNoFinish` | Same: not this run. |
| `SseError::NotUtf8`, `SseError::TooLong` | `read_stream` | none | `StreamNotUtf8`, `StreamTooLong` | Not this run; the cap needs 4 MiB, 11 events are about 4 KB. |
| Body over the cap read whole, transport errors | various | none | `BodyTooLong`, `Transport` | Not this run. |

So two paths fit, and both are the provider's behaviour, not a defect found in our code: an error frame, or a closing frame whose
finish reason is not a stop. All nine committed recordings finish with STOP, so neither has been observed. The most likely single
cause is `MALFORMED_FUNCTION_CALL`: the F contract asks the model to repeat its answer inside a function call's argument, and a
long string with quotes or newlines in an argument is what that reason is for. A mid-stream `UNAVAILABLE` or `RESOURCE_EXHAUSTED`
is the other candidate, and the 429s in the same session make it plausible. The next keyed batch prints `ended` and the status word
(from a fixed vocabulary) and settles it.

`eleven_text_events_then_a_finish_that_is_not_a_stop_is_a_rejected_reply_with_http_200` (`agent_runner_tests.rs`) pins the shape
for `MALFORMED_FUNCTION_CALL`, `MAX_TOKENS` and `OTHER`. It passed on the code as it stood, apart from the new class, so there is
nothing to fix to make it red.

One behaviour is a choice and not a bug: a closing frame that is not a stop, after prose has streamed, ends the run and is not
retried or nudged (the plan's section 5, "One retry": a retry is silent only if nothing of the request reached the sink). If `MALFORMED_FUNCTION_CALL` turns out to
be common under F, whether to nudge on it is the coordinator's ruling.

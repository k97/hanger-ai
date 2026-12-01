# Gate 2 (--dev) review: k97/ask-p2a-contract (Ask streaming P2a)

Artifact: `git diff main...k97/ask-p2a-contract`, excluding `docs/reviews/`. Ten files, 353 insertions, 24 deletions.
Pinned ref: `5ad2379b4f555c8042a6c13f681c9930a78c99c3` (merge-base with `main` is `9d3a5f30`, so the branch holds all of `main`).
Reviewer path: independent (a fresh reviewer that did not write the code), run in scratch worktrees under `/tmp`, never on the branch.
The range moved twice while this was under review. First 4 commits (`756fb9cd`, `33ad74cc`, `46127fed`, `c6179f2e`), then `09c23dd2`, a merge of `main`, `c862e698` (the revert of the prompt and schema changes) and `5ad2379b` (the plan). Everything below is on `5ad2379b`. Results gathered on the earlier tip `c6179f2e` are marked and are not used for the verdict.

## Verdict: Ship

There are no blocking findings. Finding 1 is the one to read: the reverted branch is **not dormant** for a real provider. The security path is intact, because every byte of model text still goes through `validate_in`. Anything that depends on a model that is not Gemini is **unproven**, not wrong. Only Gemini has had keyed runs; Anthropic and OpenAI have had none.

## Findings, ranked

### 1. The "dormant plumbing" is reachable by a real provider today (non-blocking, unproven per provider)
`runner.rs` (`turns`) sets `progress.answer_text = Some(reply.text)` on every reply that calls `submit_answer`, for all three providers. `run.rs` then runs `with_leading_text` on every `Answered` run. It changes the answer whenever two things hold: the reply has non-blank visible text beside the call, and the call holds no non-blank text block. The restored prompt still asks for text blocks, so both conditions have to happen together. Nobody has observed that on the restored prompt: the only keyed data (the T49 update) is three Gemini flash-lite runs on the *new* prompt with `answer_text` at 0 characters, and Anthropic and OpenAI have no runs at all. So the path is reachable, and whether a real model reaches it is unproven. Run on this tip (scratch test, same `validate` the run uses):

| call arguments (reply prose "I will submit the answer now.") | `main` | this tip |
|---|---|---|
| `{"blocks": []}` | `None`, so the run ends `unreadable_answer` | one text block, the narration |
| `{"blocks": [engine]}` | `[engine]` | `[narration, engine]` |
| `{"blocks": [{"text":"  "}]}` | `None`, `unreadable_answer` | one text block, the narration |

A run that used to fail cleanly now shows narration as if it were the answer, and a references-only answer gains a "Let me submit" line. The text is cleaned and capped, so this is a quality change and not a leak. It is deliberate under plan ruling 6 ("the prose leads the answer"), but the surrounding claims overreach:
- `runner.rs` module doc: "the reply's text is normally empty and unused". Not shown for Anthropic or OpenAI, and not shown for Gemini on the restored prompt. The 3 runs in the T49 update were on the *new* prompt. (`09c23dd2` makes the live probe print `answer_text`'s length; a length above zero on the restored prompt would turn this finding from possible to observed.)
- `docs/ipc.md` entry 57: "no real model is known to produce yet". The wording is careful, but "is read, not produced" is a statement about three Gemini runs.
- Plan P2a section: "changes nothing a person sees ... safe to release alone". That is true only while no real model sends prose beside a text-less call. It is untested on Anthropic and OpenAI.

Suggested action: say "only when a reply carries prose beside a call with no text block", name the three outcome changes above, and keep "unproven on Anthropic and OpenAI". If true dormancy is wanted, `run.rs` could pass `None` until a proven prompt turns it on.

### 2. Nothing end to end sends reply prose with bidi, zero-width or over-cap text through the new path (Verification, non-blocking)
Mutation M1 (`clean_text` keeps bidi and zero-width characters) and M2 (the 16,000 cap disabled in `validate_in`) were planted in a scratch worktree. Both went red, but only in old-shape tests: the `answer::tests` unit tests and 7 tests in `agent_run_tests` (see "Mutations" below). `agent_runner_tests` (81), `agent_dev_mock_tests` (7) and `ai_key_leak_tests` (7) stayed green. No test sends a reply whose prose carries a bidi control or exceeds the cap through `run` → `with_leading_text` → `validate_in`. A scratch test (not committed) shows the code does the right thing today: `"a\u{202e}b\u{200b}c\r\nd\te"` becomes `"abc\nde"`, and prose over the cap is cut with `shortened` set.
Suggested action: add one `agent_run_tests` case with prose carrying `\u{202e}` and an over-cap tail beside a references-only call.

### 3. Fifty references plus prose drops the last reference (nit)
`with_leading_text` inserts the prose as block 0 and `validate_in` ends in `.take(MAX_BLOCKS)` (50). `ANSWER_SCHEMA` still allows `maxItems: 50`, so 50 references plus prose yields 50 blocks and the 50th reference is silently dropped. Confirmed by scratch run (`COUNT 50`). Not reachable in practice.

### 4. A blank-but-invisible text block hides the reply's prose (nit)
`holds_text` tests `t.trim()`, not `clean_text(t)`. A call carrying `{"kind":"text","text":"​"}` counts as holding text, so the prose is not prepended, and `validate_in` then drops the block. The answer ends up with no text. Confirmed by scratch run (`BLOCKS [Engine]`). The old shape did the same thing, so this is not a regression.

### 5. `clean_text` has one caller until P2b (Simplicity, info)
`pub(crate) fn clean_text` is called only by `validate_in`. The plan (section 4) mandates it for the streaming preview, so it is not speculative, but it is dead as a shared function until P2b. The "equals the old inline filter on every char" test compares against a copy of the expression that uses the same `plain()`. It proves the refactor is identical only because the old and new expressions are character-identical in the diff (see "clean_text" below).

### 6. The mock script is coupled to the nudge wording (nit)
`scripts/dev-mock-provider.mjs` filters out the nudge turn by the literal `"Plain text isn't an answer"` and detects it by `"Call submit_answer"`. The author's own revert commit found this coupling by mutation (the filter pointed at the reverted text went red). The `contract` and `nudge` keywords also switch the mock's mode for any dev question containing those words. Dev only.

## Questions asked, answered

**Are the reverted model-facing strings byte-identical to `main`?** Yes. The five definitions were extracted from `main` and from the tip and compared by SHA:

```
ANSWER_SCHEMA                1032fb1ccad9 == 1032fb1ccad9   (answer.rs)
SUBMIT_ANSWER_DESCRIPTION    79b23d07f853 == 79b23d07f853   (runner.rs)
ENDING                       7b3d28a1d8c7 == 7b3d28a1d8c7   (runner.rs)
NUDGE                        738d3db2ebb6 == 738d3db2ebb6   (runner.rs)
AGENT_SYSTEM_PROMPT          55680ea19dab == 55680ea19dab   (mcp_server/strings.rs)
```

`git diff main k97/ask-p2a-contract -- src-tauri/src/mcp_server/strings.rs` is empty (0 lines). The only edits near these constants are doc comments on `runner.rs`'s module header and `RunResult`.

**Can anything dormant run for a real provider? What makes `answer_text` non-empty?** Yes, see finding 1. `answer_text` is the visible text of the reply that carried `submit_answer`. The wires exclude thinking: Gemini skips parts with `thought: true`, Anthropic reads only `text` blocks, and OpenAI reads only `output_text`. So a reply with narration beside the call makes it non-empty, with no prompt change needed. Text from an earlier, nudged reply is never carried (`answer_text` is set only on the reply that makes the call; `narration_before_a_nudge_is_not_the_answers_text` covers it, on all three providers, and passed). The call's own text blocks, when non-blank, win over the reply's prose, so the old shape is unchanged (`a_call_that_still_carries_text_blocks_gives_exactly_the_old_answer` passed).

**Is `clean_text` behaviour-identical?** Yes. The diff replaces `text.chars().filter(|c| *c == '\n' || plain(*c)).collect()` in `validate_in` with a function whose body is that same expression, character for character. Three unit tests pin it: a table (newline kept; CRLF gives `\n`; tab, ESC, NUL, bidi `U+202E`/`U+2066`, zero-width `U+200B`/`U+FEFF`/`U+200D` and soft hyphen dropped), equality with the old expression on every `char` from U+0000 to U+10FFFF, and joining per-character pieces equals cleaning the whole. A lone CR is not in the table but is covered by the every-char loop. M1 turned two of the three red.

**Caps on the prose.** `with_leading_text` itself has none; the prose goes into block 0 of the arguments and `validate_in` applies the 16,000-character room, the control and format strip, and the 50-block `take`. Provider bodies are already capped at 4 MiB (`BodyError::TooLong`). So the prose cannot exceed what `validate_in` already allowed for a text block.

**Nudge tests unchanged.** `git diff main...k97/ask-p2a-contract` on `agent_runner_tests.rs` has no removed lines at all, and on `agent_run_tests.rs` the only removed line is an import. The three function bodies, extracted from `main` and from `5ad2379b` (braced `"${r}:path"`; an earlier unbraced attempt hit the zsh colon trap and hashed empty input, so it was discarded), hash identically: `text_twice_is_no_answer` 780c241b173f (15 lines), `a_nudge_can_still_get_an_answer` bef56645fe64 (10 lines), `a_reply_body_over_4_mib_is_a_provider_error` 717237f1af98 (15 lines). All three are byte-unchanged. The schema-cap test `the_schema_tells_the_model_the_text_cap` is back as it was.

**`agent_live_gemini.rs`** compiles in the full `cargo test` (its one test is `#[ignore]` and was not run). `09c23dd2` adds five lines of `println!` that read `RunResult::answer_text`; nothing asserted. The `ai_key_leak_tests` guard passed (7), so `answer_text` is not a key-bearing field name.

**`docs/ipc.md` entry 57.** The number is unchanged (still `## 57. start_agent_run`, followed by 58 to 59) and no entry was added or moved. `src/types/agent.ts`, `agent.test.ts` and `agentClient.ts` cite "entry 57" generally, so none is stale. The sentence "the answer schema carries the same `maxLength` on each text block" is true again after the revert (it was false on the intermediate tip `c6179f2e`, where the schema had lost it).

**Commit-message claims.** The string claims (restored text, schema, nudge) hold by the hashes above. "Red first" in `c6179f2e` and the author's mutation lists are asserted, not committed evidence; I ran my own mutations instead. The test counts quoted in `33ad74cc` and `756fb9cd` (55/78, 53/75) are at intermediate commits and were not re-run.

## Mutations (own, in a detached scratch worktree `/tmp/p2a-mut`, never the branch)
Both planted together on `5ad2379b`, reverted with `git checkout -- <file>` in that scratch tree, which held no other tracked edits, so it discarded only the plants. Run together, so only the unit tests are attributable by name.
- M1, `clean_text` keeps every non-control character (bidi and zero-width survive): `answer::tests::clean_text_keeps_newlines_and_drops_the_rest_of_the_controls` and `clean_text_equals_the_old_inline_filter_on_every_char` went red.
- M2, text room set to `usize::MAX / 2` (over-cap text accepted): of the 7 red `agent_run_tests`, the cap ones are `a_long_answer_is_cut_at_a_word_and_says_so`, `a_cut_prefers_a_paragraph_then_a_line_then_a_space_and_only_then_the_cap`, `a_cut_in_multibyte_text_lands_on_a_character_and_a_whitespace_boundary`, `a_block_that_no_longer_fits_marks_the_answer_shortened` and `text_over_the_cap_is_cut_even_in_the_old_shape`; the other two (`format_characters_are_stripped_from_text`, `control_characters_are_stripped_and_text_is_capped`) cover M1 or both.
- Stayed green under both: `agent_runner_tests` 81, `agent_dev_mock_tests` 7, `ai_key_leak_tests` 7. That is finding 2.

## Gates, on a scratch worktree at `5ad2379b` (tree clean)
| Gate | Result |
|---|---|
| `cargo test --no-fail-fast` from `src-tauri/`, foreground | exit 0; 92 suites, 1988 passed, 0 failed, 27 ignored |
| `npx vitest run` from the root | exit 0; 275 files, 2845 tests passed |
| `bunx tsc --noEmit` | exit 0 |
| `gitleaks detect --source .` | exit 0, no leaks |
| `gitleaks detect --source . --no-git -c .gitleaks.toml` | exit 0, no leaks |

A first `cargo test` on this tip, started as a background job, ended exit 101 with `cancel_sends_sigint_then_kills_a_child_that_ignores_it` and `the_tail_printed_after_sigint_is_delivered` failing in `engine_stream_tests.rs`. The branch does not touch that file or `engine_status`. A background shell job starts with SIGINT ignored and those two tests deliver SIGINT, which is my guess at the cause; I did not prove it. The foreground rerun above is the gate result, and `engine_stream_tests` alone also passed (15) on the earlier tip. On the earlier tip `c6179f2e`, under a load average of about 70 to 100, the same two failed plus `anthropic::a_cancel_mid_request` (a `McpChild::start` unwrap), and all three passed alone (`agent_runner_tests` 84, `engine_stream_tests` 15). That is the load-dependent shape `verification.md` describes; no assertion was moved.

## What was not checked
- No real provider run; the coordinator's keyed Gemini probe on this tip (Answered, 2 turns, 2 validated blocks) is reported to me and not reproduced. The `answer_text` length from that probe was not given to me.
- No screenshot; the change has no UI.
- Anthropic and OpenAI: unproven for every model-facing behaviour above.

Repeat offenders for the hygiene pass: a doc or comment that states how real models behave ("normally empty", "safe to release alone") from mock evidence.

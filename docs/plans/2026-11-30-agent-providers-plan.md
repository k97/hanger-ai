# Agent providers and AI keys: implementation plan

Branch `feat/agent-providers`, worktree `v092-agent`, from main at `79a171b0`.
Spec: `docs/plans/2026-11-30-agent-providers-decisions.md` (the rulings; binding).
Karthik's order, 2026-11-30: revamp the Agent screen, capture AI keys in Settings
and not on the Agent screen, add OpenAI and Gemini beside Anthropic, and when a
key is present use that key's models for the agent. No questions; decide and
record. The brainstorming gate is waived by that order.

A second track (`feat/open-items`) edits OverviewCard, the Reach and
annotations code, approval-card copy and `mcp::switch`. This plan touches none
of them. `mcp_server/strings.rs` stays untouched too: the runner appends its own
sentence to `AGENT_SYSTEM_PROMPT` instead of editing it.

## Global Constraints

Copied from the order and `.claude/rules/`; every task is held to them.

- Tokens only, type roles only (`typeRoles.ts`), no blocking dialogs, counts from
  the backend, the local `cn`. Model text is never rendered as markup.
- The store schema does not move. `agent_provider` and `agent_model_<provider>`
  are existing key-value preference rows. If a migration looks needed, stop and
  report.
- No command returns a key. A key is never in a log line, event, record, error
  string, IPC reply, telemetry or Sentry payload, argv, a child's environment, a
  URL or React state beyond the input's life. It travels in an HTTP header only.
- Tests never touch the real Keychain and never call a real provider. The
  Keychain sits behind a trait; tests use the in-memory store; providers are
  local mock HTTP servers. Tests clear every `CLAUDE*` variable they spawn
  children under (T32).
- `no_mcp_server_file_reaches_vendor_cli` stays green. Never edit, weaken or
  delete a guard; a guard that reads a removed symbol is repointed at the new
  code, and the commit message says so.
- Red first for every change under `src-tauri/src/`: the failing test is shown
  failing, then passing.
- Per-kind store counts are read-only checks: `skill|global` 573 and
  `tool|global` 75 before and after (`shared-asset-machinery.md`). Shared
  machinery here: the preferences table (key-value, shared with every pane), the
  login-shell reader, and the one-run slot.
- Gates, each in its own call from the worktree root: `npx vitest run`;
  `cargo test` from `src-tauri/`; `bunx tsc --noEmit`; `gitleaks detect --source .`
  and `gitleaks detect --source . --no-git -c .gitleaks.toml`.
- Commits: explicit paths, one per call, no `-n` anywhere in the call, trailer
  `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`. Never start the
  app. Never read a key. Never push or merge.
- Every new or changed user-facing string is in the naming-round addendum
  (Task 8) and went through `/humanizer`.

## Decisions this plan makes (each reversible; cost if wrong stated)

1. **`KeySource` grows a variant instead of a new type.** `KeySource` is
   `keychain | shell | none` and is the state `get_ai_key_status` returns and the
   run record keeps. Cost if wrong: a rename.
2. **One shell call reads all three providers' presence** (one login shell, a
   marker per provider), so Settings does not start three shells. The value read
   for a run is still asked per run and never cached.
3. **The model ends a run with a `submit_answer` tool** whose parameters are
   `answer::ANSWER_SCHEMA` and whose arguments go through `answer::validate_in`.
   A reply with text and no tool call gets one nudge ("call submit_answer"); a
   second text-only reply is `failed: no_answer`. Cost if wrong: one wasted turn.
4. **Caps.** 12 turns, `RUN_TIMEOUT` 600 s wall clock, 200,000 tokens summed over
   the provider's usage figures, 120 s per HTTP request. Hanger knows no prices,
   so there is no dollar cap. `Outcome::BudgetReached` becomes `TokensReached`,
   and `Finished.cost_usd_estimate` becomes `tokens`. Cost if wrong: a constant.
   One reply may generate at most 16,000 tokens on Anthropic, 32,000 on OpenAI and
   32,000 on Gemini (`wire::*_MAX_OUTPUT_TOKENS`, read 2026-11-30). OpenAI counts
   reasoning tokens in `max_output_tokens` and recommends reserving at least 25,000
   for reasoning plus output; Gemini's thinking guide says its limit includes thought
   tokens and its non-streaming default is 32,768. Anthropic stays at 16,000: the
   request is not streamed and its docs warn against a large `max_tokens` without
   streaming. Each is far under the 200,000 run cap, so one reply overshoots it by
   at most its own cap.
5. **Refusal and provider errors are codes, never bodies.** `failed` codes:
   `authentication_failed` (401, 403), `rate_limited` (429), `provider_error`
   (other non-2xx), `unreachable` (connect or TLS failure), `refused` (provider
   refusal or safety block), `no_answer`, `unreadable_answer`,
   `unexpected_tool` (a tool name Hanger did not offer, ends the run as P8 did),
   `no_model`. A response body is never copied into an error.
6. **A debug-only mock override.** In `debug_assertions` builds,
   `HANGER_AI_MOCK_PROVIDER=http://127.0.0.1:<port>` points all three providers at
   that origin and swaps the key store for an in-memory one, so a screenshot run
   never reaches the Keychain or a provider. Compiled out of release builds; a
   test pins that the string is absent behind `cfg(debug_assertions)`.
7. **The Agent screen shows one exchange, not a thread** (0.9.1 ruling stands):
   the question as a message, tool lines, then the answer as a message. Enter is a
   newline, Cmd+Enter asks.
8. **`Conversation` is copied without `use-stick-to-bottom`.** It is a scroller
   that follows new content with a small effect; no new dependency.
9. **Order of work.** 1, 2 (and 10 beside them, it touches no Rust), 3, 7, 4, 5, 6,
   checkpoint; 8, 9, 11, checkpoint; 12 and the final gates. Task 7 (models) runs
   before the runner so `prepare` can resolve a model the moment it is wired.
   Rust tasks run one at a time because they share `target/` and the index.
10. **The tree stays green at every commit.** Task 5 adds `event.rs` with the new
    types beside the old ones in `claude.rs` (two modules, two sets of names) and
    touches nothing that reads the old ones. Task 6 is where `lib.rs`, `run.rs`
    and the tests switch over and `claude.rs` goes; the guards that read the old
    shapes (`ipc_boundary_tests.rs`, `agentCopy.test.ts`, `designSystemFixtures.ts`)
    change in that same commit, because no ordering leaves both halves passing
    (`verification.md`, Checkpoints); the commit body names each forced edit and its cause.
11. **Provider keys and redirects.** Every provider request is built with
    `redirect::Policy::none()` and the key header marked sensitive
    (`HeaderValue::set_sensitive(true)`): reqwest strips only `Authorization` and
    `Cookie` across origins, and `x-api-key` and `x-goog-api-key` would be forwarded.
12. **UI exit criteria are human-gated.** Tasks 9, 10 and 11 cannot be proved by
    happy-dom for geometry, and the app is never started here. Their tests prove
    structure and the key-handling properties; the screenshots are owed to Karthik
    and reported as steps (isolated HOME, `HANGER_AI_MOCK_PROVIDER`).
13. **docs/ipc.md numbering.** New entries are appended after the highest number
    on the branch at the time; a merge with `feat/open-items` keeps main's numbers
    and renumbers ours (`shared-checkout.md`). A removed entry keeps its number as
    a one-line tombstone ("removed in 0.9.2, see entry N") so citations in
    `DESIGN.md` and `src/types/` still resolve.
14. **The naming-round addendum is committed in the main checkout**, by explicit
    path, as the 0.9.1 navigation work did; it is the one commit this plan makes
    outside the worktree, and it is checked clean before and after.

## New dependencies

`keyring` (Task 1), MIT OR Apache-2.0, macOS feature `apple-native`. Licence
checked at install and recorded in the commit. Nothing else: `reqwest`, `tokio`,
`serde_json`, `uuid` and `hex` are in the tree already.

### Task 1: The key store (Rust)

Files: new `src-tauri/src/agent/keystore.rs`; edit `src-tauri/src/agent/mod.rs`,
`src-tauri/Cargo.toml`; tests in `src-tauri/tests/agent_keystore_tests.rs`.

- `Provider { Anthropic, OpenAi, Gemini }` with `id()` (`anthropic`, `openai`,
  `gemini`), `parse(&str)`, `ALL` in that order, and the shell variable names:
  `ANTHROPIC_API_KEY`; `OPENAI_API_KEY`; `GEMINI_API_KEY` then `GOOGLE_API_KEY`.
  Serde as the id string.
- `SecretKey(String)`: no `Debug`, `Display`, `Clone`, `Serialize`; one accessor
  `expose(&self) -> &str`, used only where the header is built. A
  `compile_fail` doctest like `SpawnAuth`'s proves `{:?}` does not compile.
- `trait KeyStore: Send + Sync { get(&self, Provider) -> Result<Option<SecretKey>, KeyError>; set(&self, Provider, &str) -> Result<(), KeyError>; delete(&self, Provider) -> Result<(), KeyError> }`.
  `KeyError` is a fixed enum (`Unavailable`, `Refused`, `Empty`, `TooLong`): no
  platform message is carried, because a Keychain error string must not reach the
  webview. `set` refuses an empty or whitespace-only value and one over 512 bytes,
  and trims one trailing newline.
- `MemoryStore` (public, for tests and the debug mock override) and
  `KeychainStore` on the `keyring` crate: service `com.rkarthik.hanger.ai-keys`,
  account = `Provider::id()`. `delete` of an absent entry is `Ok`.
- Fetch the `keyring` crate's current documentation (docs.rs, crates.io) and cite
  the URL and date in a comment: which version, which feature flags turn on the
  macOS Keychain, and what a missing entry returns.
- Tests (in-memory only; a source guard asserts `KeychainStore` appears only in
  `agent/keystore.rs` and `lib.rs`, so no test can construct it): set/get/delete
  round trip; empty, whitespace and 513-byte values refused; trailing newline
  trimmed; `delete` of absent is `Ok`; `Provider::parse` rejects an unknown id and
  a path-like one; the compile-fail doctest.

### Task 2: Key states, the three commands, the guards (Rust)

Files: edit `src-tauri/src/agent/key.rs`, `src-tauri/src/lib.rs`,
`.claude/rules/invariants.md`, `docs/ipc.md`; tests `agent_key_tests.rs` (extend),
new `src-tauri/tests/ai_key_leak_tests.rs`.

- `KeySource` gains `Keychain` (serde `keychain`, `shell`, `none`).
- `key.rs`: one script reads, for every provider in one login shell, a start and
  end marker pair per provider holding the value, and a presence-only variant that
  prints a marker per provider and never the value. `key_states_in_shell(shell,
  timeout) -> [(Provider, bool)]` (presence) and `key_from_shell(shell, provider,
  timeout)` (value, one provider; for Gemini the first non-empty of
  `GEMINI_API_KEY`, `GOOGLE_API_KEY`). `printf` stays a builtin so no value is on
  any argv. Keep the existing behaviours: banner tolerated, hang times out, nothing
  cached. Existing `agent_key_tests.rs` cases stay and are extended per provider.
- `resolve_key(store, shell, provider, timeout) -> Option<(SecretKey, KeySource)>`:
  the Keychain wins; a Keychain error counts as "none there" and the shell is
  asked; the result is `None` with neither. `key_status(store, shell, timeout) ->
  Vec<(Provider, KeySource)>` asks the Keychain per provider, then the shell once
  for the providers the Keychain lacks.
- Commands in `lib.rs`, thin wrappers, `Err` is a fixed code and never a platform
  string: `set_ai_key(provider, key) -> Result<(), String>` (codes `unknown_provider`,
  `empty_key`, `key_too_long`, `keychain_unavailable`), `clear_ai_key(provider)`,
  `get_ai_key_status() -> Vec<{provider, state}>`. Register them, document them as
  `docs/ipc.md` entries 60 to 62 with the reply shapes, and say there that `set_ai_key`
  is the one inbound secret.
- `invariants.md`: add the one user-directed inbound-IPC exception, in the
  file's own voice and with citations by symbol: the webview sends a key inbound
  once, from a write-only field the person types into; no command returns one;
  `ai_key_leak_tests.rs` is the guard.
- `ai_key_leak_tests.rs`, two tests, each with a planted-violation proof:
  1. A source scan of every `#[derive(...Serialize...)]` struct or enum under
     `src/agent/` and every `#[tauri::command]` reply type for a key-bearing
     field name (`key`, `secret`, `password`, `token`, `credential`, `api_key`,
     as whole words or snake_case parts), with an explicit allowlist of exact
     names (`key_source`, `tokens`) and the reason beside each. The scanner is a
     function; the test also feeds it a planted `pub api_key: String` and asserts
     it is flagged.
  2. A sentinel (`sk-test-SENTINEL-<random>`) set through `set_ai_key`'s inner
     function into a `MemoryStore`, then the store, key status and error paths
     exercised; asserts the sentinel is in no serialised reply, no error string
     and no captured log line (a test logger installed in this test binary). The
     run-level half of the sentinel test lands in Task 6.
- Red first for the Rust changes under `src/`.
- `key_from_shell` changes signature but its live callers (`spawn_auth`, and
  `readiness` through `key_source_in_shell`) keep compiling: keep thin Anthropic
  wrappers with the old signatures until Tasks 6 and 12 remove them.
- Scope of the reply scan, ruled: the strict pattern (the words `key`, `secret`,
  `password`, `token`, `credential`, `api_key` as whole words or snake_case parts)
  applies to every Serialize type under `src/agent/` with the two-name allowlist;
  an app-wide pass over every Serialize type in `src/` uses only `secret`,
  `password`, `credential`, `api_key`, `apikey`, `bearer`, and an allowlist of
  exact names (`asset_key`, `engine_key`, `public_key`, `ConfigFinding.key` and
  the like) with a reason beside each. Types are found by their definition, not
  by reachability from a command, so a nested or renamed type cannot hide. A
  reply built from `json!` is also scanned for those literals; the test notes
  that it cannot see a field name built at run time.

### Task 3: Provider wire formats (Rust)

Files: new `src-tauri/src/agent/wire/mod.rs`, `anthropic.rs`, `openai.rs`,
`gemini.rs`; tests `src-tauri/tests/agent_wire_tests.rs`.

Fetch each provider's current public API documentation before writing a line, and
cite the URL and the date fetched in a comment at the top of that provider's file:
Anthropic Messages (tool definitions, `tool_use` and `tool_result` blocks, auth
headers `x-api-key` and `anthropic-version`, `stop_reason` including `refusal`,
usage, the models list endpoint); OpenAI (chat completions or Responses, whichever
the docs call current for tool calling; function tool definitions, tool calls and
`tool` role results, `Authorization: Bearer`, `refusal`, usage, `GET /v1/models`);
Gemini `generateContent` (`functionDeclarations`, `functionCall` and
`functionResponse` parts, `x-goog-api-key` header, `finishReason` and
`promptFeedback.blockReason`, `usageMetadata`, `models.list` with
`supportedGenerationMethods`). Gemini accepts a subset of JSON Schema: strip
what it rejects from the tool schemas for that provider only.

The three share a shape and no more: a `Wire` implementation per provider with
pure functions and no I/O:

- `request(base_url, model, system, history, tools) -> Request { url, headers, body }`
  where the key is a header value built by the caller-supplied closure or
  parameter, so `Request` is built with the key but has no `Debug`.
- `parse(status, body) -> Result<Reply, WireFailure>` where `Reply { text,
  calls: Vec<ToolCall { id, name, args }>, tokens, refused }` and `WireFailure`
  maps to the codes in decision 5. The body of an error response is never copied
  into the failure.
- `push_assistant(history, &Reply raw)` and `push_results(history, results)`:
  each provider keeps its own JSON history. A tool result is a string, capped at
  30,000 characters.
- `models_request(base_url) -> Request` and `parse_models(body) -> Vec<ModelInfo
  { id, created }>`; `base_url` defaults to each provider's public origin. Base
  URLs are an argument so the Task 5 mock server can stand in.
- Every request is built for a client with `redirect::Policy::none()`, and the key
  header value is `set_sensitive(true)`. The Task 5 mock server answers a 302 and
  the test asserts the redirect is not followed and the key header never reaches
  the second URL.
- Fixtures taken from documentation examples use obviously fake values; run both
  gitleaks commands after adding them. An allowlist change is a guard edit and is
  reported, not made quietly.
- Tests: for each provider, one recorded-shape fixture per case taken from the
  documentation's own examples (a tool call, a plain answer, a refusal or block,
  a 401, a 429, a usage block) asserting parsed fields; the request carries the key
  only in a header and the body and URL contain no key; the Gemini schema is
  stripped; a history round trip pushes the assistant turn and the tool result in
  the order the provider requires.

### Task 4: The MCP stdio client (Rust)

Files: new `src-tauri/src/agent/mcp_client.rs`; tests
`src-tauri/tests/agent_mcp_client_tests.rs`.

A small client over the child's stdio: newline-delimited JSON-RPC, as rmcp's
stdio transport speaks it. Read the rmcp server code and the MCP specification
(cite URL and date) for the handshake.

- `McpChild::start(app_exe, run_id, real_home, path_env, cancel) -> Result`: spawn
  `<app_exe> mcp --agent <run_id>` with `env_clear`, `HOME` = the real home, `PATH`;
  nothing else (no `CLAUDE*`, no key). It starts in its own process group (`setsid` or `process_group(0)`) and is
  killed on drop. `CancelToken`'s group id is private and only `run_streaming` sets
  it, and `run_streaming` is one-shot, so `engine_status/stream.rs` gets one
  additive change: a public `CancelToken::watch_group(pgid)` that records a group
  id (and clears it) the same way `run_streaming` does. That file is shared with
  engine status; the edit is additive, its own commit, and its existing tests
  stay green. With it, `Runs::cancel` and `kill_live_group` reach the MCP child.
  Stderr goes to null.
- `initialize` then `notifications/initialized`, `tools/list` (returns name,
  description, input schema), `tools/call(name, args) -> String` (the content text,
  or the structured content serialised; an error result is returned as text the
  model can read). Each request has a timeout of `AGENT_WAIT` plus slack: a read
  proposal can wait up to 120 s inside the call. A closed pipe is an error, not a hang.
- Tests against the real binary (`CARGO_BIN_EXE_tauri-app`) in a temp home with a
  scope file, as `agent_mode_tests.rs` does: lists exactly the `AGENT_TOOLS`
  names; `list_engines` returns text; an unknown tool name is an error result;
  cancelling kills the child and its group (no process left); a child that exits
  mid-call is an error. Clear `CLAUDE*` variables.

### Task 5: The runner loop and the mock-server tests (Rust)

Files: new `src-tauri/src/agent/runner.rs`, new `src-tauri/src/agent/event.rs`
(`AgentEvent`, `Outcome`, with `Finished` carrying `tokens: Option<u64>` and
`Outcome::TokensReached` in place of `BudgetReached`; `claude.rs` keeps its own
copies until Task 6, so nothing that reads the old shapes changes here);
tests `src-tauri/tests/agent_runner_tests.rs` with a tiny in-test HTTP server.

`runner::drive(provider wire, base_url, model, key, mcp, system, question, caps,
cancel, sink) -> RunResult { outcome, turns, tokens, answer_raw }`:

- Tools offered: the child's `tools/list`, plus `submit_answer` (parameters:
  `answer::ANSWER_SCHEMA`, description from a new constant in the runner). The
  system prompt is `AGENT_SYSTEM_PROMPT` plus one sentence telling the model to end
  by calling `submit_answer`.
- Each turn: POST through `reqwest` (120 s timeout), parse, then for each tool call:
  `submit_answer` ends the run with its args; a name in `AGENT_TOOLS` is called on
  the child and its result pushed back, emitting `ToolCalled { tool }`; any other
  name ends the run `failed: unexpected_tool` without calling anything.
- Caps: turn 12 (`TurnsReached`), tokens 200,000 (`TokensReached`), wall clock via
  the caller's timeout (`TimedOut`), `cancel` (`Cancelled`, in flight request
  dropped).
- Text-only reply: one nudge, then `no_answer`. A refusal is `failed: refused`.
- The key reaches `expose()` once per request, into a header.
- Mock-server tests, every provider (Anthropic, OpenAI, Gemini) against a local
  server that checks the auth header, never a real provider: a tool call then an
  answer (asserts the tool result reached the next request in the provider's
  shape and the answer validated); a refusal; HTTP 401; HTTP 429; a request that
  outlives the timeout; a cancel mid-request; an unknown tool name from the model
  (nothing called, `unexpected_tool`); a text-only reply twice (`no_answer`); the
  turn cap; the token cap. The key is asserted present in the header the mock saw
  and absent from its URL and body.

### Task 6: Prepare, run and wire it up; retire the claude path (Rust, minimal TS sync)

Files: edit `src-tauri/src/agent/run.rs`, `mod.rs`, `src-tauri/src/lib.rs`; delete
`src-tauri/src/agent/claude.rs` and `src-tauri/tests/agent_claude_tests.rs`; edit
`src-tauri/tests/agent_run_tests.rs`, `agent_mode_tests.rs` where they read the old
types; minimal edits to `src/types/agent.ts`, `src/hooks/useAgentRun.ts`,
`src/components/AgentPanel.tsx`, `src/utils/agentCopy.ts`,
`src/data/designSystemFixtures.ts` and their tests, plus the guards that read the
old shapes: `src-tauri/tests/ipc_boundary_tests.rs` (pins `Finished` and
`AgentReadiness`) and `src/utils/agentCopy.test.ts` (reads `agent/claude.rs` for
`--max-turns` and `--max-budget-usd`; repointed at the runner's `TURN_CAP`,
`TOKEN_CAP`), each a forced edit named in the commit body, so `tsc` and `vitest`
stay green (`budget_reached` becomes `tokens_reached`,
`cost_usd_estimate` becomes `tokens`; the new start-error codes join
`START_ERROR_CODES`). The panel is rewritten in Task 11, so keep this to the
compile and the strings the old state still needs.

- `run::prepare(cfg, runs, store, subject, question)`: empty and long question
  checks, provider choice (the `agent_provider` preference if that provider has a
  key, else the first of Anthropic, OpenAI, Gemini that has one; none is `no_key`),
  `resolve_key`, model through Task 7's `models::resolve_model` (`no_model` only
  when the list endpoint gave nothing usable), the slot (`busy`), `scope_for`, the run folder,
  `scope.json` and `record.json` exactly as before. `RunRecord` keeps its shape with
  `engine_id` now the provider id, `engine_version` the model, `key_source` the new
  `KeySource`, and `cost_usd_estimate` replaced by `tokens`. No key in the record.
- `Prepared::run` starts the `McpChild`, calls `runner::drive`, forwards events,
  keeps `emit_filed` for `ProposalFiled`, validates the answer with `validate_in`
  (failure is `failed: unreadable_answer`), rewrites the record before `Finished`,
  releases the slot before the last events, and removes `scope.json` as before.
- `RunConfig` gains a `Providers` field with the three base URLs and a key store
  (`Arc<dyn KeyStore>`); `agent_config` in `lib.rs` builds the real ones, and under
  `cfg(debug_assertions)` reads `HANGER_AI_MOCK_PROVIDER` (decision 6). A test pins
  that the variable name appears in the source only inside a `cfg(debug_assertions)`
  item.
- Remove `claude_argv`, `parse_line`, `ParseState`, `write_mcp_config`,
  `child_env`, `NOT_A_SESSION` use in prepare, `spawn_auth`, `SpawnAuth` and their
  tests, and `key_source_in_shell` stays until Task 12 (readiness still calls it).
  Port what the deleted tests proved to `agent_runner_tests.rs` or `agent_run_tests.rs`
  and list in the commit what was ported and what was dropped as unreachable.
- The run-level sentinel test (in `ai_key_leak_tests.rs`): a `MemoryStore`
  sentinel, a full mock run for each provider and for a 401 and a cancel; capture
  every event serialised, the `record.json`, every file under the run folder, every
  error string, every captured log line, and the mock server's seen URL and body;
  the sentinel appears in none, and appears in exactly the auth header (positive
  control).
- `docs/ipc.md` entry 57 (`start_agent_run`) updated for the new error codes and
  the `Finished` shape.

### Task 7: Models (Rust; runs after Task 3 and before Task 4)

Files: new `src-tauri/src/agent/models.rs`; edit `lib.rs`, `run.rs`,
`docs/ipc.md`; tests `src-tauri/tests/agent_models_tests.rs`.

- `list_models(wire, base_url, key) -> Result<Vec<ModelInfo>, code>` over the
  Task 3 `models_request`/`parse_models`, filtered to chat models that can call
  tools: Anthropic all; OpenAI ids starting `gpt-`, `o` plus a digit or `chatgpt`,
  excluding names with `audio`, `realtime`, `transcribe`, `tts`, `image`,
  `embedding`, `moderation`, `search`; Gemini those whose methods include
  `generateContent`, excluding `embedding`, `image`, `tts`, `live`, `aqa`.
- `default_model(provider, &models) -> Option<String>` by name: Anthropic the
  newest id containing `haiku`; OpenAI the newest `mini` that is a `gpt-` chat
  model; Gemini the newest `flash` that is not `lite`, `image`, `tts` or `live`.
  "Newest" is the provider's own `created` or, where it gives none, the highest
  version number parsed from the name. No match gives `None`, never a hard-coded id.
  Fixtures come from the documentation examples (cite).
- `resolve_model(store, provider, ...)`: the stored `agent_model_<provider>` if it
  is still in the list, else the default, which is then stored. Task 6's `prepare`
  calls it (shell-key-only users never open Settings), so `no_model` remains only
  when the list endpoint gave nothing usable.
- Commands: `list_ai_models(provider) -> {models: [id], selected: id | null}`
  (resolves and stores the default when none is stored), `set_ai_model(provider,
  model)` (the model must match `[A-Za-z0-9._:/-]{1,100}`), `set_agent_provider(provider)`
  (only a provider that has a key), and `get_agent_readiness` is replaced by
  `get_agent_setup() -> { providers: [{provider, state, model}], selected, busy }`
  for the Agent screen. The old `get_agent_readiness` stays registered until Task 12, with its
  `key_source_in_shell` caller untouched.
  Errors are fixed codes. All in `docs/ipc.md` (entries 63 to 66).
- Tests against the mock server and a `MemoryStore`/temp preferences file: each
  provider's default pick from a fixture list; the filter; a stored model that is
  no longer listed is replaced; `set_ai_model` rejects a path-like id;
  `set_agent_provider` refuses a provider without a key; `get_agent_setup` carries
  no key (also covered by the Task 2 scan).

### Task 8: Copy and the naming-round addendum (controller)

Files: `/Users/karthik/Work/Labs/hanger-ai/docs/plans/2026-11-28-naming-round.md`
(main checkout, by explicit path, committed there per decision 14; appended section "Agent providers and AI keys,
2026-11-30"); `src/utils/agentCopy.ts`.

Every new or changed string for Tasks 9, 11 and 12, each through `/humanizer`,
each with the ruling and what it costs if wrong. `agentCopy.ts` gets the new
strings and loses the dead ones in Task 12; the Settings strings live in a new
`src/utils/aiKeysCopy.ts`.

### Task 9: Settings, "AI keys" (TS)

Main now carries the Settings redesign (`d1d57e98`: sections registry in
`src/components/settings/sections.tsx`, `SettingsSection`, `SettingsGroup`,
`SettingsRow`, and `AiKeysPlaceholder` standing in for this task). Main is merged
into this branch in the worktree before Task 6, conflicts resolved there, and
Task 9 replaces the placeholder: the registry entry `ai-keys` points at the new
component, `AiKeysPlaceholder.tsx` and anything that reads its string go, and the
copy is the 0.9.2 addendum in the naming round (main commit `3e8bf443`).

Files: new `src/components/settings/AiKeysSection.tsx`, new `src/utils/aiKeysClient.ts`,
new `src/utils/aiKeysCopy.ts`; edit `src/components/settings/sections.tsx`, delete
`src/components/settings/AiKeysPlaceholder.tsx`, edit `src/data/designSystemFixtures.ts` and the Design system page for the specimen;
tests beside each.

- Three rows in the order Anthropic, OpenAI, Gemini. Each: provider name, state
  (`keychain` "Saved in Keychain", `shell` "Found in your shell", `none` "No key",
  with the exact wording from the addendum), a write-only password field
  (`type="password"`, `autoComplete="off"`, `spellCheck={false}`, no `name`), Save,
  Remove (only when the state is `keychain`), and a model dropdown (shown when a
  key of any source exists) fed by `list_ai_models`, written by `set_ai_model`.
- The key lives only in the input's own uncontrolled value (a ref read at click)
  or a state cleared on the same tick as the call; it is cleared on save whether
  the call succeeds or fails; never `localStorage`, a URL, a log or a prop. Test:
  after Save the DOM input value is empty, the key string is in no rendered text,
  and `localStorage` and `sessionStorage` hold nothing.
- Failures are the fixed codes mapped to the addendum's lines. No blocking dialog;
  Remove acts at once and shows its result inline.
- Sentry check, before the section ships: read `src/instrument.ts` and the
  installed `@sentry/*` version's handling of fetch bodies (Tauri IPC rides fetch,
  so `set_ai_key`'s request body is the key) for the breadcrumb, tracing and replay
  integrations. If any default can capture a request body, add the smallest
  scrub (a `beforeBreadcrumb`/`beforeSend` or a replay `networkDetail` setting
  that excludes it), prove it with a test that feeds a sentinel through the hook,
  and report the `instrument.ts` edit as its own commit. If none can, say so with
  the file and version read.
- One specimen on the Design system page for `AiKeysSection` (the coverage guard
  names the file). `DESIGN.md` gets the section.

### Task 10: Conversation and Message (TS, copied from Vercel AI Elements)

Files: new `src/components/ui/conversation.tsx`, `src/components/ui/message.tsx`,
`THIRD-PARTY-NOTICES.md` if it lists files; tests; one specimen each on the Design
system page.

Copy from `github.com/vercel/ai-elements`, `packages/elements/src/conversation.tsx`
and `message.tsx`, at a pinned commit read from the repo today (cite the commit
URL, Apache-2.0, the date), in the header style of `src/components/ui/tool.tsx`
(origin, licence, date, what was kept and what changed). Trim to what the Agent
screen uses: `Conversation` and `ConversationContent` (a scroll region with
`role="log"` that follows new content with a small effect, no
`use-stick-to-bottom`), `ConversationEmptyState`; `Message`, `MessageContent`. No
`MessageResponse` (Streamdown), no branches, attachments, actions or toolbars.
Adapt to Hanger's tokens and type roles and import the local `cn`. Do not edit any
guard; if a guard objects, report it. No markdown or highlighter dependency.

### Task 11: The Agent screen (TS)

Files: edit `src/components/AgentPanel.tsx`, `src/hooks/useAgentRun.ts`,
`src/types/agent.ts`, `src/utils/agentClient.ts`, `src/utils/agentCopy.ts`, the
tests that read them, the Design system specimens that draw `AgentPanelView`, and
`.claude/DESIGN.md`.

- The hook asks `get_agent_setup` on mount and on a subject change (no timer),
  exposes `{ setup, run, startError, start, cancel, pickProvider }`, and keeps the
  0.9.1 behaviours (one run at a time, cancel on unmount, stale events ignored).
- States, each drawn by `AgentPanelView` and each with a specimen: no key (one line
  and a "Settings" button that switches `selectedSidebarItem`; no key field on
  this screen), ready with one provider, ready with two or more (a small provider
  picker, remembered through `set_agent_provider`), running with streamed tool
  lines, answered, cancelled, failed (the code mapped to a line), a waiting
  proposal (the existing `ProposalBand`/`Confirmation`).
- Layout: `Conversation` holds the question as a `Message` from the person, the
  `Tool` lines as they stream, then the answer as a `Message` whose blocks are
  drawn as today (text as plain text, assets, engines, proposals by id). `PromptInput`
  with Ask and Stop stays at the foot. Enter is a newline; Cmd+Enter asks.
- Remove the export-line instructions, `KEY_EXPORT_LINE`, `NO_KEY_NOTE`, the Copy
  button and the claude readiness lines. Keep the signed strings where they still
  apply; every changed or new string is from the addendum.
- Keep `data-testid="agent-answer"`. Model text never reaches `dangerouslySetInnerHTML`
  or a markup parser (a test plants `<img src=x onerror=...>` and `**bold**` and
  asserts it is text).
- Update `DESIGN.md` for the new anatomy, citing files by symbol.

### Task 12: Replace what dies (Rust and TS) and the dev mock

Files: edit `src-tauri/src/agent/run.rs`, `key.rs`, `lib.rs`, `mod.rs`; delete the
claude readiness code; edit `src/types/agent.ts`, `src/utils/agentClient.ts`,
`src/utils/agentCopy.ts` and tests, `src/__tests__/*` guards that name removed
symbols (repoint, never delete a guard; say so in the commit), `docs/ipc.md`,
`src/__tests__/brand-coverage.test.ts` (its floor reads `agent/run.rs
AGENT_ENGINES`; the symbol goes, so repoint or lower it with the change reported),
`docs/TODO.md` if an entry's premise is gone, README figures
(`~/.bun/bin/bun run src/__tests__/readmeCounts.ts`); new
`scripts/dev-mock-provider.mjs`.

- Remove `readiness`, `AgentReadiness`, `VersionCheck`, `Subscription`,
  `MIN_CLAUDE`, `version_of`, `subscription_of`, `chosen_engine`, `AGENT_ENGINES`,
  `AGENT_ENGINE_PREF`, `key_source_in_shell` and the single-provider shell reader if
  nothing calls it, the `get_agent_readiness` command, and their TS mirrors and
  tests. A stale `agent_engine` preference row is left alone (it is inert).
  Entry 56 in `docs/ipc.md` becomes a tombstone that keeps its number.
- `agentCopy.test.ts` mirrors Rust constants by reading the source: repoint it at
  the new constants (`TURN_CAP`, `TOKEN_CAP`, `RUN_TIMEOUT`, `QUESTION_CAP`).
- `scripts/dev-mock-provider.mjs`: a tiny Bun/Node HTTP server (no dependencies)
  that speaks the Anthropic wire (a model list; then a `list_engines` tool call;
  then a `submit_answer` call), used only with `HANGER_AI_MOCK_PROVIDER`.
- The screenshot steps for an isolated-HOME run are written in the final report.

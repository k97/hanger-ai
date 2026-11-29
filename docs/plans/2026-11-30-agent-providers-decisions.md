# Agent revamp with AI keys in Settings: rulings

Karthik, 2026-11-30: revamp the Agent screen, capture AI keys on the Settings
screen and not on the Agent screen, add Gemini and OpenAI keys beside Claude's,
and when any key is present use that key's models for the Agent. He asked for
no questions. These are the calls made under his standing order. Each is
reversible; the cost if wrong is stated.

## What exists today

The Agent runs `claude --bare` headless with `ANTHROPIC_API_KEY` read from the
login shell (P8). It has no subscription route (T23, round 59). The screen was
a swap of three AI Elements components into the old layout (0.9.1).

## Rulings

1. **Runner: direct HTTPS to the provider APIs, one tool-use loop in Rust.**
   Providers: Anthropic Messages, OpenAI, Gemini `generateContent`. Uses
   `reqwest`, which is already a dependency. Hanger's tools come from Hanger's
   own MCP server child (`tauri-app mcp --agent`), spoken to over stdio by a
   small MCP client. The model ends a run by calling a `submit_answer` tool
   whose arguments are checked by the existing `answer::validate`. The
   `claude --bare` path is retired for the Agent. Why: one code path for three
   providers, no CLI installs or CLI version checks, and each provider's wire
   format can be tested against a local mock server. Cost if wrong: the P8
   `claude --bare` argv and stream parser go unused; the run folder, scope,
   record, cancel and answer code stay.
2. **Keys live in the macOS Keychain**, via the `keyring` crate (Apache-2.0 or
   MIT; check at install). Service `com.rkarthik.hanger.ai-keys`, account =
   provider id. The Settings field is write-only: the webview sends a key
   inbound once, the backend stores it, and no command ever returns it. The
   webview learns only "set" or "not set". A key is never logged, never in an
   event, record, error string, IPC reply, telemetry or Sentry event, and never
   in argv. Inbound entry is the one user-directed exception to "secrets never
   cross IPC"; `invariants.md` records it. A key present in the login shell
   (`ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, `GEMINI_API_KEY` or
   `GOOGLE_API_KEY`) still works when the Keychain has none. Keychain wins.
   Cost if wrong: Keychain prompts; fall back to shell only.
3. **Which provider runs.** Providers with a key are available. One available:
   it runs. Several: a small provider picker on the Agent screen, default order
   Anthropic, OpenAI, Gemini, remembered in the `agent_provider` preference.
4. **Model choice.** After a key is saved, the backend lists that provider's
   models and Settings shows a dropdown. Default is picked by name (the small
   fast family: `haiku`, `mini` or `flash`); the person can override. Stored
   as `agent_model_<provider>`, non-secret. Model names are never hard-coded as
   the only choice. Cost if wrong: a bad default; the dropdown fixes it.
5. **Limits.** Turn cap 12 and a wall-clock cap stay. The dollar cap applies
   only where Hanger knows a price; otherwise a token cap.
6. **No subscription route** (round 59 stands). A key is required.
7. **Settings holds all key entry.** The Agent screen shows only "Add a key in
   Settings" with a button to the Settings screen when no key exists, and the
   provider picker when two or more exist.
8. **Agent screen revamp.** A chat-style page: question, streamed tool lines,
   then the answer, in Conversation, Message, Tool and Confirmation components
   copied (trimmed, origin header, licence) from Vercel AI Elements
   (Apache-2.0); PromptInput with Ask and Stop; clean empty, no-key and error
   states. No markdown renderer, no highlighter. Enter stays a newline;
   Cmd+Enter asks. Model text is never rendered as markup.
9. **Reasoning, Sources, Response and CodeBlock stay out.**

## Open items track

A second track finishes the open TODO entries that need no live sign-in from
Karthik. Entries that do (T47 Gemini sign-in, T40 and T43 engine runs,
T49 the keyed run) are reported, not attempted. After Settings can hold a key,
Karthik pastes one and the keyed run (T49) can be driven from the dev app
without anyone reading the key.

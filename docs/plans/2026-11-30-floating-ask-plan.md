# Floating Ask bar: plan

Spec: `docs/plans/2026-11-30-decisions-round-60.md` (its three questions are answered with
the Recommended option) and `docs/plans/research/2026-11-30-granola-chat-workflow.md`.
Karthik's order, 2026-11-30: put the chat box floating below every screen except Settings,
"dont worry about putting the agent in the right inspector panel", and remove Search from the
rail. No questions; decide. Branch `feat/floating-ask` from main `42529bc8`.

## Readings and rulings

Each ruling: what, why, cost if wrong.

- **R1. One bar, mounted once in the app shell**, absolutely positioned inside the element that
  wraps the main content column (the inspector is outside it, so the card never crosses the
  inspector). `width: min(100% - 16px, 43rem)`, centred, 16px up, no layout space reserved. If
  the shell has no such wrapper that excludes the inspector, the implementer reports it and
  picks the nearest one. Cost if wrong: one wrapper moves.
- **R2. Hidden on `settings` and `design`; collapsed on every change of `selectedSidebarItem`.**
  A live run keeps running (the bar is mounted once, so navigation does not unmount it).
  Cost if wrong: one predicate.
- **R3. A thread is a list of runs.** The backend assembles the earlier turns from run folders
  by `thread_id`; the webview never sends turn text, so it cannot forge history.
- **R4. Persistence without a migration.** `RunRecord` gains two `#[serde(default)]` fields,
  `thread_id: Option<String>` and `title: Option<String>` (the question's first 60 characters,
  one line). The run folder gains `turn.json` (0600, written like `record.json`): the question,
  the tool names, the validated answer blocks and the outcome. `record.json` still holds no
  question or answer, only the hash plus the title; `turn.json` is the first place question text
  is kept on disk, which changes a documented property (`run.rs` module doc and the
  `RunRecord` doc say "no question, answer"). Both are updated, along with `docs/ipc.md` entry 57
  (which says the question is kept only as a SHA-256; it also gains the thread argument) and any
  `DESIGN.md` or copy sentence that says a question is not kept; the report names the change.
  Risk: a secret pasted into a question stays in that file; it is local, owner-only, and never
  leaves except to the provider the person picked. Cost if wrong: delete `turn.json` writing
  and history reopens as titles only.
- **R3a. The webview mints the thread id** (`crypto.randomUUID()` on the first send of a
  thread) and sends it with every question; the backend accepts any well-formed uuid, and one
  with no runs yet simply starts that thread. `prepare` reads only the folders whose
  `record.json` names that thread. Listing and replay read `record.json` alone for the 300 most
  recently modified run folders (the folder set has no retention; this bounds the walk), and
  `turn.json` only for the thread asked about.
- **R5. Replay.** The backend replays at most the last 6 earlier turns of the thread and at
  most 12,000 characters of replayed text in total, dropping the oldest first; one answer is
  cut at 2,000 characters. A replayed turn is the question and the answer's text blocks joined
  by blank lines (asset, engine and proposal blocks are dropped). A turn with no answer
  (cancelled, failed) is skipped whole. Each turn is two entries in the provider's own shape
  (user text, then assistant text), added by a new `Wire` method `push_assistant_text`.
  The subject line still goes only on the new question.
- **R6. History list: the 30 newest threads that have a title**, newest first, name and start
  time only. Runs from before this branch have no title and are not listed. Selecting a thread
  loads its turns for display (`get_agent_thread`) and the next question continues it.
- **R7. Subject.** Computed in `App` at send time: a selected annotated asset gives
  `asset`, otherwise Global with an engine picked gives `engine`, otherwise `machine`. The hook
  reads the subject when a run starts and no longer cancels a run when the subject changes (a
  row click mid-answer must not kill it); the bar names what the question is about in the
  card's header line.
- **R8. Enter sends, Shift+Enter is a newline, ⌘Enter sends, IME composition is ignored.**
  This supersedes round 59's "Enter stays a newline" for the bar only. Enter while a run is
  live does nothing (Stop is the button). One run at a time stays. A chip click sends at once.
- **R9. ⌘J toggles; ⌘N opens the bar and starts a new thread (while a run is live it only opens the bar and clears nothing); Esc and a click outside
  collapse.** The implementer greps `src/` and the Tauri menu in `lib.rs` for ⌘J and ⌘N first;
  a collision is reported, not worked around silently.
- **R10. The model picker is the provider picker**: providers with a key (`get_agent_setup`),
  default the first by Anthropic, OpenAI, Gemini order, persisted by the existing
  `set_agent_provider` (`agent_provider` preference). One keyed provider shows as plain text.
  No key at all: the card says so with a button to Settings and the field is disabled.
- **R11. Suggestions are static question strings in `src/utils/askSuggestions.ts`**, chosen by
  screen and selection, at most five, no counts. Chips whose subject cannot run are not offered
  (an asset chip needs an annotated asset; `agentAnnotated` already answers that).
- **R12. The palette's "Ask about {name}" and "Ask about my machine" stay, retargeted** to
  select the asset (existing route) and then open the bar focused. ⌘K and its route stay;
  only the rail's Search button goes.
- **R13. The Agent screen, its rail entry, its inspector tab, `AgentTabPanel`, the `agent`
  telemetry screen name and the dead tests go.** The telemetry allowlist `SCREENS` drops
  `"agent"` (11 to 10) and `docs/telemetry.md` follows. An old stored
  `selected_sidebar_item = "agent"` must fall back to a screen that exists (test).
- **R14. Scroll behaviour**: the card's list scrolls so the new user message sits at the top
  after a send; a scroll-to-bottom pill shows when more than 20px sit below the view and hides
  otherwise. Extend the existing trimmed `Conversation` copy (header lists the change) rather
  than adding a dependency; `@shadcn/react` MessageScroller is used by group ticks and is not
  needed here.
- **R15. No new dependency.** Motion: CSS transitions on opacity and transform only, off under
  `prefers-reduced-motion`.
- **R16. The dev mock** (`scripts/dev-mock-provider.mjs`) learns two things so the screenshot
  steps can show them: its answer says how many earlier turns it saw ("This is a mock answer.
  Earlier turns seen: N."), and a first message mentioning "propose" makes it call a write
  proposal tool if the agent-mode server offers one (otherwise reported: no proposal frame).

## Global constraints

Tokens only; type roles (`src/components/typeRoles.ts`); no blocking dialogs; counts only from
the backend; model text only as text nodes; the bar never touches a key; store schema and
`user_version` unchanged (any migration need: stop and report); no new dependency; the three
adapter files are touched only for `push_assistant_text` and their tests. Guards that read a
removed symbol are repointed and each repoint is reported; none is weakened. Each part is its
own commits, red first for behaviour. Commit by explicit path, in a call of its own, without
`-n` anywhere in the call. Gates, each in its own call from the worktree: `npx vitest run`;
`cargo test` in `src-tauri/`; `bunx tsc --noEmit`; both gitleaks commands.

## Tasks

Each task is one implementer, then one scoped review. Verify column is what the reviewer runs.

| # | Task | Verify |
|---|---|---|
| 1 | **Backend memory.** `RunRecord` fields; `turn.json`; `prepare(.., thread_id)` validates the id's shape (uuid) and loads replay; `drive` takes `prior: &[PriorTurn]`; `Wire::push_assistant_text` and the three adapters; commands `start_agent_run(subject, question, thread_id, on_event)`, `list_agent_threads`, `get_agent_thread`; `docs/ipc.md` entries appended after 66; mock script change (R16). | `cargo test`: a failing test per behaviour first. Per provider, a mock-server test that the second request carries the earlier question and answer in that provider's shape and no tool results from earlier runs; a cap test (7 turns send 6; 13,000 characters drop the oldest); a thread listing test (newest first, untitled skipped, 30 cap); a bad `thread_id` is refused; `ai_key_leak_tests` still green and extended to `turn.json`; no `.sql`, `user_version` untouched (`store_migration_tests`). |
| 2 | **Data layer in the webview.** `types/agent.ts` (thread types, parsers), `utils/agentClient.ts` (thread ids on start, list, get), `hooks/useAgentRun` reworked into a thread hook (turns, `newThread`, `openThread`, subject read at start, no cancel on subject change; cancel on unmount stays). | vitest: reducer and hook tests red first; a subject change mid-run does not cancel; `newThread` while live is refused; parsers drop a malformed thread reply. |
| 3 | **Suggestions.** `utils/askSuggestions.ts` and its copy constants in `utils/agentCopy.ts`. | vitest: per screen and selection tables (machine, needs review, asset, annotated-less asset, engine, repo), max five, no duplicates, no chip for an unannotated asset. |
| 4 | **The bar's view.** First moves what `AgentPanel.tsx` holds that the bar needs (`AssetRef`, `AgentPanelHost`, `setupState`, `startErrorLine`, `outcomeLine`, `Reference`) to files the bar imports, so Task 6 can delete `AgentPanel` without losing them. `AskBar.tsx` (idle, focused with chips, expanded card, streaming, empty, no-key, error), history and provider menus on the existing `ui/dropdown-menu`, `Conversation` pin-and-pill, header line, `ProposalBand` inside the card, Enter handling, Esc and click-away. A pure view plus a wired export, like `AgentPanelView`. | vitest on the view: states, keys (Enter, Shift+Enter, ⌘Enter, composing, Esc), chip click sends, Send to Stop, no-key button, `aria` roles; a class-contract test for the placement (`absolute`, `bottom-4`, `left-1/2`, `w-[min(...)]`) with a comment that happy-dom lays nothing out. |
| 5 | **Shell wiring.** Mount in `App.tsx`; hide rule (R2); collapse on navigation; ⌘J and ⌘N; subject (R7); palette routes (R12); settings route. | vitest: `agent_open_settings`-style tests repointed; hide on settings and design, shown on global, repo and review; ⌘J toggles; ⌘N starts a thread; stored `agent` item falls back. |
| 6 | **Removals.** Rail Search button; inspector Agent tab, `AgentTabPanel` and the `agentHost` plumbing in `Flyout`, `AssetDetail` and `McpServerDetail`; `AgentPanelView` in `DesignSystemPane.tsx` and `designSystemFixtures.ts` (Task 7 supplies the bar's specimens); the hard-coded "eleven" in `telemetry.rs`, `screenName.ts`, `docs/telemetry.md` and `telemetry_session_tests.rs`, each a forced guard edit committed and reported separately; Agent screen, `SHEET_SCREENS` entry, rail entry; `AgentPanel` and its tests; `screenName`; Rust `SCREENS`; `docs/telemetry.md`; `DESIGN.md`. | vitest, `cargo test`, `tsc`; every guard that failed is listed with its repoint; `grep -rn "AgentTabPanel\|agent_rail_route\|\"agent\"" src src-tauri` shows only intended hits. |
| 7 | **Design system and docs.** A specimen for each new component file (the guard `design-system-coverage` fails otherwise), `DESIGN.md` paragraphs, `docs/ipc.md`, README figures regenerated (`bun run src/__tests__/readmeCounts.ts`). | `design-system-coverage` and `readme-sync` green; a planted component without a specimen still fails. |
| 8 | **Strings.** Every new or changed string is in `/Users/karthik/Work/Labs/hanger-ai/docs/plans/2026-11-28-naming-round.md` (main checkout, by explicit path) as an addendum with rulings, after `/humanizer`. Includes the AI keys sentence A10, which must now also name earlier turns of the chat. | grep each new constant's text against the addendum. |
| 9 | **Merge and gates.** Merge `main` into the branch, regenerate README figures, keep main's `ipc.md` numbers; four gates; `stage-gate --dev`. | the four gate outputs verbatim; the dev report. |

## Screenshot steps (returned at the end, not run)

Isolated `HOME`, the mock provider and the mock script, as in
`docs/plans/2026-11-30-agent-providers-screenshots.md`, extended with: the bar on Global, a
repository and Needs review; absent on Settings and Design system; idle, focused, expanded,
a proposal, a refusal, no key, scroll-to-bottom, the keys, both themes, 1024px and 1500px, a
follow-up thread. The app is never started by this branch's work.

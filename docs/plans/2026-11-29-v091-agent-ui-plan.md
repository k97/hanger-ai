# 0.9.1 Agent screen: real library components (plan)

Branch `feat/0.9.1-agent-ui`, cut from main at `3ead1656`. Karthik, 2026-11-29: build the Agent screen from
library components, "rather than building ground up", spending the fewest tokens and bytes.

## Direction history (so the next reader is not misled)

1. First brief: build Hanger-native components modelled on shadcn.io/ai. Superseded.
2. Then: use real library components, new dependencies allowed if earned. Superseded in part.
3. Now (binding): **lean**. Copy the real files wholesale, edit only what the guards force, keep
   `AgentPanel`'s logic, hooks and strings, add no heavy dependency.

## Sources checked (2026-11-29)

| Source | Licence | Account needed | Verdict |
|---|---|---|---|
| Vercel AI Elements, `github.com/vercel/ai-elements`, `packages/elements/src/*.tsx`, commit `ca8be600bfd01b3131f9bf6134b51602a71f4374` (docs: elements.ai-sdk.dev) | Apache-2.0 (read from the repo's `LICENSE`) | No: public repo, copy-paste source | **Chosen.** Components take plain props; `ai` appears only as types (`UIMessage`, `ToolUIPart`, `ChatStatus`). |
| Official shadcn/ui registry (ui.shadcn.com) | MIT | No | Has no chat-shaped components. Hanger already has its `components.json` and Base UI wrappers in `src/components/ui/`; nothing to add here. |
| `@shadcn/react` Message Scroller (already installed, 0.3.1) | MIT | n/a | Not used: the screen shows one run's one answer, not a thread (see Skipped). |
| shadcn.io/ai | Free components' source and licence are behind a sign-in; the page says "free for personal and commercial projects" and links /license | **Yes** | **Not used.** Nothing was signed in to; no CLI was run against it. |

The shadcn CLI is not run either: AI Elements' registry items would install `ai`, `streamdown`,
`shiki` and the rest of the package's dependency list. The files are fetched from the public repo
instead and trimmed by hand. Same source, none of the weight.

## What goes on the screen (as amended by the plan gate)

The upstream files cannot be installed whole: `prompt-input.tsx` is 1,463 lines and imports eight
wrappers Hanger lacks plus `nanoid`; `tool.tsx` imports CodeBlock (shiki); `message.tsx` imports Streamdown.
So each is a **trimmed copy**: the same component names, anatomy, data attributes and class structure,
cut to the parts the screen draws. What is kept per file is stated here; the header of each file repeats it.

| Part | Component kept | Dropped from the original | Lands as |
|---|---|---|---|
| Question box, Ask/Cancel | `PromptInput` (a `<form>` calling `onSubmit(event)`; no provider, no attachments, no drag-drop), `PromptInputBody`, `PromptInputTextarea`, `PromptInputFooter`, `PromptInputSubmit` (type stays `submit`, per the library's own note) | attachments, provider, model menu, speech, command palette, `nanoid`, the Enter-submits key handler, the default placeholder | `src/components/ui/prompt-input.tsx` |
| Streamed tool lines | `Tool` (the row container), `ToolHeader` (icon + title) | the `Badge` and its `statusLabels`, `Collapsible`, `ToolContent`/`ToolInput`/`ToolOutput`, CodeBlock | `src/components/ui/tool.tsx` |
| Proposal confirmation | `Confirmation` (rendered as a plain group, not `role="alert"`), `ConfirmationTitle`, `ConfirmationRequest`, `ConfirmationActions`, `ConfirmationAction` | `Alert`/`Button` (replaced by the mini-button tier), `ConfirmationAccepted`/`Rejected`, the `ai` state type | `src/components/ui/confirmation.tsx`, used by `ProposalBand` |

**Message is dropped** (gate finding 6): without `UIMessage` branching, `Message`/`MessageContent` are two
`div`s; copying Apache files for them earns nothing. The answer keeps `data-testid="agent-answer"` and its
`flex flex-col` stack.

**Skipped, with the reason.**
- `Conversation` and Message Scroller: one run has one answer; a scroller earns its place when there is
  a thread. `Conversation` also adds `use-stick-to-bottom`.
- `MessageResponse` (Streamdown), `CodeBlock` (shiki), `Reasoning`, `Sources`, `Loader`, `Message`: model text
  is never parsed or rendered as markup, and each is bytes and dependencies for nothing on this screen.

### Rulings taken under the standing order (Karthik can reverse any)

1. A trimmed extract counts as the library component: same names and anatomy, upstream source, Apache-2.0
   header. It is not an install, and the return says so.
2. **Enter stays a newline.** The library's Enter-submits handler is not copied: AgentPanel's behaviour is
   binding, and a keystroke that starts a billable run (`QUESTION_CAP`, `MAX_BUDGET`) is a behaviour change
   nobody asked for. Adopting it later is one handler in `PromptInputTextarea`.
3. **Tool lines are static.** `toolCalls` is a list of names with no completion state, so `ToolHeader` takes
   no `state`, draws no badge and no status words (they would be new strings), and is not a button, so
   nothing new becomes a tab stop inside the live region.
4. **Confirmation mapping.** `ProposalBand` keeps its `ul`/`li` (its test reads `li`). Inside each `li`:
   `Confirmation` is the card (on the existing `ListCard` plane), `ConfirmationTitle` holds `askLine(p)`,
   `ConfirmationRequest` holds `change.line` and the mono `pre` of `change.code`, `ConfirmationActions` holds
   two `ConfirmationAction`s with the labels and `disabled={busy}` the band has today. Its `approval`
   prop is `{ id: p.id }` and its state is `"approval-requested"` (upstream returns null without `approval`).
   Upstream's `h-8 px-3 text-sm` becomes `miniBtnClass`.
5. **The submit/Cancel state machine** (one `onSubmit` on the form, no `onClick` on the button): live and
   running and not already cancelling: Cancel; live otherwise: nothing; not live: Ask only when `ready`
   (so a form submit is blocked exactly where today's disabled button was, incl. spent and readiness-failed).
   The button keeps today's `disabled` / `aria-disabled` split, so focus stays on it through Ask, Cancel
   and the finish. The textarea stays the host's controlled field (`value`/`onChange` via `onQuestion`),
   keeps `rows={3}`, `resize-y`, no `maxLength`, and takes its placeholder from `copy.AGENT_QUESTION_PLACEHOLDER`.
6. **Licence.** Each file keeps "Copyright 2023 Vercel, Inc.", the origin URL at the commit above,
   Apache-2.0, the copy date and a change list (Apache-2.0 section 4(a)-(c)). `THIRD-PARTY-NOTICES.md`
   gains an AI Elements entry with the licence text; no NOTICE file exists upstream.

## Task 2: four readiness defects (the installed-app diagnosis, 2026-11-29), red first

The diagnosis found no Finder-only defect; with the Finder environment readiness gives the subscription line.
Whether to add a subscription route is Karthik's and is not built here. The four defects are:

1. **Pending is blank.** While readiness is being asked, the status area is empty and Ask is disabled with
   nothing saying why. Add a pending line (new string, humanized, decided under the standing order, recorded in
   a naming-round addendum in the MAIN checkout `docs/plans/2026-11-28-naming-round.md`, by explicit path).
2. **A store that won't open reads as "Pick an engine".** `chosen_engine`'s `.ok()?` (`agent/run.rs`) turns a
   store error into "no engine". It must surface as "couldn't read its settings", with Check again.
3. **A timeout reads as a fact.** `version_of` timing out reads "too old"; `subscription_of` timing out reads
   "no key". `version` and `subscription` become three-valued in `AgentReadiness` (known, no, couldn't check);
   a timeout draws "couldn't check" plus Check again. `docs/ipc.md` (section 56) and `src/types/agent.ts`
   (parse at the boundary, narrow to what the backend emits) move with it.
4. **Pins, each failing first:** a fake `claude` that sleeps past `COMMAND_TIMEOUT` (version and auth
   variants), and the store-unreadable case, in `src-tauri/tests/agent_run_tests.rs`; frontend tests for the
   pending line and the "couldn't check" draws. The Design system specimens gain the new states.

Strings: none of the signed strings change. New strings are only the pending line, the settings line and
the two "couldn't check" lines (or one shared line), all in `agentCopy.ts` with a "New" comment.

## Verification

- Existing `AgentPanel.test.tsx`, `ProposalBand` and design-system tests stay green and unedited.
- Red first: one new test file, `src/components/ui/aiElements.test.tsx`, written before the files exist:
  a form submit calls `onSubmit` and a disabled submit button does not; `ToolHeader` shows its title and is
  not a button; the confirmation shows its request and both actions and fires them, and draws nothing
  without `approval`. (The model-text-stays-literal pin is `AgentPanel.test.tsx`'s existing answer test.)
- One specimen per new file on the Design system page (`design-system-coverage.test.ts`): three entries.
- `DESIGN.md`: the `AgentPanel` and `ProposalBand` paragraphs move with the markup; one paragraph for
  the four copied primitives, citing origin and licence. `THIRD-PARTY-NOTICES.md` gains the Apache-2.0 entry. README figures regenerated (new test files).
- Gates, once at the end and again only after fixes, each in its own call from the worktree:
  `npx vitest run`; `cargo test` from `src-tauri/`; `bunx tsc --noEmit`; both gitleaks commands.
- Review: one task review over the whole diff, then `stage-gate --dev` by a fresh reviewer.
- happy-dom cannot prove layout. Widths (384px, 640px), wrapping, the submit button's place in the
  footer, the tool lines, the confirmation card on both the Agent panel and Global's shared approval band,
  and both themes go to the screenshot stage, which stops for Karthik.

## Not in this branch

Rail, Settings, `CategoryFilterCards`, `App.tsx` routing (the nav track). A subscription route for the agent (Karthik's call). Merge and push are Karthik's.

# Granola's floating chat: how it works, and what maps to Hanger's Agent

Researched 2026-11-30. Read-only. Nothing was committed.

## Sources and how each claim is tagged

Every item below carries one tag.

- **[code]** read from the installed app's own renderer bundle. Granola 7.867.0 (`CFBundleShortVersionString` and `CFBundleVersion` both 7.867.0, `/Applications/Granola.app`). The code is `dist-app/assets/primary-C6KQeftm.js` and `index-DlVNBLA6.css`, extracted from `app.asar` into a throwaway scratch folder outside the repo. Names such as `Ekn`, `K$`, `d$` are minified and change every build, so treat them as pointers for this version only.
- **[docs]** read from a public page on 2026-11-30 (URLs below).
- **[shot]** seen in Karthik's two screenshots (`images/5.png`, `images/6.png`).
- **[inferred]** my reading, not stated by any source.

Public pages fetched on 2026-11-30:

- https://www.granola.ai/chat
- https://docs.granola.ai/help-center/getting-more-from-your-notes/chatting-with-your-meetings
- https://docs.granola.ai/help-center/getting-more-from-your-notes/recipes
- https://docs.granola.ai/help-center/getting-more-from-your-notes/understanding-model-selection-in-granola-chat.md
- https://www.granola.ai/blog/say-hello-to-recipes (published 2025-09-30)
- https://help.granola.ai/article/chatting-with-your-meetings-ask-granola (301 to docs.granola.ai/article/..., not followed)

Not touched, by instruction: Granola's user data, caches, databases, logs, tokens, keychain, or any note, meeting or transcript. The app was not run, screenshotted or signed in to. The one place the bundle holds anything content-like is a decorative string of recipe names in a marketing explainer; no user content was read.

What the public pages do not say: the web page says nothing about the bar's placement, expand behaviour, shortcuts, history, new chat or voice. The help article says nothing about expand, new chat, voice, shortcuts or navigation. Those all come from the code.

## 1. What it is, in one paragraph

One floating surface per screen. At rest it is a single input bar pinned near the bottom of the screen's pane. Focusing it opens a card that sits directly on top of the bar and grows upward: first a row of suggestion chips (recipes), then, once there is a conversation, a header, a scrolling message list and the same bar as the card's footer. It overlays the content and reserves no space. It is not a sidebar; Granola has a separate docked sidebar chat for that, built from the same composer [code].

## 2. Anatomy

### Collapsed, no focus ("idle")

```
                       (note content scrolls underneath)
        +------------------------------------------------+
        |  Ask anything                                  |   56px tall pill, hairline ring
        +------------------------------------------------+
              Granola uses AI and can make mistakes.        11px, links to the privacy policy
```

- Only the bar. The model selector, attach and mic are hidden while idle: the controls render only when state is not `idle` or a dictation is running [code: `d$`, `ze=S!==\`idle\`||Re`].
- Idle bar: `rounded-[28px]`, surface-elevated fill, `ring-0.5` hairline, `border-transparent` [code: `U$`, `d$`].
- The disclosure line sits below the bar, 11px tertiary ink, and is a button that opens the privacy policy anchor `#ai-generated-content`. It renders only behind a feature flag I could not resolve (`Ka`) and its visibility is a store value (`aiDisclosureVisible`) [code: `K$`, `UB`]. Both screenshots show it [shot].

### Focused, no messages (screenshot 5)

```
   +---------------------------------------------------------------+
   | (history)  [/] Write follow up email  [/] List my todos  ...  |  chips row, inside the card
   |                                         [::] All recipes       |
   | +-----------------------------------------------------------+ |
   | | Ask anything                    Auto v   (clip)   (mic)   | |  focused: green rim
   | +-----------------------------------------------------------+ |
   +---------------------------------------------------------------+
            Granola uses AI and can make mistakes.
```

- The chips row is part of the card: `px-4 pt-[7px] pb-[3px]`, then the bar [code: `VSn` inline variant, `Ekn`]. The card is as tall as its content, so it is a thin strip above the bar [shot].
- Focus ring on the bar: `border-accent ring-3 ring-oats-green-400/20` (dark: `border-oats-green-400`) [code]. Screenshots show the olive rim [shot].
- Chips: up to five, ghost small buttons, label `max-w-[300px] truncate`, a slash-in-a-box icon for a recipe and a grid icon for "All recipes" [code: `H$`, `HSn`, `VSn`]. Chips that do not fully fit are hidden left to right with an IntersectionObserver, in order, so the row never wraps or truncates mid-chip [code: `HSn`]. "All recipes" is pinned at the right end and is always shown [code].
- The history icon leads the chips row only when there are no messages and at least one saved thread exists; it animates its width and opacity in and out over 0.2s easeOut [code].

### Expanded (screenshot 6)

```
   +---------------------------------------------------------------+
   | (history v)                                  (new chat) (max) |  header, 48px, px-3
   |                                                               |
   |                           +-------------------------------+   |
   |                           | what were the markets disc... |   |  user bubble, right, ml-6
   |                           +-------------------------------+   |
   | The meeting discussed these markets and customer segments:    |  answer: no bubble, full width
   |  * **Australia's corporate ...**, compared with ...           |
   |  * **AI consulting ...:** outreach to ...                     |
   |  * ...                                  [ down-arrow pill ]   |  scroll-to-bottom
   | +-----------------------------------------------------------+ |
   | | Ask anything                    Auto v   (clip)   (mic)   | |
   | +-----------------------------------------------------------+ |
   +---------------------------------------------------------------+
```

Elements, outermost first [code unless marked]:

| Element | Detail |
| --- | --- |
| Panel host (`ACn`) | `absolute left-1/2 bottom-4 z-floating-chat w-full min-w-60 px-2 origin-bottom`, `max-width: min(100cqw - 16px, 43rem)`, `translateX(-50%)`, `max-h-[calc(100%-4px)]`, `anchor-name: --floating-chat`. With the disclosure flag on, `bottom-0` and the disclosure line takes the last 16px. Spring transition, duration 0.2. |
| Card surface (`K$`) | One shape for card and bar: outer `rounded-[32px]` with `bg-surface-elevated shadow-bottom-bar ring-0.5 ring-hairline`; the bar inside has `p-1` and its own `rounded-[28px]` (32 minus the 4px pad). The surface fades 0 to 1 and scales 0.98 to 1. |
| Resize handle | A `h-4 w-48` strip centred on the card's top edge, `cursor-ns-resize`, with a `h-1` bar that is invisible until hover (50% on card hover, 100% on handle hover). Dragging resizes the card; height persists under the key `floating-chat-height`. Default 400px, minimum 160px, maximum "to the top of the panel's offset parent minus 4px". Not offered when the card is content-sized. |
| Header (`B$` in `XQ`) | `h-12`, `px-3`, `border-b`. Border is transparent until the list has scrolled, then hairline. Left: history button (clock icon plus chevron), label "Recent chats", disabled when there are no threads. Right: "New chat" (tooltip "New chat" plus the modifier-N hint) and "Maximize" (tooltip "Maximize") which only appears when a saved thread is selected. |
| History dropdown (`z$`) | Threads grouped Pinned, Today, then yesterday and weekly buckets ("last week", "last 2 weeks", "last 3 weeks", "last month"), then one group per month. Per row: select, rename, pin (capped), delete. Empty state "No chats yet", plus a "New chat" item. The list is filtered to threads whose `grouping_key` equals this screen's chat session, so history is per context, not global [code: `kq`]. The help page adds: "hover over it in your chat history and click the trash icon"; history is private to you [docs]. |
| Message list (`PSn`) | Scroll container `overflow-y-auto [overflow-anchor:none]`, content `px-4 pt-8 pb-12` (floating; `px-6 @lg:px-8` in the sidebar variant), `gap-0`. Virtualised, with the last user message and streamed items kept mounted. Scroll position is saved per thread. |
| User message | Right-aligned (`self-end ml-6 w-fit max-w-full`) in a faint-highlight bubble. Long text clamps to `max-h-[6lh]` with a bottom fade mask. Hover reveals Resend, Save as recipe, Copy text, Edit (`absolute right-0 bottom-0`, `opacity-0` to `100`). A message that ran a recipe renders as a "View recipe" chip instead of the prompt text. |
| Assistant message | No bubble, full width, markdown with bold lead-ins and bullets [shot]. Rendered by `wZ`, which takes tool-call outputs, citations, feedback buttons ("Send positive feedback", "Send negative feedback", "Copy as image") and an inline approval callback (`onRespondToToolApproval`). A "Thought for Xs" disclosure appears for models that reason [docs]. |
| Bottom fade | `h-12` gradient from transparent to the surface colour at the foot of the list while the list is scrollable [code: `rSn`]; visible in screenshot 6 [shot]. |
| Scroll-to-bottom | `absolute bottom-4 left-1/2 z-20`, `h-8 w-12` pill, `rounded-full`, `bg-white/80` (dark `bg-oats-neutral-700/50`), `backdrop-blur-lg`, `ring-0.5` hairline, down-arrow icon, label "Scroll to bottom". Fades and rises 8px over 0.1s [code: `iSn`]. |
| Error banner (`R$`) | In the card above the bar. Red tint, message clamped to two lines, an info icon with tooltip "Try starting a new chat or switching to a different model", and two buttons: "Retry" and "Start new chat" [code]. |
| Edit strip | When editing a past message: "Everything after the edited message will be overwritten" with a close button, above the input [code]. |
| Bar (`d$`) | Rich-text editor (TipTap), `min-h-14` (56px), `rounded-[28px]`. Controls, right side, in order: inline suggestion button (hidden on narrow widths and while focused), model selector, attach (paperclip), then mic or send. |
| Model selector (`V_n`) | Ghost small button showing the chosen model's label, "Auto" by default, with a chevron; tooltip "Select AI model". Menu is `w-58` and lists models grouped by provider, each with a provider glyph, label and an optional NEW badge; some rows carry an info tooltip. A workspace can pin the model: the button is disabled and the tooltip reads "Model set by your workspace". On Basic the menu holds Auto only plus an "Access all models / Upgrade" row; Business and Enterprise have no Auto and preselect a default [docs, code]. The choice is stored separately for single-note chats and multi-note chats [code]. |
| Attach | Paperclip. Files can also be dragged onto the card (a drop overlay appears) or pasted; pasted text over 5,000 characters becomes a `.txt` attachment [code]. Not available on iOS or Android [docs]. |
| Mic (`iB`) | Dictation. While recording the bar swaps to a waveform with a timer, a "Cancel dictation" button (hint Esc) and a "Send dictation" button (hint Enter); a spinner shows while the transcript is processed. The mic's tooltip reads "Ask anything" with the hint shift-cmd-T [code]. The transcript is appended to the editor text [code: `onDictationTranscriptReceived`]. |
| Send / Stop (`o$`) | 32px round button. The mic shows while the editor is empty; with text it becomes Send (accent fill, tooltip "Send" with the enter hint). While a reply streams it becomes Stop (soft fill, square icon). Icons cross-fade over 0.1s. |

## 3. States

| State | What changes |
| --- | --- |
| Idle | Bar only. Placeholder "Ask anything". Model, attach and mic hidden. Hairline ring [code]. |
| Focused, empty | Card with chips row above the bar. Green rim. Model, attach, mic shown. State value `chat` [code, shot]. |
| Expanded | Header plus list plus bar. Chips hide while the scroll-to-bottom button or the bottom fade shows (`group-has-data-overlay-content:invisible`) and during streaming [code]. |
| Streaming | Chips unmount. Send becomes Stop. Enter while streaming stops the reply instead of sending (the send handler is `streaming ? stop() : send()`) [code]. An idle bar shows the placeholder "Replying...". |
| Empty (no context) | If the screen has no chat context or no documents the whole component returns `null`. A disabled bar reads "Transcribe a meeting to start asking questions" [code]. |
| Error | Error banner inside the card; the conversation stays [code]. |
| Menus | `/` opens the recipes menu in place of the card's content; `@` opens a note-mention menu [code]. |
| Editing | The edit strip above the bar [code]. |
| Dictating | Waveform replaces the text field [code]. |
| Dragging a file | Full-card drop overlay at `z-chrome-overlay`; placeholder "Drag & drop note(s)" [code]. |
| Selected text | Placeholder "Chat with selected text" [code]; help page says you highlight a passage before opening chat [docs]. |
| Other placeholders | With messages and idle: "Continue chat". In a folder: "Ask about folder"; in a filtered view: "Ask about notes in this view" [code]. |

Placeholders also include a random pool ("What did we talk about yesterday?", "Summarize my meetings this week", ...) used for an inline suggestion that Tab accepts on an empty editor [code: `gvn`, `Nvn`]. The state machine itself has three values: `idle`, `chat`, `transcript` (the last is Granola's transcript panel and has no Hanger analogue) [code].

## 4. Interactions and keys

All [code] unless marked.

| Input | Effect |
| --- | --- |
| Click the bar | Moves to `chat` and focuses the editor. A click on anything inside the bar that is not a control also focuses it. |
| Mod+J | Toggle. Idle: open and focus. Open and focused: collapse and blur. Open but unfocused: focus. If a menu is open, it closes the menu first. |
| Mod+N | Open the bar if closed, start a new chat, focus. Ignored when the full-page chat is open. |
| Esc | If a menu is open, the menu handles it first. Otherwise collapse to idle and blur (consumes the event). Also cancels dictation. |
| Click outside | A transparent full-window backdrop (`fixed inset-0 z-20`) closes the card on mousedown. Wheel events on the backdrop are forwarded to the scrollable element underneath, so the page keeps scrolling while the card is open. |
| Enter | Send (default). Setting `chatEnterBehavior` switches it. |
| Shift+Enter | New line (default). |
| Mod+Enter | Always sends. |
| Setting "newline" | Enter is a new line; Shift+Enter and Mod+Enter send. The send tooltip shows the enter glyph or the cmd-enter glyph to match. |
| Tab (empty editor) | Fill the inline suggestion. |
| `/` at line start | Recipes menu. Arrow Up/Down or Ctrl+P/N move, Enter or Tab selects (not Shift+Enter). Typing filters. |
| `@` | Mention a note. Same keys. |
| Chip click | Sends that recipe immediately as a new chat turn; it does not just fill the bar [code: `Ze`]. Hovering a chip shows a 26rem card with the recipe's description or instructions. |
| "All recipes" | Puts `/` in the editor and focuses it, which opens the recipes menu [code]. |
| Maximize | Navigates to the full-page chat at `/chat?thread_id=...` (or `preserve_context=1` when there is no thread) [code: `Zxn`]. |
| Shift-Cmd-T | Shown as the mic tooltip hint; I did not trace the binding [code: tooltip only]. |

Recipes menu (`t$`): "Recipes" header; sections Recent, My recipes, All recipes (Recent is dropped once you type a search); glass surface `rounded-[20px] border bg-white/60 backdrop-blur-xl`. Picking one inserts a recipe token into the editor; sending transmits the recipe id and shows a "View recipe" chip in the thread [code].

## 5. Motion [code]

- Card height: spring, duration 0.2, bounce 0.2 opening and 0 closing. Resize drag disables animation.
- Card surface: opacity 0 to 1, scale 0.98 to 1.
- Panel host: spring, duration 0.2.
- Scroll-to-bottom: opacity and translateY 8 to 0, 0.1s.
- Send/Stop/mic swap: 0.1s fade.
- Leading history button: width and opacity, 0.2s easeOut.
- Pinned slot at the foot of the list (used for the usage-limit message): slides up from 100%, spring stiffness 300, damping 30.
- Brief chip: `chip-enter` 400ms, scale 0.95 to 1, then a text gradient slide. (Granola-specific; ignore.)
- Border and ring colour changes use `transition-colors`.
- After you send: the list scrolls so your new message sits at the top (16px offset), with a spacer under it sized to leave room for the reply. Smooth when within two viewports, instant otherwise. On first mount the list jumps to the bottom instantly unless a saved position exists.
- The button to jump to the bottom appears when more than 20px of content is below the view; a saved scroll position is kept when the reader is more than 70px from the end.

## 6. Placement rules

- **Mounted by each screen, not by the shell.** The component (`Q1` wrapping `Ekn`) is rendered as a sibling after the scroll area inside the page's own container on the home list, a folder, a company, a person, search results and a note [code: ten call sites, eight without a note id and two for a note]. So it floats over that screen's pane, not the window, and it is absent from screens that do not mount it. I did not enumerate which screens omit it; Settings and the Recipes view are [inferred] to.
- **Centred in the pane**, fixed maximum width 43rem (688px), shrinking to the container minus 16px, never below 240px [code]. At the screenshot's scale the card is about 680 css px inside a window about 1,200 px wide, much wider than the note column [shot, measured, inferred from 2x capture].
- **Bottom offset 16px** (0 when the disclosure line is on) [code].
- **It overlays content and reserves no space.** The page text runs under the bar; the bar's own fill and the bottom fade hide it [shot]. I did not find bottom padding added to the page, so the last lines of a long note sit under the bar until scrolled [inferred].
- **Stacking.** `z-floating-chat` is 20, the same value as `z-toolbar` (20); `chrome-overlay` 25, sidebar 40, menu portal 200 [code: CSS custom properties]. The click-away backdrop is also z-20 [code].
- **Docked alternative.** The same composer also runs as a docked right sidebar (`isInSidebar`, anchor `--multi-chat-sidebar`) with the same chips [code]. Granola has no inspector, so there is no precedent for a floating card over a detail pane. [inferred]
- **Navigation.** Unmounting runs `setFloatingChatState('idle')`, so moving to another screen collapses the card. The conversation is not lost: threads are keyed by the screen's chat session and reappear in that screen's history [code: `Ekn` cleanup effect, `kq`]. The card also yields to the full-page chat: when that is open, a non-note screen forces the floating state to idle [code].
- **Scope follows the screen.** Home searches all notes, a note searches that note, a folder searches that folder, and you can tick specific meetings [docs].

## 7. Where recipes come from

- A recipe is a saved fixed prompt; no variables or placeholders [docs]. Fields seen in code: slug, instructions, description, `publisher_slug`, `ranking_priority`, optional model, and extra-context flags (`web_search`, `related_meetings`, `upcoming_events`, `force_transcripts`) [code].
- Three sources: Granola's own (publisher recipes), the user's, and ones shared by workspace members or by link. Views: Discover, My recipes, Workspace. Search matches titles and prompt text [docs]. All are fetched from the server; the bundle holds none of the chip texts [code, inferred].
- "Made for" scope: a recipe is either Single meeting (shown in a note's chat) or Multiple meetings (shown on home, folders, people, company, or a multi-select). That is why the chips differ by screen [docs, code: `Ea`].
- Chip selection (`gyn`), at most five, in this order [code]: the pinned recipe for a folder or search context; the most recently used recipe in this context; the user's own most-used recipe; Granola's curated recipes; anything else. Everything is filtered by the screen's scope.
- Slash menu: type `/` (docs: "Hit / in chat for quick access to all your Recipes") [docs]; the Recipes view is also in the sidebar [docs].
- A user message can be saved as a recipe from its hover toolbar ("Save as recipe") [code].

## 8. What maps to Hanger

I read `src/components/AgentPanel.tsx` (401 lines) only to ground this; Hanger's Agent is the `agent` sheet screen today (`SHEET_SCREENS` in `src/App.tsx`), a one-ask-at-a-time panel with a provider select, tool-call list, `ProposalBand`, a Cancel while running and Cmd+Enter submit. I did not read the run lifecycle in Rust or `docs/plans/research/2026-11-28-phaseB-in-app-agent.md`; check both before building.

| Granola piece | Hanger fit |
| --- | --- |
| Idle bar, focus opens a card, Esc closes, click-away closes | Copy as is. Hanger already has a Cmd+K palette that asks the Agent (`utils/agentPalette`); the bar is a second, visible entry to the same run. Grep Cmd+J and Cmd+N for collisions before binding. |
| Mounted per screen | Choose deliberately. Per-screen mounting lets each screen carry its own context chips and collapses on navigation. A shell-level mount keeps one bar everywhere. Granola's per-screen choice is what gives it per-context chips. [inferred] |
| Placement over the pane, not the window | Centre it over the list column and let it stop at the inspector's edge; do not cross the inspector. Hanger's `every-screen-carries-the-sheet-corner` rule and "a pane never paints its own full-bleed bg-page" apply to the host; the card itself is an elevated surface. Granola's 32/28/20px radii and `shadow-bottom-bar` are not Hanger tokens; `no-off-token-styles` bans bare radius scale and `shadow` other than `shadow-overlay`. Use Hanger's tokens. |
| Hide on which screens | Granola omits it where there is no context. For Hanger: hide on the `agent` screen itself (that is the maximised form), on Settings and anywhere a modal owns the sheet. Show on Global, a repo, MCP servers and Needs review. [inferred] |
| Maximize to a full page | The existing `agent` screen is the full-page form. Maximize navigates there with the current run, the way `Zxn` passes a thread id. |
| One run at a time | Granola's send turns into Stop while streaming and Enter during a stream stops it. That is exactly Hanger's Cancel and Cmd+Enter; keep Hanger's. While a run is live: no chips, a Stop button, and the placeholder "Replying..." style line. |
| Tool lines | Dim single lines above the streamed answer inside the message area (Granola renders `tool_call` outputs inside the assistant message and a "Thought for Xs" disclosure). Reuse AgentPanel's tool-call rendering, not a new component. |
| Proposals waiting for approval | Granola has a slot pinned to the foot of the message list that springs up from below (stiffness 300, damping 30) for the usage-limit message, and its assistant messages carry an approval callback. `ProposalBand` fits that slot: above the bar, inside the card, never behind the scroll-to-bottom pill. Decision: while any proposal waits, either block a new ask (matches one-at-a-time) or let the bar stay live; Granola gives no precedent. |
| Model selector | The provider picker. Show only providers with a key (the existing rule), one row per provider with its mark, and a final row "Add a key in Settings". No "Auto". Granola stores the choice separately by chat kind; Hanger need only store one. If only one provider has a key, show it as plain text, not a menu, as AgentPanel already does. |
| Attach and mic | Skip both in v1. A better "attach" for Hanger is a context chip showing what the ask is scoped to (the selected asset, the open repo, "your whole setup"), since the Agent answers about the user's own setup. Granola's scope-follows-the-screen rule is the model. [inferred] |
| History and New chat | The Agent is single-ask today, so there is no thread to list. Do not build the history button until multi-turn exists. If it does, scope threads per screen as Granola does (`grouping_key`). Needs a decision, not a default. |
| Error banner | Reuse `startErrorLine` and `outcomeLine`. Granola's pair of actions, Retry and Start new chat, maps to Retry and Clear. |
| Scroll-to-bottom pill | Needed only once answers can outgrow the card. Rule: show when more than 20px sits below the view; hide while a menu or the pill's own animation runs. |
| Disclosure line | Hanger sends questions to a third-party model; a one-line note under the bar naming the selected provider is true to the code. Needs `/humanizer` and the ui-copy rules. |

### Hanger's equivalent of recipes: suggested questions about the user's own setup

Granola's recipes are server-fed, user-authored and shareable. Hanger needs none of that for v1: a small fixed list of questions, scoped by screen the way "Made for" scopes recipes, with the same rank rule (pinned for this screen, last one used, most used, then the rest), capped at five, hidden when they do not fit, and an "All questions" entry that opens the menu on `/`. Chips send immediately, as Granola's do, so only offer questions that are safe to run. Starting set, to be confirmed:

- Whole setup (Global, Needs review): "What's broken?", "What changed recently?", "Which skills are duplicated or unused?"
- One asset selected: "Which engines read this skill?", "Where does this come from, and does it still match?", "What would break if I remove this?"
- One MCP server: "Which engines have this server enabled?", "What tools does it expose?"
- One repo: "What is set up here that is not set up globally?"

Constraints from the repo: every chip label is a first-time label and needs a naming brief and Karthik's sign-off (`ui-copy.md`); every string goes through `/humanizer`; copy must be literally true of what the Agent can do (it has read tools and files proposals, it does not write); counts in an answer must come from the backend, not be counted in the frontend (`invariants.md`). Chips tied to a selection need the "Single asset" versus "Whole setup" split, and an empty selection must not show a chip that cannot run.

## 9. What I could not determine

- What `Ka` (the flag that moves the card to `bottom-0` and shows the disclosure line) represents.
- The real binding behind shift-cmd-T; only the tooltip is in the bundle.
- Which screens omit the chat bar; I found the call sites that mount it, not a list of those that do not.
- Whether pages add bottom padding for the bar; I found none.
- The persistence mechanism behind `floating-chat-height` (a store helper, `Xh`); likely local, not checked.
- The actual default chip texts and model list: both are server data, not in the bundle. The five chip names in screenshot 5 ("Write follow up email", "List my todos", "Make notes longer", "Write tldr", "All recipes") match a decorative string of recipe names in the bundle, so they are Granola-published recipes [inferred].
- Whether Granola's keyboard shortcuts match the help pages: no help page lists them.
- Hanger side: whether the Agent can carry a second turn, whether Cmd+J and Cmd+N are already bound, and the exact bottom inset of Hanger's list column.
- None of this is verified in a running Hanger build; geometry and motion claims need screenshots from the dev app (`verification.md`: happy-dom lays nothing out).

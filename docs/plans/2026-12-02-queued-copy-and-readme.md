# Queued copy and README, 2026-12-02

Two small tasks, run after the Ask composer branch (`k97/ask-composer-gel`) is merged to `main`. Each task is run by a fresh implementer in a worktree off the merged `main`, then reviewed.

Decided by Karthik on 2026-12-02: the Ask field's placeholder is option 1 below; the repo blurb is already set on GitHub ("The harness for your harnesses: see what every coding agent loads and change it safely. A model proposes, you approve."); the README's section set is fixed (`.claude/rules/readme.md`); Cargo.toml's description and the README's platform statements stay as they are.

## Global constraints

- Surgical diffs: only the files each task names. No `src-tauri/` change in either task.
- Strings go through `/humanizer`; copy must be literally true of the code (`.claude/rules/ui-copy.md`). Every claim a task writes is grepped against the code first.
- Gates, each its own command with its exit code, from the worktree root: `npx vitest run`, `~/.bun/bin/bunx tsc --noEmit`, `gitleaks detect --source .`, `gitleaks detect --source . --no-git -c .gitleaks.toml`. `cargo test` is not needed (no Rust change); say so.
- Commits end with `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`. Never `git commit -a`, never `git push`.

## Task 1: the Ask field's placeholder

`ASK_PLACEHOLDER` in `src/utils/agentCopy.ts` changes from "Ask about your setup" to **"Ask about your setup, or ask Hanger to change it"**. It is also the field's accessible name, so every test that finds the field by the old string changes with it (`grep -rn "Ask about your setup" src`). `ASK_LIVE_PLACEHOLDER` is unchanged. Red first: change the pinned assertions in `src/components/AskBarView.test.tsx` (the two `placeholder` expectations) before the constant. No other behavior change. Report which of the touched tests assert text and which only look the field up, and say that the pill's fit at the 1024px window width is a geometry claim happy-dom cannot check.

## Task 2: README refresh

Edit `README.md` prose only. Keep the eight `##` headings exactly (`src/__tests__/readme-sync.test.ts` `SECTIONS`). Do not hand-edit the three generated regions (`coverage`, `ipc`, `tests`); run `~/.bun/bin/bun run src/__tests__/readmeCounts.ts` and commit whatever it changes. Leave the `![IMAGE — main inventory view]` placeholder line alone (screenshots are pending).

1. **Opening paragraph:** rewrite to the new positioning: an interface for the agent harness; Hanger shows what each engine loads and changes its setup safely; a model can propose changes and nothing applies until the person approves. Keep "local-first macOS app" (true today) and the two reference links.
2. **How it works:** after the existing read-time paragraph add one short paragraph on changing things: switches, Add server and skill install are each backed up, written in one step and read back, and can be undone; the Agent only files proposals and the approve path is reachable only from the webview. Link `docs/mcp-server.md`; do not restate its tool list.
3. **Design decisions:** add a seventh quoted item, "The model proposes; only you apply", and change "Six choices" to "Seven choices". The allow-list of what the Agent may file is pinned by `src-tauri/tests/agent_mode_tests.rs`; name it.
4. Nothing in the README that a `docs/` file already carries (grep before adding). Cite by name, not line range. Every relative link resolves (`readme-sync`). `readme-sync` and the full suite stay green.

## Task 3: the Search button returns to the icon rail

Karthik, 2026-12-02: "queue up the adding back the search icon in sidebar". `6fae34b9` (2026-11-30) removed it, with the Agent entry, because the Ask bar and the palette's ⌘K replaced both. Only Search comes back; the Agent entry stays removed.

Restore, by reading `git show 6fae34b9 -- src/components/IconRail.tsx src/App.tsx` and `git show a4c62a70` and applying the reverse for Search alone (do not `git revert`: the commit also removed the Agent entry and edited eight files):

- `src/components/IconRail.tsx`: an `onOpenSearch: () => void` prop, a `MagnifyingGlassIcon` button with `aria-label="Search"` inside `<Tooltip label="Search  ⌘K">`, beneath the mark's divider and above the places, followed by the same divider (Karthik's ruling of 2026-08-28: an action over the whole machine, so never `aria-current`). The strings are the old ones, not new labels.
- `src/App.tsx`: pass `onOpenSearch={() => setSearchOpen(true)}` (the palette is `SearchPalette`, opened by ⌘K at the keydown handler).
- Tests, red first: the rail assertions that went with the removal (`src/components/IconRail.test.tsx`, `src/__tests__/icon_weight.test.ts`, `shell_first_gap.test.tsx`, `ask_bar_shell.test.tsx`, `src/components/HangerMark.test.tsx`) must say the button is present, labelled, calls the handler, never reads as current, and keeps the icon stroke rule (`strokeFor`). Where a test pinned the rail's vertical rhythm, say what moved.
- `.claude/DESIGN.md`: move any paragraph that describes the rail without the button, in the same commit.
- Report that the rail's spacing and the tooltip are geometry claims happy-dom cannot check; the coordinator captures the running app.

## Task 4: the picker's review findings F1 to F6

From `docs/reviews/2026-12-02-dev-ask-composer-gel.md` (read it: file:line evidence is there). Run this task FIRST, before Tasks 1, 3 and 2: it touches the picker the placeholder and rail tasks do not, and the README figures are regenerated last.

- **F1 (should-fix):** the checked row must be scrolled to the middle on open (`block: "center"`), and the test must fail without it. The review planted a removal of the picker's own `reveal` and all 51 tests stayed green, because cmdk scrolls the highlighted row itself with `block: "nearest"`; the owner's screenshot shows the checked row at the bottom edge of the list, so the centring is not happening either. Red first: assert a `scrollIntoView` call with `block: "center"` on the checked row; then make the code do it.
- **F2 (should-fix):** a test that fails when the visible check mark is removed (assert an `svg` inside the checked option, none inside the others), for both the model rows and the Auto row.
- **F3 (should-fix):** run `/humanizer` on "Search models" and "All", and on the Design-page prose the diff added (the specimen note, "Rest", "Empty field: disabled", "Running: Stop"). Change a string only where the pass finds a reason; report each decision. Any string that changes updates every test that pins it.
- **F4 (should-fix):** arrow keys wrap again (the old menu looped; cmdk needs `loop`). Red first: ArrowDown on the last row lands on the first, ArrowUp on the first lands on the last.
- **F5 (nit):** remove `OverflowMenu`'s `collisionPadding` and `finalFocus` props and `DropdownMenuContent`'s `collisionPadding` pass-through only after `grep` shows no caller; keep any that something else uses, and say which.
- **F6 (nit):** give the rail's state sentinel its own constant, not the "All" copy string (`ALL_VENDORS_LABEL`); fix the doc comment in the picker commit that states the chip's later move in the present tense, if the text still says so.

Gates as in the global constraints. Each fix is its own commit, tests first. The picker's popover size, opening direction and rail layout stay screenshot claims: say so.

## Task 5: three layout defects the demo captures showed

Found 2026-12-02 while capturing `docs/evidence/2026-12-02-site-captures-2/` (read its INDEX, "Findings"). Karthik: "queue the fixes". Not in scope: `OverflowMenu`'s callerless `side` and `onOpenChange` (no ruling yet), and anything to do with how the proposal toast looks (a design ruling, below). Two earlier suspicions were checked and dropped: "Not available now" while the page is hidden is by design (`useMcpProposals` polls only while the document is visible and once when it becomes visible), and nothing in the Ask code declines a proposal when the view closes (only the Decline button reaches `decide_mcp_proposal` with `approve = false`).

All three are layout or paint claims: happy-dom cannot reach them. Each fix pairs a class-contract test (red first, and the test comment says that is all it is) with a screenshot the coordinator takes in the running app at a 757 px window height and at about 1000 px wide. The implementer may not capture the app (the owner's dev app holds the port); say what to capture.

- **5a, the closed pill's placeholder.** With the inspector open at about 1000 px, "Ask about your setup, or ask Hanger to change it" wraps to a second line and is clipped. Keep it on one line and cut it with an ellipsis (`white-space: nowrap`, `text-overflow: ellipsis` on the placeholder, or the shortest change that does it; the textarea is `rows={1}` in `AskBarView.tsx`). Do not change the wording. The accessible name must stay the full string.
- **5b, the compact Ask card runs over the title band.** A tall card (the install proposal is one) grows upward past the 36 px band and overlaps the breadcrumb at a 757 px window height. The card must stop a gap short of the band and scroll inside itself. Find where the open card's height is capped (`AskBarView.tsx`, `AskBar.tsx`, the `COLLISION_PADDING` and `BAND` constants the picker uses show the intended gap) and apply the same rule.
- **5c, the expanded Ask view hides Approve and Decline behind the composer.** With a proposal card as the last item, the buttons sit under the composer and the thread does not scroll far enough to reach them (`scrollHeight` equals `clientHeight` on the node that should scroll; the "Scroll to bottom" button does nothing). The last item must end above the composer (bottom padding equal to the composer's height, or the thread scroller's own contract: read `.claude/rules/ui-primitives.md`, "MessageScroller owns its scroll node and appends one hidden spacer"). The existing scroller tests must stay green.
- **Design ruling, not built:** the proposal toast ("Hanger's Agent asks to install … Review") stays up while a proposal waits and covers the composer's top edge. Report where it sits and what it covers; do not move it.

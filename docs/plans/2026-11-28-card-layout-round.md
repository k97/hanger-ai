# Combined overview card layout round, 2026-11-28

Gate G2 of `docs/plans/2026-11-28-t19-engine-status-plan.md` (Task 4). It places every wave's addition to the overview card (`src/components/OverviewCard.tsx`, 280px) at once, so P2, P5b, P6 and P4b build to one layout. Run and ruled by track S's controller under Karthik's standing order of 2026-11-28 (decide at the gate, record the call, keep going). Karthik may overrule any line, and the plans then build to his answer.

**The options:** `docs/design-ref-prototypes/2026-11-28-card-layout-round-options.html`, with `…-option-a.png`, `…-option-b.png` and `…-option-c.png` beside it. All three are drawn at the card's true 280px width, in the real tokens from `src/styles/tokens.css`, light and dark. The files are on branch `feat/w1-t19` and reach `main` when track S merges. Each option is drawn in seven states: All engines; Claude Code picked; Gemini CLI picked; Antigravity CLI picked; checks off; an installed CLI with no MCP server; and the repository card.

- **A.** The Status block sits below the kinds: kinds, then the applies line, then a Status block of key and value rows, then a footer with Refresh and the profile control.
- **B.** Status goes in the engine's head line: name, version and update inline.
- **C.** Status is one summary line under the head, which opens to show the full rows.

## Ruling: a hybrid of A's order and C's disclosure

**Why:**
- **A is too tall.** It is the clearest option, but with Claude Code picked, the engine section alone runs past 450px at 280px wide. Most of that height is Status rows the user has no reason to read on most visits. Every finding they carry (signed out, a settings file that won't open) already reaches Needs review.
- **B doesn't fit.** The name, version, Refresh and profile control cannot share a 244px line: "Claude Code · 2.1.330" truncated in the drawing.
- **C puts Status first.** It closes the block, but above the token figure, which is the card's reason to exist. So we keep the token figure first, as A does, and close Status into one line, as C does.
- **Cost if wrong:** a reorder inside `EngineSection` in Task 9. No interface, prop or string moves.

### The picked engine's section, top to bottom

1. **Head:** the engine's name and its "{n} servers on" caption, unchanged.
2. **Token figure and Measure all:** unchanged.
3. **Kinds rows (Skills, Rules, Subagents, MCP servers):** unchanged, except that P5b fills in the Skills row (slot below).
4. **The applies line (P6):** one quiet line directly under the kinds rows, full width, `text-ink-2`. It is not drawn when `applies` is `None`.
5. **The Status line (T19):** one row, closed by default, with a chevron, plus the update mark when `update_available` is true.
   - Closed, it reads the Version value and its update state, using G1's strings only:
     - "2.1.330 · 2.1.332 is available"
     - "2.1.330 · Up to date"
     - "2.1.330 · Update checks are off"
     - "Not found"
     - a bare version where there is no update source, or the latest version isn't known yet.
   - The closed line carries no count and no sign-in or settings summary, so it computes no count in the webview.
   - Opened, it shows A's key and value rows:
     - **Version.** The update line "{latest} is available" sits under the version. The command follows in a full-width monospaced box that wraps, with an icon button labelled "Copy this command".
     - **Sign-in.**
     - **Settings.** One entry per file: the path, then "Open in editor", or "No file yet" or "Can't open", stacked under the path.
     - **Refresh** at the block's foot, left-aligned.
   - The open or closed state is local to the component: closed on mount, and closed again when the picked engine changes. It has no preference and is not persisted.
6. **Section footer (P4b):** the profile control, right-aligned. Provisional.

### All engines

The update mark (T19) sits on an engine's row, right after its name, before the token figure. Its aria-label and tooltip read "Update available". No Status rows appear in this state.

### An installed CLI with no MCP server (disagreement 7 of the T19 plan)

**Accepted:** it has no card row and no Status rows, because the card lists engines from `get_engine_contexts`, which comes from registrations. Its findings still reach Needs review.
- **Why:** widening the card's list is a change to the card's data source that no plan in this wave owns.
- **Cost if wrong:** such a CLI's version and update state stay invisible until the card lists engines by `AGENT_CONFIGS`. Revisit then.

### The repository card (`engineCounts` mode)

Unchanged: the "By engine" asset counts and the store section. It gets no Status rows, no applies line and no profile control.

## Slots for the other plans

Each is provisional until that plan's own naming round signs its strings. The position is ruled here.

| Plan | Addition | Where it goes | State |
|---|---|---|---|
| T19 (P7) | Status line and rows, update mark | Items 5 and "All engines" above | Ruled; strings signed in `2026-11-28-naming-round.md`, T19 section |
| P5b | Claude Code's Skills figure, plus the "descriptions are being dropped" note when `over_cap` | The figure takes the Skills row's existing value cell, replacing "Not measured" for Claude Code only. The note is one line under the Skills row, inside the kinds block, with a dot in `bg-state-warning`, the legend's drifted dot. Other engines keep "Not measured" | Position ruled, strings provisional |
| P6 | The applies line | Item 4: one line under the kinds rows, above the Status line | Position ruled, strings provisional |
| P4b | The profile control (save, and load with its preview) | Item 6: a small menu button, right-aligned in the section footer, opening "Save profile…" and "Load profile…". The load preview opens from it and is P4b's own surface, not part of the card | Position ruled, label and strings provisional |
| P2 | "Off in this repo" | **Not on the card.** It is a row action on an MCP server's row in the repository view's list, right-aligned beside the row's link state, shown where the project context makes the server switchable. The repository card has no server rows to carry it | Position ruled, strings provisional |

**Order inside the engine section:** head, then the token figure, then kinds (with P5b), then applies (P6), then Status (T19), then the footer (P4b). Design §5's build order (P2, P5b, P6, P4b) is the merge order, not the visual order.

## Not drawn in the options page

- The hybrid itself is described above, not drawn; T19 Task 9's screenshot from the dev app is its first true-width rendering.
- The "Refreshing…" state.
- The MCP segment's "M of K servers measured" caption, which adds one line to the kinds block in every option alike.

## P3 addendum (track F, Gate G-L): where the add form, Registry search, Copy to… and Remove sit

Task 14 of `docs/plans/2026-11-28-slice3-add-remove-plan.md`, ruled by track F's controller under Karthik's standing order of 2026-11-28. Not the overview card: these surfaces live on Global › MCP servers. **The options:** `docs/design-ref-prototypes/2026-11-28-p3-add-form-options.html` (theme toggle; `?opt=a|b|c#dark`), with `…-p3-add-form-option-a.png`, `-a-dark.png`, `-b.png`, `-b-dark.png`, `-c.png` beside it, on branch `feat/w1-slice3`. Widths from the code: window 1024×700 (`tauri.conf.json`), rail 56 (`IconRail.tsx`), source list 216 (`App.tsx`), inspector 384 (`INSPECTOR_MIN_WIDTH`, `utils/inspectorLayout.ts`). Strings are the P3 section of `2026-11-28-naming-round.md` only.

- **A.** The inspector column becomes the form, opened from an **Add server** action in the MCP servers list head; MCP Registry search sits at the top of the same column, the form below it.
- **B.** A 560px sheet over the content (dismissable, not a dialog) holding search above the form.
- **C.** An inline panel at the top of the MCP servers list, drawn with the inspector closed because it needs the width.

### Ruling: A, with four corrections

A reuses the inspector column and its cap, which already exist on every asset; B needs a sheet surface this branch doesn't have, and C takes the list's width and pushes the rows it adds below the fold. The new row appears in the list beside the form that made it. Cost if wrong: Task 15's form component moves from the inspector to a sheet; its fields and their tests don't change.

1. **"Add to" lists the four first-cut engines only** (Claude Code, Codex, Gemini CLI, Antigravity CLI, Answer Q5), never every host. The options page drew Cursor; that was wrong.
2. **`no_entry_write` beside an engine is a state, not an error:** secondary ink, no danger colour, and the engine's choice is disabled. Until a live check lands its row, every engine reads this way.
3. **One head.** The inspector cap carries **Add server**; the form under the search has no second head.
4. **Registry trust signals need no new words:** the repository is its link text with the external-link icon, and the published date is shown as data (the app's existing date rendering). No label is added.

Copy to… and Remove sit in the server row's existing menu; Remove's confirm is inline in the row; the notice with Undo is the existing switch notice slot.

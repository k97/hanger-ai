# Round 64: sign-offs and rulings, 2026-12-02

Everything below is built, gated and merged on `main` (`bff6d365`); nothing is pushed. Each item is
something only Karthik can sign. Mark an item **OK**, write a replacement, or say "ask me in the app".
Strings are the final text from the workers' reports and the files named; where a line holds
`{name}`, `{engine}` and the like, the app fills it.

## A. Rulings

1. **Checkbox or Switch for the Add server ticks.** Built as checkboxes (the plan's default). Switching
   to the new Inner-light Switch is one control swap, no logic moves. Recommended: keep checkboxes for
   a "choose where to add" list; Switches mean "on now".
2. **Streaming.** Gemini's `streams()` stays false: the keyed bar did not hold (answered 10 of 11 valid
   runs; the preview equals the validated answer in almost none). Options: (a) keep streaming dark and
   split out P4 (markdown rendering of validated answers, which does not need streaming); hold P3
   (Anthropic and OpenAI keyed runs) and P5 (sources); (b) try the "write the answer once" prompt
   variant first (keyed runs, your key in one command); (c) drop streaming. Recommended: (a).
3. **S4, the live probes.** Needs you: a real GitHub search and install run in a throwaway store, and
   keyed runs for Anthropic and OpenAI (one command each, key read from the environment, never printed).
   Say when, and whose keys.
4. **Push and release.** Nothing is pushed. Every gate is green on `main`. Say "push" or "release" and
   what version; I do neither without it.
5. **Throwaway folders** I cannot delete under the permission rules: `/private/tmp/hanger-a4-live.QoZJ2Q`,
   `/private/tmp/hanger-a4-live.G3AaBk`, `/tmp/s2u-rel-target`, plus scratch worktrees under `/tmp`.
6. **Where the dev keychain skip is used.** To stop the Keychain prompt in dev:
   `HANGER_DEV_NO_KEYCHAIN=1 bun run tauri dev` (debug builds only; a Settings key save is refused with
   `keychain_unavailable` while it is on).

## B. Labels (first-time labels need your sign-off, `ui-copy.md`)

| Where | Label |
|---|---|
| Ask chip | **Auto**, **Select model**, "Run with Auto", "Uses {model}"; captions "Nothing picked: Auto", "No key saved: Select model", "Two vendors, a model picked" |
| Ask answer row | icon buttons (tooltips reuse "Copy answer", "Copied", "Try again"), a time at the right edge |
| File card | **Copy contents** (tooltip and name), beside View source |
| Skills screen chip (Agent) | **Which skills could I add?** (alternative: "Find a skill I could add") |
| Skill search step line | **Search for skills** · {the words you used} |
| Add server | **Result**, **Done**, **Try again**, **Use**, **Removed**, **Adding**, **Save in Global**, **Copying**, **Not confirmed** |
| Recent changes / row | **Redo** (button) |
| Update | asker **You**; "Update {n} from {repo}" |

## C. Lines that make a new claim (full text in the files named)

**Add server** (`src/utils/switchCopy.ts`, `ADD_LINES`, 27 lines; `addScreenCopy.ts`): the nine that say
something about an engine or your files: `no_entry_write` (both scopes), `url_unconfirmed`,
`refs_unconfirmed`, `needs_trust`, `read_only`, `already_there`, `unparseable`, `not_undoable`,
`would_not_come_back`. Reworded this round:
- `url_has_query`: "This URL has a query, a fragment or an @ that Hanger would cut, and any of them can hold
  a secret. Hanger won't write it. Take it off the URL, or pass it in a header that reads a shell variable."
- `unparseable`: "Hanger couldn't read {engine}'s config, or couldn't make sense of it. Check the file's
  permissions and contents, then try again."
- A secret-shaped server name has its own line under the name field; an unreadable copy source says
  "the server being copied".
- Notes under an engine's tick row, before you press Add:
  - "{engine} lists this server as disabled in a folder it doesn't trust." (Gemini user scope)
  - "Hanger won't add an SSE server to {engine}. It writes URL servers there over streamable HTTP only."
  - "Engine replaces a variable in the command or an argument with its value when it starts the server."
    (the worker names the engine in the shown line)
- Partial Undo: "Hanger had already removed {server} from {engines}."
- Result caption: names untouched engines only for refusals that wrote nothing; `not_confirmed` has its
  own row label.

**Skill install, Undo, Redo and Update** (`src/utils/proposalCopy.ts`, `updateCopy.ts`,
`src-tauri/src/mcp_server/strings.rs`): the install card's 14 refusal lines, flag lines and labels; and
- "X was already gone." · "Took X out of the global store. Hanger kept the folder at B." · "You'd changed
  X. Hanger moved your version out of the global store, to B."
- Redo: "{n} is back in the global store." (+ " Hanger couldn't put back N link(s) to it."); "Hanger can't
  put {n} back now. Nothing was changed."; "{n} is back in the global store, but Hanger couldn't save its
  record."; "{n} changed while Hanger kept it, so Hanger left it where it is."
- Undo, record not saved: "{name} is out of the global store, but Hanger couldn't save its record."
- Update card: "This replaces your copy of {n}. Hanger keeps the old folder, so Undo can put it back.";
  markers New / Changed / Removed / Unchanged; a local-changes warning; "Updated {n}."; "Took the update
  to {n} back."; the not-in-store button "{X} isn't in the global store. If you switched it off, switch it
  on and try again."
- Update already gone: "X was already gone, so there was nothing to take back. The old version is at PATH."
  (Recent changes) and "X was already gone, so there was nothing to take back." (band); "Hanger can't take
  the update to X back now. Nothing was changed."
- Model-facing tool texts: `search_skills`, `propose_install_skill` (descriptions, refusal lines).

## D. Things to look at in the running app

Not screenshots: your eyes, with the dev window uncovered. Add server (paste, read-back card, ticks,
Save in, result rows with Undo); install flow with Redo; Update from the ⋮ (only for a gh-listed skill;
Hanger's own Update for a skill it installed); the Inner-light switches (pressed, disabled grayscale,
mixed); the Ask chip's Auto menu; the selected-row tint; the expanded Ask without glass and the rail click;
the header's Open split button; the overlay scrollbar. The remaining screenshot frames (MCP and Settings
switches, Design system specimens, kept rows, all light frames) need the window visible; I will take them
the moment it is.

## Answers (Karthik, 2026-12-02)

Plannotator decision on this page: `approved`, 0 annotations (the session's JSON output, 2026-12-02 about 05:20).

How the coordinator reads it, under the standing order (Karthik may correct any line):

- **Approved as written:** every label in B and every line in C, with the wording shown here and in the files
  named. Nothing was edited, so nothing changes.
- **A1, checkbox or Switch:** the recommended default stands: checkboxes.
- **A2, streaming:** option (a), the recommended one: streaming stays dark; **P4 (markdown for validated
  answers) is built now**; P3 (Anthropic and OpenAI keyed runs) and P5 (sources and follow-ups) stay held.
- **NOT given by an empty approval, so still open:** A3 (S4 live probes, which need his keys and a time),
  A4 (push and release: he has not said "push" or "release"), A5 (the throwaway folders, which need him to
  delete them), and D (his look at the app). An approval with no note is not permission to push or release.

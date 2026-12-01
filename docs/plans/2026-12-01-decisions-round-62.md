# Round 62: the Add server screen

Three layouts are drawn in the second file of this review, `2026-12-01-add-server-options.html`, in the app's real tokens at the real width, with light and dark and four states each (empty, filled, a refusal, success with Undo). It opens offline. Read its top box first: it lists what the screen does today and what is confusing, each point tied to a control or a code path.

One correction to my own brief: the Add server screen is the inspector column (384px minimum, 18px padding, on the shell ground), not the content column. The layouts are drawn at 384 and 480, with a 704 toggle.

The worker's five main findings about today's screen:
1. It asks for the engine and the scope before the shape of the server, though both depend on the shape.
2. Per-engine limits (Gemini and Antigravity take no URL or environment references, Codex matches by name, trust for repositories) are only refused after you press Add. One refusal says "switch", which names the mechanism and not what to do.
3. Errors, including a token-shaped variable name, appear as one line above the buttons, away from the field.
4. In the registry, "Add" only fills the form.
5. "Save in" defaults to user even when you started from a repository, and one add reaches one engine.

:::question
Which layout?

- [ ] 1: one box where you paste a command, URL or JSON, and Hanger reads it and fills the rest
- [ ] 2: two steps, what first, then which engines
- [ ] 3: the current form reordered by what people fill in, with errors under their sections
- [ ] A hybrid: layout 3, plus a paste row at the top, plus each engine's limits shown live before you press Add; no two-step

Recommended: the hybrid. People who paste from a README get the shortcut, people who know the fields keep a plain form, and the per-engine limits stop being surprises. The two-step flow adds a screen for little gain. Cost if wrong: the paste row is an addition that can be removed.
:::

:::question
Should one add be able to reach several engines at once?

- [ ] Yes: tick the engines, with the ones that can take this server ticked by default, and the success line says "Adds to X and Y."
- [ ] No: one engine per add, as today

Recommended: yes. Adding the same server to three engines today means three trips through the form. Each engine is still written through Hanger's own write path with its own backup and Undo. Cost if wrong: one more place where a partial failure has to be explained (two engines added, one refused).
:::

:::question
What should "Save in" default to?

- [ ] The repository, when you started the add from a repository screen; user otherwise
- [ ] User always, as today

Recommended: the repository when you came from one. Today a server added from a repo quietly lands in your user config, which is the surprise. Cost if wrong: a repository config file you did not expect gets a line added.
:::

:::question
Do the draft strings in the layouts' last table look right to you?

- [ ] Yes, go with them, I will see them in the build
- [ ] No, I will comment on the ones I want changed

Recommended: yes for now. Every string gets a humanizer pass and a read against the code when it is built, and you see it in the app before release. Cost if wrong: a round of copy edits.
:::

## Answers (Karthik, 2026-12-01)

1. **Layout:** he did not pick one of the three. He asked for research on how other apps do it, to bring into Hanger. Result: `docs/plans/research/2026-12-01-add-mcp-server-ux.md` and the redraw `docs/design-ref-prototypes/2026-12-01-add-server-v2.html` (round 63).
2. **Several engines in one add:** yes, as recommended.
3. **"Save in" default:** the repository when the add starts from a repository screen; user otherwise.
4. **Draft strings:** same as 1: research first; the v2 file's strings table carries the sourced drafts.

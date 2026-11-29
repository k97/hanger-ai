# Round 58: your three notes on the rail and the category tabs

You left three notes on the dev build. Before I build them, a few questions
so I build the right thing. First, the release.

:::question
Should 0.9.0 ship first, with these three in the next release?

- [ ] Yes: ship 0.9.0 now as planned, and build these three for 0.9.1
- [ ] No: hold 0.9.0 until these three are in it

Recommended: Ship 0.9.0 now and build these for 0.9.1. The release is ready, and each note changes navigation that needs its own screenshots, so holding would push the release back by hours.
:::

## 1. A home icon on the rail

Your note on **My machine** says: "change this to a home icon and then swap to
machine one over".

:::question
Which one did you mean?

- [ ] My machine gets a **home** icon, and the computer icon moves to the **Agent** screen ("Ask about my machine"), which today has its own glyph
- [ ] The Hanger mark at the top becomes a **home** button with a home icon, and My machine keeps the computer icon
- [ ] My machine gets a **home** icon, and nothing else on the rail changes

Recommended: My machine gets the home icon and the computer icon moves to the Agent screen. My machine is where you start, and "Ask about my machine" is the screen that's really about the computer.
:::

## 2. Settings as a screen of its own

Today Settings opens as an overlay over whatever you're on. Your note asks for
a proper screen route. Per your rail rule, it gets a crumb ("My machine ›
Settings"), the sheet corners, and its place on the rail stays where it is, at
the foot.

:::question
Should Settings keep the same sections, moved onto a full screen?

- [ ] Yes: same sections and controls, on a full screen with a crumb, opened from the rail and from ⌘K
- [ ] No, I want to rethink what Settings holds as well

Recommended: Yes, the same sections on a full screen. It's a clean move, and any rework of what Settings holds can follow once it has room.
:::

## 3. Category tabs that follow what's on the machine

Today the tabs (All, Skills, MCP servers, Rules, Subagents) hide a kind that
has nothing in it. Your note asks for them to be fully contextual, including
the name. For example, "Subagents" shouldn't say "Subagents" for an engine that
calls them something else.

How Hanger would decide:

- **On Global, with no engine picked:** show only the kinds found anywhere on
  the machine, under Hanger's own names (Skills, MCP servers, Rules,
  Subagents).
- **With an engine picked:** show only the kinds that engine has, under that
  engine's own word for each, wherever the engine's docs use a different one.
  For example, Codex calls its rule file "AGENTS.md" and its subagents
  "agents", and Cursor calls rules "Rules". Every word would come from the
  engine's own docs, cited in a table in `agents.rs`, and go through the
  naming round.
- The counts still come from the backend.

:::question
Is that the behaviour you want?

- [ ] Yes, as described: Hanger's names on Global, and the engine's own names when an engine is picked
- [ ] Use the engine's own names everywhere, even on Global
- [ ] Only hide empty kinds, as now, but per engine; keep Hanger's names

Recommended: Yes, as described. On Global one vocabulary keeps the tabs comparable across engines, and with an engine picked its own words match what you see in its docs.
:::

## Answers (Karthik, 2026-11-29)

1. **Ship 0.9.0 now and build these for 0.9.1.** v0.9.0 is tagged and building.
2. **Home icon:** My machine gets a home icon, and the computer icon moves to
   the Agent screen.
3. **Settings:** the same sections, moved onto a full screen with a crumb,
   opened from the rail and from ⌘K.
4. **Category tabs:** Hanger's names on Global, showing only the kinds found on
   the machine. With an engine picked, only that engine's kinds, each under the
   engine's own word, taken from its docs and cited. Counts stay in the backend.

# Round 61: your page feedback of 1 December, and what is still open

Your five notes on 1 December, and where each stands. Done and merged to main (not released yet): the link map filling the whole sheet with the legend on top (note 4), and the short explainer on the Presets screen (note 5). Open and needing you: the inspector header's actions panel (note 3), removing Find on GitHub and giving the Agent that job (note 1), and the Add server screen (note 2). Four smaller items from the last two days are at the end.

Every question has my recommendation and what it costs if I am wrong. Tick one option per question, or write over it.

## Note 3: the inspector header's actions panel

Your T3 Code reference shows a header button that opens one panel: the split button "Open in Zed" whose chevron lists Cursor, VS Code, Zed (with ⌘O) and Finder, then the other actions. You pointed at the inspector's header row ("next to the update or before it") for where it lives.

:::question
Where exactly does the trigger button go in the inspector header row?

- [ ] Before the Update / On-Off control, at the right end of the title row
- [ ] After it, as the last thing in the row
- [ ] In the title row for assets, and in the window bar when nothing is selected

Recommended: before the control. The On-Off switch and the Update button are state, so they should stay at the edge where the eye already goes. A button that opens a panel reads better as the thing beside the title. Cost if wrong: one move in one file.
:::

:::question
What does the panel hold?

- [ ] Open in {editor} as a split button (the chevron lists every detected editor with its icon and Finder last, ⌘O opens in the default), then *Link to…*, then *Copy path*
- [ ] The same, plus *Reveal in Finder* as its own row (it duplicates the Finder entry)
- [ ] The same, plus other actions you name in a comment

Recommended: the first. Finder in the editor list already does Reveal, and T3 does the same. Cost if wrong: a row added or removed.
:::

:::question
The Open button and the ⋮ menu leave the inspector's top bar. Does the top bar keep anything of them?

- [ ] No. It keeps only the asset's kind and scope, the finding chip, Expand and the panel toggle
- [ ] Keep a small ⋮ for rarely used actions

Recommended: No. The panel replaces both; two places for one action is the problem you are fixing. Cost if wrong: a menu comes back.
:::

## Note 1: Find on GitHub goes, and the Agent learns to do it

Today the Skills list has a Find on GitHub row. It searches GitHub through the `gh` command-line tool, previews a result and installs it. You want that gone, and the Agent to be able to search online and install skills instead.

:::question
What does "remove" cover?

- [ ] Remove the search, the preview and the install from the list. Keep the Update and Switch-on controls for skills already installed from GitHub
- [ ] Remove everything GitHub-related, including Update for installed skills

Recommended: the first. Removing Update would strand skills you already installed, and Update is a status of an installed skill, not a search feature. Cost if wrong: Update goes too, or comes back.
:::

:::question
What may the Agent do with skills?

- [ ] Search GitHub (read only), and file an install as a proposal that waits for your approval in the band, like other changes the Agent proposes. Never install on its own
- [ ] Search and install directly, no approval
- [ ] Search only; installing stays a manual step

Recommended: the first. An install writes files into an engine's skills folder, so it takes the same approval, backup and Undo as every other write Hanger makes. Cost if wrong: the second saves a click and removes the safety; the third leaves the job half done.
:::

:::question
"Search online": GitHub only, or the open web?

- [ ] GitHub only, as the Find on GitHub row did
- [ ] GitHub and the open web (needs a search provider key or a fetch tool; a new outbound call and a new place for untrusted text)

Recommended: GitHub only for now. It matches what exists, needs no new service, and the web adds a prompt-injection surface (a page telling the Agent to install something) that deserves its own review. Cost if wrong: web search comes in a later release.
:::

:::question
In what order?

- [ ] Build the Agent's search-and-propose capability first, with its review, and remove the Find on GitHub row in the same release, so nobody is left without a way to find skills
- [ ] Remove the row now and add the Agent capability later

Recommended: the first. Cost if wrong: a release where skills can only be added by hand.
:::

## Note 2: the Add server screen

You called it "very confusing and awfully put together".

:::question
Can I put three layouts in front of you before I build anything?

- [ ] Yes: three static layouts drawn at true width in the app's real tokens, each reaching the same result, and you pick one or mix them
- [ ] No: tell me in a comment what confuses you and I will redesign from that

Recommended: yes. You usually pick a hybrid once you see them. I would draw: (1) one box where you paste a command, URL or JSON and Hanger works out the rest; (2) a two-step flow, what then which engines; (3) the current form, tidied and ordered by what people fill in. Cost if wrong: one round of drawings you do not use.
:::

## Smaller items

:::question
The two things already merged since 0.9.3 (the link map and the Presets explainer): release them now as 0.9.4, or wait for the header panel?

- [ ] Wait and release together with the header panel
- [ ] Release 0.9.4 now

Recommended: wait. Neither has been seen in the real app yet, and a capture pass of both plus the panel is one pass instead of two. Cost if wrong: a few days later for two small changes.
:::

:::question
Streaming: shall I run the next keyed probe (does Gemini stream function-call arguments, and does any prompt make it write prose before its answer call)?

- [ ] Yes, run it now with your Gemini key, in one command's environment, never printed
- [ ] Pause streaming

Recommended: yes. It decides whether streaming is a 13-day project or a different shape. Cost if wrong: nothing; it is read-only.
:::

:::question
The Ask bar's glass reads as frosted more than clear over this app's flat backgrounds. A lower fill makes secondary text fail 4.5:1 contrast.

- [ ] Keep the fill at 76 to 78%
- [ ] Lower it and accept weaker contrast on secondary text

Recommended: keep it. Real Liquid Glass needs something colourful behind it. Cost if wrong: the bar stays looking frosted.
:::

:::question
You asked "who is using FB here, and why?" and I found no Facebook anywhere in the app or its dependencies.

- [ ] I will tell you where I saw it (add a comment)
- [ ] Drop it

Recommended: add a comment with the spot, such as a network request or a label. Cost if wrong: nothing.
:::

I am not acting on any of this until you answer. Nothing here is waiting on the other work: the Ask streaming plan, the picker and the 0.9.3 release are done.

## Answers (Karthik, 2026-12-01)

1. **Trigger:** before the On-Off / Update control in the inspector header row.
2. **Panel:** Open in {editor} split button (editor list with icons, Finder last, ⌘O for the default), *Link to…*, *Copy path*.
3. **Top bar:** Open and ⋮ leave it. Note: "move the ⋮ also next to it after moving for now": the ⋮ menu moves into the header row beside the new trigger and stays for now.
4. **Remove scope:** the search, the preview and the install go; Update and Switch-on for skills already installed from GitHub stay.
5. **Agent and skills:** the Agent searches (read only) and files an install as a proposal for approval; it never installs on its own.
6. **Search sources:** GitHub only, and https://www.skills.sh/ as well (added by Karthik).
7. **Order:** build the Agent capability first, with its review, and remove the row in the same release.
8. **Add server:** three layouts first (paste-one-box, two-step, tidied form); he picks or mixes.
9. **Release:** 0.9.4 now, with the link map and the Presets explainer.
10. **Streaming:** run the keyed Gemini probe now.
11. **Glass:** keep the fill.
12. **"FB":** no spot given yet.

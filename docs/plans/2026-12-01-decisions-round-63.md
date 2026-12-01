# Round 63: skills.sh, the Add server design, and a streaming detail

Where things stand since round 62.

Released: 0.9.3 and 0.9.4 (the 0.9.4 build is Latest; it has the full-screen link map and the Presets explainer).
Merged to main and waiting on your eyes in the dev app: the inspector header's actions panel.
Plans, each through an independent gate that said "Needs answers", with my rulings applied: the Ask streaming plan (Gemini-first; three keyed runs back its core contract) and the Agent skill-search plan. Nothing is being built from either until the gate rulings land. Three questions need you.

## 1. skills.sh as a search source

You asked for skills.sh as a source next to GitHub. The worker who read it and the reviewer who checked it agree on the facts:

- Its documented API (`/api/v1`) needs a token from Vercel. Hanger cannot hold a token for you, so that route is closed.
- Its unauthenticated `/api/search` works (it is what the `npx skills` command uses), but it is undocumented, its `robots.txt` disallows it, and its results carry no description or file path.

:::question
How should Hanger use skills.sh?

- [ ] Not yet: the Agent searches GitHub only. skills.sh is added later, when it has a documented, permitted way in (or we ask them)
- [ ] Use the undocumented endpoint anyway, as `npx skills` does
- [ ] Link out: the Agent can tell you "this is also listed on skills.sh" with a link you open yourself, and never calls it

Recommended: the first. A robots-disallowed endpoint can change or be blocked without notice, and calling it from your machine against its stated rules is a choice I would rather you make knowingly. The plan is built with a source adapter, so adding skills.sh later is a small change. Cost if wrong: GitHub's results only, for now.
:::

## 2. The Add server screen

The research read each product's own documentation (the apps were not run). The five patterns that reduce confusion: one input for a command, a URL or JSON; a read-back before writing, with the name editable; where to save chosen after what the server is, defaulted from context; refusals that name the field and never the value; and "added" meaning written, not working. No product shows each engine's limits before writing, which is where Hanger can do better. Both options are drawn in the file `2026-12-01-add-server-v2.html` (second page of this review), at 384 and 480px, in eight states.

:::question
Which design?

- [ ] The recommendation: a paste box, a read-back card, then "Save in" and "Add to" ticks, with each engine's limit written on its row before you press Add, and a result row per engine with its own Undo
- [ ] Alternative B: engines and "Save in" first, each saying what it takes, with your paste checked against the ticked set
- [ ] A mix: say which parts in a comment

Recommended: the first. It keeps the fast path for people pasting from a README and puts the engine limits where the decision is made. Cost if wrong: Alternative B front-loads the choice and the paste box comes second; both need the same backend. One backend change either way: adding to several engines at once means one write per engine, so a partial result (two added, one refused) is possible and each added engine keeps its own Undo.
:::

## 3. Streaming: what Stop does to a half-written answer

When the Agent streams its answer as text and you press Stop partway, the text already on screen is unvalidated model text.

:::question
What happens to it?

- [ ] It disappears; only a validated answer is ever kept (the cancelled run's record says "Cancelled", as today)
- [ ] It stays on screen, marked as unfinished, and is not saved to the thread

Recommended: it disappears. The first rule of the Agent's design is that only a validated answer is kept; a stopped preview was never checked. Cost if wrong: you lose a partial answer you wanted to read, and can ask again.
:::

I am not acting on questions 1 and 2 until you answer. Question 3 has a safe default (the first option) and only matters once streaming ships.

## Answers (Karthik, 2026-12-01)

1. **skills.sh:** not yet. The Agent searches GitHub only; skills.sh waits for a documented, permitted way in. The plan keeps a source adapter.
2. **Add server:** the recommendation: a paste box, a read-back card, then "Save in" and "Add to" ticks, each engine's limit written on its row before Add, a result row per engine with its own Undo.
3. **Stop during streaming:** the preview disappears; only a validated answer is kept.

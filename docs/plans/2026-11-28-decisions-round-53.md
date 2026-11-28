# Round 53: where the agent lives in Hanger

P8, the in-app agent, has its plumbing built and reviewed through Task 13.
That covers reading your key from your login shell, streaming one headless
`claude --bare` run, parsing what comes back, and Hanger's own typed answer
format. The gates are green. What's left is the surface itself. Nothing is
drawn until you pick a layout.

The options page is open beside this file:
`2026-11-28-phaseB-agent-surface-options.html`, in light and dark. Each option
shows all 14 states: not installed, no key, ready, running, a proposal
waiting, answered, cancelled, failed, and the rest. Engine and asset marks
are placeholder squares on the page.

- **A:** an **Agent** tab in the inspector of whatever asset or engine you
  have selected, started from ⌘K, plus an **Ask about my machine** button on
  Global. No screen of its own, so nothing on the rail.
- **B:** a dedicated **Agent** screen with its own rail entry, where you pick
  what to ask about.
- **C:** both. The inspector tab for asking about the thing in front of you,
  and a rail screen for asking about the whole machine.

:::question
Which layout should the agent surface use?

- [ ] A: the inspector tab plus an Ask button on Global (no rail entry)
- [ ] B: its own screen on the rail
- [ ] C: both, the inspector tab for one thing and a rail screen for the whole machine

Recommended: C. Most questions are about the thing you're looking at, and the inspector tab answers those without leaving the list. Questions about the whole machine need a place of their own, and your rule is that a screen like that goes on the rail. Track B's own pick was A, as the smallest start with C later. I'd rather not ship a machine-wide ask that hides behind a button.
:::

## The labels your pick signs

These are first-time labels, so they need your sign-off:

- **Agent**: the tab's and the screen's name.
- **Ask**: the button that starts a run.
- **About**: the line naming what the question is about.
- **Ask about {name}**: the ⌘K item, with the caption **Opens the Agent tab**.
- **Ask about my machine**: the Global entry.

:::question
Do these labels stand?

- [ ] Yes, as written
- [ ] Yes, except the ones I've annotated on this page

Recommended: Yes, as written. They say what each control does and use Hanger's own nouns, and none claims more than the run does.
:::

## What still needs you after the pick

- **Task 14:** screenshots of the built surface.
- **Task 15:** one live run with your `ANTHROPIC_API_KEY`, read from your
  shell. Hanger never reads, stores or prints the key. That run settles five
  facts only a keyed run can show, including whether the key ever reaches
  Hanger's server. It shouldn't.

## Answers (Karthik, 2026-11-28)

1. **C:** the Agent tab in the inspector for asking about the selected asset
   or engine, plus a rail screen for asking about the whole machine.
2. **The labels stand as written:** Agent, Ask, About, "Ask about {name}"
   with "Opens the Agent tab", and "Ask about my machine".

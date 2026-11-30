# Round 60: a floating Ask bar on every screen

You called the Agent screen bad, and pointed at Granola. I read Granola's
public pages and the UI code inside its installed app (no notes, meetings or
data, and I didn't run it). The spec is
`docs/plans/research/2026-11-30-granola-chat-workflow.md`.

## What I'll build

A bar, "Ask anything", floating at the bottom of every screen except Settings.
It sits centred over the content, 16px up, and takes no layout space.

```
 collapsed          focused                 expanded
                    ┌ ◷ chip chip chip  All suggestions ┐   ┌ ◷▾              ⊕  ⤢ ┐
                    └──────────────────────────────────┘   │        your question │
 ┌───────────────┐  ┌───────────────────────────────┐     │ answer, tool lines,  │
 │ Ask anything ⏎│  │ Ask anything  Auto▾  ⊕  ⏎     │     │ proposals waiting    │
 └───────────────┘  └───────────────────────────────┘     ├──────────────────────┤
                                                          │ Ask anything  Auto▾ ⏎│
                                                          └──────────────────────┘
```

- Focusing the bar opens suggested questions about your own setup ("Which
  engines read this skill?", "What's broken?", "What changed recently?"). One
  click sends one.
- Sending expands the bar into a floating conversation card above it: your
  question, Hanger's tool lines as they stream, then the answer, with a
  scroll-to-bottom button. Send turns into Stop while it runs.
- Esc or a click outside collapses the card. ⌘J toggles it, ⌘N starts a new
  chat. The ⌘K palette stays.
- The model picker on the bar lists the providers you've added a key for in
  Settings, and picks the first one by default.
- Proposals the Agent files still wait for your approval in the existing band.

## What goes

- The Search button on the rail. The ⌘K palette stays as the keyboard route.
- The Agent tab in the inspector (you said not to).

## Questions

:::question
Should the chat remember the conversation, so you can ask a follow-up?

- [ ] Yes: a chat is a thread, ⌘N starts a new one, and the history icon lists earlier chats
- [ ] No: every question is a fresh run, like today

Recommended: Yes. It's what makes a chat feel like a chat, and Granola does it. It means the runner sends the earlier turns with each question, and the history list reads from the run records Hanger already keeps. About a day of work.
:::

:::question
What happens to the Agent screen on the rail?

- [ ] It goes: the floating bar covers every screen, so a screen of its own is redundant
- [ ] It stays as a full-page view of the same chat, for long answers

Recommended: It goes. Two places to find the same chat would be one more than needed, and the "expand" button on the card already gives a larger view.
:::

:::question
Where should the bar not appear?

- [ ] Only Settings
- [ ] Settings and the Design system page
- [ ] Settings, the Design system page and the Needs review list

Recommended: Settings and the Design system page. Settings is where you set up keys, and the Design system page is for developers. Needs review is where a question like "what's broken?" is most useful.
:::

I'm building with my recommendations now, so nothing waits on you. If you
answer differently, I'll change it.

## Answers (Karthik, 2026-11-30)

1. **Yes:** a chat is a thread; ⌘N starts a new one; the history icon lists
   earlier chats.
2. **The Agent screen goes.**
3. **The bar is absent on Settings and the Design system page.**

All three match the recommendations the build started with.

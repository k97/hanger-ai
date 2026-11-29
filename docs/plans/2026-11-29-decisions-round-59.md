# Round 59: the Agent and your Claude subscription

You said the Agent screen doesn't work in the installed app. I had it
diagnosed. There's no defect that only shows up in the installed app. With the
same environment a Finder launch gives, the Agent screen reports:

> You're signed in to Claude Code with a subscription. The agent needs an API key.

and Ask stays off. That's the design you ruled in T23: the Agent runs `claude
--bare` with your own `ANTHROPIC_API_KEY`, and has no subscription route. Your
shell has no such key, because you sign in with a subscription.

Separately, the diagnosis found four real problems with the check itself:
blank status while it's checking, a false "Pick an engine" if the store won't
open, and a false "too old" or "no key" if one of the two status commands
times out. Those are being fixed now, without a decision from you.

## Should the Agent use your subscription?

A subscription route would run `claude -p` without `--bare` and use whatever
you're signed in with. The earlier plan says nothing builds that route until
Anthropic says whether a third-party app may drive a person's subscription
this way. No answer from Anthropic is on record.

:::question
What should Hanger do about the subscription?

- [ ] Keep the API-key-only rule, and make the no-key screen say exactly what to do (the `export ANTHROPIC_API_KEY=…` line to put in your shell profile, and that Hanger reads it when a run starts)
- [ ] Add a subscription route now, as an option you turn on, and accept the risk that Anthropic's terms don't allow it
- [ ] Add it, but only after I check Anthropic's published terms and bring you the quote

Recommended: Keep the API-key-only rule and improve the no-key screen. A subscription route could breach terms you haven't seen, and the risk lands on your account, not on Hanger. The improved screen costs an hour. If you want the route, ask me to check Anthropic's terms first.
:::

## Also: what does the installed app show?

I couldn't see the installed app's window; other windows were covering it. If you open the Agent screen there, the line under the Ask button tells us whether it matches the above. If it shows something else, tell me what it says.

## Answer (Karthik, 2026-11-29)

**Keep the API-key-only rule**, and make the no-key screen say exactly what to
do: the `export ANTHROPIC_API_KEY=…` line to put in his shell profile, and that
Hanger reads it when a run starts. No subscription route.

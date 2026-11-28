# Round 57: P8's keyed run has no key to use

Everything except P8 is merged into `main`, with gates green. P8, the in-app
agent, is fixed, reviewed and retaken, apart from one small Reach card check
that's running now.

The keyed run (Task 15) couldn't start, because your login shell has no
`ANTHROPIC_API_KEY`. You use Claude through your subscription (`claude auth
status` reads `authMethod: "claude.ai"`). The agent runs only with an API key,
by design: `--bare`, and no subscription route, as you ruled in T23. So on
this Mac today the Agent panel will show "You're signed in with a
subscription. The agent needs an API key."

What the keyed run would confirm is still open:

- what a successful run reports;
- that the key never reaches Hanger's own server;
- the structured answer's real shape;
- that no tool call is denied;
- that the streams and the run folder hold no trace of the key.

The code assumes the safe reading of each, and tests pin those readings. But
nothing has run against the real Claude API yet.

:::question
What should happen with P8's keyed run?

- [ ] Merge P8 now with the keyed run owed; I'll add a key when I want to try the agent, and you run the check then
- [ ] I'll put an `ANTHROPIC_API_KEY` in my shell now; run the check, then merge
- [ ] Hold P8's merge until the keyed run has passed

Recommended: Merge now with the keyed run owed, before any release. Every other check has passed. Nothing is pushed without your word, and the run needs a key you don't keep in your shell today. I'd file it as a release blocker, so P8 can't ship untested against the real API.
:::

## Also owed before any push

Your screen was locked during the last runs, so these were proven by the
app's page text and the engines' own JSON lists, not by screenshots:

- P5c's plugin checks;
- P3's final surfaces;
- P8's retakes.

They need you at an unlocked screen for about 15 minutes.

## Answer (Karthik, 2026-11-29)

**"merge P8".** Merged into `main` as `473cbca7`. Gates on the merged tree:
vitest 2191, cargo test 1710 passed and 0 failed, tsc 0, gitleaks clean ×2.
The keyed run is a release blocker (TODO T49), and the frames are still owed
before any push.

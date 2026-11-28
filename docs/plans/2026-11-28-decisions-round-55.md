# Round 55: P8's last questions, and its keyed run

P8 (the in-app agent, option C) is code-complete. The final Opus review found
five Important issues, and all five are fixed, re-reviewed and approved. On
its tip `bac79dad`, 1695 Rust and 2161 frontend tests pass, and so do `tsc`
and both gitleaks runs. It adds no new dependency, and the store schema
hasn't moved.

Five questions for you, then the keyed run.

## 1. The panel's new lines

These were written for the panel after the naming round, so they need your
sign-off.

| Where | Line |
|---|---|
| Readiness check failed | Hanger couldn't check whether the agent can run. · **Check again** |
| Saving the engine pick failed | Hanger couldn't save that choice. |
| A reference the scan no longer has | Not available now |
| Finished | Answered. {n} turns, about ${cost}. *(or "Answered. {n} turns." with no cost)* |
| No scan record for the subject | Hanger has no scan record for that, so it can't be asked about. |
| Unknown engine | Hanger doesn't know that engine. |
| No scan yet | Hanger hasn't finished a scan yet. Ask again once it has. |
| Store unreadable | Hanger couldn't read its own scan results. |
| Run files couldn't be written | Hanger couldn't write the files a run needs, so nothing started. |
| Hanger's own binary missing | Hanger couldn't find its own program, which the agent needs to read your engines. |

:::question
Do the panel's new lines stand?

- [ ] Yes, as written
- [ ] Yes, except the ones I've annotated

Recommended: Yes, as written. Each one says what happened and what's true now, in Hanger's nouns, and none promises more than the code does.
:::

## 2. Two checks run in your real home

To say whether the agent can run, Hanger runs `claude --version` and
`claude auth status` in your real home. A throwaway home would always read as
signed out. Hanger reads only what those two commands print, never a
credential file, and `docs/ipc.md` says so.

:::question
Is that acceptable?

- [ ] Yes, keep the two readiness checks in the real home
- [ ] No, find another way

Recommended: Yes. They're read-only status commands, and they're the only honest way to know whether you're signed in.
:::

## 3. Run folders

Each run writes `mcp-config.json` and `scope.json` into its run folder, and
nothing removes them afterwards. Neither holds a key or a secret. They hold
the path to Hanger's own server and the ids the run was allowed to see.

:::question
Should Hanger prune those two files once a run's record is written?

- [ ] Yes, delete them once the run ends, and keep the record
- [ ] No, keep them for debugging

Recommended: Yes, delete them once the run ends. The record keeps what matters, and nothing then builds up in your data folder.
:::

## 4. The engine half of option C

Option C puts an Agent tab in the inspector. Assets have an inspector, but
engines don't yet, so there's no engine Agent tab. You ask about an engine
from the Agent screen on the rail.

:::question
Is that acceptable for now?

- [ ] Yes, and file the engine Agent tab as a TODO for when an engine inspector exists
- [ ] No, build an engine entry point now

Recommended: Yes, as a TODO. The rail screen already covers engines, and building an engine inspector just for this would be a new screen of its own.
:::

## 5. The keyed run (Task 15)

The last check needs a real `claude --bare` run with your
`ANTHROPIC_API_KEY`, which Hanger reads from your login shell. One question
costs cents. It confirms things only a keyed run can show:

- what a successful run reports;
- whether the key ever reaches Hanger's own server (it shouldn't);
- the structured answer's real shape;
- a long call against the 120-second wait;
- that the run folder holds no trace of the key. The check greps for it and
  never prints it.

The screenshots, Task 14, use a fake `claude` and a fake key in a throwaway
home, so they need nothing from you. I'll run them as soon as the spike runs
free the app.

:::question
Can I do the keyed run myself, letting Hanger's dev build read your key from your shell the way the product does?

- [ ] Yes, run it; nothing prints or stores the key
- [ ] No, I'll run it myself; send me the steps

Recommended: Yes, run it. That's exactly the path the product takes, the check greps every file for the key without printing it, and it costs cents.
:::

## Answers (Karthik, 2026-11-29)

1. **The panel's new lines stand as written.**
2. **Yes:** the two readiness checks stay in the real home.
3. **Yes:** delete `mcp-config.json` and `scope.json` once the run ends, and
   keep the record.
4. **Yes, as a TODO:** an engine Agent tab waits for an engine inspector
   (TODO T45).
5. **Yes, run the keyed check:** Hanger's dev build reads his key from his
   login shell, as the product does. Nothing prints or stores the key, and
   the run folder is grepped for it without printing it.

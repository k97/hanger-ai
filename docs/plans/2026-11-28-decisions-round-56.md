# Round 56: the spike results, Gemini, and what the runs left behind

You can reopen Hanger AI now: every engine's `spike` is removed, and your
store counts are unchanged.

## What the runs found

| Engine | A tool the server adds | A tool it removes | Hanger's switch off / on |
|---|---|---|---|
| Claude Code (default mode) | picked up next turn | dropped, and Claude Code itself refuses a call | from the next session |
| Claude Code (tool search off) | the same | the same | the same |
| Codex 0.172.0 | only in a new session | **not dropped**: it called a tool the server no longer offered | from the next session |
| Antigravity 1.5.18 | next turn | dropped next turn | **next turn** |
| Gemini CLI | not measured, because it stopped at sign-in | | |

**Your Q12 bar is met.** Claude Code and Antigravity both drop a removed
tool mid-session, so the gateway shim goes on the roadmap. Codex is the
counter-case. The overview card's "applies" line will say, per engine:
the next session for Claude Code and Codex, the next turn for Antigravity,
and nothing for Gemini until it's measured.

## 1. Gemini

When it launched, Gemini updated itself from 0.56.0 to 0.71.1, then stopped
at "No authentication method selected". I didn't sign in for you.

:::question
Should Gemini be measured?

- [ ] Yes: I'll sign in to Gemini CLI, and you rerun its spike (about ten minutes, with Hanger quit again)
- [ ] No: leave Gemini unmeasured; its card claims nothing about when changes apply

Recommended: No, for now. The bar is already met without it, and the card stays honest by claiming nothing for Gemini. Measure it whenever you next use Gemini (filed as a TODO).
:::

## 2. What the runs left on your machine

None of these involve Hanger, and all of them are harmless:

- **Codex:** `~/.codex/config.toml` gained `[tui] screen_reader_detection_done = true`, written by Codex itself on its first terminal launch.
- **Antigravity:**
  - `mcp_config.json` holds the same servers, but `agy` rewrote it with the keys in a new order.
  - A stray cache file stayed after `agy mcp remove`: `~/.gemini/antigravity-cli/mcp/spike/spike_alpha.json`, 110 bytes.
  - Its `settings.json` gained a trusted-workspace entry for the scratch folder.
- **Gemini:**
  - It updated itself to 0.71.1.
  - `~/.gemini/trustedFolders.json` gained the scratch folder.
  - `projects.json` and `installation_id` changed.
- **Terminal:** the windows the runs opened are still open.

:::question
What should happen to the leftovers?

- [ ] Delete the stray `spike_alpha.json` cache file and leave the rest
- [ ] Leave everything as it is
- [ ] I'll tidy them myself

Recommended: Delete the stray `spike_alpha.json` cache file and leave the rest. It's the only file that names the test server. The trust entries point at a `/tmp` folder that will vanish, and the rest are the engines' own bookkeeping.
:::

## Answers (Karthik, 2026-11-29)

1. **Gemini stays unmeasured for now.** Its card claims nothing about when
   changes apply, and it gets measured the next time he uses Gemini (TODO T47).
2. **Delete the stray cache file and leave the rest.** Done:
   `~/.gemini/antigravity-cli/mcp/spike/spike_alpha.json` (110 bytes, the
   spike's tool schema, checked before deleting) and its empty `spike` folder
   are removed. Nothing named `spike` is left there.

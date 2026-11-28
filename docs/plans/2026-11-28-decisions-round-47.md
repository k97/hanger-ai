# Round 47: one macOS prompt only you can answer

Engine status (P7) is built and reviewed, and everything in its G3 live check
that could run has passed: the CLI versions, the update checks, the Refresh
button and the off switch for update checks, and the store counts. G3 also
found a real bug, where a signed-in Codex user showed as "Not reported". It is
fixed, tested, and the release build was rebuilt.

**The last piece is blocked by a macOS prompt.** The rebuilt app asks for
access to your Documents folder. A rebuilt, ad-hoc-signed app has a new code
identity, so macOS asks again. The prompt is still on screen on your Mac,
and the app can't finish its first scan until it's answered. Allow or Don't
Allow records a privacy decision for this build, and that isn't mine to make.

What the prompt blocks: seeing the Status rows in an app opened from Finder,
and proving that Codex now reads "Signed in". The unit tests and the dev
build already show both. What they can't show is the Finder launch itself.

:::question
How should P7's last check be closed?

- [ ] I'll click Allow on the prompt — then I rerun the check against the built app, and merge P7 after it passes
- [ ] Accept the gap in writing — merge P7 now, and the Finder-launch check becomes a TODO for you to run by hand
- [ ] Hold P7's merge until I can answer it

Recommended: I'll click Allow on the prompt. It's a test build of Hanger from this repository, and the check has real value. If you're not at the Mac, the second option is safe: the unit tests and the dev build already cover the fix.
:::

## Answer (Karthik, 2026-11-28)

**I'll click Allow on the prompt.** The G3 agent reran against the rebuilt app. The prompt was gone and the scan finished within 5 seconds, so the answer is confirmed by the store, not taken on trust. All five engines were checked in a Finder-launched build, including Codex reading "Signed in with ChatGPT" (`docs/plans/2026-11-28-t19-g3.md`).

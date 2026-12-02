# Queued copy and README, 2026-12-02

Two small tasks, run after the Ask composer branch (`k97/ask-composer-gel`) is merged to `main`. Each task is run by a fresh implementer in a worktree off the merged `main`, then reviewed.

Decided by Karthik on 2026-12-02: the Ask field's placeholder is option 1 below; the repo blurb is already set on GitHub ("The harness for your harnesses: see what every coding agent loads and change it safely. A model proposes, you approve."); the README's section set is fixed (`.claude/rules/readme.md`); Cargo.toml's description and the README's platform statements stay as they are.

## Global constraints

- Surgical diffs: only the files each task names. No `src-tauri/` change in either task.
- Strings go through `/humanizer`; copy must be literally true of the code (`.claude/rules/ui-copy.md`). Every claim a task writes is grepped against the code first.
- Gates, each its own command with its exit code, from the worktree root: `npx vitest run`, `~/.bun/bin/bunx tsc --noEmit`, `gitleaks detect --source .`, `gitleaks detect --source . --no-git -c .gitleaks.toml`. `cargo test` is not needed (no Rust change); say so.
- Commits end with `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`. Never `git commit -a`, never `git push`.

## Task 1: the Ask field's placeholder

`ASK_PLACEHOLDER` in `src/utils/agentCopy.ts` changes from "Ask about your setup" to **"Ask about your setup, or ask Hanger to change it"**. It is also the field's accessible name, so every test that finds the field by the old string changes with it (`grep -rn "Ask about your setup" src`). `ASK_LIVE_PLACEHOLDER` is unchanged. Red first: change the pinned assertions in `src/components/AskBarView.test.tsx` (the two `placeholder` expectations) before the constant. No other behavior change. Report which of the touched tests assert text and which only look the field up, and say that the pill's fit at the 1024px window width is a geometry claim happy-dom cannot check.

## Task 2: README refresh

Edit `README.md` prose only. Keep the eight `##` headings exactly (`src/__tests__/readme-sync.test.ts` `SECTIONS`). Do not hand-edit the three generated regions (`coverage`, `ipc`, `tests`); run `~/.bun/bin/bun run src/__tests__/readmeCounts.ts` and commit whatever it changes. Leave the `![IMAGE — main inventory view]` placeholder line alone (screenshots are pending).

1. **Opening paragraph:** rewrite to the new positioning: an interface for the agent harness; Hanger shows what each engine loads and changes its setup safely; a model can propose changes and nothing applies until the person approves. Keep "local-first macOS app" (true today) and the two reference links.
2. **How it works:** after the existing read-time paragraph add one short paragraph on changing things: switches, Add server and skill install are each backed up, written in one step and read back, and can be undone; the Agent only files proposals and the approve path is reachable only from the webview. Link `docs/mcp-server.md`; do not restate its tool list.
3. **Design decisions:** add a seventh quoted item, "The model proposes; only you apply", and change "Six choices" to "Seven choices". The allow-list of what the Agent may file is pinned by `src-tauri/tests/agent_mode_tests.rs`; name it.
4. Nothing in the README that a `docs/` file already carries (grep before adding). Cite by name, not line range. Every relative link resolves (`readme-sync`). `readme-sync` and the full suite stay green.

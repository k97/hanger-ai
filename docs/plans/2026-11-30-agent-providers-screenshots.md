# Agent providers: screenshot and live-run steps for Karthik

Nothing in this branch has been seen in a running app. The tests prove structure,
key handling and the wire formats against local mock servers; happy-dom lays
nothing out. These are the steps that close the gap. They follow
`.claude/rules/verifying-ui.md`: the dev window is `Hanger AI (dev)` with owner
`tauri-app`, filter CGWindowList by the dev pid, take the window with width at
least 900 and height at least 600, re-read the bounds before each capture, focus
the window first, and corroborate each frame by state (the store, the mock log),
not by the click having been sent.

## 1. Isolated HOME and the mock provider

```
export REAL_HOME=$HOME
export CARGO_HOME=$REAL_HOME/.cargo RUSTUP_HOME=$REAL_HOME/.rustup
export TH=$(mktemp -d)/home
mkdir -p $TH/.codex $TH/.claude/skills/demo
# a codex config with one server and a skill, so the app has something to ask about
printf '[mcp_servers.github]\ncommand = "echo"\n' > $TH/.codex/config.toml
printf -- '---\nname: demo\ndescription: demo\n---\n' > $TH/.claude/skills/demo/SKILL.md
```

Before moving HOME, read the real store's mtime and per-kind counts and keep them:

```
sqlite3 -readonly "$REAL_HOME/Library/Application Support/com.rkarthik.hanger/hanger.db" \
  "select category, scope, count(*) from assets group by category, scope order by category, scope;"
stat -f %Sm "$REAL_HOME/Library/Application Support/com.rkarthik.hanger/hanger.db"
```

Start the mock (any free port), then the dev app from this worktree. Scrub
`CLAUDE*` variables first. Debug builds only: a release build ignores the
variable, and a debug build with it set keeps keys in memory, so the real Keychain
is never touched.

```
node scripts/dev-mock-provider.mjs 8788 > $TH/../mock.log &
curl -s -H 'x-api-key: k' 127.0.0.1:8788/v1/models        # lists claude-mock-haiku-1
env $(env | grep -o '^CLAUDE[A-Za-z_]*' | sed 's/^/-u /') \
  HOME=$TH HANGER_AI_MOCK_PROVIDER=http://127.0.0.1:8788 ~/.bun/bin/bun run tauri dev
```

Wait for the first scan (`last_scan_completed_ms` in `$TH/Library/Application Support/com.rkarthik.hanger/hanger.db`).
Set the window to 1024 wide; capture each frame below in both themes (Settings,
General, Theme: Light, then Dark; read the `theme` preference first and restore it).

## 2. Frames

1. **No key.** Agent screen with no key anywhere: the line `Add an AI key in Settings to use the Agent.` and the button `Open Settings`. Click it: Settings opens on AI keys.
2. **Key states.** Only now create the shell key, since the login shell is asked each time and an earlier file would have spoiled frame 1: `printf 'export GEMINI_API_KEY=mock-shell-0000\n' > $TH/.zshenv`, then reopen Settings, AI keys, three rows. Gemini reads `Found in your shell profile. A key saved here takes priority.` (the mock run reads presence only, never the value, so this key cannot run anything: the Agent screen would offer Gemini and a run on it fails with no key). Anthropic and OpenAI read `No key saved.`
3. **Saving.** Paste `mock-key-0000` into Anthropic and Save: the field empties, the row reads `Saved in your Keychain.` (in a mock run it is memory), `Saved.` appears, a Remove button shows, and the Model row appears with `claude-mock-haiku-1`. Do the same for OpenAI. Check by state: the field's value is empty; the mock log has `GET /v1/models` lines and no key text (the log never records headers).
4. **Remove.** Remove OpenAI's key: the row goes back to `No key saved.` and the Model row goes.
5. **Picker.** With Anthropic and OpenAI both keyed the Agent screen shows `Run with` with both. Pick OpenAI and check the `agent_provider` row in the throwaway store.
6. **Ready.** With Anthropic keyed in Settings the line reads `Using claude-mock-haiku-1 from Anthropic.`, because listing the models after the save stores the default. The shorter `Using Anthropic.` only shows for a provider with a key and no stored model, which a mock run reaches only if the preference row is deleted by hand.
7. **Answer.** Ask `Which engines are on this Mac?` with Cmd+Enter: your question appears as a message, a tool line (Engines on this Mac), then `This is a mock answer.` and `Answered. 2 turns, ...`. Enter alone adds a newline and does not ask.
8. **Refusal.** Ask `Please refuse this one.` The failed line for a refusal reads `Anthropic declined to answer that.` (use the provider you picked).
9. **The other wires.** Pick Gemini only after saving a key for it in Settings (a shell key cannot run in a mock run), then repeat 7 for each of OpenAI and Gemini.
10. **Cancel.** Ask, then Cancel while it works (the mock answers at once, so start with a long question or add a delay with a `sleep` on the mock; if the run ends first the frame shows the answered state instead, which is fine).
11. **Waiting proposal.** The mock never files one; this state is covered by the Design system specimen only. Open it there.
12. **Specimens.** Design system page: the Conversation, Message, AI keys and every Agent panel state, in both themes.

Things the tests cannot see and these frames settle: the Conversation's scroll
follow and whether a long answer lands at its tail, the empty-state height, the
provider select at 384px (the inspector's Agent tab) and 640px, a 100-character
model id in the Settings select, focus after Save and Remove, and the Cancel
button while a run is live.

## 3. Clean up

Kill the app and the mock, `rm -rf` the throwaway, and re-read the real store's
mtime and counts. Both must match step 1 (expected `skill|global` 573, `tool|global` 75).

## 4. Owed: the live run with a real key

Only Karthik can paste a real key in Settings. With one saved (Keychain, outside
the mock), ask the Agent a question for each provider you hold a key for
(T49 in `docs/TODO.md`): check that the model calls `submit_answer`, that each
provider accepts the replayed turns and Gemini's schema, and that a reasoning
model fits the output caps (Anthropic 16k, OpenAI and Gemini 32k). Nobody reads
the key at any step.

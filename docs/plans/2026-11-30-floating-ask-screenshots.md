# Floating Ask bar: screenshot and hands-on steps

Nothing in this branch has been seen in a running app. Tests prove structure, keys, state and the
wire formats; happy-dom lays out nothing (every offset and rect is 0), so placement, the 16px gap,
radii, the focus rim, the scroll pill's position, menu flipping and every real click are still
open. These steps close that gap. They follow `.claude/rules/verifying-ui.md`: the dev window is
`Hanger AI (dev)` with owner `tauri-app`; filter CGWindowList by the dev pid; take the window with
width at least 900 and height at least 600; re-read bounds before each capture; focus the window
first; and corroborate every frame by state (the store, the mock log, the DOM), not by the click
having been sent. Nobody reads or pastes a real key at any step.

## 1. Isolated HOME and the mock provider

```
export REAL_HOME=$HOME
export CARGO_HOME=$REAL_HOME/.cargo RUSTUP_HOME=$REAL_HOME/.rustup
export TH=$(mktemp -d)/home
mkdir -p $TH/.codex $TH/.claude/skills/demo $TH/Work/repo-a/.codex
printf '[mcp_servers.github]\ncommand = "echo"\n' > $TH/.codex/config.toml
printf '[mcp_servers.alpha]\ncommand = "echo"\n' > $TH/Work/repo-a/.codex/config.toml
printf -- '---\nname: demo\ndescription: demo\n---\n' > $TH/.claude/skills/demo/SKILL.md
```

Before moving HOME, keep the real store's per-kind counts and mtime (`shared-asset-machinery.md`):

```
sqlite3 -readonly "$REAL_HOME/Library/Application Support/com.rkarthik.hanger/hanger.db" \
  "select category, scope, count(*) from assets group by category, scope order by category, scope;"
stat -f %Sm "$REAL_HOME/Library/Application Support/com.rkarthik.hanger/hanger.db"
```

Start the mock and the dev app from the worktree (debug build only: a release build ignores the
variable, and with it set keys live in memory, so the Keychain is never reached). Scrub `CLAUDE*`:

```
cd /Users/karthik/.config/superpowers/worktrees/hanger-ai/v092-ask
node scripts/dev-mock-provider.mjs 8788 > $TH/../mock.log &
env $(env | grep -o '^CLAUDE[A-Za-z_]*' | sed 's/^/-u /') \
  HOME=$TH HANGER_AI_MOCK_PROVIDER=http://127.0.0.1:8788 ~/.bun/bin/bun run tauri dev
```

Wait for the first scan (`last_scan_completed_ms` in `$TH/Library/Application Support/com.rkarthik.hanger/hanger.db`).
Link `$TH/Work/repo-a` as a repository so a repository screen exists. Read the `theme` preference
first; capture each frame in light and dark (Settings, General, Theme) and restore it after.
Widths: 1024 (the default) and 1500 (zoom the window, or resize it through the MCP bridge's
`manage_window`; the capability refuses sizes under 860).

The mock's keywords, in the newest question: `refuse` (a refusal), `long` (fourteen paragraphs),
`shorten` (over the 16,000-character cap), `slow` (the reply is held 12 s: Stop shows),
`busy` (a 503 with the provider's own text). Every answer says `Earlier turns seen: N.`, which
proves the follow-up memory. The mock files no write proposal (its propose tools need ids only
Hanger can give), so a proposal waiting is seen only in the Design system page's `proposal`
specimen (§3, frame 20).

## 2. Frames

Capture each in both themes at 1024; frames marked (W) also at 1500. State in brackets is what to
read from the DOM or store to corroborate.

**No key and placement**
1. Global, idle bar (W): the pill centred over the list column, 16px above the foot, `⌘J` hint at the right; the page text runs under it. [DOM: `[data-testid="ask-surface"]` rect: its bottom is 16 above `main`'s bottom edge, its width is min(main width - 16, 688); `ask-bar` is the full-width wrapper]
2. Click the pill: with no key the card says there is no key and shows `Open Settings`; the field is read-only. [mock log empty]
3. Click `Open Settings`: Settings opens on AI keys; **no bar on Settings**. [`selected_sidebar_item=settings` in the store]
4. Design system page (dev builds): **no bar**. [`selected_sidebar_item=design`]
5. Save `mock-key-0000` for Anthropic (Settings, AI keys). Back to Global: idle bar again, no stale no-key line. [the setup re-asks on return: mock log shows `GET /v1/models`]

**Focus, chips, the three screens**
6. Click the field (W): the card with chips: no history icon yet, five or fewer chips, `All suggestions` at the end. Global without a selection: `What's broken?` first.
7. `All suggestions` menu: lists every question that fits the screen; click one: it sends at once.
8. Select the `demo` skill row: chips become subject-aware (`Which engines read this skill?` ...) and the header reads `About demo` once a thread exists. Select an MCP server: server chips. Select an engine on Global: engine chips.
9. A repository (`repo-a`): repository chips. Needs review: `What's broken?` first.

**Conversation**
10. Send `Which engines are on this Mac?` with Enter (W): the card expands, your question is a bubble pinned to the top, a tool line, then `This is a mock answer. Earlier turns seen: 0.` Send turned to Stop and back. [the run record under `$TH/Library/Application Support/com.rkarthik.hanger/agent/runs/<id>/` has `record.json` and a 0600 `turn.json`: `ls -l`]
11. Shift+Enter in the field inserts a newline and does not send; ⌘Enter sends.
12. A follow-up in the same chat: `And which of those are switched off?` The answer ends `Earlier turns seen: 1.`
13. ⌘N: a new empty chat; chips return, the history icon appears. Open it: two entries with times; pick the first: its turns load and a new question continues it (`Earlier turns seen: 1` becomes 2 after one more).
14. `slow please` (W): Stop shows for 12 s; click Stop: the run ends `Cancelled`; Try again appears.
15. `refuse this`: the failed line names the provider. `busy please`: the busy line plus the provider's own text (`mock: this model is busy right now`) in secondary ink, two lines at most, and Try again; the runner retries once itself, so allow about 3 s.
16. `long please` (W): the answer outgrows the card; the question stays at the top; scroll up: the scroll-to-bottom pill appears when more than 20px sit below and is hidden while a run is live; click it.
17. `shorten please`: the shortened line under the answer.
18. Expand toggle: a taller card; collapse back.

**Keys and dismissal** (state read from the DOM: card present or not, active element)
19. ⌘J opens and focuses; ⌘J again collapses and blurs. Esc collapses (and does not close an open inspector). Click anywhere outside the bar collapses it; a click inside a menu (history, providers) does not. Navigating to another screen collapses the card; a live run keeps going (frame 14's run survives a screen change). ⌘N while a run is live only opens the bar.
20. Palette: ⌘K, type `demo`, pick `Ask about demo`: the asset is selected and the bar opens focused.
21. Design system page, Composites: the bar's eleven specimens in both themes (idle, chips, two providers, no key, streaming, expanded, **proposal**, shortened, refused, busy, empty history).

**Provider picker**
22. Save a second key (OpenAI): the picker shows both; pick OpenAI; ask: mock log shows `POST /v1/responses`. Reload (`touch index.html`): the pick persists. [`agent_provider` row in the store] Run once more: the picker is unchanged after the run (the frame run on main saw it flip).

**Layout against the neighbours**
23. Global with the overview card docked and open, bar idle and then expanded: main's docked card reserves 72px at the bottom; confirm the card's last row is not under the pill.
24. Needs review with a long list: the last row can be scrolled clear of the pill? (The bar reserves no space, as designed; note what is hidden at rest.)
25. Rail: no Search button, no Agent entry. [`icon_rail` label list]

**Things only a hand can prove** (synthetic input lies here; see `verifying-ui.md`):
a real click in the no-key field opens the card; focus returns to the field after Send/Stop and after the palette closes; history and provider menus flip upward at the window foot; the pill's sticky position over a scrolling list; text selection in the answer; Tab order through the chips.

## 3. Clean up

Kill the app and the mock, `rm -rf` the throwaway, and re-read the real store's mtime and
per-kind counts: both must match step 1.

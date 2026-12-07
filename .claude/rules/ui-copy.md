# UI copy and labels

- **A first-time label gets a researched naming brief and Karthik's sign-off
  before it lands.** Renames he has already ruled on are exempt (the pane is
  "Global", not "Profile"; "Needs review"; "Design system").
- **Every user-facing string goes through `/humanizer` before it lands** —
  empty states, pending states, banners, tooltips, buttons. Karthik asked for
  this on 2026-08-16 after a pending line shipped as first drafted.
- **His suggested wording is direction, not the string.** Take the intent,
  write the line properly in the app's voice, show him the result.
- **A label that tells rows apart is proven on rows that tie, at drawn
  width.** The same-name folder chip (2026-12-07) passed on this machine's 21
  pairs and took two `--dev` rounds: copies in one parent got the same label,
  a first-four-characters cut tied `writ…`/`writ…`, and the 160px chip cut at
  the end, where the labels differ. Test same parent, shared prefix and long
  names, and measure `scrollWidth` against `clientWidth` in the dev app.
- **Copy must be literally true of the code.** "Results appear as roots
  finish" shipped and was false — inventory lands only on `scan://complete`.
  Read what the code does before describing it. A claim of absence ("X is
  not read") goes false when a sibling branch adds X, so at each merge grep
  the merged tree's strings, model-facing ones included, for claims the
  other branch falsifies (the Antigravity sentence, round 39, 2026-11-27).
- **Claims about what a file holds, what a ruling is, or what a retry does
  are the ones that went false.** Each was caught by a review, not a test:
  ipc.md said two files held no provider text, and one held a failed run's
  detail and the other the question's first 60 characters (`10fa0b24`); a
  comment called rulings "signed" that were decided under the standing order
  (`d1c85a69`; "signed" is only what Karthik signed and is committed); a 429
  line promised that trying again may work, and a 429 can be a daily quota
  (`38e96982`); a tooltip generated for every engine and kind pair claimed a
  count for pairs Hanger has no directory for (`cfe78194`). Before writing
  one, grep the field, the ruling's commit, the status or the table the
  sentence ranges over.
- **Two sentences each true of its own kind can contradict each other.** The
  Unused line named Codex as counted (MCP servers) and its note named Codex as
  unseen (skills); both true, read together a contradiction (`6bb25568`). When
  an engine is counted for one kind and not another, the sentence names the kind.
- `no-hardcoded-engine-copy.test.ts` reads comments under `src/components/`
  too: say "an engine counted for one kind", not "Codex" (`20bd2d36`).
- **Empty is a finding; pending is not.** No pane asserts an absence before
  `scannedAt` is set. `.claude/DESIGN.md` → Panes has the states and the
  final strings.
- Use the app's own nouns: "engine" (not "agent" for Claude Code et al.),
  "MCP servers" (not "tools"), "the global store". `src/utils/prose.ts` has
  `categoryNoun` and `joinNames` for the sentence forms.

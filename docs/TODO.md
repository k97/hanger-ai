# TODO

Work that is queued rather than open-ended. Each entry says what is wrong,
what blocks it, and what "done" looks like, so it can be picked up without
re-deriving anything.

This is not `docs/findings.md` (defects recorded with evidence and
deliberately left unfixed) and not `.claude/rules/known-debt.md` (standing
constraints an agent should know before touching an area). Things here are
meant to be finished and deleted.

---

## T1 — `docs/findings.md` cites `AGENTS.md`, which is now a stub

**Karthik's instruction, 2026-08-16: pick this up first thing once the
current sessions are finished.**

`AGENTS.md` was captured into `.claude/rules/` and archived on 2026-08-16
(commit `a8418c7`). Four citations in `docs/findings.md` still point at it:

- `:24` — "AGENTS.md already pinned the invocation" → the gates now live in
  `CLAUDE.md` → Verification.
- `:52` — F6, "AGENTS.md mandates" the DisclosureBanner rule →
  `.claude/rules/known-debt.md`.
- `:281` — "`AGENTS.md:88` currently *mandates* DisclosureBanner" → same
  file; the line number is dead and should become a section reference, not
  another line number.
- `:293` — "amend AGENTS.md and DESIGN.md" → names the file to amend in a
  proposed sequence of work.

**Blocked on:** `docs/findings.md` was modified by a concurrent session
throughout 2026-08-16 and was left alone deliberately. Editing it while that
session holds it risks sweeping their work (see
`.claude/rules/shared-checkout.md`). Confirm the file is nobody's before
touching it.

**Done when:** the four citations resolve to a file that exists, and
`git grep -n "AGENTS\.md" -- docs/findings.md` returns nothing.

**Not in scope:** every other `AGENTS.md` in the tree is the product concept
— the rules file Hanger scans for — not a citation of the governance
document. `docs/scanning.md`, `docs/ipc.md`, `SECURITY.md`, `scanner.rs`,
`agents.rs`, and the test fixtures are all correct as they stand. Do not
"fix" them.

**Done 2026-11-30 (`0a85abd0`):** the four citations now name `CLAUDE.md` → Verification and `.claude/rules/known-debt.md`; a grep for the archived file name in `docs/findings.md` returns nothing.

---

## T2 — DESIGN.md's chrome citations need re-deriving — CLOSED

**Half resolved 2026-08-17.** Karthik ruled the orphaned hunks should land;
they did, as `40bc898`. `tauri.conf.json` now has `trafficLightPosition.y: 22`
and `App.tsx` the crumb's `pl-[51px]` plus `shrink-0` on the three `tbBtn*`
variants, so `DESIGN.md:606` and `:637` are true as written again.

**Closed 2026-08-25**, audited rather than assumed. Every citation in the
"Window chrome — one vertical baseline" section (`DESIGN.md:1054-1116`) now
points at what it claims, verified line by line:

    App.tsx:1325        <div data-tauri-drag-region … relative z-40 h-10 shrink-0 flex items-center>
    App.tsx:1440        <header data-tauri-drag-region … relative h-10 shrink-0 flex items-center>
    App.tsx:1781        <div data-tauri-drag-region className="relative h-10 shrink-0">
    App.tsx:1327        <div className="w-[76px] shrink-0" aria-hidden="true" />
    App.tsx:1148-1153   const tbBtnClass = "relative h-[27px] min-w-[27px] …"
    App.tsx:1320-1324   the z-40 comment
    App.tsx:1451-1453   the crumb's pl-[51px] / pl-[18px]
    tauri.conf.json:26  "y": 22
    InspectorCap.tsx:93-94  const tbBtnActiveClass

Three things the audit found that the entry did not predict:

1. **The entry's own success criterion had drifted.** `DESIGN.md:605-611` and
   `:633-645` hold Flyout props and the identity row today; the section moved
   to `:1054-1116` during v4. A done-when written as line numbers into a
   churning document decays exactly like the citations it polices.
2. **The `App.tsx` citations became correct by accident.** Before `bd26400`,
   `App.tsx:1325` pointed at a *comment*, five lines above the cap it names.
   Narrowing `InspectorCapAsset` deleted five lines higher up and slid the
   citation onto its target. Nobody re-derived it; arithmetic did.
3. **Editing a comment invalidated nine citations.** Lengthening
   `InspectorCap.tsx`'s header comment by nine lines (`08aceda`) shifted
   seven `DESIGN.md` citations and two of that file's own. All repointed
   here.

One claim was also incomplete rather than mis-cited: the crumb's `pl-[51px]`
applies when `sidebarCollapsed` **and** the view is not the link map, not on
`sidebarCollapsed` alone. Corrected.

**What this says for the citation problem generally.** Points 2 and 3 are the
argument: a line citation into a file under active edit is correct only until
the next unrelated change above it, and neither direction of drift produces a
signal. All 215 citations are in bounds, so a bounds guard is decoration; the
token-proximity check that found 16 stale ones covers only the ~25 citations
with an adjacent backticked token and false-positives on paraphrase. The
durable fix is a convention change — cite symbols, or ranges anchored to
symbols — not a guard over line numbers. Left as a proposal, not taken.


---

## T3 — Needs review still asserts a negative during the first scan

The empty-state work (`1d33d39`) gated the *list body* on `scannedAt`, and
stopped there. The two figures around it were missed and still make the same
claim the fix existed to remove:

- The summary reads **"0 things need a decision from you"** while the first
  scan is running (`NeedsReviewPane.tsx`, the `review-total` span and the
  sentence beside it).
- The foot reads **"0 issues across 0 locations"** at the same moment.

Figures rather than prose, so it reads as a measurement rather than a
sentence — which arguably makes it worse, not better. `hasScanned` already
exists in that file (`:78`) and reaches only the empty-list branch.

Left alone at the time because the approved scope was the list body and the
copy; extending to the summary would have been scope creep on a brief
Karthik had already ruled on.

**Done when:** neither figure asserts a total before `scannedAt` is set, and
a test pins it the way `needs_review_pane.test.tsx` pins the list body.

**Done 2026-11-30 (`03ee82c0`):** with a zero total and no `scannedAt`, the summary holds its line blank and the foot draws no figure; the zero shows once a scan has looked. A nonzero total before `scannedAt` still shows, because it is not a negative claim and an existing test renders it. Owed: a screenshot of the first scan.

---

## T4 — "Showing 0 of 3" — CLOSED

When the backend count for a repository is already known but the inventory
has not arrived, the foot line pairs a real total with an empty table:
`RepoPane.tsx` (`Showing {visibleCount} of {assetCounts?.total ?? visibleCount}`)
and the equivalent in `ProfilePane.tsx`.

Not false — both halves are accurate — but it is a third state nobody
designed, and it reads as a bug to anyone who sees it. Decide what it should
say, rather than patching the arithmetic.

**Seen in the running app, 2026-08-25 (Karthik).** Reported as "the global
screen while scanning isn't showing anything" — a blank area where the table
would be. Confirmed as this item, not a regression from the animated-icons
work (`git diff 1cf00a7..HEAD -- ProfilePane.tsx` touches no gate condition;
only which mark renders inside the planes).

The asymmetry that makes it visible: **the repository pane animates while
scanning and the global pane does not**, and both are correct.
`ProfilePane.tsx:460` reads `storeEmpty` from `assetCounts` first, so a
global store with counts persisted from an earlier scan is not empty ->
`pendingState` never fires -> the table branch renders `AssetHeaderRow` over
an `inventory` that is still `null`. A freshly linked repository has no
counts, so `RepoPane.tsx:305` sees zero, `isRepoPending` fires, and the disc
spins. Column headers over a void versus a designed plane.

**Cheaper than when this was written.** `EmptyState` now exists (T5, closed
2026-08-25) and the scanning plane is a component call, so the third state is
a branch rather than new markup: counts known, rows not yet arrived, render
what the repository pane already renders.

**Done when:** the foot line has a deliberate answer for "count known,
rows not yet loaded".

**Closed 2026-08-25.** Both panes now key `pendingState`/`isRepoPending` on a
new `nothingToShow`, not on `storeEmpty`. `storeEmpty` reads `assetCounts`
first — the exact mechanism above — so it was the wrong gate for "is there
anything to draw"; `nothingToShow` asks that question directly, over every
row source each pane can actually put on screen:

- **`ProfilePane.tsx`**: the four global-scope asset arrays — skills, tools,
  rules, subagents. `storeEmpty`'s own formula had never checked subagents;
  fixed here, since a subagents-only pending screen would otherwise have
  blanked real rows the same way the counts race did. On top of those,
  `nothingToShow` also checks two sources `storeEmpty` never considered at
  all, because neither comes from `inventory`: `mcpServers` (the grouped MCP
  server rows — a second, machine-global fetch that can resolve before a
  scan's `inventory` does) and `configProblemRows` (Appendix A.3/A.4's rows,
  sourced from `mcpCoverage`). Missing either would have covered real,
  already-arrived rows with the pending plane instead of fixing the blank
  table it exists to replace.
- **`RepoPane.tsx`**: the same four arrays, unscoped by category
  (`unscoped`, already computed for `storeEmpty`'s own fallback branch — no
  new derivation needed). This pane has no `mcpServers`-style second fetch
  and no config-problem rows — Tools here stays per-registration, sourced
  from `inventory` alone — so those four are everything a row in its list
  can come from. `unscoped.agents` is left out on purpose: RepoPane renders
  no Agents section at all, so an agents-only repository has no row here for
  the plane to cover.

**`emptyState` / `isRepoEmpty` were left alone, deliberately.** Both still
key on `storeEmpty` exactly as written and ruled 2026-08-16/08-18: a
negative claim ("Nothing in the global store yet") is a finding, and a
finding still needs a finished scan and real counts behind it — that ruling
holds unchanged. Only the *pending* branch changed; it now answers "do I
have rows to draw?" instead of silently treating a non-zero count as proof
that rows exist.

Seven tests pin this (`ProfilePaneIntegration.test.tsx`,
`RepoPaneIntegration.test.tsx`, `describe("... — T4: ...")`): the bug itself
in each pane — non-zero counts, `inventory` null, mid-scan, no `scannedAt` —
must render the scanning plane, not a blank table under a real header; both
were confirmed red by temporarily reverting just the two source files
(tests left in place) and rerunning, then green again on restore.
`emptyState`/`isRepoEmpty` each get a dedicated regression test proving the
finding still requires a finished, idle, genuinely-empty store. And in each
pane, the most load-bearing case: counts *and* rows both already arrived,
still `loading` (a rescan) — the table must render, not the plane, which is
what actually exercises `nothingToShow` rather than a coincidentally-correct
`storeEmpty`. ProfilePane carries a fourth: Appendix A's config-problem rows
must not be covered by the pending plane either, with `inventory` still
`null` — proving the `mcpServers`/`configProblemRows` half of the fix is not
decorative.

---

## T5 — `EmptyState` was never extracted — CLOSED

Four empty-plane blocks in `ProfilePane.tsx` and four in `RepoPane.tsx`, all
the same markup (`emptyPlaneClass` + icon + headline + subline, sometimes a
button). Held back deliberately during the copy work: a shared component
earns its place with a second real caller, and the copy was still moving at
the time. The copy has since settled, so the argument for holding is weaker
than it was.

Would also become a Design system page specimen (`DesignSystemPane.tsx`),
which is the second caller that justifies it.

**Done when:** one component, both panes using it, and a specimen on the
design system page — or a decision that eight near-duplicates are fine.

**Closed 2026-08-25: extracted as `EmptyState.tsx`** with the design-page
specimen as the ninth caller; see
`docs/superpowers/plans/2026-08-25-animated-icons.md`. All eight sites in
`ProfilePane.tsx` and `RepoPane.tsx` were pure refactors — same icons, same
copy, same `data-testid="scan-pending"` placement — verified by
`ProfilePaneIntegration.test.tsx` and `RepoPaneIntegration.test.tsx` passing
unmodified against the new component.

---

## T6 — One copy line never ruled on — CLOSED

The Global empty state, engines-present branch, ends with "Discovery lists
places to find some." It is accurate and points at a real pane, but it is
the empty state selling a feature, which may not be wanted. Raised twice on
2026-08-16 and 2026-08-17 without a ruling; keeping it is the current
default. `ProfilePane.tsx`, the `enginesDetected` branch.

**Closed 2026-08-25: Karthik ruled CUT.** The subline now ends at the
finding — "…hold no skills, rules, MCP servers or subagents yet." — with no
pitch after it, matching the sibling branch, which states its finding and
then names an action the user can actually take ("Run one of them once, then
rescan"). There is no such action here, so the sentence simply stops.

Pinned, because nothing held it: the test asserted a *prefix* regex that
stopped before the final full stop, so it could not see the trailing
sentence at all and would have passed just as happily with it restored. It
now matches the whole subline, and putting a sentence back fails it.

---

## T7 — Discovery's icon-vs-monogram branch has no test

`DiscoveryPane.tsx` now renders `<img src={DISCOVERY_ICONS[dir.mark]} />`
when a bundled icon exists for a mark and the plain monogram span when it
doesn't (landed `9e65645`). `discovery_pane.test.tsx` passed unchanged
through that commit — nothing in the suite renders a `Directory` on each
side of that branch and asserts which element appears. A regression (a
deleted asset file, a broken glob pattern in `discoveryIcons.ts`) would not
fail any gate. Recorded as `docs/findings.md` F41.

**Done when:** a test asserts an entry present in `DISCOVERY_ICONS` renders
an `<img>`, and an entry absent from it renders the monogram span.

**Superseded 2026-11-30:** the Discovery page and everything only it used were removed in `5d6acc98`; `DISCOVERY_ICONS` no longer exists, so there is no branch to test.

---

## T8 — Five Discovery entries have no usable icon

`io` (agentskills.io), `am` (agents.md) and `mm` (mcpmarket.com) have real
favicons that are pure black linework with no backdrop of their own —
invisible against `--page: #000000` in dark mode, confirmed by rendering
both themes. `sd` (skillsdirectory.com) is a near-white pattern, weak in
both themes. `re` (registry.modelcontextprotocol.io) has no favicon at all.
All five currently fall back to the plain monogram, which is correct
behaviour, not a bug — but it's a worse outcome than the other 29 entries
get. Recorded as `docs/findings.md` F38.

**Done when:** hand-authored monochrome-safe marks exist for these five
(the same role `src/assets/brand/generic.svg` plays in the brands system) —
or Karthik rules the monogram is the permanent, intended treatment for
sites with no usable identity asset, closing this the way F40/F44–F48 are
closed (decided, not a defect).

**Superseded 2026-11-30:** the Discovery page was removed in `5d6acc98`; there are no entries left to icon.

---

## T9 — No refresh path for Discovery's bundled icons

The 29 favicon/avatar PNGs under `src/assets/discovery/` were fetched once
by hand on 2026-08-16 (curl against Google's favicon service, GitHub's
avatar endpoint, and a few sites' own icon routes) and bundled at build
time, matching `brands.ts`'s "nothing fetched at runtime" rule. Unlike
`brands.ts`'s small, slow-changing set of coding-agent logos, Discovery's
29 icons belong to unaffiliated community sites that can change their
favicon at any time — and there's no script, no re-fetch command, and no
"icons checked as of" marker analogous to `CATALOGUE_CHECKED`
(`directories.ts:15`) to say when the bundled images might be stale.
Recorded as `docs/findings.md` F36/F37.

**Done when:** Karthik decides staleness is worth guarding against (and a
small fetch script gets committed, mirroring how the catalogue itself gets
hand-rechecked) — or rules a one-time snapshot is fine, same keep-or-cut
shape as T6.

**Superseded 2026-11-30:** the Discovery page and its bundled icons were removed in `5d6acc98`; nothing is left to refresh.

---

## T10 — The MCP redesign: stages 1-3 shipped, §6.1 partly unbuilt

**Audited 2026-08-25.** The body of this entry was written 2026-08-17 and was
wrong in most particulars by the time anyone read it again. Rewritten against
the code and the ledgers; the old text is in git.

**Stage 3 is COMPLETE at `ff02faa` (2026-08-20)** — all 15 tasks, per
`.superpowers/sdd/2026-08-19-mcp-stage-3/progress.md:1549`. Stage 2 merged
with `main` at `15da8c2`. Both stages' exit criteria have evidence:
`docs/superpowers/evidence/2026-08-18-mcp-stage-2-list/` for §5.8, and
fourteen `docs/evidence/s3-t14-*.png` screenshots from a running build for
§6.5.

**Verified done, against the code** (this entry listed all of these as
outstanding):

- **§5.6 the list** — one row per server (`useGroupedTools`), grouping and
  sort in `ViewControl`.
- **§5.2 agreement** — `agreementLine` (`src/utils/serverRows.ts:42`) renders
  Consistent, Conflicting and Duplicate as the row's second line.
- **§6.1, the parts that were planned** — the launch-spec diff aligned on the
  differing token (`DiffChooser`, task 8, `b8ad4ce`), the normalisation and
  bridged-endpoint note (task 9), `Open config`.
- **§6.3 the nine states** — tasks 11-13, evidenced. One caveat below.
- **The `Display` naming brief is SATISFIED.** `ViewControl.tsx:40` records
  it: *"The Display control" of spec §5.6, signed off as "View"*. This entry
  still demanded the brief; it had already happened.

**Genuinely outstanding:**

- **§5.2 `Aliased` is carried but never rendered.** `aliased_with: string[]`
  is on the row type (`serverRows.ts:15`) and `agreementLine`'s switch has no
  case for it, so an aliased server reads as whatever its other fields say.
- **§6.1's verdict card, `Reconcile` and `Compare`** were never planned into
  stage 3 — the plan covers the diff and the note, not these — and do not
  exist. Only `Open config` shipped (`McpServerDetail.tsx:998`).
- **The inspector eyebrow differs from the spec.** It reads
  `MCP servers · {count}`, not `MCP servers · user profile`; the place became
  a figure. Decide which is wanted rather than assuming drift.
- **§6.3 state 7 (FormatUnread) is unreachable live** — no SOURCES row uses
  `Dialect::Unsupported`, so it is evidenced at harness level only, and it is
  the one state with no screenshot. The registry comment names Continue as
  the intended first occupant, blocked by brand-coverage floors.

**Eight items needing Karthik's eye**, rescued here from
`.superpowers/sdd/2026-08-19-mcp-stage-3/finishing-report.md`, which is
gitignored and dies with its worktree — the same loss T12 exists to prevent:

1. State 7 above, as a spec-vs-code finding.
2. The summary panel counts 23 (host, server) pairs beside a list of 19
   distinct servers. Both true, neither labels its unit. Copy question → T11.
3. Row-level display cannot distinguish "unaskable" from "not yet asked";
   only the panel note explains. Design question.
4. Every stage-3 string is unsigned → T11, including two changed surfaces:
   the project-override note now renders for the first time, and the
   multi-launch Tools label can show an endpoint where a command stands.
5. Zed's `HostKind` classification, flagged at task 11 and untouched.
6. A peer session's exploratory `ProfilePane`/`ViewControl` tweak: land or drop.
7. The manual app check from the stage brief: a running server's declined
   probe reads as deliberate; a stopped server fills on open and reopens
   instantly from cache.
8. Nine parked minors, all AGREE-PARK at final review, listed in that
   worktree's `final-review-parked-list.md` — answered-covers-errored
   wording, freshness ignored on cached reads, blank-fetching inspector body,
   Local-tier divergence, "N files across 0 engines" grammar, T11 header
   count drift, IPC sanitisation control, RepoPane Project-tier gap,
   machine-scoped undeclared banner in fixture instances.

**Done when:** the four outstanding items above are built or ruled out of
scope, and items 1-8 have Karthik's answer.

**Still true from the original entry:** the prototype
(`docs/v3-prototype-references/hanger-mcp-identity.html`) is **reference, not
spec** — take the MCP elements and the filter beside the tabs, not the
layout. Reconcile against the code first.

---

## T11 — The MCP strings shipped without a naming brief

`.claude/rules/ui-copy.md` wants a researched naming brief and Karthik's
sign-off before a first-time label lands, and a `/humanizer` pass on every
user-facing string. Karthik ruled on 2026-08-19 that the brief-and-sign-off
round is **deferred until after stage 3** rather than blocking it. The strings
still get written in the app's voice and still get the `/humanizer` pass as
they land; what is owed is the deliberate review of the set.

In the queue:

- The three `agreementLine` forms — `{n} registrations · agree`,
  `· {k} different launch specs`, `· declared twice by the same engine`.
- `Check again`, the reload control's accessible name and tooltip
  (`McpServerDetail.tsx`, `CheckAgainButton`).
- The probe loading indicator, shipped in Task 6 (3131d77) as
  **"Asking the server…"**, on a 250ms delay so a fast server does not make
  it strobe.
- The already-running-so-not-probed state, shipped in Task 6 (3131d77) as
  **"This server is already running. Asking for its tool list means starting a
  second copy, and some servers only allow one at a time, so Hanger left it
  alone."** This one carries a real explanation, not just a label: it has to
  say why Hanger declined to ask without reading as a failure, which is why it
  renders in `text-ink-3` like the resting copy rather than in a warning
  colour.
- Whatever distinguishes a cached tool list from a freshly probed one.
  Task 6 deliberately added no string for this: `mcp_cached_probe` returns the
  row's own `verified_at`, so the Identity section's existing
  `verified {n}d ago` now states the real age of a cached answer instead of
  `Date.now()`. Confirm that is enough, or decide what else the panel owes.
- Task 11's two Tools empty states (`ProfilePane.tsx`,
  `McpZeroServersEmptyState` / `McpNoEnginesEmptyState`). Appendix A's own
  templates, substituted, never rephrased — but the fill-in words and the
  disclosure controls are this task's own copy:
  - A.1 headline: **"No MCP servers registered"**. Body: **"{engine list}
    is/are installed here, but {none has|neither has|no engine has} a server
    configured."** — the three-way fork (`no engine has` for one detected
    engine, `neither has` for exactly two, `none has` for three or more) is
    this task's own grammar choice, not spec text.
  - A.1's count line: **"Checked {n} config file/files across {m}
    engine/engines"**, backend-counted (`get_mcp_coverage`), rendered only
    once the count has actually arrived (fix round 1: a pending or failed
    fetch shows no count line at all rather than a false zero).
  - A.2 headline: **"No AI engines found"**. Body: **"Hanger looks for
    {engine names} in their standard locations."**, with a no-roster fallback
    (fix round 1, item 3, mirroring the whole-store empty state's own
    pattern): **"Hanger looks for the engines it knows about in their
    standard locations."**
  - The count line **"Checked {n} location/locations"**
    (`get_known_engine_locations`), shared by A.2 and, since fix round 1, by A.1's
    own fallback for the true-zero-files case (an engine detected with none
    of its MCP config files ever created) — a hybrid Karthik should rule on:
    is a locations count the right thing for A.1 to fall back to, or should
    that state read some other way entirely?
  - The four disclosure toggles: **"Show files" / "Hide files"** (A.1),
    **"Show locations" / "Hide locations"** (A.2 and A.1's fallback).
    Appendix A's own text is bracketed, `[Show files]`; rendered here as
    plain button text without the brackets, on the reading that the spec's
    brackets mark "this is a control" rather than literal copy — no other
    button in the app uses brackets either way, so there was no precedent to
    confirm against.
- **Retired 2026-08-28** — Task 15's `McpEngineSummary` and the strip's
  probe-coverage legend. The component is deleted and the meter went with
  it, so none of these render anywhere and nothing is owed on any of them.
  They are struck rather than dropped, so nobody reopens the question:
  - The panel title **"What every request carries"** — never signed, and
    now never shown.
  - `REQUEST_CARRIES`, **"Every tool a registered server can reach is
    described to the model on every request."**, and its closing **"That's
    the running cost of what's registered."**
  - `partialityNote`'s three clauses — **"{answered} of {total}
    server/servers answered so far."**, **"{unasked} hasn't/haven't been
    asked yet."**, **"{unaskable} can't be asked at all. No local process to
    start, nothing to dial."**
  - The row line **"{n} server/servers registered"** and the tool figure's
    subtext, **"tool"/"tools"** or **"not yet asked"**.
  - The coverage legend's three words in `SummaryStrip` — **"answered"**,
    **"not yet asked"**, **"can't be asked"**.

  Two of those ideas came back in new words that ARE owed a ruling, in the
  entry below: the per-request cost is the hero's caption now, and "can't be
  asked" is the band's unit word for a host with no probed launch.

- **Added by the hero band, 2026-08-28.** Karthik signed three strings on
  the canvas that day and they need nothing further — **"By host"**,
  **"By engine"**, and the hero's caption **"Described to the model on every
  request, used or not."** The eight below he signed on 2026-08-29, in one
  word ("strings all good"), after each had a `/humanizer` pass as it landed
  that found nothing to change:
  - **"MCP servers · {n} tool descriptions across {m} hosts"**, with the
    unprobed form **"MCP servers across {m} hosts"** — the Global MCP hero's
    subtitle (`ProfilePane.tsx`). Signed 2026-08-29.
  - **"A tool counts once per host that carries it."** — the band's note
    when it is open (`ProfilePane.tsx`). Signed 2026-08-29.
  - **"Running with no config behind it."** — the review popover's line for
    an MCP process nothing on disk accounts for (`ProfilePane.tsx`).
    Signed 2026-08-29.
  - **"Show disagreeing servers"** — the popover's action on the MCP tab
    (`ProfilePane.tsx`). Signed 2026-08-29.
  - **"The scan skipped something it could not read."** — the popover's line
    for a scan warning (`RepoPane.tsx`). Signed 2026-08-29.
  - **"Show in list"** — the popover's filter action, in both panes
    (`ProfilePane.tsx`, `RepoPane.tsx`). Signed 2026-08-29.
  - **"{n} nested repo counts towards this row"** / **"{n} nested repos
    count towards this row"** — the engine band's foot row (`RepoPane.tsx`).
    Signed 2026-08-29.
  - **"assets in {repo}"** — the project hero's subtitle, with the
    **"· {n} engines"** tail dropped now that the band carries the
    per-engine breakdown (`RepoPane.tsx`). Signed 2026-08-29.

- The final fix wave (2026-08-20) — one new string and two surfaces whose
  content changed. All **UNSIGNED**; a `/humanizer` pass ran on the new
  string as it landed and found nothing to change (no significance
  inflation, no `-ing` analysis, no em dash, no hedging; it is deliberately
  parallel to the launch sentence it sits beside).
  - New, `McpServerDetail.tsx`: **"These hosts reach {name} at different
    endpoints. Whichever you are using decides which server answers."** —
    the M1 fix's second divergence line, for a server two hosts point at two
    different endpoints. Written to mirror the existing **"These hosts
    launch {name} differently. Whichever you are using decides which version
    you get."**, since the two render in the same place and answer the same
    question; whether they should instead be one sentence with a swapped
    verb is a question for the pass.
  - No new string, but visible for the first time: the project-override
    note, **"also declared for {path} — the version used there"**
    (`serverRows.ts`, `projectOverrideNote`). It shipped in an earlier task
    and could never render, because the list filtered Local-tier
    registrations out before the backend computed the note. It renders live
    from this tree on, so it has never actually been read on screen.
  - No new string, but new content: the multi-launch Tools block's label
    (`McpServerDetail.tsx`) now shows a direct remote group's sanitised
    endpoint where it previously showed an empty string. That is a URL
    standing where a launch command normally stands — check it reads as a
    label rather than as something to run.

- **Added by the T10 audit, 2026-08-25**, routed here by stage 3's finishing
  report: the summary panel counts **23** `(host, server)` pairs beside a list
  of **19** distinct servers. Both figures are true and neither labels its
  unit, so the two read as a contradiction. This is a copy problem, not a
  counting one — the backend owns both numbers.

**Audited 2026-08-25.** Every string below still existed in the code,
checked one by one. The title said "Seven"; the body had grown to cover Task
11's empty states, Task 15's `McpEngineSummary` and the 2026-08-20 fix wave,
so the count was the only stale part and the heading now carries no number.
Re-read that claim as "every string still in the queue exists in the code":
the hero band retired one block of the set outright on 2026-08-28 and added
eight more, both marked in place above.

**Done when:** the set has had one deliberate pass together, Karthik has ruled
on each, and any renames have landed.

**Not in scope:** re-reviewing copy he has already signed off — the empty and
pending states from stage 2, the eyebrow forms, "Needs review", "Design
system".

---

## T12 — The v4 hardening pass

**Karthik asked for this on 2026-08-23**, after Phase 1's reviews found five
tests that were live, green, and asserted nothing. It grew across all four
phases. Recorded here because the per-phase SDD ledgers it came from live in
`.superpowers/sdd/`, which is git-ignored and dies with the worktree.

Every item below was **found by a reviewer, and most were proven by mutation** —
the defect was planted, the suite stayed green, the defect was reverted. They
are not suspicions.

**Tests that assert nothing (proven: planting the defect left the suite green)**

**All five are closed** (2026-08-25). Each was re-proven against the current
tree before it was fixed — the defect planted, the suite watched to stay
green — then the new test was watched to go red on that same defect before
any green was counted. The red output travels in each commit body.

- ~~`SegmentedTrack` capsule position~~ — **closed**, `7be2554`. Split in two,
  because one test could not carry both halves. The wiring half is assertable
  and now pinned: shadowing `offsetTop`/`offsetLeft`/`offsetWidth` with three
  distinct values proves each reaches its own CSS property (planting the swap
  in the layout effect *and* in the JSX style binding each fails it). The
  geometry half is not assertable in `happy-dom` at all and was routed to a
  screenshot, per `verification.md`: `docs/evidence/t12-capsule-*.png`, from
  the running dev app, with the capsule on **MCP servers** — the third
  segment, where `offsetLeft` is ~178pt and `offsetTop` is still the 4px
  inset, so a swap would drive the capsule out of the track. On `All`, the
  first segment, both offsets are the same 4px inset and the shot proves
  nothing; that is why the third segment is the one captured.
- ~~`SegmentedTrack` arrow-key wraparound~~ — **closed**, `7be2554`. ArrowLeft
  from the first asserts a landing on the last and ArrowRight from the last on
  the first. Each half was planted separately and fails independently.
- ~~`OverflowMenu` `align`~~ — **closed**, `cea2a7c`. The count in the original
  entry was wrong: `OverflowMenu.test.tsx` holds 6 tests, not 13. The claim
  holds and is worse than recorded — hardcoding `right-0` passed **31** tests,
  every one that touches the component (OverflowMenu 6, InspectorCap 20,
  toolbar_avionics 5). Both edges now assert their own class *and* the absence
  of the other, so it is a choice and not a presence check.
- ~~`ProfilePane`'s `mcpReviewOnly` reset~~ — **closed**, `b675f98`. Deleting
  the reset passed 70, not 49 (ProfilePaneIntegration 49, ProfilePaneSelection
  6, mcp_card_row 15). The case asserts both halves — the pill unpressed and
  the list it gates unfiltered — and each fails on its own.
- ~~The track/strip ordering assertion~~ — **closed**, `f308e16`. Both blind
  spots re-proven against the current tree, each passing the **full 806**:
  `order-2`/`order-1` on the two wrappers, and the four spacing values
  reverted to their pre-`2de751a` form (`pt-3` `pb-2.5` `mt-[18px]`, no
  `mb`). Fixed with a class contract whose comment says that is what it is —
  each wrapper's exact class list, plus a sibling check, since siblings under
  one flex column is the only arrangement where `order` applies. Paint order
  itself stays a screenshot claim; happy-dom has none. Both panes carry it,
  and `DESIGN.md` → Pane composition cites the same two strings, so they move
  together now. A `not.toMatch(/order-/)` line was written and removed: the
  className assertion fails first, so nothing could have made it fire.

**Nine more from Phases 1 and 2a** — **all closed** (2026-08-25). Each was
re-proven blind against the current tree before it was fixed; the red output
travels in each commit body.

- ~~T3 icons~~ — `80f3a4b`. The assertions were `viewBox`/`width`/`stroke-width`,
  all supplied by the `sized` wrapper rather than the mark. Each export is now
  compared against the Heroicons mark it claims to wrap, which pins identity
  without hardcoding path data, plus a distinctness check a consistent pair
  swap would otherwise satisfy. The loop of twelve row marks had the same hole
  and was not named in the ledger; it is covered by the same table.
- ~~T4 `ListCard` divider~~ — `730de83`. Half is genuinely un-assertable and
  stays a screenshot claim: no Tailwind CSS under happy-dom. The other half
  was not — `>` matches DIRECT children, so one wrapper div breaks every
  divider while leaving all class strings correct.
- ~~T5 `miniButton`~~ — `d9c00e8`. Whole class strings, the way `miniSetClass`
  alone already did. A fill button carrying both `bg-fill` and `bg-page` passed
  before.
- ~~T6 `ScanStamp`~~ — `3bb79b3` (boundaries) and `3f51276` (the dead default,
  production). Correction: the ledger says the samples are "interiors"; two of
  the three already sat ON their boundary. What no sample reached was the
  59-side, and **four of six** single-unit threshold moves shipped green.
  The dead default became a required prop, so the compiler enforces it.
- ~~T9 re-flow~~ — `2774649`. Correction: not the alphabetical sort. The
  fixture's unlinked root is LAST in its column, so filtering before layout and
  hiding after it produce byte-identical output. A third root beneath it splits
  them, and positions reach the DOM as `<rect y>`.
- ~~T10 absence assertion~~ — `1e244b2`. The toolbar slot is gated on
  `linkmap`; ungating it so the stamp leaks into every view passed before.
- ~~T14 clamp~~ — `9217856`. Stubbed rects let the effect run. Note: stubbing
  is exactly what bypasses the zero-rect guard, so removing that guard stayed
  green until a deliberately unstubbed fourth case was added for it.
- ~~F6 empty directory~~ — `51e8cb7`. The case set `dirResult = []` and also
  switched category to Rules; the switch alone returns before `invoke`, so the
  empty branch was never reached. Split, and the new case asserts the command
  WAS called before asserting the absence.
- ~~M5 `toolCount`~~ — `5263832`. The backend now says 5 while the list holds
  3, and a `perTool` entry has no twin. That splits two choices at once: the
  tab's source, and the row set's.

**Guards that cannot see what they exist to check**

**All three are closed** (2026-08-25), and each corrected something the entry
had recorded wrongly.

- ~~`tokens_contrast.test.ts`~~ — **closed**, `38bbc0a`. The recorded mechanism
  was only half of it, and the proposed fix would not have worked. The scan
  pairs a `bg-*` with a `text-*` **in the same className**; the capsule's
  surface sits on an absolutely positioned `<i>` (`SegmentedTrack.tsx:89`)
  while the text it backs is on sibling buttons (`:108`, `:112`), composited
  by z-index. So resolving `@utility` backgrounds would still not have found
  the pair — and `capsule-raised` is in any case the only `@utility` carrying
  one. Pinned explicitly instead, resolved through the same `tokens.css` the
  scan reads. `capsule_tokens.test.ts` pins what the token IS; this pins
  whether the result is LEGIBLE, the half that moves when the surface is
  redesigned. Reproduced by planting `--capsule: #c8c8c8` in dark and moving
  the declaration guard with it, as a real edit would: a selected label at
  **1.67:1** passed all 806 tests. The count pair (`--ink-2`) is pinned
  alongside the label pair the entry named — a light-theme plant failed the
  count and legitimately passed the label.
- ~~`no-frontend-counting`~~ — **closed**, `704f1e2`. The exemption is a modulo
  that immediately consumes the sum, which no asset count has, and it
  suppresses only the sum signal — the reduce, inventory and `…Count` rules
  still apply to the same line. Six real violations were planted in production
  source and all still fail, including counting disguised as index math.
  `SegmentedTrack` keeps its ternary, so nothing in `src/` exercises the
  exemption; it has a direct table instead, which fails in both directions.
- ~~`issuesForAsset`~~ — **closed**, `a0e461a`. The Tools fixture is now a
  fault carrying a real registration key, queried by `registrationKeys` and
  nothing else. Correction: the entry says real duplicates "are reached by the
  `copies` branch, which has no test" — they cannot be, since `asCopy` requires
  `asset.path !== undefined` and `AssetIdentity`'s server arm types `path` as
  `never`. They are reached by `asServerDuplicate`, which is tested.
  **This one turned up a live defect** (`3420ee0`, production): the branch
  matched with `issue.id.endsWith(key)`, and config paths nest, so
  `"/b/a/.claude.json:x".endsWith("/a/.claude.json:x")` handed a healthy
  server another server's fault — the 2026-08-24 ruling's failure reopened
  through `id`, where its `never` arms could not see it. Now whole-id
  equality.

**Debt taken deliberately, with the reason** — **all four addressed**
(2026-08-25). Only the first carried a *Done when*; for the other three the
reasons were re-checked and found to still hold, so each got the control it
was missing rather than a rewrite. A decision recorded and left unguarded is
the failure `verification.md` calls "a ruling recorded is not a ruling
executed".

- ~~`InspectorCapAsset`~~ — **closed**, `bd26400`. Narrowed to `category`,
  the only field read. `capAsset` is an annotated object literal, so
  excess-property checking makes the compiler the control: narrowing alone,
  before touching callers, errors at `App.tsx:1216` and three fixtures. The
  fixture edit could not be split into its own commit — the wide interface
  REQUIRES `name` there and the narrow one forbids it, so no ordering leaves
  both halves typechecking; reported in the commit body instead.
- ~~`tbBtnClass`~~ — guarded, `223e7f3`. Both reasons still true, and the two
  copies are still byte-identical. But a duplicate taken on purpose still
  drifts, and nothing would have noticed. Now three plants fail it: drift, a
  third declaring file, and a rename (which throws rather than passing on
  nothing, per the text-guard warning).
- ~~`forceShed`~~ — guarded, `5baa71c`. Reason still true; happy-dom's
  `observe()` is still a no-op. The unguarded failure is a *production* call
  site passing it, which pins the shed and disables the measured path at
  `InspectorCap.tsx:141`, with nothing red because the suite passes this prop
  on purpose.
- ~~`ViewControl`'s `p-1`/`p-1.5`~~ — **fixed**, `6623d2d`. Padding moved to
  the call sites, so exactly one lands on the panel and nothing depends on
  Tailwind's emission order. Rendered output unchanged; DESIGN.md cites the
  panel's shadow, radius and animation, not its padding, so no citation went
  stale. Guarded against a second one creeping back.

~~**Stale `DESIGN.md` citations predating this work**~~ — **closed**,
`5c5ac3d`. Both named spots fixed, and both were worse than recorded. Every
one of the Shell subsection's eight citations was stale, and four of its
claims were wrong as well as mis-cited — the inspector is 384px not 396
(there is no `396` in `App.tsx` at all), the source list clamps 216–320 not
200–320, and it is the **link map** that renders no second column, not
Discovery, which has one. The inventory said 24 components against 46, under
a "all default-exported with an `interface <Name>Props`" rule that has seven
exceptions, now named.

Checking those turned up that the drift is systemic. All 215 `file:line`
citations in `DESIGN.md` are IN BOUNDS, so a bounds check proves nothing
here: `App.tsx:249` was in bounds and pointed at a comment about Appearance.
Checking whether the backticked token beside a citation appears near the
cited line found **16 of 25** such citations stale; all repointed, each
verified against the code.

**No guard shipped, deliberately.** The bounds rule cannot see this failure,
and the proximity rule false-positives on any paraphrased token — it flagged
`sized()` against `function sized(Icon: SvgIcon`, and
`display: inline }` against `display: inline;`. A guard authors must write
around is worse than none. **For T2:** the 190 citations with no adjacent
token are unchecked by any means, and the ~25 with one now pass proximity —
that is the state to start from.

**Not in scope:** re-litigating any ruling recorded in the phase ledgers or in
the commit bodies — the reasoning travels with the commits that made each call.

---

## T13 — Three never-iconed states, proposed but never judged in the app

`docs/v5-animate-icons/00-state-inventory.md` §3 marks four sites `•` —
"has no icon today; the mark is a proposal, not a swap" — and the animated-icon
pass that closed out every other family in that document left these three
exactly where it found them:

- `Sidebar.tsx:180`, no repositories linked — proposed `folder-plus`.
- `NeedsReviewPane.tsx:240`, a filter hiding every issue — proposed `search`
  (kind/place chips only since 2026-08-27; text search moved to the palette).
- `LinkMapPane.tsx`'s notices control (`ExclamationTriangleIcon` /
  `InformationCircleIcon`, `:613`/`:615`) — proposed `badge-alert` /
  `circle-help`.

Confirmed still true against the running tree 2026-08-25: all three render
today exactly as the inventory describes — plain text or the pre-existing
Heroicons, no animated mark. Left alone deliberately, not missed: the other
34 sites in the document were swaps of an existing mark for an animated one,
judgeable against a screenshot; these three would add a mark where none exists
today, which is a design call for the running app, not a code change with an
obvious right answer.

**Done when:** each of the three is looked at on screen and Karthik rules
accept, replace with a different mark, or "no icon here" — and whichever are
accepted get iconed and pinned the way the rest of the family now is.

---

## T14 — The gel meter snaps instead of animating

Raised by Karthik, 2026-08-25, from the running app: the hero banner's gel
meter jumps to its new proportions when you switch tabs or screens rather
than moving to them. It reads as a load artefact, not a transition.

`GelMeter.tsx` sizes its segments from the counts it is handed, and a new
scope hands it different counts in one render — nothing interpolates. The
app has a spring and three beats (`--spring`, `--dur-hover/nav/press`) that
every other moving thing already uses, so the vocabulary exists.

Worth deciding what actually animates: the segment widths, or the whole bar
fading through the change. A width transition on a bar whose segments can
reach zero has a degenerate case to handle.

**Done when:** switching scope moves the meter rather than redrawing it, on
the app's own beats, and the zero-segment case is stated.

**Done 2026-11-30 (`cf587efa`):** gel segments carry `transition-[flex-grow,width] duration-nav ease-spring`; reduced motion is already off globally in `index.css`. Zero-count segments stay unmounted, so a segment appearing from or falling to zero snaps and only persisting ones glide; stated in the component. The line tone (the overview card's kind rows) is not changed. Owed: a recording of a scope switch.

---

## T15 — Hanger has no splash screen

Raised by Karthik, 2026-08-25. The app currently opens on
`App.tsx:1052`'s centred boot mark (now `Disc3Icon`, spinning) while
`onboardingComplete` resolves — functional, but it is a spinner on an empty
page rather than an entrance.

Potentially animated. The v5 icon-motion vocabulary landed 2026-08-25
(`index.css`, `@utility aim-*`) and the hanger mark itself
(`HangerMark.tsx`) has never moved, so there is material for one without new
machinery.

Two things to settle before building: whether Tauri shows it as a real
splash window or as the webview's first paint (they behave differently on
cold start, and the wrong one adds perceived latency rather than hiding it),
and what it does when startup is fast — a splash that must be waited for is
worse than none.

**Done when:** there is a ruling on window-vs-webview and on the fast-start
case, and whatever ships is verified on a cold launch, not a reload.

---

## T16 — `Link2Icon` may blink on its first cycle, unverified

Found by the final review of the animated-icons work, 2026-08-25, and
deliberately not chased: Karthik's call was that the linking workflow it
lives in "needs to be reworked" anyway, so a mark inside it is not worth
verifying yet.

**The mechanism, so nobody re-derives it.** `@utility aim-loop`
(`src/styles/index.css`) originally set only `animation-iteration-count`,
with no `animation-fill-mode`. A *staggered looping* mark gives its 2nd and
3rd elements delays of 110ms and 220ms, and during that delay an element
with no backwards fill renders in its un-animated state — for `aim-draw`
that is `stroke-dasharray: 1` with `stroke-dashoffset` at its default 0,
i.e. **fully drawn**. It then snaps invisible and draws in.

`Link2Icon` (`LinkPanel.tsx:423`, the Link button while running) is the only
exposed mark: it is the only `aim-draw aim-stagger` mark that also loops.
`FrameIcon` and `FileTextIcon` are immune because `hanger-aim-scan`'s 0%
frame is `stroke-dashoffset: 0`, identical to the un-animated state.

**A fix already shipped** (`374e73d`, `animation-fill-mode: backwards` on
`aim-loop`) but was verified **declaration-only** — happy-dom has no CSS
engine, so the test pins that the declaration exists, not that the blink is
gone. Confirming it needs the running app and a real link operation, which
writes to disk.

**Done when:** either the linking workflow rework lands and this is checked
as part of it, or someone watches the Link button in a running build and
confirms the mark draws in from nothing rather than flashing complete first.

---

## T17 — Review kinds for what the pill's popover only discloses

The hero's Needs review pill lists three things with no route out of it.
Undeclared MCP processes, servers whose registering hosts disagree, and the
warnings a scan raised are all popover lines that lead nowhere, because
`src/utils/reviewIssues.ts` has no kind for a thing with no asset behind it:
`IssueKind` is `broken | drifted | duplicate | parse` (`:24`), and every one
of those names a row you can open.

The follow-up is a fifth `IssueKind` — and a sixth, and a seventh — plus
what each needs to become a destination rather than a line: a
`ReviewSidebar` row, a `NeedsReviewPane` legend entry, and a
`ReviewInspector` body that says what the thing is and what to do about it.

**Karthik's ruling, 2026-08-28:** "popover as disclosure" for now. The lines
are disclosed where they are found and the route is deferred.

**Done when:** every line the pill's popover can show has somewhere to go.

## T18 — Context control: slices 2 to 6

Slice 1 (MCP servers off and on per engine) and the skill switch from slice 5
shipped in v0.7.0. The rest of `docs/plans/2026-11-24-context-control.md` →
"Later slices" is unbuilt:

2. Per-project overrides of global servers: Claude Code's per-project lists
   and a project picker.
3. Add and remove servers, add from the official MCP Registry with a pinned
   version, and Needs review findings for plaintext secrets and unpinned
   packages (mcpick's `doctor` checks).
4. Profiles (named on/off sets) and the backup and restore UI over the
   receipts the switch already keeps.
5. The rest of skills: update and install through `gh skill`, then Claude
   plugins, marketplaces, hooks and cache. Install and find moved to the
   Agent (`docs/plans/2026-12-01-agent-skill-search-and-install.md`); the
   Skills list's Find on GitHub row is gone, and Update stays for skills
   already installed from GitHub.
6. The gateway: mid-session switching through `tools/list_changed`.

**Blocked on:** the model-integration research (T20). Karthik, 2026-11-27:
research and plan Hanger as a harness first, then see which of these slices
that plan covers.

**Done when:** each slice is built, folded into the T20 plan, or ruled out.

## T19 — Engine status for the CLIs, then the apps

`docs/plans/2026-11-24-tool-manager-phase-a.md`: version, update available,
sign-in and settings for Claude Code, Codex, Gemini CLI and OpenCode, then the
apps. Its Tasks 2 and 3 exist as `engine_status` (`search_path`,
`run_capture`); the rest is unbuilt, and the plan predates the Engines tab
becoming the overview card, so its UI tasks need re-planning against Global.

**Done when:** the CLIs and the apps report all four facts, or the T20 plan
replaces this one.

**Status 2026-11-30:** the CLIs report version, update, sign-in and settings (merged as `a9bcf2db`, P7). The apps are not built and stay a new surface; this entry is not done until they are or the T20 plan replaces them.

## T20 — Research: Hanger as a harness, with a model in it

Karthik, 2026-11-27: after the PRs, research and then plan how a model is
integrated into Hanger so it becomes the harness, not only its interface. He
has several ideas to bring. The 2026-11-24 ruling is the starting point, not
the answer: phase B's agent is a headless run of an installed engine
(`claude -p`, `codex exec`), scoped to the selected tool, needing approval to
read outside that scope and for every write.

**Done when:** a research note and a plan are written and Karthik has ruled on
it, including which of T18 and T19 it absorbs.

**Done 2026-11-30 (`e673e207`):** the harness design was approved in round 43 with all 13 answers; phase B shipped as the Agent (P8).

## T21 — Does PostHog replace GA4 and Sentry?

PostHog landed in `add3527` alongside both (Karthik's ruling, 2026-11-27), so
usage now goes to two services and crashes to two. `docs/telemetry.md` §2 and
§2b describe each.

**Done when:** one service per purpose, or a stated reason to keep both.

## T22 — Antigravity's MCP servers are invisible to Hanger — CLOSED

Found 2026-11-27 while checking a lead from
`docs/plans/2026-11-27-harness-model-layer-research.md`. The Antigravity CLI
(`agy` 1.5.18, `~/.local/bin/agy`) keeps its MCP servers in
`~/.gemini/antigravity/mcp_config.json`, with per-server folders under
`~/.gemini/antigravity-cli/mcp/`. Neither `mcp/registry.rs` (`HOSTS`,
`SOURCES`) nor `agents.rs` mentions `antigravity`, although the engine is named
"Gemini / Antigravity". So those servers appear nowhere in Hanger.

Untested: whether `agy` also honours `~/.gemini/mcp-server-enablement.json`,
the file Hanger's Gemini switch writes (`mcp/registry.rs` → `SWITCHES`). If it
does not, switching a server off "for Gemini" does nothing for Antigravity.

**Done when:** Antigravity's config is a source in `registry.rs`, and the
Gemini switch is proven against `agy` or documented as Gemini CLI only.

**Closed 2026-11-27 by `docs/plans/2026-11-27-antigravity-engine.md`.** The
file named above is not the one `agy` reads: it reads
`~/.gemini/config/mcp_config.json`, and nothing else (measured on a throwaway
home). Antigravity CLI is now its own engine and MCP host, with that file as
a Global source (`77134a5`); on this machine that adds 11 skills and 4 MCP
servers and moves 2 subagents from Gemini CLI, per a scan of a copy of the
store. The Gemini switch does nothing for `agy`, which ignores
`~/.gemini/mcp-server-enablement.json`; Antigravity CLI has its own switch, a
`disabled` key in the entry (`e6a3cc2`), and its own mark (`60472a8`). The
engine matrix has the evidence; what the first cut leaves unread is in
`docs/roadmap.md`. Not yet done: Karthik's live check that a running `agy`
session skips a switched-off server (Task 5 of the plan).

## T23 — Ask again: A2UI or Hanger's own format for model output

Karthik, 2026-11-27 (decisions round 28, Q2): decide the format for model
output that reaches the screen when the first model-filled card is built, and
**do not forget to ask him again then**. The options and the research are in
`docs/plans/2026-11-27-harness-model-layer-research.md` → "A2UI and AG-UI":
an A2UI catalogue of Hanger's specimened components, or a typed JSON format of
Hanger's own. Check first whether `@a2ui/react` works with React 19.

**Trigger:** any plan or task that renders model output on screen. Its
author asks Karthik this question in Plannotator before the task starts.

**Done when:** he has ruled, and the ruling is recorded in that plan.

## T24 — Gemini CLI is detected by `~/.gemini`, which `agy` creates

Found 2026-11-27 by `docs/plans/2026-11-27-antigravity-engine.md` (Q4,
accepted for that plan by Karthik). `agy` creates `~/.gemini/config` on its
first run, and so `~/.gemini`: an empty throwaway home held `.gemini/config`
after `agy mcp list`. Gemini CLI is detected by `~/.gemini` existing
(`scanner.rs` → `get_global_agents_with_denials`), so an Antigravity-only
machine shows a Gemini CLI engine for a program that is not installed. The
reverse does not happen: `gemini mcp list` (0.56.0) on an empty home created
`~/.gemini/history/`, `~/.gemini/projects.json` and `~/.gemini/tmp/`, and no
`~/.gemini/config`. A first interactive `gemini` run was not measured.

The fix is detecting Gemini CLI by a file such as `~/.gemini/settings.json`.
`AgentConfig` has no field for a detection file beside a root today
(`detect_files` is read only when no root exists).

**Done when:** an Antigravity-only home shows no Gemini CLI engine, pinned by
a test.

**Measured 2026-11-30, not fixed:** in throwaway homes, `agy` 1.5.19 left
nothing for `mcp list` and `conversations list`, `.gemini/antigravity-cli/`
for `agents`, and `.gemini/config/mcp_config.json` for `mcp add`; it ignored a
`~/.gemini/settings.json` placed beside it. `gemini` 0.71.1 left
`.gemini/projects.json`, `history/` and `tmp/` for `mcp list`, and only an empty
`.gemini` with temp files for `--version`. So `settings.json` or `projects.json`
separates the two. The rule (a root counts only when one of those files sits in
it) is small, but it stops detecting `tests/fixtures/home/.gemini/mcp.json`, a
home with neither file: `scanner_tests::test_count_assets_ground_truth` then
counts 3 global tools, not 4 (the rest of that file then failed on the
poisoned lock, so what else moved is unmeasured). Needs a ruling: change that fixture, or accept `mcp.json` as a third
marker, which no measurement supports. A first interactive `agy` run was not
measured.

**Done 2026-11-30 (`c5b813e9`):** `AgentConfig` has a `root_markers` list
(empty for every engine but Gemini CLI), and a root counts as present only
when one of those files sits in it. Gemini CLI's markers are `settings.json`
and `projects.json`, so `~/.gemini` made by `agy` no longer shows an engine,
and Antigravity CLI is still found by `~/.gemini/config`. Pinned in
`antigravity_engine_tests.rs` (agy-only home, `projects.json` alone, empty
`.gemini`). Forced fixture edit, ruled acceptable by the controller:
`tests/fixtures/home/.gemini` gained an empty `projects.json` (`{}`), because
`test_count_assets_ground_truth` counted 3 global tools, not 4, without a
marker; `settings.json` was not used because it is an MCP config source.
Consequence: skills or rules put in `~/.gemini` by hand, on a machine where
`gemini` never ran, are no longer scanned for Gemini CLI. Still unmeasured:
an interactive, signed-in `agy` run may create files in `~/.gemini` beyond
these; the marker rule does not depend on them unless one is named
`settings.json` or `projects.json`.

## T25 — A repository's nested-paths list can't be scrolled with the keyboard

Found by the repo-view parity plan's final review on 2026-11-27 and parked
there; Karthik ruled it a TODO in decisions round 32, Q3. On a repository
with nested repos, the overview card's notice lists their paths in a column
capped at 120px with `overflow-y-auto` (`RepoPane.tsx` → `nestedFoot`). The
column has no `tabIndex`, so a keyboard user can't scroll it past roughly ten
paths. The paths are still reachable through Promote… and a screen reader
reads them all.

**First step:** a naming brief for the column's accessible name
(`.claude/rules/ui-copy.md`). Making it focusable needs one, and the string
is new.

**Done when:** the column takes focus and scrolls with the arrow keys, its
name has Karthik's sign-off, and a test pins `tabIndex` and the name.

**Done 2026-11-30 (`1e11e1ba`):** the list is `role="region"`, `tabIndex={0}`, named "Nested repository paths"; a test pins both. Owed: a screenshot of the global focus ring on it, and Karthik's sign-off on the name.

## T26 — Window drag follow-ups from the `2654ba8` review

The title band now drags through `start_window_drag` (`window_drag.rs`,
`windowDrag.ts`), not Tauri's `data-tauri-drag-region`. Its `--dev` review
(`docs/reviews/2026-11-28-dev-main-2.md`) shipped it with three non-blocking
points. Karthik, 2026-11-28: record them, fix later.

1. **Double-click zoom works but is glitchy.** Karthik's words after trying
   it in the dev app. Not traced. The likely cause: the first press of the
   double-click now starts a real window drag, which it mostly failed to do
   before, so the zoom on the second release follows a drag that already
   began. Measure first, as the drag itself was measured on 2026-11-28: a
   listen-only `CGEventTap` logging each press and release with the
   window's origin, beside a capture-phase `mousedown` recorder in the page
   (through the MCP bridge). Synthetic `cliclick` input does not reproduce
   real presses; use real ones.
2. **A hand-moved drag is not kept below the menu bar.** When the pointer
   has left the press point, `window_drag.rs` moves the window itself with
   an unconstrained `setFrameOrigin`, so a fast upward drag near the top of
   the screen could tuck the band under the menu bar, which the native drag
   prevents. Not seen in use so far. Fix by clamping to the screen's
   `visibleFrame`.
3. **`core:window:allow-start-dragging` is now unused.** Nothing in the
   webview opts in to Tauri's drag region any more, and the non-macOS
   fallback calls `start_dragging` from Rust, which needs no capability.
   Karthik agreed to remove it. Remove the line from
   `src-tauri/capabilities/default.json` in its own commit and say so.

**Done when:** double-click zoom is smooth in a running build (Karthik's
call), an upward drag near the top of the screen stops below the menu bar,
and the capability line is gone with the gates green.

**Done 2026-11-30 (`3477c1c2`, `64e8f9ae`):** items 2 and 3. `below_menu_bar` in `window_drag.rs` lowers y so the band stays under the screen's `visibleFrame` top (unit-tested red first; left, right and bottom are untouched), used by the by-hand move on the screen under the pointer. The `core:window:allow-start-dragging` line is gone from `default.json`; `editor_tests` read that file for the opener scope only and pass. Item 1 (double-click zoom) is still open. Owed: real presses dragging a window up past the menu bar, single and two displays; the capability change shows only after a rebuild.

## T27 — Approval band: a Decline that didn't register, and notices that stack

Found by P1's G4 live check on 2026-11-28 (`docs/plans/2026-11-28-mcp-phase2-g4.md`).

- **A Decline that didn't register.** In the light-theme pass, the first click
  on Decline left the proposal `waiting`, and the inspector closed at the same
  moment (`inspector_open` went to false). Review, then Decline again, worked
  at once. The cause wasn't found. It may be the click landing while the band
  re-rendered, or the inspector toggle catching the press.
- **Notices stack.** An Undo's "… is back on" notice stayed on screen under
  the next proposal pill.

**Done when:** Decline registers on the first click, which a test can show by
clicking during a re-render, and the inspector stays open. A new pill
replaces the old notice or sits clear of it. Both are confirmed in a running
build.

**Done 2026-11-30 (`a83554e5`):** stacking only. `SwitchNotice` takes `waitingCount` and dismisses the notice when it rises, so a new proposal pill replaces an Undo's "is back on" line; a notice that lands under an existing pill stays. Still open, no cause found: the first-click Decline and the closing inspector. Ruled out by reading and a throwaway test: a re-render between pointerdown and click does not replace the button (`ProposalBand` keys by proposal id; the same node took the click and `onDecide` ran once); no handler wraps the band that could reach `toggleInspector` (it is called only from the cap and the collapsed-main button); `decideProposal` returns early on a decline without touching the inspector; the poll swaps `pending` for a new object with the same ids. Not ruled out: the first press landing on an unfocused window (synthetic input swallows it, `verifying-ui.md`) and a layout shift moving the band under the pointer so the press hit the cap's toggle. Needs a running build with real presses. Owed: that, and a screenshot of the pill with no notice under it.

## T28 — Gemini CLI's per-project write, seen working live

P2 shipped with this gap accepted in writing (decisions round 46, 2026-11-28).
Hanger's refusal in an untrusted folder was seen live, and the write itself
is covered only by tests. To close it:

1. Trust one folder in Gemini CLI yourself, since Hanger never writes trust:
   `cd ~/Documents/Codex/2026-08-05/ih && gemini`, choose "Trust folder",
   then quit.
2. In Hanger, switch a Gemini server off in that repository.
3. Check that `gemini mcp list` there reads it as blocked.
4. Undo, and check the file is back byte for byte.

**Done when:** the run's artefacts are under `docs/evidence/` and the P2
plan's pending step is ticked.

## T29 — Repository view: two rows that look the same, and tooltips that cover a row

Found by P2's Task 9 capture on 2026-11-28 (evidence under
`docs/evidence/2026-11-28-slice2/task9-capture.md`, local).

- **Duplicate-looking rows.** `spades-audio · Claude Code` shows twice in the
  Global MCP servers group. One row comes from `~/.claude.json`, which Hanger
  can switch; the other comes from `~/.claude/mcp.json`, which is read-only.
  Nothing on either row says which file it is.
- **Tooltips cover the next row.** The long reason tooltips are wider than
  the list, clamp to the window's right edge, and hide the next row's state
  word while they're open.
- **Unconfirmed: the Global group's tick.** On the MCP servers tab, where it
  is the only group, it draws no tick. That's probably intended, but nobody
  has checked it against `GroupTicks`' rule.

**Done when:** each duplicate row names where it comes from, the tooltips
fit or sit clear of the next row, and both are confirmed in a running build.

**Done 2026-11-30 (`4f144cc5`):** two rows that share a server name and an engine now lead line 2 with `Declared in <file>` (`~/.claude.json`, `~/.claude/mcp.json`), through `namedBySourceFile` in `listRowCopy.ts`; a row alone in its name and engine is unchanged. The group tick is intended: `GroupTicks` returns null with fewer than two groups ("there is nowhere to jump"), and the MCP servers tab has one group, so no tick is correct. The tooltips are not fixed: the tile tips are `Tooltip.tsx` at `placement="bottom"`, `whitespace-nowrap`, so a long reason runs past the list and sits over the next row's right end where its state word is; a max width would not clear that, and every placement covers some row. The candidate is a `left` placement (over the row's own line 1, clear of line 2). Not one class, and it needs a screenshot to judge. Owed: a screenshot of the duplicate pair in Global, and the tooltip decision.

## T30 — `hangers_own_probe_measures_hangers_own_server` fails once in a while

Seen on 2026-11-28 by tracks Q (first full run) and F ("server closed its
output"), and a sibling test, `engine_context_and_reach_answer_over_the_protocol`,
by track S. Each time it passed alone and on the rerun, and nobody kept the
full panic text. The `--dev` reviewer ran it 16 times and couldn't make it fail,
and judged it load-sensitive through its 10-second timeout.

**First step:** when it next fails, keep the whole panic line, which prints the
probe's error. Then either raise the timeout, or find what closes the server's
output (a hard-linked binary being relinked by a parallel build is one
suspect).

**Done when:** the test has either survived 50 consecutive full-suite runs, or
its cause is named in a commit.

**Done 2026-11-30 (`7fd173fd`):** reproduced under 40 CPU burners (5 failures in
about 150 runs): the server died of SIGKILL before answering. The unified log
(`/usr/bin/log show`, not zsh's `log`) read `syspolicyd: Unable (errno: 2) to
read file` then `Terminating process due to Malware rejection`; the harness
hard-linked the binary once per test, so a finished test's removed name was
probably the one the scan asked for. The harness now copies it. The proof is the
log line plus 39 clean runs at a load average near 300, not a hard-link versus
copy comparison: a second hard-link run of 120 passed too, so the rate depends
on how busy syspolicyd is. Also fixed: the 2 s stdin-close wait (4 failures in 40
runs) and `dropping_the_run_kills_the_child_and_its_group`'s fixed 800 ms. Still
open: `the_tail_printed_after_sigint_is_delivered` lost its last line once in 30
runs under 20 burners (not reproduced again; the 1 s `DRAIN` in `stream.rs` is
the suspect). The 50 full-suite runs were not done.

**Same cause found in `agent_mode_tests.rs`, 2026-11-30:** it still hard-linked the binary and failed `no reply to 1` once in 7 runs of its own binary (and once in the full `cargo test` for the T42 merge). It now copies, like `mcp_server_protocol_tests.rs`; 14 runs in a row passed. The gate run that caught it is the only red-first evidence.

## T31 — Engine status: the Status rows sit below the fold at the default window size

Found by P7's G3 on 2026-11-28 (`docs/plans/2026-11-28-t19-g3.md`). In a
Finder-launched build, the overview card's Status rows were below the card's
scroll fold at the default 1024×700 window, and wheel scrolling never moved
the card in three forms. The G3 agent only saw them after enlarging the window
(Option-click on the green zoom button). Also open from that run:

- the card draws in two positions, left of the inspector after a pick and
  flush right after the Status line opens;
- no `engine_latest:*` fetch has been exercised under a Finder launch's PATH,
  because the daily cache was still valid;
- Refresh and "Update checks: Off" were checked only in the dev build;
- `opencode upgrade` has never been seen drawn, since OpenCode is up to date.

**Done when:** the Status rows are reachable by scrolling at the default
window size in a built app, the card keeps one position, and a built app has
fetched a fresh `engine_latest:*` row under a Finder PATH.

**Done 2026-11-30 (`2e1f07cb`):** the popover form's popup had no max height
or overflow (the docked frame had both); it now takes
`max-h-(--available-height) overflow-y-auto`, pinned by a class-contract test.
Nothing above the docked frame swallows wheel events by the markup (it is
`absolute z-10` in the pane's `relative overflow-hidden` root, with its own
`overflow-y-auto`). Still owed, needs a built app: a screenshot of the Status
rows reached by wheel at 1024x700 in both forms, the two card positions, the
`engine_latest:*` fetch under a Finder PATH, Refresh and Update checks Off in a
built app, and `opencode upgrade` drawn.

## T32 — A `claude` spawned with `CLAUDECODE` inherited refuses Hanger's writes

Found 2026-11-28 by P4's V1/V2 live check. A dev app launched from inside a
Claude Code session inherited `CLAUDECODE`, and with it set, the `claude` CLI
refused `mcp add-json` on stdin. So every Claude Code switch-off was refused
with "wouldn't give this server back unchanged". Relaunched with the
`CLAUDE*` variables scrubbed, the same switches worked. A Finder launch
doesn't carry the variable. A user who starts Hanger from a terminal inside
Claude Code would hit it, though, and the refusal names the wrong cause.

**Done when:** Hanger's `claude` spawns either clear the inherited
`CLAUDECODE` (if that is safe for every command it runs) or refuse with a
line naming it, pinned by a test that sets the variable.

**Update, 2026-11-28 (P3 track F):** the variable that trips it is
`CLAUDE_CODE_CHILD_SESSION`, not `CLAUDECODE`; nine other session variables
were bisected and none triggers it, and an empty value counts as unset. P3
(`495898e1`) clears it for Hanger's own `claude` calls, pending Karthik's
answer in round 52.

**Done 2026-11-30 (`495898e1`):** Hanger's `claude` calls clear `CLAUDE_CODE_CHILD_SESSION` (`mcp/switch/vendor.rs` → `NOT_A_SESSION`), pinned by the set-the-variable case in `mcp_entry_live.rs`.

## T33 — Switching a Codex server back on writes `enabled = true`

Found 2026-11-28 by P4's V1 live check. Switching a Codex server off writes
`enabled = false`. Switching it back on writes `enabled = true`, even when
the original entry had no `enabled` key, so off-then-on isn't byte-identical.
It reads the same to Codex. Undo and Restore do give back the original bytes;
only the plain on switch doesn't.

**Done when:** switching on removes the key when the backup before the off
switch had none, or the ruling that `enabled = true` is fine is recorded here.

**Done 2026-11-30 (`6d732580`):** an on switch straight after Hanger's own off,
with the file untouched since, writes back the text the off replaced, so a
no-key entry comes back byte-identical and an explicit `enabled = true` keeps
its comment. After any other edit it still writes the key. Antigravity's
`disabled` key takes the same path. Still owed: a live Codex check.

## T34 — The overview card's kinds rows run past the card's right padding

Found 2026-11-28 by track K's screenshots (`k-13-02`). `KIND_ROW` uses fixed
columns (`grid-cols-[96px_minmax(48px,1fr)_88px] gap-3 px-2.5`), so each
kinds row is at least 276px wide, but the 280px card's `px-2` section leaves
264px. Every kinds value cell ("≈ 9,013", "≈ 7.5k", "Not measured") sits
about 12px past the right padding the engine rows keep. It was already on
main at `8ea0236`; P5 didn't introduce it.

**Done when:** a kinds row fits 264px (shrink a fixed column or the gap) and
a screenshot shows its values aligned with the engine rows' values.

**Done 2026-11-30 (`ed6965dd`):** the kinds rows fit the card's 264px. The screenshot of the values aligned with the engine rows is still owed.

## T35 — The overview card's headline counts MCP servers only

Karthik, round 49 Q2 (2026-11-28). On Claude Code's card the headline
("≈ 9,013 tokens every session") is the MCP servers alone, while the Skills
row under it (≈ 7.5k, from P5b) is also loaded every session. The headline
should hold everything Hanger measures: MCP servers plus skills, summed in
Rust (`invariants.md`: counts come from the backend), with the Skills part
marked as an estimate. A follow-up after wave 1, so P5's merge stays as
reviewed.

**Done when:** the headline is a backend-summed figure including the skills
estimate, an engine with no skills figure keeps its MCP-only headline, and a
screenshot shows both.

**Done 2026-11-30 (`0dfbc5c7`, `b97f61b6`):** the backend adds Claude Code's
skills estimate to the context (`with_skills`, summed in
`skill_budget::fold_skills`), the headline and the engine rows read it, and a
tooltip says the figure includes an estimate (and an upper bound when
`at_most`). The MCP servers row stays MCP alone. Still owed: a screenshot of
Claude Code (headline with skills, tooltip) and of an MCP-only engine, and a
check that the visible text needs no "at most" wording beyond the tooltip.

## T36 — A skill Hanger is keeping offers Install, which is then refused

Found 2026-11-28 by P5's screenshot retakes (`k-9-03a-reinstall-refused.png`).
After an install's Undo, Hanger keeps the skill switched off. Searching for it
again offers Install in the inspector, and Install is refused: "A skill called
brand-guidelines is already in the global store, or Hanger is keeping one
that's switched off." The refusal is honest, but the button shouldn't be
offered. The way back is to switch the kept copy on.

**Done when:** a search hit whose name Hanger is keeping offers to switch the
kept copy back on instead of Install, pinned by a test, with a screenshot.

**Done 2026-11-30 (`51eec15e`):** a kept skill offers Switch on, not Install, pinned by a test.

## T37 — "This repository" isn't pre-disabled when git tracks the file

Found by P3's Task 17 review (2026-11-28). Adding a server to a repository
whose engine config is tracked by git is refused at write time (`ReadOnly`,
proven live for Codex and Gemini CLI), but the form still offers "This
repository" as if it would work. The naming round's line for a tracked file
isn't drawn there yet.

**Done when:** the form shows "This repository" disabled, with the signed
line, when git tracks the target file, pinned by a test and a screenshot.

**Done 2026-11-30 (`a84599ec`, `2ed43488`):** `get_mcp_add_targets` takes an
optional `project` and each target carries `repo_file_tracked` (the write's own
`refuse_if_tracked`); the form refuses a tracked engine with the
`repo_file_tracked` line and disables "This repository", with that line as its
tooltip, when every engine Hanger can write there is tracked. Still owed: the
screenshot (the tooltip, the refused engine's ink).

## T38 — Repository rows have no Remove

P3 (2026-11-28) adds Remove to machine rows' menus only. A repository's MCP
rows can be added to but not removed from Hanger.

**Done when:** a repository row offers Remove where the engine's
`ENTRY_WRITES` row allows it, through the same write path and receipt, with
a live check per engine in a throwaway home.

**Done 2026-11-30 (`23e0f021`):** a server the repository's own file declares,
for an engine with a `Project` row and no read-only reason, has a menu with
Remove (the machine rows' confirm line and receipt, sent with the repository;
its Undo sends it too). The backend already took `project`. Codex and Gemini CLI
are the only engines with a `Project` row; Claude Code (vendor-command ruling),
Antigravity CLI and the hosts without an `ENTRY_WRITES` row have no repository
Remove. Live: `mcp_entry_live` `live_codex_project` and `live_gemini_project`
passed in a throwaway home (add, list, remove, Undo, tracked refusal), not
through the UI. Still owed: the screenshot of the menu and confirm line in a
row. (Unit tests for Gemini CLI's project remove — untracked remove/undo, tracked refusal, and untrusted refusal — added in `846526ff` in `mcp_switch_tests.rs`.)

## T39 — Approval-card wording for P3's three new proposals

P3's Task 18 (2026-11-28) adds three model proposals (add from the Registry,
remove, copy). Their approval cards reuse P1's generic frame. Each needs its
own signed heading and line, through the naming round and `/humanizer`.

**Done when:** each card has signed wording and a test asserting it.

**Done 2026-11-30 (already fixed by `fbb751b9`, `dc130642`):** the add and
remove cards have signed wording ("P3 addendum 2" of the naming round) and
`proposalCopy.test.ts` pins each line; `mcp_proposal_tests.rs` pins `entry` on
all three asks. A Registry add and a copy both read as an add by that ruling
("A copy is an add"); telling them apart on the card would need a preview field
and Karthik's ruling.

## T40 — Gemini CLI's user-scope add hasn't proven variable references

P3's live runs (2026-11-28) proved `${VAR}` references at repository scope
for Gemini CLI, in a trusted folder. Its user-scope row keeps
`env_refs: false`, because that run was in an untrusted folder, where Gemini
suppresses every server. A user-scope run from a trusted folder would likely
prove it. Antigravity CLI's user-scope row is in the same state.

**Done when:** a throwaway-home live run from a trusted folder shows the
user-scope entry's reference expanded (the probe's `seen` file reads the
variable's value), and the row's `env_refs` flips to true in the same commit
as its test.

## T41 — A failed "Add to" read shows an empty list with no message

From P3's final review (2026-11-28). When `get_mcp_add_targets` fails, the
Add server form renders an empty "Add to" list and says nothing, which reads
as "no engine can take a server" (`ui-copy.md`: empty is a finding).

**Done when:** a failed read shows a line saying Hanger couldn't read the
engines, pinned by a test.

**Done 2026-11-30 (`7379f26a`):** a failed read shows a line saying Hanger couldn't read the engines, pinned by a test.

## T42 — A bare `$NAME` value is a secret at scan and a reference on copy

From P3's `stage-gate --dev` (2026-11-28). The scanner's plaintext-secret
check flags a value like `$GITHUB_TOKEN`, while the copy and add path treats
it as a reference to a variable. One of them is wrong for each engine, and
which depends on whether that engine expands a bare `$NAME` (Claude Code and
Gemini expand `${NAME}`). The gate asked for a ruling before release.

**Done when:** each engine's expansion of a bare `$NAME` is checked against
its docs or a throwaway-home run, and both paths follow one rule per engine,
pinned by tests.

**Done 2026-11-30 (`061cafe7`):** ruled from each engine's docs, one table
(`registry::expands_bare_ref`) read by the scan and the copy. Documented: Gemini
CLI expands a bare `$NAME` (`docs/tools/mcp-server.md`, "Environment variable
expansion"; headers rest on `configuration.md`'s general sentence about string
values). Documented as not expanding it: Claude Code (`${VAR}` and `${VAR:-default}`
only), Codex (names variables, no inline expansion). Undocumented, so treated as
a literal: Antigravity CLI, and every host Hanger scans but does not write. A
literal bare `$NAME` is a finding only where the usual heuristics call it a
secret, and a copy of one refuses with `secret_in_entry`; a plain-key one is
carried verbatim, never written as a reference. Still owed: a throwaway-home run
of Gemini and Claude Code reading a bare `$NAME` (the docs are the evidence),
and the refusal says "secret", not "will not be expanded".

**Amended 2026-11-30 (`8899312a`, `db3ed4e5`):** a repository's `.gemini/settings.json`
now follows the same rule as the machine one (the project sweep passed the engine's
display name where `parse_swept` wants its id, so the host read as empty); Antigravity's
`.gemini/config` keeps its own id. Ruling by the controller: a Gemini value is a
reference only when it is entirely one upper-case name, `$` then `[A-Z_][A-Z0-9_]*`
(or `Bearer $NAME`). `$ecret123` and `$password` go to the usual heuristics, since the
identifier rule cannot tell a lower-case secret from a variable name; a false positive is
the safe side. `${NAME}` is unchanged.

**Follow-ups 2026-11-30 (`3e8cc986`, `a6fbd1c2`, `f35325d1`):** from the review of the four
commits above. A `${VAR:-default}` with a non-empty default is no longer a placeholder: the
default is a literal, judged by the secret rules (flagged under a secret-looking key, refused
on copy). Ruled (a) over dropping the default, which would change what the engine receives
and which `env_vars` cannot carry anyway. `${VAR:-}` and `${VAR}` stay references. New cases
pin `$Ecret123` and a `$AKIA...` value that only the value pattern flags; the scan-only test
no T42 mutation could fail is gone; the `expands_bare_ref` comment now says the upper-case
and env-and-headers limits are Hanger's own. The copy trims padding as the scan does (both
`str::trim`, not one function). `4f994b49`: a token-shaped value (`$AKIA...` or `${AKIA...}`)
is a literal on the copy too, so it is refused with `secret_in_entry` instead of being written
as a variable name; the scan and the copy read the same `VALUE_PATTERNS`. `75995159`: a
placeholder is one reference only (`${NAME}`, `${NAME:-}`, `${env:NAME}`, `${input:id}`), so
`${A}${B:-x}`, `${VAR:=x}`, `${VAR:+x}`, `${VAR-x}`, `${VAR:?x}` and `${${X}}` under a
secret-looking key are findings and refused on copy. `a3015fd2`: the copy reads `${NAME:-}` as a
reference to NAME. Left open: `Bearer<tab>${X}` is a reference on the scan (`\s+`) but a
literal on the copy (it requires "bearer " with a space); and a Codex-source `env_vars` or
`bearer_token_env_var` entry holding a pasted token is copied as a variable name, because the
scan never reads those keys (older than T42).

**Second follow-ups 2026-11-30 (`13c128b4`, `0b1e9067`, `5eb1a8af`):** both of those are closed. A
variable name shaped like a credential (`AKIA` and 16 capitals, `ghp_` and 20 or more letters) is
refused with `secret_in_entry` by `entry::check`, so the Add form and a Registry add no longer write
it as `${name}` or into `env_vars`, and a Codex source's `env_vars`, `bearer_token_env_var` and
`env_http_headers` are refused on the copy the same way. `${env:NAME}` is a reference to NAME on the
copy; `${input:id}` (VS Code asks the person for it when it runs) is refused with the new
`input_reference` code wherever it sits in an env or header value, an argument, the command or the URL.
The placeholder takes only a valid variable spelling after `env:`, so `${env:}`, `${env:my-var}` and
`${env:A}${env:B}` are literals the secret rules judge. The copy reads any whitespace after `Bearer`
as the scan does. Left known and unfixed: the older placeholder exemptions `^your[-_ ]?` and `^<.+>$`
(`yourhunter2hunter2`, `<hunter2hunter2>` are placeholders under a secret-looking key, so neither is
a finding nor refused on the copy). Still owed: a screenshot of the `input_reference` line in the add
form. The MCP agent's copy proposal reports an `input_reference` source as `input_reference`
(`9627aa07`), with its own sentence, instead of `not_found`.
`${input:-x}` (and `+`, `=`, `?` after the colon) is the shell's default on a variable named `input`:
the scan judges it as a literal and the copy no longer calls it an input reference.

## T43 — Repository rows' header and URL flags are unproven

P3's repository live runs (2026-11-28) proved variable references only. The
Codex and Gemini CLI repository rows keep `header_refs` and `urls` false
until a throwaway-home run adds a URL server with a header reference at
repository scope and the engine's own listing shows it.

**Done when:** that run passes per engine and flips the flags in the same
commit as its test.

## T44 — A plugin write's already-installed and already-on checks race the lock

P5c's ruling R43, parked by its final review (2026-11-28). Before a plugin
install, or a turn on or off, Hanger reads Claude Code's plugin list to see
whether the change is already true, and it does that before taking the write
lock. Two Hanger windows writing within milliseconds could turn a real change
into a no-op, or record an Undo of Hanger's own concurrent write.

**Done when:** the check runs under the same write lock as the command, pinned
by a test that interleaves two writers.

**Done 2026-11-30 (`2a7a1fbe`):** the check moved into `write_and_reread`,
inside the same hold of `WRITES` as the command; a test with a fake `claude`
that holds `disable` mid-write pins it. `WRITES` is an in-process mutex, so a
second Hanger process is still not ordered. Still owed: a live two-window run.

## T45 — Engines have no Agent tab

Karthik, round 55 Q4 (2026-11-29). P8 builds option C, an Agent tab in the
inspector plus an Agent screen on the rail. Assets have an inspector and get
the tab. Engines have no inspector, so for now you ask about an engine from
the rail screen.

**Done when:** an engine inspector exists and carries the same Agent tab,
scoped to that engine.

**Superseded (0.9.2):** the Ask bar replaced the Agent tab and the Agent screen. The bar asks about an engine picked on Global (`askSubject.ts`), so the "done when" above names a tab that no longer exists. Entry kept for the record.

## T46 — A run interrupted by a quit or crash leaves its run files behind

From P8's pruning task (2026-11-29). When Hanger quits or crashes mid-run,
the exit hook kills the run's process group, but the run never finishes. Its
`mcp-config.json`, which holds the real home path, and its `scope.json` stay
in `agent/runs/<id>/`, beside a record with no outcome. Round 55 asked for
those files to go once a run ends.

**Done when:** a best-effort sweep at startup removes those two files from
every run folder except a live run's, and marks the orphaned record as
interrupted, pinned by a test.

**Done 2026-12-05 (`500fa739`):** `agent::run::sweep_interrupted` runs in app setup (`lib.rs`), removes leftover `scope.json` (and legacy `mcp-config.json`) from non-live run folders without following symlinks, skips any live run id, and marks orphaned `record.json` files (`outcome: None`) as `Outcome::Failed { code: "interrupted", detail: None }` (`ended_ms` stays `None`). Pinned red-first by `startup_sweep_cleans_orphaned_run_files_and_marks_interrupted_without_touching_live_run` in `agent_run_tests.rs`.

## T47 — Gemini CLI's list_changed and applies behaviour is unmeasured

Round 56 (2026-11-29). P6's spike measured Claude Code, Codex and
Antigravity. Gemini CLI updated itself to 0.71.1 on launch and stopped at
"No authentication method selected", so it has no row, and the overview card
claims nothing about when a change applies for Gemini.

**Done when:** a signed-in Gemini run of the spike sheet records the four
cells (tool added, tool removed, Hanger off, Hanger on), and the card's
Gemini line follows from it.

## T48 — Reach picks a root-level CLAUDE.md symlink as a skill's `via_root`

Found by P8's retakes (2026-11-29) and traced to `annotations.rs`; it predates
phase B, because the annotation dumps match between main `1d42fb59` and P8's tip.
In a layout where `~/.claude/skills`, `~/.claude/agents` and
`~/.claude/CLAUDE.md` are all symlinks into `~/.agents`, a skill's and a
subagent's Reach card ends with a `.claude/CLAUDE.md` path. `annotations.rs`
picks the one root-level symlink that resolves into the `.agents` store as
each row's `via_root`. A "Not linked" line on the same card is untraced.

**Done when:** each row's `via_root` is the symlink that actually reaches it
(the skills or agents root, never `CLAUDE.md`), pinned by
`reach_iso_layout_tests.rs`, and the card's "Not linked" line is explained or
fixed.

**Done 2026-11-30 (`a602db50`):** `engine_reach` now takes the root link whose
resolved target the asset lives under, so a skill names `.claude/skills` and a
subagent `.claude/agents`; red-first in `reach_iso_layout_tests.rs`. The "Not
linked" line was not a second defect: it lists the other engines (the test adds
an empty `~/.codex`) whose directory links nothing into the store. Owed: a
screenshot of the Reach card on a symlinked layout.

## T49 — Release blocker: P8's keyed live run (Task 15)

Karthik, round 57 ("merge P8", 2026-11-29). P8 merged without its keyed run,
because his shell has no `ANTHROPIC_API_KEY` (he signs in to Claude by
subscription). Before any release that ships the Agent surface, run Part B of
`docs/plans/2026-11-28-phaseB-screenshot-and-live-steps.md` with a real key.
It confirms or tightens: the keyed success `terminal_reason`; that the key
never reaches Hanger's server child; the `StructuredOutput` tool name and
`structured_output` field; a tool call not denied under Manual mode; the
130 s `slow` call against `AGENT_WAIT`; sanitised streams; and a run-folder
grep for the key that never prints it.

**Waived for 0.9.0 and 0.9.1 by Karthik (2026-11-29):** he asked for both to
be tagged with this check still open ("push and tag a release", then "go ahead
and tag it"). The release notes say the Agent is new and hasn't been checked
against every Claude response shape. Still owed before the Agent is called done.

**Update 2026-11-30 (agent providers, Task 12):** the run this entry describes
is gone. The Agent no longer starts `claude`: it calls Anthropic, OpenAI or
Gemini over HTTP with a key from Settings, so `terminal_reason`,
`StructuredOutput`, Manual mode and the 130 s `slow` call no longer exist. What
is still owed is a keyed run on each provider the person has a key for: the key
in no event, record or run-folder file and never in the MCP child's
environment, and one real answer shape per provider read by its wire. The
steps in that plan file are for the old run and need rewriting before they are
followed.

**Update 2026-12-01 (streaming P2a, three keyed Gemini runs):** the P2a prompt
and schema (`k97/ask-p2a-contract`, not merged) ask the model to write its
answer as the reply's own prose and to call `submit_answer` for references only.
`gemini-flash-lite-latest` answered all three runs with a references-only call
and no prose: `answer_text` was 0 characters, the validated answer was one
`engine` block, 2 turns, about 4,270 tokens each. The mock providers emit prose,
so every mock test passed; the real model did not follow the new prompt. A
person would have seen an engine chip and no sentence. P2a stays out of main
until the contract tolerates a model that does not narrate (the plan's
decisions, section 9). Anthropic and OpenAI have no keyed run of either contract.

**Update 2026-12-01 (streaming K0 probe, one keyed Gemini run of three variants,
`gemini-flash-lite-latest`, `agent_live_gemini_stream.rs` on `k97/k0-probe`):**
`streamGenerateContent?alt=sse` works with the key in the `x-goog-api-key`
header (HTTP 200, `text/event-stream`). A `functionCall` part's `args` arrive
whole in one SSE event, never split, so partial-JSON streaming of
`submit_answer` is not possible on Gemini. With the system sentence "Before you
call any function, write one short sentence saying what you are about to do",
the same turn carries prose before the call (two text events, 46 characters, then
the call); without it the turn is the call alone, as in the P2a runs.
`includeThoughts` was accepted and produced no thought parts. This probed a
tool-using turn (`list_engines`), not the final answer turn, so whether the model
writes its answer as prose before `submit_answer` is still unproven (K1).
Anthropic and OpenAI have no keyed streaming run.

**Update 2026-12-01 (streaming K1 probe, the final answer turn, one keyed Gemini
run of four variants, `gemini-flash-lite-latest`, `k97/k0-probe`):** with the
earlier `list_engines` call and result replayed, the model's last turn was:
(D) the production prompt: the call alone, the answer in a text block inside
`submit_answer`; (E) "write a short plain-text reply first, then call
`submit_answer` with only references" with the text kind still allowed in the
schema: no prose, the call again held a text block; (F) "write your whole answer
in plain text, then call `submit_answer` with the references and the same text in
a text block": prose before the call, 119 characters in three text events
(7, 64 and 48), then the call (about 2.8 s to the last event); (G) E with the
references-only schema of P2a: no prose, engine blocks only, the answer text
missing as in the three P2a runs. So `gemini-flash-lite-latest` writes prose
first only when told to write the whole answer first, and a schema that allows a
text block lets it skip the prose. Whether the same instruction with the
references-only schema works is untested (K2). One run each, not a rate.

**Update 2026-12-01 (streaming K2 probe, three runs each of two variants,
`gemini-flash-lite-latest`):** (F) "write your whole answer in plain text, then
call `submit_answer` with the references and the same text in a text block":
prose before the call in 3 of 3 runs (119, 128 and 116 characters, first text
event 1.0 to 1.2 s), the call carrying a text block and references in 3 of 3.
(H) the same instruction with the references-only schema: prose before the call
in 1 of 3 runs (80 characters), references in 3 of 3, no text block in any. So the
references-only contract of P2a is unreliable on this model, and the contract that
worked every time is F: prose first, then a call that repeats the text. Three runs
is a sample, not a rate. Recorded streams are in `src-tauri/tests/fixtures/` on
`k97/k0-probe`. Anthropic and OpenAI have no keyed streaming run.

**Update 2026-12-01 (streaming P2b-2, keyed runs of contract F through the real runner, `gemini-flash-lite-latest`,
`agent_live_gemini.rs` on `k97/p2b2`, key in the environment of each command, leak check 0):** counts only; no text from any
run was kept. With the production F sentence: batch 1 (3 runs) prose before the call 3, non-empty `Answered` 2 (run 3 was
nudged once and ended `failed:no_answer`); batch 2 (3 runs) prose 3, `Answered` 3. A `GEMINI_RUNS=8` batch: runs 1 to 5
`Answered`, runs 6 to 8 `rate_limited` (429, not samples); of the 5, preview equal to the validated text 0, prose before the call
at most 4, a third turn (a nudge) in 3. Two more batches ended in 429 and are not samples. Over the 11 valid runs with the
production sentence: `Answered` 10. In the first four batches the preview was not the validated text in 7 of 8 valid runs.
The alternate sentence (`GEMINI_PROMPT_VARIANT=once`, 3 runs): run 1 the preview was the answer written twice, run 2
`failed:provider_error` with HTTP 200 after 11 text events and no validated block, run 3 no prose before the call. Ruling 12's
bar (prose preview before the call and a non-empty `Answered`, 3 of 3) was met by one batch of three and missed by another, so it
is not reliably met, and by the plan the flip does not ship: `Wire::streams` for Gemini is false again (revert of `a4820c28`)
and ruling 8 is reopened. The F sentence, the harness, `GEMINI_RUNS`, `RunResult::ended` and the dev-mock route stay on the branch,
inert while dark. Open: (1) the preview differs from the validated text in nearly every run, so a person would watch a swap
when `answered` lands; (2) the HTTP 200 failure is an error frame or a finish reason that is not a stop, most likely
`MALFORMED_FUNCTION_CALL` (`docs/diagnostics/2026-12-01-stream-provider-error-http-200.md`), not yet seen with a printed class;
(3) whether to nudge on a non-stop finish after prose has streamed is undecided; (4) 429s ended three batches, so the
sample is thin. Anthropic and OpenAI still have no keyed streaming run.

**Done when:** that run passes, and every rule it contradicts is fixed with a
red-first test.

**Gemini, live attempts, 2026-11-30 (`src-tauri/tests/agent_live_gemini.rs`,
`#[ignore]`, key from `GEMINI_KEY`, throwaway HOME, in-memory key store, real
`generativelanguage.googleapis.com`).** Seven runs; the seventh answered. The
failures before it were the model, not the adapter.
- Run 7 (`GEMINI_MODEL=gemini-flash-lite-latest`, direct, the real runner and
  Hanger's own MCP child, scope machine, "Which engines does Hanger know about?"):
  `Answered` in 2 turns, 4,180 tokens, 5 s in all. One tool call, `list_engines`,
  then `submit_answer`, which validated: two blocks, a sentence and the engine
  block `codex` (the throwaway home held only Codex). Both replies passed the wire's
  finish check (STOP or unspecified; anything else fails). Confirmed live for Gemini:
  the key header, the model list, the 13 tool declarations plus `submit_answer`
  (schema cut included), a function call read, the tool result and the model's
  own turn replayed whole on turn 2 (so any thought signature went back) and `submit_answer`
  read and validated.
- Runs 1 to 6 (`gemini-3.8-flash`, the newest flash by name): quick
  `provider_error` twice, then no reply in 120 to 200 s three times, and a 503
  UNAVAILABLE "high demand" after 16 s. Run 4 (`gemini-2.5-flash`): 404, "no
  longer available to new users", though it is listed. A listed name is not a
  callable model for a key, and no name rule shows which is.
- Fixed because of it: the Gemini default is now a stable flash-lite
  (`gemini-flash-lite-latest` first, else the newest lite without preview or
  exp, else a stable flash; `models.rs`, fixture is the real list); a 429, 500
  or 503 is retried once (2 s plus jitter, or `Retry-After` up to 10 s); a call
  with no reply in 30 s gets that one retry and then ends `unreachable`; a
  failed reply's HTTP status and the provider's own error words reach the
  `failed` outcome as `detail` (`docs/ipc.md`, AgentEvent).
- Still owed: the 30 s first-byte cap applies to a non-streaming reply, which
  starts when it is whole, so a slow model on a long conversation may be cut;
  nothing here has run a run past two turns live. Anthropic and OpenAI have had
  no live run at all, and a key-bearing error body has been exercised only
  against the mock.

## T50 — "Not measured" on Codex's Skills, Rules and Subagents reads like a missing figure

Found 2026-11-29 by the merged dev build's read-only check. On the overview card
with Codex picked, Skills, Rules and Subagents read "Not measured", beside a
tab count of 562 skills. Only Claude Code has a skills token figure (P5b), so
the line is true, but it reads as if Hanger failed to count. The wording should
say what isn't measured: the token cost, not the assets.

**Done when:** the card's wording separates "no token figure for this engine"
from a missing count, signed through the naming round, with a screenshot.

**Done 2026-11-30 (`65546748`):** Skills (once `get_skill_budgets` has answered
without an entry for the engine), Rules and Subagents read "No token figure"
with a tooltip ("Hanger doesn't measure the token cost of Codex's skills.",
reworded after the --dev review: the first draft claimed a count for kinds an
engine may not have); MCP servers, a pending Skills row and a failed Claude Code
estimate keep "Not measured". Still owed: a screenshot with Codex picked (check
that 15 characters fit the 88px cell), and signing through the naming round.

## T51 — Retire `repo_file_tracked` and the `can_add*` flags from `get_mcp_add_targets`

Found 2026-12-01 by the A3 `--dev` review (`docs/reviews/2026-12-01-dev-k97-a3.md`, finding 8). The Add server screen
asks `get_mcp_add_targets` without `project` and reads only each engine's id, name and key: what an engine can take,
at the machine or in a repository, including a tracked file (`read_only`), is `check_new_server`'s verdict
(`docs/ipc.md` entry 69). `AddTarget.repo_file_tracked`, `can_add` and `can_add_in_project` are still sent, so
`repo_file_tracked` is always `false` and the other two are read by nothing in the webview, while `AddTarget` in
`src/types/engineContext.ts` still types them and `add_targets_in` still runs `git ls-files` for a path nobody sends.
Two sources of one fact is how they drift (`docs/plans/2026-12-01-add-server-redesign.md`, section 10).

**Done when:** with Karthik's ruling to delete them, the three tests in `src-tauri/tests/add_targets_tests.rs` that
assert the flags (`an_engine_whose_repository_file_git_tracks_is_flagged`, `the_machine_read_flags_nothing`,
`an_unresolved_repository_flags_no_engine_as_tracked`) go; the fields leave `AddTarget` (`ops.rs`) and
`src/types/engineContext.ts`; `add_targets_in`, `add_targets_unresolved` and the `project` argument of
`get_mcp_add_targets` go with them or are shown to have another caller; `docs/ipc.md` entry 55 drops the sentence that
says they are unread; the per-kind counts (`shared-asset-machinery.md`) and `cargo test` are reported before and
after. Not done without the ruling: `verification.md`, Scope forbids deleting a test to land a change.

## T52 — Skill install: what S2d left queued

Found 2026-12-02 building S2d (`docs/plans/2026-12-01-agent-skill-search-and-install.md`, "What S2d built"). Each is named in the plan's owed
tables for S2.2 or S2.4, or is a nit from the S2c review; none is S2.6 or S2.7 work, so none was done there. Each was read against the tree that day.

- `pin` and `stage` take a `Duration` (`fetch::stage(.., deadline: Duration)`), not the run's cancel token the plan names (4.3 step 5): the host tool drops the future when the token fires.
- `Pinned` has public fields and `stage` trusts them; only `pin` builds one today. Make them private behind accessors, or have `stage` re-run `pin`'s entry checks.
- `pin::target` answers `root_skill` for any path that does not end `/SKILL.md`, so `skills/x/skill.md` reads as a root skill. Correct it to `unsupported_entry`, or accept the mislabel in writing.
- `component_ok` (`agent/host_tools.rs`) allows a component that starts with `-`. Safe while every write is a Rust `fs` call and `install_slot` refuses a leading `-` for the store name; no staged or installed name may ever be handed to a command as an argument (`nothing_under_skill_source_starts_a_program` guards `skill_source`).
- A live record whose folder the person deleted by hand blocks that name for the Agent (`already_there`) until Undo in Recent changes marks it already gone. For an Update's record it takes two Undos: the Update's (answers `already_gone`, the install it replaced becomes current), then the install's (S2b re-check, finding 1).
- An install whose receipt write failed (`receipt_id: None`, completed at the next start) cannot be taken back by `propose_undo`, so the tool description's "propose_undo can take it back" is false for that case only.
- An Undo whose record write fails after the folder moved answers `write_failed` through `vendor_cli::undo`'s `Err(_) => NotUndoable`, and the row says "Hanger can't take this one back now. Nothing was changed." The folder **was** moved. Redo has its own `not_recorded` for the same shape; Undo needs the same code and a line, and the start-up pass already completes the record (`recover::backups`).
- A Redo of a folder the person edited before the Undo, killed before its record write, stays undone (`recover::redone_unrecorded` compares the install's fingerprint). Storing the moved folder's fingerprint on the record at Undo would close it.
- `recover::redone_unrecorded` fingerprints the folder at the store path of an undone record before it checks `entry_gone && !another_live` (only when a folder sits there, which after an Undo is rare). Moving the fingerprint behind the two checks is a one-line short-circuit.
- The band's own Undo says "Took {name} out of the global store." and nothing of where the folder went or that Redo exists: `undo_mcp_proposal` returns the proposal, not the Undo's facts.

**Done 2026-12-05 (partial):** items already closed in `main` or fixed in `8cc36e2d`:
- `fetch::stage` calls `pin::revalidate` (`stage_refuses_a_pinned_it_did_not_build_before_any_request`), `path_ok` refuses lowercase `skills/x/skill.md` as `unsupported_entry` (`a_lowercase_skill_md_is_an_unsupported_entry_and_only_a_top_level_one_is_a_root_skill`), `component_ok` refuses a leading `-` (`a_path_component_that_starts_with_a_dash_is_refused`), and `undo_install` / `vendor_cli::undo` return `not_recorded` when the folder moved before the record write failed (`an_undo_whose_record_write_fails_after_the_move_says_not_recorded_and_the_skill_is_out`).
- `8cc36e2d` records `moved_fingerprint` on `InstallRecord` at Undo, clears it at Redo, uses it in `recover::redone_unrecorded` (`a_redo_of_an_edited_skill_whose_record_write_fails_still_recovers_at_start`), and short-circuits `entry_gone && !another_live` before fingerprinting the store folder.
Still open: `pin`/`stage` cancel token vs `Duration`, live deleted-folder blocking (`already_there`), `propose_undo` when `receipt_id: None`, and the band's own Undo message (`undo_mcp_proposal`).


## T53 — Skill update: what S2b left queued

Found 2026-12-02 building S2b (`docs/plans/2026-12-01-agent-skill-search-and-install.md`, "What S2b built"). Each was read against the tree that day.

- R7 says a `failed` swap journal is reported in the next Recent changes read. `recover::at_start` returns `swaps_failed` and nothing reads it: a swap left `failed` (a stranger took the store path; a journal that does not parse, counted again at every start) shows the person nothing. Needs a row or a banner and its own ruling; DisclosureBanner is the only banner (`known-debt.md`).
- An Update's Undo has no Redo. The new folder is whole in a swap folder; the way back is another Update. If Karthik wants a Redo, it is the same swap with the two folders exchanged.
- Backups are never swept (D14): each Update keeps its old folder, each Undo of one its new folder.
- The band's own Undo of an Update says "Took the update to {name} back." with no path (its reply carries none); Recent changes says where.
- An Undo of an Update whose store folder was removed by hand is marked undone with nothing moved (`already_gone`, and where the old version is); the band says so by the code `already_gone` and not by a Proposal status, so that proposal stays `applied` while its record is undone (S2b re-check, finding 1).
- `read_dir` order decides which of two stale swap folders `recover::swaps` reads first; each is decided on its own, so the order does not matter — pinned in `7527b71b` (`two_killed_swaps_at_once_both_recover_without_interfering` in `skill_swap_recovery_tests.rs`).

**Done when:** the remaining items (`swaps_failed` surfacing, Update Undo Redo / path copy / Proposal status rulings, backup retention) are fixed or accepted in writing.

## T58 — An Ask answer's stored text can hold a literal backslash-n

Found 2026-12-02 by a capture of the dev app, traced by the `polish2` worker. A stored answer drew `\n` as two visible characters. The stored text itself holds the backslash and the letter n, with no real newline and one level of JSON, so the provider wrote the escape inside the text it put in `submit_answer`; Hanger did not double-escape it. Which provider produced it is not known (the thread file does not record it for that turn; only Gemini has had keyed runs).

Finish line: reproduce it with a keyed run that prints counts only (how often an answer's text blocks contain a literal backslash-n outside a code fence), then decide between a prompt line, a normalisation in `answer::clean_text` that turns a literal `\n` outside code into a line break, or leaving it. A blanket replace is wrong: an answer can legitimately show code containing `\n`. Not started; no code changed.

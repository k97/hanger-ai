# Findings

Observations with evidence, recorded so they are not re-derived and not
silently "fixed" in passing. None of these is a decision; each needs its own
task. Line references verified 2026-08-14 on `redesign/mono-tight` unless
marked otherwise. Files marked *(held)* were being edited by a concurrent
session when recorded — treat their line numbers as approximate.

## Gates and tests

**F1 — The frontend gate could not go green on a clean tree. FIXED 2026-08-14**
(the one exception to "none of this is fixed" — it was promoted to a task and
resolved). `npx vitest run` exited 1 with every test passing: six unhandled
rejections from `useScanStatus.ts:29`, where `listen()` rejects under jsdom
(`window.__TAURI_INTERNALS__` absent) and the only `.catch` attached at
unmount, not creation. Ruled a production defect (an unhandled promise), fixed
at the definition with a branch `.catch` at creation. Evidence: gate red at
exit 1 / 320 passed / 6 errors, then green at exit 0 / 320 passed / 0 errors,
same tree.

**F2 — The gate has a silent wrong-directory mode.** Run from `src-tauri/`,
vitest resolves no config, matches zero test files, and exits 1 having tested
nothing. Guarded 2026-08-14 by `src-tauri/vitest.config.ts`, which throws a
loud startup error naming the fix. `CLAUDE.md` → Verification already pinned the invocation;
the pin alone did not prevent the mistake in practice.

**F3 — `mcp_discovery_tests.rs:3-4` cites gitignored paths.** The tracked test
file's header cites `docs/superpowers/specs/2026-08-14-mcp-server-visibility-design.md`
and `docs/superpowers/plans/2026-08-14-mcp-discovery-correctness.md`;
`docs/superpowers/` is ignored (`.gitignore`), so a fresh clone has tracked
tests citing files that do not exist. Recommend promoting those two specs
somewhere tracked or removing the citations. Not fixed here — the file is
held by the concurrent session. *(held)*

## Citations and configuration

**F4 — `dialect.rs` cites `docs/scanning.md`** *(held)* — broken when the
docs move put scanning.md in the pen, repaired 2026-08-14 as a side effect of
promoting `scanning.md` back to `docs/` root (decision: contributor docs live
tracked at `docs/`). The citation resolves again; `dialect.rs` itself was
never edited. Fragility remains: nothing detects a tracked file citing an
untracked path. Same class as F3.

**F5 — `McpServerDetail.tsx:148` forward-references a rule that was never
written** *(held)*: a comment says 17–20 tools exceed a panel and "DESIGN.md
fixes" it. No design source defines a panel height. The component caps its
list at `max-h-[240px]` locally and `DisclosureBanner.tsx:83` independently
caps at 240px — the agreement is emergent, not specified. `.claude/DESIGN.md`
records the absence; do not point the comment at it, delete or rewrite the
comment into a real decision.

**F6 — The DisclosureBanner rule has no detector.** `.claude/rules/known-debt.md` mandates
DisclosureBanner for non-blocking diagnostics; nothing enforces it.
`no-blocking-dialogs.test.ts` bans only `confirm`/`alert`/`prompt` (`:24`).
Evidence: `rg -ln "DisclosureBanner"` across test files returns its own unit
test plus four feature tests, none asserting exclusivity. Convention only.

**F7 — `tauri.conf.json` sets `"targets": "all"` against a macOS-only
codebase.** `README.md:9` says macOS; nothing in the repo builds or tests
another platform. A config asserting something the product does not do.
Do not change it without deciding the platform question first (also listed as
a gap in `CLAUDE.md`).

**F8 — `release.md` held out of promotion.** Two lines block it from a public
repo pending a ruling: line 56 carries a machine-local
`file://~/Projects/demo/hanger-ai/...` link, and line 35 names
`k97/hanger-pvt-ai` as the private development archive. It stays in
`docs/to-be-reviewed/` until ruled; everything else a contributor needs was
promoted.

**F9 — `ipc.md` is stale in scope.** It documents 13 commands; `lib.rs`
registers 26. Promoted anyway as the best available contract doc; the gap is
the finding.

## Design tokens (from `.claude/DESIGN.md` §Not implemented)

**F10 — Two type voices, one value.** `--font-sans` and `--font-flex` are
byte-identical stacks (`tokens.css:27-28`); the distinction exists in markup
and resolves to nothing.

**F11 — Dark neutral ramp is partial.** Light declares 13 stops
(`tokens.css:77-89`); `.dark` redefines 4 (`tokens.css:165-168`). Anything
using `--n-200`…`--n-950` renders its light value in dark mode. Promoted to a
task in this run — see the consumer list and resolution in the run report.

**F12 — ~60 legacy token aliases still live** (`tokens.css:51-118`,
registered `index.css:19-91`), including brand hues revalued to `--ink-2`
(`tokens.css:61-63`) — the names survive with their meaning gone.

**F13 — `--radius-control: 6px` outlived its retirement note**
(`tokens.css:112`, called retired at `index.css:105`).

**F14 — "Semantic colour in exactly one place" is aspirational.** The legacy
layer still declares tinted state grounds (`tokens.css:66-74`, `:96-103`);
`DisclosureBanner` honours the rule, the tokens remain for anything that
does not.

**F15 — Vertical rhythm is not tokenised.** `--gutter: 18px` and `--step: 8px`
exist (`tokens.css:42-43`) but are unregistered; every use is a call-site
literal kept in agreement by hand.

**F16 — `--step: 8px` has no consumer at all**, alongside a deliberate 4px
grid (`index.css:96-103`).

**F17 — The 240px scroll-cap agreement is emergent** (same evidence as F5,
recorded once as a token-system fact: two independent 240px caps, no shared
token).

**F18 — Panel-height rule absent** — see F5.

## Documents

**F19 — `product_documentation.md` (pen) is wrong in its first paragraph**:
"cross-platform" (macOS-only, `README.md:9`) and "Bluesky Design System
tokens" (mono ink-and-paper, `tokens.css:1-16`). Most dangerous file in the
pen; reads as current.

**F20 — `DESIGN_RECONCILIATION.md` (pen) rules on documents that no longer
exist** and is wrong on every checkable value (type scale, radius, four
required tokens absent, theme default falsified). Detail in the session-2
delta; not re-derived here.

**F21 — The pen `DESIGN.md` icon section describes a superseded pipeline.**
It names `docs/icons/v8` as the app-icon source and `.agents` skill scripts
as the pipeline; the tree now carries an in-flight rework
(`src-tauri/scripts/generate-icons.sh`, `icon-tool.swift`, `dev_icon.rs`,
regenerated `src-tauri/icons/*`) by the concurrent session. Note: v8-as-bundle-
source vs v9-as-rail-mark is NOT a contradiction — different artifacts
(`HangerMark.tsx:3` reads v9 SVGs for the rail; the bundle pipeline used v8).
An earlier classification here called that "wrong"; retracted.

**F22 — A prior public-audit finding is stale in the good direction**:
`evidence/public-audit/publication-checklist.md` records LICENSE as ABSENT;
`LICENSE` and `SECURITY.md` are now present and tracked. Anyone acting on
that audit should re-verify its other findings first.

## Data layer (carried from the stop report, still open)

**F23 — `links` has no production writer. PARTIALLY FIXED 2026-08-14.**
Was: one row-creation path (`upsert_link`), test callers only; behind the
shipped `0 linked · 121 local only`. Landed: the v4 migration (dedup,
`UNIQUE(asset_id, dest_path)`, `dest_root_id` index, tracked-copy backfill
from `deploy_checksums`), a real upsert preserving `created_at`, and
deploy-time recording on both `execute_deploy` branches via
`record_deploy_link`, which declines when the source was never scanned
rather than inventing an asset row (see F26). Real-machine accounting on a
store copy: `user_version 4`, 0 checksum rows → 0 backfilled links, fully
accounted. **The scan-time symlink backfill landed 2026-08-14 evening**
(86c7c70 store half: `record_walk_symlink` with typed decline reasons;
2fbaa2c walk half: call sites on dir and file entries — a symlinked skill
directory is yielded but never descended, so the dir entry is the only
chance to see it). Verification is an accounting, pinned by
`tests/walk_symlink_backfill_tests.rs`: every symlink the walk meets either
records a row or carries a typed reason (TargetNotInStore, TargetInSameRoot,
unresolvable). F23 is now CLOSED except by later regression. Root-level
engine symlinks stay out of `links` permanently by design: one filesystem
object must not become N rows; engine reachability derives from `roots` at
read time — which is exactly how the link map draws its store→engine edges.

**F24 — `count_assets` has no destination axis** (`scanner.rs:9-23`): one
parameter filtering the owning root; edges (source→destination) are
inexpressible without modification. Any second counting path is how the
sidebar and header once came to disagree — extend the function, in the open,
or do not count edges. *Outcome 2026-08-14: the link map counts neither.*
Its edge counts are counts of LINKS (rows in `links`, root-level symlinks
for engine edges — `linkmap.rs`), a different quantity; its node asset
counts come from `count_assets` per root. The destination axis for asset
counts remains absent, and nothing new counts assets.

**F25 — `Subagent` lacks `drifted`/`is_symlink`** (`domain.rs:95-110`) —
the only asset struct without them; its `link_state` derivation differs from
the other seven sites. Accidental asymmetry or unwritten rule; needs a ruling.

**F26 — `upsert_asset` re-parenting: RULED A BUG, 2026-08-14. FIXED the same
evening** (4a8a248): when the existing row's canonical path lies outside
every project root, the row keeps its root_id — a project walk that reaches
such a path has followed a symlink, and a link is not ownership. The probe
flipped from documenting the defect to guarding the fix (red pasted:
root_id 2≠1; then green), with a companion pinning that genuine nested
project assets still resolve to the deepest root. Real-store accounting on
a live-DB copy: 351 assets, every per-root count identical before and after
a full rescan — no stolen rows existed on this machine, and the fixed walk
steals nothing. Original mechanism, proven by `tests/reparenting_probe_tests.rs`
against real behaviour: the project walk canonicalizes a symlinked asset's
path (`scanner.rs::canonicalize_asset_path` resolves symlinks), so the upsert
arrives with the store's canonical path; `abs_path` dedup finds the existing
store row (`preferences.rs:1052-1057`); `resolve_deepest_root` cannot match a
store path to any project root and falls back to the passed project root id
(`preferences.rs:1045-1050`); the existing-row UPDATE then **moves `root_id`
to the project while `scope` is not in its column list**
(`preferences.rs:1068-1071`). Result: one row, root stolen last-walk-wins,
`scope='global'` frozen under a project root — the store's count silently
loses the asset and the project gains it in its *global* bucket. This is the
mechanism behind shipped count disagreements of the 121-vs-329 class. Intent
witnesses all point the other way: the walk's own comment defends against
exactly this re-parenting (`scanner.rs:1298-1304`), the v2 migration purged
the mirror-image incoherence, and the deepest-real-location doctrine
(`scanner.rs:830-843`) puts the row with the store. Fix belongs in
`upsert_asset`: when the existing row's canonical path lies outside every
project root, keep the existing `root_id`. The probe test asserts the
defective behaviour on purpose and must flip into the fix's red/green pair.

**F29 — Mixed-theme render on OS appearance change (running release build).**
Observed 2026-08-14 while capturing item-6 evidence: with `theme=auto`, an OS
dark→light flip left the running app (release bundle, pid 68229) in a mixed
state six seconds later — titlebar, sidebar, and inspector light; the content
column's ground and the selected row still dark. Six seconds is 30× the app's
200ms colour transition, so this is unlikely to be a transient paint frame.
Not the F11 ramp defect (that would be light values in dark; this is the
inverse) and not reproduced from the current tree. Screenshot retained in the
run report. Needs its own diagnosis: candidates include a `.dark`-scoped
subtree that misses the toggle, or a surface reading the OS scheme directly
instead of the resolved `darkMode` state.

**F30 — Link map edge labels can collide near a shared source anchor.**
Observed in the running build (2026-08-14 screenshots, dark, 1280 and 860):
several long edges leaving one store node place their "N symlink(s)" labels
at curve midpoints, and two labels overlap where the curves run close.
Legible at 1280, tight at 860. Labels are positioned from endpoints only —
the same determinism rule that keeps the map from reshuffling — so any fix
is deliberate label layout, not jitter. Polish task; the data is right.

**F31 — `test_write_transactional_validation_failure_rollback` is
load-flaky.** Failed once ("Expected ValidationFailed error" — a different
`TransactionError` variant came back) while three gate processes ran in
parallel, then passed 3/3 in isolation and in the full serial suite, twice.
`transactional.rs` is untouched since the initial commit. Suggests
`write_transactional` can surface a non-validation error under filesystem
contention; worth a look at its error taxonomy before anyone trusts a red
from a busy machine.

**F32 — HEAD did not compile from a fresh clone between 12:02 and ~20:45
on 2026-08-14. FIXED** (recorded so the class is remembered, not the
instance): commit 4dcccfc referenced `dev_icon.rs` and, at compile time,
`include_bytes!("../icons/dev-Assets.car")` while both stayed untracked in
the shared working tree — every clone since failed `cargo build`. Traced by
a concurrent session (`git log -S "pub mod dev_icon"`), surfaced to the
user, and landed properly as b5ab6e4 with an explicit tracked-vs-generated
decision. The class: in a shared checkout, a commit can silently depend on
a neighbour's uncommitted files, and `cargo test` run locally will never
notice. The same day also produced e394bf5 (swept an in-flight function)
and ac54d57 (swept a staged 70-file set; reset within the minute, recommitted
clean as d6e5dd4). Only `git commit -- <paths>` is safe here, and a red gate
is not trustworthy without checking mtimes of what it read.

**F33 — `get_inventory` is a sync command that runs a full scan on the main
thread.** `#[tauri::command] fn get_inventory` (lib.rs) calls `run_scan`,
the same shape that froze the webview for a measured 11.2 seconds in
`get_mcp_processes` until 93e2b90 made that command `(async)`. Every sync
command runs on the main thread in Tauri 2; any that touch the filesystem
inherit the hazard. `link_graph` had the shape and was fixed the same day;
`get_inventory` predates every current session and is load-bearing at boot,
so it is recorded rather than flipped in passing — flipping it changes
which thread a boot-critical path runs on and deserves its own red/green.
Lead credit: the MCP session, 2026-08-15.

**F34 — Warning banners explain faults in two places; Needs Review should be
the only one. RECOMMENDED, deliberately not built (2026-08-15).** Today a
diagnostic gets a DisclosureBanner body in whichever pane noticed it *and*
a ReviewInspector body in Needs Review — two anatomies for one fault, and
neither authoritative. The proposal (Karthik's, this session): banners keep
their summary line and gain an action that navigates to Needs Review with
the exact issue selected and the inspector open; the accordion body goes
away. Doctrine agrees — the rail already frames Needs Review as "what is
wrong with them" — and App already holds `reviewKind`, `reviewPlace`,
`selectedIssue` and `inspectorOpen`, so the navigation itself is a helper,
not new plumbing.

Not built because the prerequisite is a model change, not a UI move:
`ReviewIssue` is per-asset (`reviewIssues.ts:27-51`) and
`deriveReviewIssues` reads only `Inventory`, while three of the four banner
payloads have no asset to key on — RepoPane's scan warnings are walk events
(`project_scans.parse_warnings`), ProfilePane's undeclared MCP servers are
processes outside `Inventory` entirely, and the link map's graph warnings
are Rust-side strings, one of which reports that the asset row itself is
gone. Each needs a new `IssueKind` and its own derivation before it can be
selected.

Three consequences to accept first: the rail badge inflates (scan warnings
alone move 91 upward — arguably more honest, but the number changes
meaning); `.claude/rules/known-debt.md` (the DisclosureBanner rule) currently *mandates* DisclosureBanner for
non-blocking diagnostics, so this is a governance amendment (see F6, which
notes the rule has no detector); and DisclosureBanner's accordion becomes
dead weight, reducing it to a one-line notice with an action across
ProfilePane and RepoPane.

**One banner must not move**: the link map's "Per-asset project links have
not been recorded yet" is an empty-state explainer, not a fault — sending
someone to Needs Review to find nothing is worse than the accordion.

Suggested order if taken up: grow the review model to hold non-asset faults
(load-bearing, independently testable) → navigate-to-issue helper → flip
banners one pane at a time → amend `.claude/rules/known-debt.md` and DESIGN.md → simplify
DisclosureBanner last. Sequencing note: `NeedsReviewPane.tsx` was claimed
by a concurrent session on 2026-08-15.

**F35 — Local-scoped rows lose their engine and mark; the inspector shows
both. PRE-EXISTING, not fixed here.** `ProfilePane.tsx:208,228,244,259` and
`RepoPane.tsx:192,214,231,247` each build a row's `engine` field from
`scope?.Global?.agent || scope?.Project?.agent` — a two-branch chain that
predates `Scope::Local`. `AssetDetail.tsx:140` instead calls the Local-aware
`scopeAgent(asset.scope as Scope)` (`src/utils/scopeAccess.ts:30-36`), which
also checks `"Local" in scope`. Divergence: for a `Scope::Local { agent, root
}` asset, the row-construction chain finds neither `Global` nor `Project` and
falls back to `null`, so the table row reads "Any agent" with no brand mark;
opening that same row's inspector calls `scopeAgent`, which resolves the
`Local` branch and shows the real engine with its mark. This predates the
brand-mark work: `scopeAccess.ts`'s own header (lines 1-11) records that
adding `Scope::Local` "broke all of them silently" across five files because
it matches neither `Global` nor `Project` — the row-construction sites in
ProfilePane and RepoPane were never updated to route through it. The
brand-mark feature did not introduce the gap; it made the divergence visible
as a missing mark where before it was only a missing engine label. Reproduce:
find or create a Local-scoped asset (`Scope::Local`, private to one repo
directory rather than `Project`-shared or machine-wide `Global`), locate its
row in ProfilePane or RepoPane — it reads "Any agent" with no brand mark —
then open its inspector and see the real engine with its mark. Not fixed
here: out of scope for the brand-icons feature, and row construction in both
panes has its own tests.

## Discovery favicons

**F36 — Discovery icons are a one-time fetch with no refresh path.**
`src/assets/discovery/*.png` (29 files) and `src/data/discoveryIcons.ts` were
populated by hand on 2026-08-16 via curl against Google's favicon service,
GitHub's avatar endpoint, and a few sites' own icon routes — matching
`brands.ts`'s "nothing fetched at runtime" rule. But `brands.ts` vendors a
small, slow-changing set of coding-agent logos; Discovery's 34 entries are
unaffiliated community sites whose favicons can change at any time, and there
is no script, no re-fetch command, and no "icons checked as of" marker
analogous to `CATALOGUE_CHECKED` (`directories.ts:15`) to say when the images
might be stale. Not fixed here: needs a decision on whether staleness matters
enough to warrant a periodic manual refresh (like the catalogue itself) or a
small fetch script committed to the repo.

**F37 — Adding a Discovery entry does not get an icon by default.**
`DiscoveryPane.tsx` falls back to the plain monogram whenever
`DISCOVERY_ICONS[dir.mark]` has no match, which is correct behaviour, but the
process that produces `src/assets/discovery/<mark>.png` for an entry was
manual: fetch a candidate (GitHub avatar for `github.com/<owner>/<repo>`
entries, else the domain's favicon via Google's s2 service or the site's own
`/favicon.ico` / `apple-touch-icon.png` / framework-specific icon route),
reject Google's generic placeholder (detected by duplicate SHA-256 hash
across unrelated domains), and reject any icon whose artwork has no backdrop
of its own (verified by rendering against both `--page: #ffffff` and
`--page: #000000`, `tokens.css:5,143`). None of this is captured as a
repeatable script; a future directory addition needs the same investigation
repeated by hand or it silently ships with just a monogram.

**F38 — Five entries keep the monogram despite having *some* real
favicon.** `io` (agentskills.io), `am` (agents.md) and `mm` (mcpmarket.com)
have real favicons that are pure black linework with no backdrop — invisible
against `--page: #000000` in dark mode, confirmed by rendering both themes.
`sd` (skillsdirectory.com) is a near-white pattern, weak in both themes. `re`
(registry.modelcontextprotocol.io) has no favicon at all — `/favicon.ico`
returns a JSON API error body, not an image. A future revisit could
hand-author small monochrome-safe marks for these, the way
`src/assets/brand/generic.svg` is a hand-made fallback in the brands system,
rather than leaving plain text.

**F39 — `cursor.com` and `cursor.directory` render near-identically.** `cu`
and `cd` both show a dark rounded-square "cube" mark, differing only by
which face is filled light vs dark (`src/assets/discovery/cu.png`,
`.../cd.png`) — cursor.directory appears to deliberately echo Cursor's own
icon style. At 26px in the row the two are easy to mistake for each other;
the row text still disambiguates them, but part of the point of adding icons
was faster visual recognition, and this pair undercuts that for these two
rows specifically.

**F40 — Two entries intentionally share one icon.** `an`
(anthropics/skills) and `pc` (anthropics/claude-plugins-community) both
render the Anthropic org's GitHub avatar — same source image, correct since
both repos share the `anthropics` owner. Noted so it isn't mistaken for a
fetch bug later; those two rows are distinguished by name text only, same as
before this feature.

**F41 — No test asserts the icon/monogram branch.**
`src/__tests__/discovery_pane.test.tsx` passed unchanged by this feature —
nothing in the suite renders a `Directory` with a mark present in
`DISCOVERY_ICONS` and asserts an `<img>` appears, or a mark absent from it
and asserts the monogram span appears. A regression (a deleted asset file, a
broken `import.meta.glob` pattern in `discoveryIcons.ts`) would not fail any
gate.

**F42 — Four Discovery icons are real people's photos, baked into the
shipped binary. DECIDED, not a defect (2026-08-16).** `mp.png`, `ar.png`,
`pj.png`, `s5.png` are the GitHub avatar photos of mattpocock, alirezarezvani,
PatrickJS and sanjeed5 — the maintainers behind four individual (non-org)
Discovery entries. Karthik's explicit call this session: use the real avatar,
matching how org-owned entries show their real logo, rather than a monogram.
Recorded because it differs from a live-loaded avatar in a web app in one
way — once compiled into the app binary and distributed, it stays frozen even
if that person changes or deletes their photo, and there is no refresh path
(see F36). Revisit only if that becomes a live concern; not treated as a
defect today.

## Agent detection: scan cost and modelling gaps

**F43 — Scan cost after the agent-detection expansion: no measurable
regression.** The walk gained roughly thirteen new global/project roots
across eight new `AgentConfig` rows (`src-tauri/src/agents.rs:58-184`,
Trae/OpenCode/Amp/Zed/Roo Code/Kilo Code/Cline plus Kiro). Measured on
Karthik's machine (macOS 26.5.2, arm64, 14 logical cores) by building two
detached `git worktree` checkouts — `f2cb533` (this work's branch point,
"before") and `ed1ee22` (current `redesign/mono-tight` HEAD at measurement
time, "after") — and timing `DirectoryScanner::scan(Path::new(""))` (the same
global-scan call shape `lib.rs`'s `run_scan` uses) against the operator's
real `$HOME`, `cargo test --release`, 5 runs each after a warm build:
before 179/186/141/135/125 ms (mean 153.2 ms), after 178/175/129/134/148 ms
(mean 152.8 ms) — flat, well inside noise, nowhere near the plan's ~20%
threshold. `--test scanner_tests` wall time (the brief's fallback proxy, not
a real-directory scan) moved from 2.90–2.98 s (38 tests) to 2.98–3.00 s (39
tests, one new test added by this work) — also flat. Both signals agree: on
this machine most of the newly added roots don't exist, so the walk pays a
cheap missing-directory stat per root, not a full traversal. This is a
single-machine, single-point-in-time measurement on one real home directory,
not a synthetic worst case with every new agent's directories populated —
recorded as a measurement, not a guarantee for every install.

**F44 — Aider is not modelled. DECIDED, not a defect.** Aider has no config
*directory* to inventory — one `.aider.conf.yml` about runtime behaviour
(model choice, edit format, auto-commit), plus arbitrarily-named files the
user points at with `--read`/`--file` on the command line. Nothing
category-shaped (skills/rules/subagents) for an `AgentConfig` row
(`src-tauri/src/agents.rs:20-34`) to hold.

**F45 — Goose is not modelled. DECIDED, not a defect.** Goose's config is a
flat `~/.config/goose/config.yaml`, and its per-project file,
`.goosehints`, is walked hierarchically N levels up the directory tree the
way `.editorconfig` is — not read from one fixed project root. Hanger's
`AgentConfig` shape is one global root plus one project root
(`global_roots`/`project_roots`, `agents.rs:24-26`); there is no slot for a
file resolved by upward directory search.

**F46 — Amp's five-tier rules resolution is not modelled. DECIDED, not a
defect.** Amp resolves rules across five tiers (cwd-and-parents, subtree,
system-wide, user-config, home). Amp's `AgentConfig` row detects it only via
the shared `.agents/` convention (`reads_agents_dir: true`, `rules: None`,
`agents.rs:122-132`) — a *reach* edge, not ownership of any rules tier. The
five-tier resolution itself has no representation.

**F47 — Windsurf/Devin's machine-wide system tier is not modelled. DECIDED,
not a defect.** Devin Desktop (formerly Windsurf) has a
machine-wide rules directory, `/Library/Application Support/Devin/rules/`,
that applies across every user and project on the machine. `Scope` has only
`Global` (home-relative) and `Project` (repo-relative) variants
(`src-tauri/src/domain.rs:4-11`); Devin Desktop itself is modelled only as an
MCP host, not an `AgentConfig` row, with sources at `.config/devin/config.json`
(Global tier) and `.devin/config.json` / `.devin/mcp_config.json` (Project
tier) (`src-tauri/src/mcp/registry.rs:148-150`). Neither tier reaches a
machine-wide directory outside any one user's home.

**F48 — Roo Code's Custom Modes are not modelled as subagents. DECIDED, not
a defect.** Roo Code's own docs describe Custom Modes as behavioural
specialisations of the one agent, not independent delegates — unlike Claude
Code's `.claude/agents/` or Codex's `.codex/agents/`, which spawn separate
subagent processes. Roo Code's `AgentConfig` row accordingly ships
`subagents: None` (`agents.rs:146-158`), matching Kilo Code and Cline, its
siblings in the same family — Custom Modes are not surfaced as a subagent
category anywhere in the product. Recorded with that caveat here so a future
change that *does* add a Custom Modes surface knows going in that they are
not peers of a true subagent, per Roo Code's own documentation.

## Reach column (2026-08-17)

**F49 — two `ink: true` brand marks do not read as logos at 16px.** OpenCode
renders as a solid dark rectangular frame and Zed as a scribbled outline; at
tile size neither is recognisable as a logo, and beside full-colour neighbours
they read as missing-glyph boxes. Karthik's first reading of the row was that
they were tofu.

Cause is the artwork, not a rendering failure. Both are `ink: true` in
`src/data/brands.ts`, so they draw in `currentColor` — near-black on the light
page. `opencode.svg` is `<path d="M16 6H8v12h8V6zm4 16H4V2h16v20z"/>` with
`fill-rule="evenodd"`: two rectangles, the inner one a hole, so the mark *is* a
rectangular frame. `zed.svg` is `fill="currentColor"` line art whose strokes
collapse at 12px.

Proven independent of the overflow defect fixed the same day: the identical two
glyphs appear in the sidebar's Scope chip, where nothing overlaps anything.
Eleven of the nineteen brands carry `ink: true`, so this is not limited to
these two — it surfaces as each such engine is installed. Karthik's ruling
2026-08-17: record, fix separately. Not a licensing question; the marks are
unmodified from source per `src/assets/brand/SOURCES.md`.

**F50 — the Reach cap can hide an engine that does reach the asset.** The
column draws at most three marks plus an ellipsis (`EngineReachTiles.tsx`),
ordered reached-first. When more than three engines reach one asset, the fourth
onwards sit behind the chip. Observed immediately on the machine it was built
against: `wayfinder` is reached by Claude Code, Codex, Gemini **and Zed**, and
Zed is behind the chip.

Not silent — the chip's label names every engine it stands in for, and the
inspector lists all of them with verdicts. Recorded because the column
under-reports readers by design, and because the fix is one constant:
`SHOWN_WHEN_CAPPED = 4` measures 96px against a 100px cell and still fits. Left
at three because Karthik asked for "1-3 icons and then some sorta of ellipsis"
before the fourth reader was known about.

## Transactional writes (2026-08-17)

**F51 — `cargo test` fails intermittently, and the cause is a relative path in
production code.** Observed 2026-08-17 on a tree with no Rust file modified:
four full `cargo test` runs went green, red, red, green — 2 of 4 failing on
`transactional::tests::test_write_transactional_validation_failure_rollback`
with `Expected ValidationFailed error` (`transactional.rs:143`). `cargo test
--lib` passed 11 of 11, warm and cold, so it only surfaces in the full run.

Two defects, one of them in production code:

1. **`write_transactional` writes backups to a CWD-relative path.**
   `transactional.rs:51` is `Path::new(".hanger/backups")`, resolved against the
   process working directory rather than the target file's directory or the
   app's data dir. A Tauri app's CWD is not something the caller controls, so
   the safety backup lands somewhere unpredictable — and running the suite
   leaves a stray `src-tauri/.hanger/` behind.
2. **Two tests share that one hardcoded directory and one deletes it.**
   `test_write_transactional_backup_created` ends with
   `fs::remove_dir_all(backups_dir)`, while
   `test_write_transactional_validation_failure_rollback` calls
   `write_transactional` on an existing file, which `create_dir_all`s the same
   directory and then copies into it. Cargo runs both in parallel threads; when
   the cleanup lands between the create and the copy, the copy fails, the
   function returns `BackupFailed`, and the test's `_ => panic!("Expected
   ValidationFailed error")` fires. Timing-dependent, hence intermittent.

Not fixed here: found while gating an unrelated frontend change (the Reach
column cap), and `transactional.rs` is production code that needs its own
red/green cycle rather than a fix smuggled into a UI commit. Whoever takes it
should fix (1) — the path — because fixing only the test isolation leaves
backups still going to an arbitrary directory.

## Mechanism / state vocabulary (recorded earlier, unchanged)

**F27 — `Mechanism::Copy` is unreachable in production** and the watcher
would silently skip it (`watcher.rs:75,130`); the decode fallback
`_ => TrackedCopy` (`preferences.rs:1146-1148`) absorbs unknown strings.
Left untouched by ruling 2026-08-14; the watcher gap is the actionable part.

**F28 — `LinkState::Broken` carries two meanings**: frontmatter parse failure
(scanner, asset concern) vs dangling destination (`resolve_state`, link
concern). UI already separates them ("Won't parse" / "Broken links"). No
rename; code touching these keeps them apart.

## Rule 2 cannot see an `npx` server (2026-08-19)

**F52 — a launch spelled `npx` never matches its own running process, so
`cached_probe`'s live check permits a spawn it should decline.**

Rule 2 — never auto-probe a server that is already running — rests entirely on
`mcp::observe::launch_is_running`, which asks `matches_launch` whether any
process on the machine is this launch. `matches_launch` requires every declared
part to appear in the process's command line, and is deliberately strict: a
subset match would let `node` alone claim every Node server on the machine,
which is the failure it exists to avoid (`observe.rs`, its doc comment).

`npx` re-executes itself as `npm exec`. The declaration and the process
therefore share no text at all. Measured against this machine's live process
table on 2026-08-19 — **six distinct `npx` specs, 30 running processes between
them**, every one reading as not running:

```
running="npm exec @modelcontextprotocol/server-memory@2026.1.26"
declared=npx @modelcontextprotocol/server-memory@2026.1.26          matched=false
running="npm exec chrome-devtools-mcp@latest"
declared=npx chrome-devtools-mcp@latest                             matched=false
running="npm exec @modelcontextprotocol/server-github@2025.4.8"
declared=npx @modelcontextprotocol/server-github@2025.4.8           matched=false
running="npm exec @modelcontextprotocol/server-sequential-thinking@2025.12.18"
declared=npx @modelcontextprotocol/server-sequential-thinking@2025.12.18  matched=false
running="npm exec @playwright/mcp@0.0.69"
declared=npx @playwright/mcp@0.0.69                                 matched=false
running="npm exec @upstash/context7-mcp@2.1.4"
declared=npx @upstash/context7-mcp@2.1.4                            matched=false
```

**Consequence.** Opening the panel for an `npx`-declared server that a host
already has running will start a second copy of it. For most stdio servers that
is harmless — each host spawns its own private child and six concurrent copies
is routine (`freshness.rs`, module docs). It is not harmless for a server that
tolerates exactly one instance, which is the entire reason Rule 2 exists.

**What IS fixed, and the qualifier that matters.** The sibling defect — a
launch carrying a credential failing to match because the process line had been
redacted — was closed the same day: `launch_is_running` compares against raw
argv inside `observe`, so a directly-declared `telegram-mcp --bot-token <token>`
now matches itself.

**The two blind spots compose, and this one wins.** A Telegram MCP declared the
ordinary way — `npx telegram-mcp --bot-token <token>` — is still not matched,
because `npx` never appears in the process line and the redaction fix is
irrelevant to that. So `anthropics/claude-code#40220` is covered only where the
server is *not* npx-declared, and npx is the dominant declaration form for Node
MCP servers: all six specs above are npx, and none of them match. Stating
"#40220 is covered" without this qualifier would be an overclaim in the
security-relevant direction, in the same document that records the defeating
condition.

**Why it is not fixed here.** Bridging `npx foo` to `npm exec foo` means either
teaching the matcher a launcher-specific rewrite table (npx, uvx, bunx, pnpm
dlx, each with its own re-exec form and versions of its own), or resolving the
declaration to the file it actually runs — `npx` lands under
`~/.npm/_npx/<hash>/node_modules/.bin/<name>`, where the hash is npm's and not
ours to reconstruct, the same wall `freshness::stat_target` stops at and
returns `None` for rather than guessing. A half-right rewrite fails in the
dangerous direction: a wrong match declines a probe that was safe, which is
merely annoying, but a rewrite that mis-parses and matches too broadly makes
`node` claim every Node server on the machine and declines everything.

**If it is taken up**, the honest fix is probably not string matching at all:
resolve the running process's own executable path (`sysinfo` exposes `exe()`,
which this module does not currently read) and compare that against the
declaration's resolved target. That answers `npx`, `uvx` and `bunx` with one
mechanism instead of three tables.

---

**F53 — the MCP strip shows two units side by side, and says so nowhere.**
Recorded 2026-08-24 from the running build at `a0e4d7d`, after Karthik looked
at the shipped surface and observed that 19 appears consistently everywhere
else.

With MCP servers selected, the Global pane's summary strip reads:

```
19  MCP servers registered · 11 host configs read
    ●  10 answered   ○  6 not yet asked   ⌁  7 can't be asked
```

`10 + 6 + 7 = 23`, against a headline of 19. **Neither figure is wrong.**

- **19** is distinct server names — the same count the category chip, the list
  header (`MCP SERVERS · 19`) and the foot (`Showing 19 of 144`) all carry, so
  it is consistent across every other surface.
- **23** is `(host, server name)` pairs. `mcp::engine_summary::McpEngineSummary`
  says so in its own doc comment: the buckets are "(host, server name) pairs,
  never a launch count and never a globally deduplicated server count." A
  server registered by two hosts is one of the 19 and two of the 23.

The plan for Phase 3 drew it this way deliberately — its Decision 7 states
"**these are two units and the prototype draws them side by side**" and marks
the question *unruled — report*. This entry is that report, now that the
surface exists to look at.

**Why it is not a defect.** The two counts answer different questions: how many
servers are declared, and how many host-server pairs Hanger has managed to ask.
A meter that deduplicated to 19 would have to pick one host's answer per server
and discard the rest, which is the cross-host coverage the feature exists to
show.

**Why it is still worth recording.** Nothing on the surface tells a reader the
meter is measuring something else, and the two numbers sit within about 200px
of each other. The legend's words ("answered", "not yet asked") are about
asking, which hints at it, but never names the unit.

**Options, if it is taken up.** Leave it as drawn; or add a qualifier naming
the meter's unit — new user-facing copy, so it needs a naming brief and
Karthik's sign-off under `ui-copy.md`; or make the headline the pair count,
which is worse, because it would then disagree with the chip above it and the
list below it. Karthik's own reading on 2026-08-24 was that 19 reads
consistently; no change was made.

## TCC denial classification (2026-08-26)

**F54 — TCC does not deny `stat(2)`, and one of this branch's stated
motivations was wrong.** Measured on this machine on 2026-08-26 against
`~/Library/Safari`, which is TCC-protected for a process without Full Disk
Access:

```
~/Library/Safari                      stat OK     listdir EPERM (errno 1)   exists() -> True
~/Library/Safari/Bookmarks.plist      stat OK                               exists() -> True
~/Library/Safari/definitely-not-here  stat ENOENT (errno 2)                 exists() -> False
```

TCC gates directory *contents* — `readdir`, `open` — not metadata. `stat`
succeeds on a blocked directory exactly as it would on an unblocked one, and
`Path::exists()` is built on `stat`, so it returns true for both.

The plan this branch executed, `docs/superpowers/plans/2026-08-26-tcc-denial-classification.md`,
asserted in its Background (line 20) that `Path::exists()` "collapses blocked
into absent — a blocked Cline reads as 'not installed'". The fuller wording —
"a blocked `~/Documents/Cline` reads as 'Cline is not installed'" — belongs
to lines 308–309 and 494, not to line 20; the plan file is gitignored and
local-only, so this quotation cannot be checked against it, which is exactly
why it should not overstate what line 20 says. **That is false for TCC**
regardless of which wording is read. It is true only for a mode-bit (EACCES) denial — a `chmod 000`
parent directory — which does deny `stat`. The two error kinds this branch
exists to distinguish behave differently at the exact call the plan's
motivating example rests on.

**Consequences that follow, not just the wrong sentence:**

- `probe_path` (`src-tauri/src/scanner.rs`) can never return
  `Blocked(Denial::MacosBlocked)` in practice. It calls `stat` (via
  `Path::exists`/`symlink_metadata`), which TCC does not deny. Tasks 3 and 4
  of the plan — the ones that added `Denial::MacosBlocked` and its
  classification — catch EACCES only; no code path exercised by those tasks
  can produce the errno they were written to distinguish.
- TCC denials on engine roots are still caught, just not by `probe_path`: the
  two global walkers (skills, subagents) and the project walk all reach
  `readdir`/`open` directly, and those calls are where TCC actually acts.
- The good consequence: because `exists()` reads true for a blocked root, a
  linked repo inside a blocked `~/Documents` is not silently discarded as
  absent. The walk proceeds, fails at `readdir`, and is classified into the
  TCC panel the way a live denial should be.
- **Limit on this measurement.** It was taken against a path gated by Full
  Disk Access (`kTCCServiceSystemPolicyAllFiles`), not against the
  Documents-folder grant specifically
  (`kTCCServiceSystemPolicyDocumentsFolder`), which is the one `~/Documents`
  itself sits behind. The enforcement mechanism is the same TCC file-access
  layer, but the Documents case has not been separately measured on this
  machine.

**Why it is not being fixed now.** The plan's own tasks (3, 4, and the walker
classification) are already correct for the errno that actually reaches them
— `probe_path` was written to classify `Blocked`, and EACCES is the only
input any test, real or synthetic, can produce for it (no test can manufacture
a real EPERM; only macOS's tccd can). Nothing in the shipped code is wrong.
What is wrong is the stated reason for building it, and the fix for that is
this correction, not a code change. Re-deriving the true motivation — that
`probe_path`'s `Blocked` arm exists for defence in depth against a
mode-bit-denied global root, not for the TCC case the plan led with — belongs
in a future pass over the plan's own prose, not in this branch.

---

**F55 — the TCC panel recommended Full Disk Access, which Hanger does not
want. FIXED 2026-08-27.** `src/components/RepoPane.tsx` around line 465,
inside the TCC denial panel, read:

> To proceed, grant Hanger permission to access this folder. Open **System
> Settings → Privacy & Security → Files & Folders** (or Full Disk Access),
> check **Hanger**, and then retry the scan.

Full Disk Access grants an app everything under TCC's file-access umbrella —
Mail, Safari history, other apps' containers, even the TCC database itself.
Hanger needs none of it: every path it reads is either unprotected
(`~/.claude`, `~/.config`, `~/Library/Application Support/<host>`) or covered
by the narrower Files & Folders per-folder grant the copy already named
first. For a product whose pitch is that it only reads the harness, offering
Full Disk Access as an equal alternative asked for far more than the job
needed.

That was the smaller problem. The Files & Folders instruction itself was
impossible to follow: that pane lists an app only after the app has
triggered a TCC prompt, and has no "+" to add one that has not. Hanger never
triggers one — every folder it reads arrives through the picker's open-panel
selection, which macOS treats as user intent and grants via `com.apple.macl`
(WWDC 2019 Session 701), a mechanism the TCC database, and therefore that
pane, cannot see. Confirmed from screenshots of both the Files & Folders and
the Full Disk Access panes on 2026-08-27: Hanger appears in neither. The copy
was sending a denied user to a settings screen where the fix it described
does not exist.

**Why this was fixed.** Karthik reviewed the finding on 2026-08-26 and chose
to leave the copy as-is for the moment, to revisit later — at that point the
finding read as over-asking, not as broken. Seeing the screenshots above
changed that: the instruction was not just asking for more than necessary,
it was asking for something the user could not do. He approved the rewrite
on 2026-08-27. `b399630` ("fix(ui): offer the folder picker, not an
impossible Settings trip") replaced the panel's copy with:

> macOS is blocking Hanger from reading this folder. Choose it again to
> restore access: macOS counts picking a folder as permission to read it.

and a `Choose Folder Again` button that re-invokes the picker. No
"System Settings" or "Full Disk Access" text remains in the panel. The
remedy works because an open-panel selection is Apple's "User Intent"
mechanism and writes `com.apple.macl`, which the kernel honours independently
of TCC — the same mechanism that made Hanger invisible to both settings
panes in the first place. Left in the record rather than deleted: the
reasoning above is worth keeping even though the copy it was written against
is gone.

---

**F56 — two `exists()` sites carry the same stat/readdir collapse as F54,
deliberately left.** `src-tauri/src/scanner.rs:1152` (`skills_path.exists()`)
and `:1286` (`subagents_path.exists()`): if the skills or subagents root
*itself* is unreadable, `exists()` reads true or false purely off `stat`, the
walker is constructed (or skipped) on that answer alone, and the new
classifier downstream of `readdir` never sees anything either way. The same
family shows up at `:1139`, where a failed `fs::read_dir(g_path_buf)` on the
engine's own global root sets `global_has_skips = true` with no
classification at all — a plain skip, not a denial.

Per F54, TCC exposure here is nil: `stat` succeeds under TCC regardless, and
none of `~/.claude/skills`, `~/.claude/agents`, or the equivalent per-engine
paths sit behind a TCC-protected location in the first place. Mode-bit
(EACCES) exposure is real — a `chmod 000` on `~/.claude/skills` itself would
hit exactly this gap — but low value: it requires the user to have broken
their own global config directory's permissions, not an OS policy acting
without their input.

This branch's own test fixtures
(`blocked_global_skills_walker_yields_denial_not_silence`,
`blocked_global_subagents_walker_yields_denial_not_silence`) block a
*subdirectory* of `skills/`/`agents/` (`.claude/skills/blocked`,
`.claude/agents/blocked`), never the root itself, so the suite cannot see
this gap — it was never trying to.

**Why it is not being fixed now.** Reproduction: `chmod 000` the skills root
itself (`~/.claude/skills`, not a child of it) and rescan — the walker is
silently never built, no warning appears, and the difference from "no
skills/ directory at all" is invisible. Left as-is; the fix is a small
extension of the same classification this branch already added to the
walkers' `Err` arms, applied one level higher, to the `exists()` check itself.

## `com.apple.macl` cannot be revoked, so the denial panel is rarer than the feature assumes

Recorded 2026-08-27, from a live attempt to photograph the TCC panel on a
real build.

Selecting a folder in an open panel makes macOS infer consent and stamp
`com.apple.macl` on that folder (Apple's "User Intent", WWDC 2019 Session
701). The grant is held by the kernel's Sandbox.kext rather than the TCC
database. Two consequences already recorded above; this entry is the third,
and it is the one that changes how often any of this is seen.

**The grant cannot be taken back.** Measured on this machine:

```
$ xattr -d com.apple.macl ~/Documents/gemini-superpowers-antigravity
$ xattr ~/Documents/gemini-superpowers-antigravity
com.apple.macl
com.apple.provenance
```

`xattr -d` returns success and removes nothing. There is no error to read.
System Settings cannot revoke it either — Privacy & Security reads TCC.db and
`macl` is not in TCC.db, which is the same reason Hanger appears in neither
the Files & Folders nor the Full Disk Access list. `tccutil reset` does not
reach it for the same reason.

**So the denied state is hard to arrive at.** Once a user has picked a folder,
Hanger keeps access to it for as long as that folder exists. A denial needs
the *item* to change, not the permission: a repository deleted and re-cloned,
restored from a backup, replaced by a sync tool, or checked out fresh at the
same path — each gives a new inode carrying no grant. A user who links a
folder and leaves it alone will never see the panel.

**Why this is recorded rather than acted on.** Nothing here is wrong. The
classification is still correct, the panel still says the true thing, and the
`Choose Folder Again` remedy is still the only one that works — more so, given
System Settings genuinely cannot help. What changes is expected frequency: this
is a rare-path feature, and it should be weighed as one when deciding how much
further work it earns.

**It also blocked its own verification.** The panel has never been rendered in
a real build. It could not be photographed on this machine, because producing a
denial requires removing a grant that cannot be removed, and the alternative —
replacing a real repository to force a fresh inode — was not something to do to
a user's working tree. Reaching it needs a second user account or a fresh VM
where Hanger holds no grants at all. The happy-dom tests prove the routing and
the handler wiring; they lay nothing out, and no screenshot exists.

---

**F57 — an engine-root denial repeats once per linked repository, not once
per machine.** `get_global_agents_with_denials()` (`src-tauri/src/scanner.rs:495`)
is called from inside `DirectoryScanner::scan` (`scanner.rs:977`), which
`run_scan`'s `for dir in dirs` loop (`src-tauri/src/lib.rs:809`) invokes once
per linked directory. Each call folds its own denials straight into that
call's `parse_warnings`, and the `!parse_warnings.contains(&w)` guard around
each push (`scanner.rs:1183`, `:1314`) only de-duplicates within that one
list. Nothing de-duplicates across `project_scans`: `dedupe_combined`
(`lib.rs:760`) retains skills, agents, tools, rules and subagents by key but
never touches `project_scans` or the warnings inside it.

So a user with N linked repositories and one genuinely blocked engine root
(a `chmod`-mangled `~/.claude/skills`, say) sees the same "Cline may be
installed — …" line (format string at `scanner.rs:547`) once in each of the
N panes, not once for the machine.

**Why it is not being fixed now.** It is bounded, not a flood — one line per
linked repo, not an unbounded or growing count. It does not reach the TCC
panel: the format leads with the engine name, not "macOS blocked access to",
by design (see F54 and the "Ruling E" comments this branch's later cleanup
turned into stated reasons, `scanner.rs:1168`, `:1298`), so RepoPane.tsx's
`startsWith` routing never picks it up. And per F54, an OS-policy TCC denial
essentially never reaches this path at all — TCC gates `readdir`/`open`, not
`stat`, so in practice seeing this repeated line needs a user to have
`chmod`-mangled their own engine root, not macOS acting on its own. This is
the same family of debt already named in `.claude/rules/known-debt.md` — a
warning from one scope leaking into a panel scoped to another — not a new
defect, so it is recorded here rather than fixed in this branch.

## Claude Code's .mcp.json ancestor walk is undocumented

2026-08-27. The MCP docs place `.mcp.json` at "the project root"; measured
behaviour is an ancestor walk. A probe server defined only in an ad-hoc
directory's `.mcp.json` resolved from a grandchild cwd with no config of its
own, and stopped resolving outside that tree. `~/.mcp.json` therefore reaches
every project under `$HOME` — which is how a `skill-retrieval` registration
sat invisible to Hanger while `claude mcp list` showed it from every repo.

The registry models this as three rows: `HomeRelative`/Global at home
(shipped), `RepoAncestors`/Project in between (Plan B), `RepoRelative`/Project
at the root (pre-existing). If Claude Code documents or changes the walk,
those rows are where the model lives.

## discover_repo has no production callers

2026-08-27. `mcp::discover::discover_repo` is called by no production code:
the project pass finds repository MCP configs through the directory-walk
sweep (`found_tools` + `parse_swept`, `scanner.rs`), not through the registry.
That is why a `.mcp.json` in a directory above a project root is invisible to
both paths — it sits inside no project root and no agent root, so no walk
reaches it.

Left in place deliberately (Karthik's ruling, 2026-08-27) rather than deleted
alongside unrelated work. Anyone reworking `mcp/` should decide whether to
remove it or route the project pass through it.

## Plugin-delivered skills are never inventoried

2026-08-27. A skill installed by a plugin marketplace has no row in the store,
on any machine. Measured: on this machine `karpathy-guidelines` exists at
`~/.claude/plugins/cache/karpathy-skills/andrej-karpathy-skills/1.0.0/skills/karpathy-guidelines`
and has zero rows, and

```
sqlite3 hanger.db "select category, count(*) from assets
  where abs_path like '%/plugins/cache/%' group by category;"   -> (empty)
sqlite3 hanger.db "select category, count(*) from assets
  where abs_path like '%/plugins/marketplaces/%' group by category;" -> tool|6
```

So MCP sees the plugin store and the asset walks do not.

**The cause is coverage, not symlinks.** The global skills walk is rooted at
`<agent global root>/skills` (`scanner.rs:1216`, `WalkBuilder::new(&skills_path)`
where `skills_path = g_path_buf.join("skills")`), and `AGENT_CONFIGS` gives
claude-code `global_roots: [".claude", ".config/claude"]` with
`skills: Some("skills")` (`agents.rs:109-117`). No engine's config names
`plugins/cache` or `plugins/marketplaces`, so no agent-root walk ever arrives
there. The six tool rows are found by MCP discovery, which uses its own
SOURCES table rather than agent roots.

`follow_links` being off is a *second*, independent barrier rather than the
cause: it blocks the natural workaround of symlinking a plugin skill into
`~/.claude/skills`. No `WalkBuilder` in `src-tauri/src/` enables it (the
comment at `scanner.rs:1779` says so), and the project walker also skips
directory entries outright. This matters because the two have different
fixes — a declared root or source for the former, a walker flag plus
cycle-safety for the latter. Distinguishing them was hanger-ai-e2's catch,
2026-08-27; the first framing of this finding named only the second cause.

**Kind asymmetry.** Subagents and rules are not affected the same way: their
identity is the *file*, so a `.md` symlinked into the plugin cache is yielded
by the walk and canonicalizes into it. A skill's identity is its *parent
directory*, which is the thing the walk will not descend.

**Why it is not being fixed now.** Making the scan reach the plugin store is a
product change — a new root or source per engine — and it would move the
per-kind counts, which the provenance work that surfaced it explicitly
forbids itself from doing. Recorded here so the next person to touch asset
discovery decides it deliberately. The consequence to know: the provenance
work's "Delivered" origin class (repo + pinned commit, read from
`known_marketplaces.json` and `installed_plugins.json`) is implemented
uniformly but can only ever fire for subagents, rules and MCP servers — never
for skills, the largest kind.

## `gh` ran with Hanger's whole environment (2026-12-01, fixed the same day)

Found while writing the outbound key test for the Agent's skill search (plan
`docs/plans/2026-12-01-agent-skill-search-and-install.md`, 5.2 and 5.6). The plan said `gh` "runs with `PATH`,
`GH_PROMPT_DISABLED` and `NO_COLOR` only". It did not: `vendor_cli::run` passed those three through
`engine_status::run::run_capture`, whose `Command` adds them with `.envs(...)` and clears nothing, so a child got the
app's environment with those three on top. A throwaway test ran `/usr/bin/env` through it with
`ANTHROPIC_API_KEY=planted-not-real` set for the test process, and the child's names included it. So when Hanger was
started from a shell that exported a provider key, every `gh` and `claude` plugin command could read it. Neither sends
its environment anywhere, and a Finder launch carries no such variable, so this was exposure to a local child, not a
request that left the machine. The Agent's own first outbound test could not fail on it (its sentinel lived in a
`MemoryStore`), which is why the dev review called it decoration.

**Fixed** (Karthik's ruling, the same day). `engine_status::run::run_capture_scrubbed` runs a child with only what
`engine_status::run::vendor_env_allows` names, the one list, plus whatever the caller passes: `PATH`, `HOME`, `USER`,
`LOGNAME`, `SHELL`, `TMPDIR`, `TERM`, `LANG`, `TZ`, the proxy variables in either case, `SSL_CERT_FILE`,
`SSL_CERT_DIR`, `NODE_EXTRA_CA_CERTS`, `CLAUDE_CONFIG_DIR`, and by prefix `GH_`, `GITHUB_` (the person's own `gh`
credentials and config), `LC_` and `XDG_`. It is an allowlist, so a provider key, `AWS_*`, an `*_TOKEN` or any name not
listed is dropped without being named. `vendor_cli::run` (every `gh` and `claude plugin` command) and the five spawns in
`mcp/switch/vendor.rs` (`claude mcp add-json` and `remove`) use it; the unscrubbed helpers are now named
`run_capture_inheriting` and `run_capture_both_inheriting`, so a caller picks that on purpose. Because Claude Code can
authenticate with `ANTHROPIC_API_KEY`, those `claude` commands now run without it: a person who signs in that way,
with the key only in the environment Hanger was started from, may see plugin and server commands refuse until they use
`claude`'s own login. That is unproven either way (no real `claude` was run). `tests/vendor_env_tests.rs` puts a
sentinel value under 14 names (the provider keys, `AWS_*`, `HF_TOKEN`, a `SECRET` name, a name no rule mentions),
has a fake `gh` record its variable names and whether the sentinel is present (a word, never the value), and asserts
absent, with the kept names and the three Hanger sets present; a second test pins the list by class, and a third fails
if a vendor file spawns with an inheriting helper.

**Follow-up, not changed.** These spawn children with the whole environment and were left as they were, because each
may need an engine's own key and has to be judged on its own:
- the engine CLI probes for `claude`, `codex` and `gemini` (`engine_status/status.rs`: `--version` and the status
  commands, through `run_capture_inheriting` and `run_capture_both_inheriting`), and the `mcp list` checks;
- the streaming `claude` run (`engine_status/stream.rs`);
- the MCP server probe (`mcp/probe.rs`, which starts a server by its own launch and sets `PATH` only);
- the editor opener (`editors.rs`, `open -a` through the opener plugin) and `diagnostics.rs`;
- the login-shell calls that ask for `PATH` or whether a key exists (`engine_status/resolve.rs`, `agent/key.rs`),
  which need the shell's environment by design;
- `mcp/switch/project.rs`, which runs `/usr/bin/env` to unset git variables.
The Agent's own MCP child is not on this list: it starts with a cleared environment (`agent/mcp_client.rs`).

**What the allowlist costs.** It drops `SSH_AUTH_SOCK` and every `GIT_*` variable. A `gh` or `git` operation that reaches a remote over SSH, or reads a `GIT_*` setting (`GIT_SSH_COMMAND`, `GIT_CONFIG_*`), will fail under it, and the failure can read as "not signed in", because Hanger maps a `gh` that refuses to that state. The skill search and `gh skill list` use HTTPS and the person's own `gh` credentials, so they are not affected, and nothing has been seen to fail. Any later install path (S2) that runs `gh` or `git` must be checked against this list before it ships, and gets `SSH_AUTH_SOCK` or a `GIT_*` name added by name, with a test, if it needs one.

## A key typed with separators passes the search's key check as short words (2026-12-01, known limit)

`host_tools::check_query` refuses a query word shaped like a key, or 20 or more characters with a digit. It checks the query word by word, and a query word is a run between spaces. A secret the person pasted into their question can still reach the query when it is cut into pieces of fewer than 20 characters with spaces, or when its own separators make each word short enough: the re-check showed `xoxb-1234-abcd`, `AKIA_...` and `a.b.c` shapes passing as separate short words, since the word rule also accepts a word's parts split on `.`, `_` and `-`. No code was changed; the ruling is to record it.

It is bounded. It needs the person to paste their own secret into their own question, and then the model to search with its pieces. A run makes at most 4 calls of 80 characters. GitHub receives the words as the person's own account, and the Ask bar's step line shows each query as it goes out, so the person sees it leave. The mitigation that remains is the one the plan names for scenario 17: the person's own words can carry something private, and Hanger does not claim to stop that.

## Eleven commits of `k97/p2b1-backend` do not compile the test tree (2026-12-01)

`f0b02108` (T2b.3) added `ttft_ms` and `worked_ms` to `AgentEvent::Finished`. The struct literal
in `src-tauri/tests/ipc_boundary_tests.rs` (`Finished { outcome, turns, tokens }`, one line, at that
commit) then misses two fields, an E0063 by construction; the fix lands only in the branch tip
`1309963c`. So `cargo test` cannot build the `ipc_boundary_tests` target at any commit from
`f0b02108` through `f4984482` (11 commits, `git log --oneline f0b02108^..f4984482`), and a
`git bisect` over the branch needs the tip's version of that file to get a build. Found by the
full gate, not by the per-target runs the work was done with. History was not rewritten; the
per-commit failure was derived from the two files at `f0b02108`, not rebuilt commit by commit.
The lesson for the next cycle: after changing a type that tests construct as a literal, grep every
`tests/*.rs` for it without a `head` and compile the whole tree (`cargo test --no-run`) before
the commit that changes it.

## A server name with a non-BMP character is missed as a call (2026-12-04, open; matters before slice 3 deletes)

`usage::names::namespace`, which `claude_mcp_servers` matches through, turns each character outside `[A-Za-z0-9_-]` in a server's name into one `_`,
as Claude Code does for the `mcp__<server>__<tool>` form. A character outside the Basic Multilingual Plane (an emoji,
say) is one `char` in Rust and two UTF-16 units in Claude Code, so Claude Code writes two `_` where Hanger expects one.
Every call to such a server then fails to match, and the server can be listed as unused in 30 days (`unused_assets`)
while it is in use. Rare, but it errs toward a false "unused", which is the direction that matters once slice 3 can
delete from that list. Found by the review of usage slice 2, Task 1; not fixed on `k97/usage-show`.

## A `skills:` preload is lost on `---` inside a frontmatter value or on bad YAML (2026-12-04, open; matters before slice 3 deletes)

`usage::names::preloaded_skills` reads a subagent's frontmatter through `names::frontmatter`, which splits the file on the string `---`, not on a line, and keeps
what lies between the first two. A value that holds `---` anywhere cuts the frontmatter short, and YAML that does not parse gives nothing. Either way the
subagent's `skills:` list is lost, so a skill it preloads is not kept off the unused list; `frontmatter_name` reads
through the same function, so the file's current `name` alias is lost too. Both err toward a false "unused". Found by the review of usage slice 2, Task 1;
not fixed on `k97/usage-show`.

## The unused list matches a skill by one stored name (2026-12-04, open; matters before slice 3 deletes)

`usage::show::unused_assets` takes a skill's stored name from the first global row with `parse_status` ok among those
at one path. The schema allows two ok rows at one path to hold different names. If the window's calls were recorded
under the name that is not picked, and the file's folder, links and current `name` do not give it either, the skill
is listed as unused while it was called. It errs toward a false "unused". Building the aliases from every ok row's
name would close it. Found by the re-review of the slice's last fix round; whether the scanner writes such a pair was
not traced.

## Usage slice 2: smaller items left open (2026-12-04, open)

Each of these errs toward "used", or is cosmetic or a test-quality gap. Recorded from the slice's review ledger, which
is not tracked. Symbols are on `k97/usage-show`.

- **Matching.** An empty alias matches any call ending in `:`; no negative test covers the `:` boundary.
  `CONNECTOR_KEY` is a typed literal. `tally` has no kind filter, and a call from an engine that does not count the
  asset's kind would be added to `total` (no engine can produce one today). A settings-file `agent` key records no
  Agent call. A server name with surrounding whitespace is counted in the unused figure but not drawn: rows group by
  the trimmed name, `server_names` holds it untrimmed. A registration key is spelled differently through a symlinked
  config (slice 3 must settle which spelling it writes). A skill with no link is canonicalised once per skill.
- **Replies.** `AssetUsage` cannot tell a blocked session folder from a missing one. `NoCallsHeld` carries no
  `preloaded` flag and no uncounted lines. `get_asset_usage` reads folders and files on an async worker before its
  Off check, and every usage command runs machine discovery and annotations on each ask; the whole command path
  measured under 120 ms over 200k calls (`usage_perf.rs`, `each_commands_whole_path_over_200k_calls`). The
  repository card's dates and its "also loads" sentence range over the four shown rows only.
- **Server tool counts.** A probe that finishes later leaves Details' tool count stale until the next ask, and Check
  again does not re-ask. `listed_tool_count`'s test does not cover its call from `asset_usage_at`. Older and not
  from this slice: the server list draws "0 tools" for an empty cached list, `mcp/probe.rs` follows no
  `nextCursor` and drops nameless tools, so "{n} listed" can be low for a server that pages.
- **Screens.** On returning to Details the previous reply shows briefly. A project registration removed by hand
  stays a loader while reaping is off. The Agents tab (shown only from a saved preference) is not filtered by
  "Unused in 30 days", and with no agents it draws "Nothing to review.". The repository card's rows carry hover and
  pointer styling though they do nothing. The Usage head is an `h3` beside spans. The Settings first-read row pads
  itself by hand, and its progress bar's accessible name repeats the visible label. The Modified row formats dates
  in en-US. A long figure on an engine row can cut the engine name, possibly to nothing, with no `title`; other
  `ListCardRow` callers with long values were not audited. The View menu's group labels render uppercase
  (`OverflowMenu.tsx`, older than this slice; the new "Show" label inherits it). In the one-row-per-registration
  view "Not shown" counts servers by name while the group head counts registrations. On the synthetic fixture one
  server read "Needs review" with two different flag figures; not investigated.
- **Tests.** The worker's announce test sleeps about 12 s. Four slice-2 assertions went red only inside a helper or
  at compile time. No test pins: that the unused filter survives a rescan answering ready again; that the card's
  row goes when a ready reply turns silent with the card open; that a sweep under 1 s sends no repeated end reply;
  the progress growth cap; that the later-read line is absent with counting off. The date-format test repeats the
  production formatter; `usageResult` is reset at the end of a test, not in `beforeEach`; the Design system
  specimen lacks a subagent and the `not_read_yet` and `no_calls_held` states; `DataSection`'s test has a brittle
  `below()` helper; `agent_run_tests.rs` has a `202e` assertion that cannot catch what it names (older). No unused-list case lists two
  kinds at once, so an All line built from one kind's engines would pass. Timing tests in `agent_run_tests` and
  `agent_runner_tests` fail now and then under load (older than this slice).
- **Docs.** The refetch sentence for usage replies in `.claude/DESIGN.md` is loosely worded, and a few of the slice's
  doc lines wrap unevenly.
- **Code shape.** A failed snapshot reads `first_read_done` as false. `worker::run` takes nine arguments.

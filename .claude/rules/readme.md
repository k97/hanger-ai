# The README

`README.md` is the front door. It orients and links out; it does not restate
what `docs/` already says. Established 2026-08-30; design in
`docs/plans/2026-08-30-readme-structure-design.md`, execution in
`docs/plans/2026-08-30-readme-structure-plan.md`.

- **The section set is fixed** and pinned by
  `src/__tests__/readme-sync.test.ts`. Adding or renaming a section means
  changing `SECTIONS` in the same commit, and saying why in the message.
- **Figures are generated, never typed.** They live between
  `<!-- hanger:<name>:start -->` and `<!-- hanger:<name>:end -->` — three
  regions today: `coverage`, `ipc` and `tests` — and come from
  `src/__tests__/readmeCounts.ts`. Regenerate with
  `~/.bun/bin/bun run src/__tests__/readmeCounts.ts`.

  Each region sits in the section answering the question it belongs to. They
  were one table headed "Asset coverage" until 2026-08-30, which read as a
  scan of somebody's laptop — the figures are what Hanger recognises on **any**
  machine, and the heading said otherwise. It also mixed capability with
  repository statistics, which are not coverage at all.

  A number typed into the prose beside a region is the defect the regions
  exist to prevent, though nothing enforces that half: the README still
  spells small figures in words ("four kinds", "four gates") and no guard can
  tell those from a stale tally. `agents.rs:48-57` records the same mistake
  being fixed once already, in the Global empty-state copy, which "listed
  three engines by hand and went stale the moment `AGENT_CONFIGS` grew past
  them".

- **A commit that adds a test file regenerates the `tests` region in that
  commit.** `readme-sync.test.ts` fails otherwise. The 0.9.2 cycle carried
  eleven `docs(readme)` commits (`git log v0.9.1..main`), three of them
  test-file counts (`99d49a24`, `91e33aff`, `5b62e0ac`), and one `--dev` blocker (`docs/reviews/2026-11-30-dev-feat-open-items.md`,
  finding 1). Run `readmeCounts.ts` before the gate, not after it goes red.
- **Entries are counted between an array literal's bounds**, so a token that
  also appears in a struct definition or an `impl` cannot inflate the number:
  `AgentConfig {` matches 12 times in an 11-entry table, `McpHost {` 18 times
  in a 16-entry one. Within those bounds the patterns are still token matches,
  and a `rustfmt` rewrap can change what they see — which is why the tally and
  the roster are parsed by different anchors and then asserted equal. Only the
  `generate_handler!` parse is structural, and it throws rather than dropping a
  line it cannot read.
- **Nothing goes in the README that a `docs/` file already carries.** Grep
  before adding. **Not enforced** — no guard can tell restatement from
  reference. The four blocks deleted on 2026-08-30 had each been duplicated
  for months with nothing going red, and one of them — a hand-typed roster of
  eleven engine names — was the highest-drift content in the file.
- **Cite a section by name, not a line range.** `invariants.md` cited
  `README.md:27-30` for the reaping rule; those lines were the platform-support
  table and the rule was at line 72. The link guard checks that a cited line
  range exists, and cannot check that it still says what you think.
- **A change that invalidates a diagram moves it in the same commit.** This
  clause is **not enforced**. No guard can read a mermaid graph and judge
  whether it still describes the code, and nothing here rasterises one — the
  diagrams' rendering is unverified until the file is seen on GitHub. It is
  prose, and recorded as prose on purpose: `verification.md` holds that a
  clause nothing can fail is decoration, and naming it beats pretending.

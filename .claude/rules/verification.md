# Verification

This file owns verification — what counts as proof that work is done. It
carries the content of `AGENTS.md` and `.agents/AGENTS.md`, archived
2026-08-16 under `docs/archive/`. Superpowers owns method — how work is
planned, tested, debugged and reviewed. Where the two disagree on whether
something has been demonstrated, this file wins; if a skill would have you
declare a phase complete on evidence this file disallows, stop and report the
conflict rather than resolving it yourself.

## Gates

`CLAUDE.md` → Verification pins the exact commands.

**Parallel tool calls share one shell, and its working directory.** A
backgrounded `cd src-tauri && cargo test` leaves a concurrent gate running from
`src-tauri/`, where no `.gitleaks.toml` allowlist exists. That reported
"leaks found: 2" against a clean tree on 2026-08-26 and was one step from being
escalated as a security finding. Run each gate in its own call with an explicit
`cd`, and re-read `pwd` before believing a gate that disagrees with the last one.
 A figure quoted from any
other invocation is not a gate result. Numeric exit criteria are run in the
dispatch that reports them; a figure copied from an earlier log is fabricated
evidence.

## What counts as evidence

Ranked; use the highest available.

1. A test that failed, then passed, with both runs committed.
2. Command output pasted verbatim, including the command and its exit code.
3. A file diff.
4. A screenshot from a running build (see `verifying-ui.md`), or GUI
   automation against the real application window with corroborating state
   evidence (database reads, file checks). Automation may *execute*
   verification; only Karthik may declare an iteration closed.

Nothing else is evidence.

## What is never evidence

- Any generated or synthesised image. Screenshots come from a real running
  build or they do not exist; if you cannot run the build, say so.
- A described UI outcome with no screenshot from a running build, regardless
  of whether backend tests pass. "Build succeeds" is not "the UI shows X".
- A test written after the implementation and passing on first run. Red
  first, or it did not verify anything. Where tasks already went code-first,
  the recovery is a planted mutation per test in a detached worktree,
  reverted by inverse edit; slice 5's pass (2026-11-28) found
  `an_unknown_field_does_not_cross` could not fail until strengthened.
  **Record each plant in the body of the commit it proves** — the mutation,
  the test that went red, the revert. A plants table copied later from
  reports not in the tree was flagged by the 2026-12-07 usage branch's
  `--dev` re-review as a description of a red, not evidence of one; the
  first review had found no record of the plants at all.
- A description of a test rather than its output; a summary asserting a
  criterion is met without the artefact; a sign-off, checkmark, or completion
  marker you produced yourself.
- Prior conversation history. Context resets between sessions; a claim that
  something was done earlier is not proof it was done.
- A control proves only the artefact it ran against: a guard validated on a
  scratch branch and re-authored on trunk is unproven. A guard, detector, or
  allowlist change is unverified until a planted violation outside its scope
  is shown to still fail — green alone proves nothing.
- **A live, green control can still assert nothing**, which is a different
  failure from the one above and was the most repeated finding of the MCP
  detector cycle. Four shapes, all found only by asking what input would make
  the check fail: a regex whose pattern could not match the code it existed to
  catch; a fixture that stopped carrying the credential it asserted absent; a
  loop that iterated an empty collection; a comment claiming two modules were
  mirrored, which no test exercised. If the answer to "what would make this
  fail?" is "nothing", it is decoration. Plant that input, watch it fail, then
  count the green.
- **An assertion of absence is decoration when its input cannot occur.** The TCC
  branch pinned its central invariant with
  `denials.iter().all(|d| !d.starts_with("macOS blocked access to"))` — three of
  them, reported in the ledger as the invariant being pinned. No test can produce
  an EPERM denial (only tccd does; `chmod` yields EACCES), so every string those
  assertions ever saw began "Permission denied:" and none could fail under any
  mutation. A reviewer reverted the guarded formatting outright and all 48 tests
  stayed green. Assert the property positively — that the string *leads with* the
  engine name — so reverting the code reddens the test.
- **A fixture built from the type, not from the producer, is that failure
  wearing a shape.** The probe answer types `error` and `cost` as independent
  optionals, so it can express four states where the backend emits three: a
  FAILED probe arrives carrying *both* an error *and* a truthy all-zero cost,
  because `tool_cost` is built unconditionally over an empty tool list. Every
  error fixture in `McpServerDetail.test.tsx` omitted `cost`, so none of them
  could exercise the bug they existed to catch — and a card shipped reading
  "0 of 0 tools carry one" for a server that never answered. Where a type
  permits states its producer never emits, narrow the type at the boundary; a
  guard repeated at five call sites is the same bug waiting for a sixth.
  A hand-written mirror of a Rust struct is the usual source, and codegen does
  not fix it — it reproduces the wide type faithfully.
- **A floor set below the real number is that failure wearing a number.**
  `brand-coverage.test.ts` carried per-source floors of 3/9/5/2 against actual
  counts of 11/16/13/2 — live, green, and able to sleep through a fourfold
  collapse in what it collected. A threshold guards only at the value it is
  set to; when the thing it counts grows, the floor moves with it or it stops
  being a control.
- **A ruling recorded is not a ruling executed.** Those floors were stale
  because a preflight ruling committed to raising them at a later task, and
  nothing red ever signalled that it had not happened. Intent in a plan or a
  ledger carries no enforcement. A decision that must survive needs a control,
  not a note.
- **Moving a symbol can disarm a guard that reads it as text.** Several guards
  here scan source for an anchor — `block(scanner, "pub const AGENT_CONFIGS")`
  — and throw when it moves file. Before relocating a const, type or function,
  grep the guards for its name. Repointing is trivial; discovering it from a
  red gate two commits later is not, and repointing it at *less* than it read
  before is how the guard quietly stops guarding.
- **A missing file is a claim about your working directory first.** A relative
  path resolves against wherever the last `cd` left the shell, not the repo
  root. This session read three such failures as a destructive clean having
  wiped the spec, plan and ledger, and reported that to Karthik before checking
  `pwd`. Nothing had been deleted. Use absolute paths, or `cd` to the root in
  the same command.
- **A live proof against the real store reads what older builds wrote.** A
  key the branch's own build writes is absent until that build has run.
  Hanger's MCP server refuses ("hasn't finished a scan") until an app that
  writes `last_scan_completed_ms` has finished one scan; the first Gate G2
  run on 2026-11-27 was spent on that refusal. Before a live proof, run the
  branch's dev app through one scan and read the key from the store.
- **A mock that passes says nothing about the provider.** The provider mocks
  speak the wire as the author remembered it. Seven keyed Gemini runs found
  what they could not: a listed model that answers 404, the newest model
  answering 503 or not at all, and a failure that reached the person as a bare
  `provider_error` (`1922afc8`, `743c27af`, `6bf8f2c1`; `docs/TODO.md` T49).
  A model pick, timeout or retry is unproven until one keyed run per
  provider; name the providers with none. T49 still lists Anthropic and
  OpenAI, and a fixture of a provider's reply is a recording of the real one,
  not a type's idea of it.
- **A keyed run takes the key from the environment of that one command, and
  the key's file is not read by the session.** The live check
  (`agent_live_gemini.rs` → `gemini_answers_one_question_through_the_runner`)
  reads `GEMINI_KEY`, holds it in a `MemoryStore`, uses a throwaway HOME and
  prints counts and codes only; nothing else may carry the key (argv, a log,
  a report, a commit body). The gitignored root `.env.local` is visible only
  to the `--no-git` gitleaks walk, so `6265ac69` allowlisted it anchored to
  that one path: the cost is that a secret force-added there would pass both
  gates, so never widen it to `.env*` and never add a second key file beside
  it.
- **A gate that goes red only under load is a finding, not a pass.** Rerun the
  file alone, then the gate on a settled tree, and report both runs with the
  load. The cure is to move the allowance, never the assertion: `6d06c84f`
  (300 ms to 3 s), `7c4e9dd4` (copy the binary the OS policy daemon kills).
  A load-dependent fix cannot be red first; its evidence is the failure
  rate before and an unbroken run after (`7c4e9dd4`: 14 in a row).
- **A deleted test is a guard that may outlive its screen.** Deleting the
  Agent screen deleted the test that pinned "no setup login shell at launch",
  and the bar then asked at every launch; the `--dev` review found it
  (`61e1066e` fixed it). The markup-sink guard AgentPanel's tests held had to
  be rebuilt (`98c6583a`). Before deleting a screen's tests, read each
  assertion for a rule that is not about that screen, and carry it over.
- **A process started inside a Claude Code session poisons the `claude` it
  spawns.** It inherits `CLAUDE_CODE_CHILD_SESSION`, and `claude mcp
  add-json <name> -` then refuses stdin and writes nothing; `CLAUDECODE` was
  blamed first and is innocent (TODO T32, `495898e1`, `mcp/switch/vendor.rs`
  → `NOT_A_SESSION`). Before any live check, scrub `CLAUDECODE` and every
  `CLAUDE_CODE_*` variable, and keep a deliberate `CLAUDE_CONFIG_DIR`.
- **A write that succeeded is not proof the engine reads it.** Codex ignores
  an untrusted repository's `.codex/config.toml`, and Gemini CLI lists an
  untrusted folder's servers as Disabled (TODO T40; `mcp/switch/project.rs`
  → `codex_trusts`, `gemini_trusts`). A live check asks the engine's own listing (`gemini mcp list`,
  `codex mcp list`), run from the target folder, and names its trust state.
- **A commit SHA you did not resolve is not a citation.** Writing release
  notes on 2026-08-26 this session invented `1e2d5ff` for a changelog entry —
  a plausible-looking hex string for a commit that does not exist. `git
  cat-file -t <sha>` settles it in a second, and every SHA in a document that
  cites them should be checked as a set, not spot-checked. The generated
  entries were all real; the one hand-written line was not.

- **A citation that resolves only outside the repository strands the reader.**
  The TCC branch shipped six comments in `scanner.rs` and `scanner_tests.rs`
  justifying a design choice as "Ruling E" — a decision recorded in an SDD
  ledger under `.superpowers/`, which is gitignored scratch and dies with the
  worktree. The string existed nowhere in the tree, so nothing could resolve it.
  Cite decisions the way this file does — a date and a commit — or state the
  reason inline. A comment that defers to a document the reader cannot open is
  worse than no comment, because it looks like there is an answer.

- **A `file:line` citation is stale until you open it.** Ten distinct ones were
  wrong here on 2026-08-30, across twelve occurrences in `CLAUDE.md`,
  `docs/harness.md` and `.claude/rules/shared-asset-machinery.md` — read by
  every session, wrong for months, with nothing able to go red. One was
  correct. Two `domain.rs` ranges could not be repaired at all: they cited the
  four asset kinds, and there is no enum, so no line number is right. Cite the
  symbol — `agents.rs` → `AGENT_CONFIGS` — it is what the reader wants and it
  cannot drift. A first draft of this very clause said "seven" and listed six,
  four bullets below "a count you did not grep is a claim".

- **A plan's checkboxes are not evidence of what was built.** This session
  reported a peer's Task 5 as "0 of 5 steps done" and told Karthik the panel
  was mid-build, having counted unticked `- [ ]` boxes. Every task in that
  plan read 0 of N: the session executing it simply never ticked them. The
  commit log showed all five tasks landed. Read what the work produced —
  commits, files, tests — never the tracking artefact that describes it.

- A control that fails to fire is a finding about the detector and is
  reported. Replacing it with one that fires, without disclosure, is
  fabricated evidence.
- Stacking fixes on a diverged tree: when a verified baseline works and later
  changes break it, revert to the baseline before patching forward.
- Browser-mock shims in application code. UI verification happens in the real
  Tauri window only; if it cannot be driven, hand verification to Karthik —
  never simulate it in a mocked web build.
- **A green test in `happy-dom` is not evidence about geometry.** It lays
  nothing out: every `offsetTop`/`offsetLeft`/`offsetWidth`/`scrollWidth` and
  every `getBoundingClientRect` is 0, there is no paint order, and its
  `ResizeObserver` exists (`typeof` is `"function"`) but `observe()` is a no-op
  that never fires. So position, overflow, shedding, clamping and hit-testing
  are unassertable here — swapping a capsule's `top` and `left` left three
  tests green. Say which claims the environment cannot reach, and route them to
  a screenshot rather than counting the green. A class-contract guard is an
  honest substitute only if its comment says that is what it is.

Backend-only work: when a task changes no meaningful UI, no screenshot is
acceptable evidence for its exit criteria; a checkpoint that contains one is
rejected without review.

- **A count you did not grep is a claim, not a citation.** One plan cycle
  (2026-08-28) wrote "five version pins" (there were nine), "two cases
  deleted" (three), "the scanner's ten `upsert_asset` sites" (sixteen) and
  "the two places an inventory becomes final" (one — `run_scan`'s only live
  caller was `get_mcp_processes`, so the hook it placed there ran a full
  index rebuild on every server-detail open). Each cost a fix round or a
  live defect. Every number and call-site a brief or comment states comes
  from a `grep -c` or `grep -n` run against the tree it describes.
- **A comment that describes a later commit's wiring in the present tense is
  false at the commit that carries it.** Two doc comments said the index "is
  rebuilt after every scan" three commits before anything called the
  writer; each cost a fix round. State intent as intent ("nothing calls this
  yet; the hooks land with …") and make it present tense in the commit that
  wires it.

## Human-gated steps

- A step gated on Karthik's action — verification, confirmation, approval —
  is never narrated as complete unless his result is present in the
  conversation. Restoring and removing a verification mechanism without his
  confirmation in between is a false completion claim, the same class as
  fabricated evidence.
- His confirmation applies only to the items he named. Extending a partial
  confirmation to unnamed checklist items is fabricated sign-off.
- **His answer is not his result; the artefact is.** A hands-on check
  answered "done" leaves a trace — a changed config, a backup, an exported
  file, a registered server. Read it before proceeding. Twice on 2026-11-27
  (rounds 33 and 37) "done" came back with the config unchanged, no switch
  backups, an empty export folder and no `hanger` server in any Claude Code
  scope. When the trace is missing, say so, and offer to run the step on his
  explicit word (round 38); never merge on the answer.
- A checkpoint with any verification item marked incomplete is not merged
  until he accepts the gap in writing.
- Self-instrumentation and reading your own runtime logs is encouraged for
  diagnosis; final verification of user-facing behaviour stays human-gated.

## Checkpoints and reporting

- Stop after each numbered section of a brief's scope. Report, then wait; do
  not begin section 3 because section 2 went smoothly.
- A checkpoint report contains: what was built, the evidence per the ranking
  above, what is left, and anything encountered that contradicts the brief.
  Report blockers immediately rather than routing around them — a brief that
  turns out to be wrong is useful information; a workaround that hides it is
  not.
- Any destructive git operation — `reset --hard`, checkout of a different
  base, force push, branch delete — is reported in the checkpoint that
  follows it, always.
- Production source changes are never staged in a commit prefixed `test()` or
  `docs()`, and never omitted from the report. Any change under
  `src-tauri/src/` gets its own red/green cycle and its own diff.
- Any edit to a test, detector, or allowlist forced by another change is
  reported with its cause and committed separately from the change that
  forced it. An unreported enforcement-file edit fails the task even if
  correct. **Unless no ordering leaves both commits passing the gates** —
  a narrowed type whose fixtures must stop feeding it the removed fields is
  the shape: the wide type *requires* them and the narrow one *forbids*
  them, so either half alone fails `tsc`. Then combine them, and name the
  forced edit and its cause in the body. Karthik's ruling, 2026-08-25, on
  `bd26400`. The exception is about ordering only — it never licenses
  folding in an edit that *weakens* a control, which stays separate and
  stays reported whatever it costs.

## Scope

- A brief's "Out of scope" list is binding; raise a blocker rather than
  building something on it, even a two-line change that is obviously needed.
- Decisions a brief lists as locked are locked; raise a blocker if the
  implementation contradicts one, do not silently pick another approach.
- Do not delete or weaken a test to make a build pass. When a production
  change fails an existing test, stop and report; never edit a detector,
  matcher, or guard to make a violation invisible. Exceptions go in an
  explicit allowlist with a stated reason; Karthik decides whether the test
  or the change is wrong.

## Exit

Work is complete when every exit criterion has evidence attached, in order,
in one report. Partial completion is reported as partial. Do not round up.

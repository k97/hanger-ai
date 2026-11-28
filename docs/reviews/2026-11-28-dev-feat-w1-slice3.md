# --dev review: feat/w1-slice3 (P3, track F)

- Artifact: `git diff ea55a7f2...4403ed97 -- . ':!docs/reviews'` (merge base with main, so main's merged-in work is excluded)
- Pinned ref: 4403ed97f8a87ff24c8335dfdbfd0582ece73313
- Reviewer: independent (fresh subagent given the request, the diff, the Verification section and the gate reference only)

---

**Reviewed:** `feat/w1-slice3`, head `4403ed97f8a87ff24c8335dfdbfd0582ece73313`, base `ea55a7f2`. I read every production hunk in Rust and TypeScript, the guard and allowlist edits, and the test-file hunks that touch enforcement. I read the integration test bodies only in part.

**Not run:** the full gates (`npx vitest run`, `cargo test`, `tsc --noEmit`, both gitleaks runs), per your instruction. I also ran no focused test and launched no app. I did grep the diff for literal tokens in test sources and found none.

## Findings

File: src/utils/reviewIssues.ts:127-152 (also 11693-11737 in the diff, `src/utils/configFindingCopy.ts:8-39`)
Lens: Simplicity
Guideline: One copy of a table that "must grow with `mcp/findings.rs`"; no second caller needed to justify a duplicate.
Why: `SECRET_NAME`, `secretProblem`, and the fix strings in `reviewIssues.ts` repeat `PATTERN_NAMES`, `secretProblem`, `SECRET_FIX` and `UNPINNED_FIX` from the new `configFindingCopy.ts`, character for character. Adding a detector pattern now means editing two tables, and a missed one makes Needs review and the add form describe the same finding differently.
Suggested action: Import `secretProblem`, `SECRET_FIX` and `UNPINNED_FIX` from `configFindingCopy.ts` in `reviewIssues.ts` and delete the copy.

File: src-tauri/src/mcp/findings.rs (`PLACEHOLDERS`, `secret_findings`), against src-tauri/src/mcp/switch/entry.rs (`reference`)
Lens: Verification
Guideline: New behaviour needs a test that could fail, and new code in one module should agree with its neighbours.
Why: `entry::reference` treats a bare `$NAME` as a variable reference when copying. The scan's placeholder list only skips `${…}`, so `"GITHUB_TOKEN": "$GITHUB_TOKEN"` gets a "Plaintext secret" finding (key name is secret-like, value isn't a placeholder). I only reasoned this through; I did not run it. `mcp_findings_tests.rs` has no `$NAME` case. The two modules disagree about the same value. The extent of the false positive depends on which engines expand a bare `$VAR`, which I did not check.
Suggested action: Decide whether `$NAME` is a reference and make both sides agree. Add a test for that value either way.

File: src-tauri/src/mcp/switch/ops.rs:3076-3086 against 3301-3312 (`write_new`, `dry_add`)
Lens: Simplicity
Guideline: One predicate for one decision.
Why: Both repeat the same seven-step pre-write sequence: `check`, `literals_fit`, row lookup, `render`, refs and URL confirmation, `refuse_new_launch`. The preview and the write can drift apart. A drift would break the "approve only what the card showed" guarantee, which `shown_holds` depends on. The only difference is `entry_row_for` with a project versus `entry_row`.
Suggested action: Have `dry_add` and `write_new` call one `prepare(rows, engine, project, &server, &literals) -> (row, rendered)`.

File: src-tauri/src/mcp/switch/ops.rs (the `add_*`, `remove_*`, `copy_for_*`, `undo_*_with` families)
Lens: Simplicity
Guideline: No abstraction serving a single call site.
Why: Twelve public entry points, eight of them `#[doc(hidden)] *_with` that exist so tests can pass rows. This mirrors the existing `*_within` seam pattern, and tests use them (counts: `mcp_switch_tests.rs` 12, `mcp_entry_live.rs` 7). The footprint is still large, and `write_new` carries `#[allow(clippy::too_many_arguments)]` at eight parameters.
Suggested action: None blocking. If trimming, fold `add_for_with` and `add_at_with` into one.

File: src/components/AddServerForm.tsx:9462-9487 (diff lines), 9426-9428
Lens: Surgical
Guideline: Match the file's formatting and idiom.
Why: The `headers.filter(...).map(` chain in `build()` is mis-indented. Two JSDoc blocks sit back to back on `onAdded` (the first is orphaned).
Suggested action: Run the formatter and merge the two comments.

File: src-tauri/src/mcp/switch/entry.rs `SourceHasValues`; ops.rs `SwitchFailure::SourceHasValues`; src/utils/switchCopy.ts `source_has_values`
Lens: Surgical
Guideline: Orphans created by the diff.
Why: Nothing returns this code (the doc comment says so), yet it threads through three layers plus a user-facing string. The plan sanctions it for the Q8 alternative, so I count this as plan-traceable, not an orphan.
Suggested action: None. Note it for the post-Q8 cleanup.

File: .claude/DESIGN.md (added paragraphs: "Not yet seen in the running app: the 384px fit, the sheet corner and the refused engines' ink", "Unverified … the menu's placement in a 384px row")
Lens: Verification
Guideline: `verification.md`: UI claims need a screenshot from a running build; only Karthik closes an iteration.
Why: The Add server column, the ⋮ menu, "Save in", the Global head's button and the refused-engine ink have only happy-dom tests. These do not cover layout, and the diff itself says the UI is unseen. The guardrail is met honestly because the gap is disclosed. The report must still say UI verification is outstanding and hand it to Karthik.
Suggested action: Do not claim the UI done. Carry "unverified in a running app" into the push report.

File: src-tauri/src/mcp/registry.rs:1618-1665 (`ENTRY_WRITES` `confirmed` strings)
Lens: Verification
Guideline: A control proves only what it ran against.
Why: Six rows assert live checks ("claude 2.1.332", "codex-cli 0.172.0", "gemini 0.56.0", "agy 1.5.18", all 2026-11-28). The evidence lives in gitignored `docs/evidence`, so I could not check it. The rows are the whole write gate. Gemini and Antigravity keep `env_refs`, `header_refs` and `urls` false, which is conservative. Codex and Claude claim `header_refs` and `urls` true.
Suggested action: Say in the report that the rows rest on evidence outside the tree. Have `brand-coverage.test.ts`'s floor of 6 re-checked against the six rows.

File: src/__tests__/no-launch-args-in-ipc.test.ts
Lens: Verification
Guideline: Enforcement-file edits are reported and committed separately.
Why: The guard was widened to catch bracketed reads and destructures, and gained one reasoned allowlist entry for `NewServer.launch.args`. It is a strengthening, committed alone as `0e83e4a6`, and the allowlist has a stale-entry test. This complies. I did not plant a violation to see it fail.
Suggested action: Mention it as a forced edit in the report. Plant one violation before relying on it.

File: src-tauri/src/mcp/findings.rs:1-24 (module doc)
Lens: Surgical
Guideline: Comments should read.
Why: The header sentence is garbled ("query pairs, URL / the URL username as ...").
Suggested action: Fix the sentence.

## Observations (no finding)

- `known_project` in `lib.rs` now returns `not_found` on a store failure. This is an adjacent edit, but commit `3a204ba9` and the plan's "no match is `Err("not_found")`" cover it.
- `README.md`'s generated figures are consistent with the diff: 80 commands (73 plus 7 new) and six new frontend test files (204 to 210).
- The ReviewInspector `kind === "parse"` guard on "Parser said" is needed, because `detail` is now also set for secret and unpinned issues.
- Untrusted Registry text is rendered only as text. `openUrl` of `repository_url` is bounded by the `opener:default` scope.

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | Secret-name tables and fix strings duplicated in `reviewIssues.ts` and `configFindingCopy.ts` | Simplicity | No |
| 2 | Bare `$NAME` is a reference to `entry::reference` but a plaintext-secret finding to the scan; no test | Verification | No (decide before release) |
| 3 | `write_new` and `dry_add` repeat the same seven pre-write checks | Simplicity | No |
| 4 | Twelve `add`/`remove`/`copy`/`undo` entry points, eight of them `_with` seams | Simplicity | No |
| 5 | Mis-indented chain and doubled JSDoc in `AddServerForm.tsx` | Surgical | No |
| 6 | `SourceHasValues` threaded through three layers, reachable by nothing (plan-sanctioned) | Surgical | No |
| 7 | New UI never seen in a running app (DESIGN.md says so); must be reported as unverified | Verification | No, report it |
| 8 | `ENTRY_WRITES` rows rest on gitignored live-check evidence | Verification | No, report it |
| 9 | Guard widened with an allowlist entry, committed separately; no planted-violation proof seen | Verification | No |
| 10 | Garbled `findings.rs` module doc | Surgical | No |

**Verdict: Ship.** Nothing blocks the push. Every changed line traces to the plan's Part A and Part B. Findings 1 to 3 are the ones worth trimming first. Findings 7 and 8 must be named in the push report, and finding 7 stays Karthik's to close.

**Skipped or unchecked:** all gates and the live engine evidence. I did not read the Rust integration tests line by line, only enforcement-relevant hunks and fixtures. The `$VAR` claim in finding 2 comes from reading the code, not from running it.

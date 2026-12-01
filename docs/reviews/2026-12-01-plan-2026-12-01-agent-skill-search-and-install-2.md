# Plan gate, second pass: the Agent searches for skills and files an install

- **Artifact gated:** `docs/plans/2026-12-01-agent-skill-search-and-install.md` (1,366 lines, the revision in `d8389fa8`), re-read from disk in full after `git merge main`.
- **Pinned ref:** `dd60108f` (branch `k97/plan-gate-skills`). The first report is `docs/reviews/2026-12-01-plan-2026-12-01-agent-skill-search-and-install.md` (`8fa1c693`) and is not touched.
- **Reviewer:** independent. The same worker that ran the first pass, with a fresh read of the revised plan, the tree and the vendors; it did not write the plan or the revision. No subagents.
- **Method:** the stage-gate `--plan` checklist, plus `.claude/rules/{invariants,verification,shared-asset-machinery,known-debt,shared-checkout}.md`, `docs/ipc.md` numbering and `docs/plans/2026-12-01-decisions-round-63.md`. Tree claims by `grep` and `sed`; the `awesome-copilot` figures by re-analysing the recorded listing of commit `c6c7ee0f` (the same 1,430,505-byte file fetched in the first pass, tree sha matching) and two live path-scoped calls; the `sha1` crate from `Cargo.lock` and the local registry copy. Nothing installed, no `gh` login, no code run.

## Verdict: Needs answers

S1 is **Ready to build** now (GitHub only, read only, nothing deleted, no new dependency). S2 and S2b are not: four blockers below, three of them in the pieces the revision added. The five first-pass blockers are closed, with two corrections to the closures.

## First-pass blockers: closed?

| First pass | Closed? | Where, and what is left |
|---|---|---|
| 1. D3: skills.sh endpoint | **Closed.** | R1 (1.1), 4.1 "source adapter", S1.2, S5. Round 63 answer 1 is "not yet" (`decisions-round-63.md:57`). S1 to S4 name no skills.sh host. **Stale text:** section 1 ("D3 is open"), D3 in section 10 and S5 ("blocked on D3", "after Karthik's sign-off") still say undecided. His answer is "not yet, until it has a documented, permitted way in (or we ask them)". Reword; S5's gate is that condition, not a sign-off |
| 2. D4 gh metadata and preset `github-*` keys | **Closed**, with one caveat. | R2, 4.4 "Provenance", 5.8, 4.3 step 6 "Preset keys", scenarios 14 and 15. Hanger writes no keys, ignores any in a skill, and Update is a pinned proposal. **Caveat:** the exclusion of gh's Update button for a skill with a Hanger record is S2b.1, not S2. A hostile skill that presets `github-*` is listed by `gh skill list`, so in a release that ships S2 without S2b it gets gh's one-click, unreviewed, un-undoable Update (`gh_skill::update` returns `undoable: false`). Move S2b.1's exclusion into S2 (blocker 4 below) |
| 3. Preview depth | **Mostly closed.** | R3, 4.3 steps 5 and 6, 4.4 "The card". Whole `SKILL.md`, flags computed from staged bytes, binary executables refused. **Not closed:** every other text file, scripts included, shows its *first 200 lines* with lines cut at 2,000 characters (4.4). A 256 KiB script has most of its bytes past that. Section 5.4 row 13 says "Hanger shows everything" and section 1 says "every script open"; neither is true. See blocker 3 |
| 4. Body cap against real trees | **Closed.** | R4, 4.3 step 3 and 4. Verified live: `git/trees/{commit}:{folder}?recursive=1` returned 200 for `skills/eyeball` (1,035 bytes, 3 entries) and for `skills/qdrant-scaling` (4,236 bytes, 17 entries, nested `SKILL.md` folders inside); both folder shas equal the folder entries in the whole-repository listing |
| 5. "Backup" in answer 5 | **Closed, by a larger decision.** | R5, 4.4 "Backup" and "Undo". Backup exists for an overwrite and not for a new install; Undo of a new install **deletes**. That is a new kind of write for Hanger and is blocker 1 |

The first-pass wrong claims are fixed: "no user id" (5.9, 3.4, 1.2 now say GitHub receives the query as the person's account), the recording contradiction (S1.2 records in S1), the Q10 walk's red-first (S1.3 uses a planted verb), `annotations.rs` privacy (4.4 uses `agents_reading_shared_dir`, `pub` at `agents.rs:654`), the cap-before-pin order (4.3 step 2), `sha1` as a direct dependency (section 8 "Dependencies"), the outbound leak test (5.6), dotted owners (4.2), `#` and `+` encoding (4.2), the `DECIDING` lock (4.4: nothing fetched at approval), empty-store creation (4.4), the crash sweep (4.4), and frontmatter-name collisions (4.3 step 6, scenario 18).

## Blocking questions

In the order they block.

1. **S2.4 and S2.5, before the installer: should Undo of a new install delete, or move aside?** R5 has Undo delete the recorded files, then the empty directories, then the folder, after a per-file hash check. It names this "the one irreversible step in the plan". Four problems the plan does not answer, each checked against the tree:
   - **A crash mid-delete leaves a half-removed skill** with no record of how far it got. A rename cannot half-happen.
   - **It leaves dangling links.** The card itself says "the person links the skill afterwards with Link to…" (4.4). The keep-based Undo this replaces goes through `switch_off_with`, which finds the links (`find_links`, `recorded_links`, `ops.rs:390`) and removes them, and puts them back on On. Delete-Undo mentions none of that, so a linked skill leaves symlinks in engine directories pointing at nothing.
   - **`.DS_Store` makes Undo refuse forever.** "The folder must hold no other file" (4.4, Undo step 1) fails the moment Finder opens the folder. The repository already knows this: `skill_switch/keep.rs` has `FINDER_FILE: ".DS_Store"` and `tree::fingerprint` skips it (`tree.rs:41`). The plan's own hash walk reinvents `fingerprint` without that rule, and without the mode bits it already records (a `chmod +x` on a script is not caught by a content hash).
   - **It departs from the repository's stance.** Skill Off moves, never deletes (`docs/plans/2026-11-26-skill-switch.md`); reaping is off because it "caused data loss twice" (`invariants.md`); round 43 Q9 keeps copies "none deleted before 30 days". The plan's own D14 refuses to sweep backups for the same reason, and then Undo deletes the user's folder.
   Recommendation: **Undo moves the folder into `backups/skills/<uuid>/<name>/`** (one `rename_no_replace`, guarded by `tree::fingerprint` equal to the one recorded at install, links removed and recorded as `switch_off_with` does). That is the same machinery the Update's backup already uses, it frees the name (the first draft's D8 cost, which was the reason for deleting), and nothing is irreversible. If Karthik wants delete, the plan owes the link handling, the `.DS_Store` rule, a record of progress and a crash test. This changes an invariant-adjacent rule, so it is Karthik's word, not a builder's.
2. **S2b.3, before the overwrite: what happens if Hanger is killed between the two renames of an Update?** 4.4 handles a *failed* second move (the old folder moves back, both records go). A kill, a crash or a power loss after the old folder is in `backups/` and before the new one is in the store leaves **no skill in the store**, a backup record, and nothing that notices. The backup record's job is exactly this, and no start-up reconciliation reads it (the staging sweep at start is the only one named). State the reconciliation (a backup record whose store folder is absent restores it), give it a test (`a_killed_update_is_restored_at_start`), and say which stage markers the record carries, as `keep::Stage` (`Moving`, `Kept`, `Restoring`) already does for the same problem. The install record has the mirror question: 4.4 writes the record, moves the folder, then writes the receipt, so a kill between the move and the receipt leaves an installed skill with no Recent changes row. The first draft wrote the receipt first, as the keep does; say which order, and what start-up does with a record that has no receipt.
3. **S2.3, before the card: show scripts whole, or say plainly that they are cut?** R3 ruled "the first 200 lines" for text files and `read_install_file` also cuts lines at 2,000 characters (4.4). With each file capped at 256 KiB, a script can carry its payload on line 201 or after column 2,000 of a minified line. The plan states the opposite twice (section 1, "every script open"; 5.4 row 13, "Hanger shows everything"). Options: (a) scripts and `SKILL.md` whole up to the 256 KiB cap, other text files at 200 lines, and the card says "Showing 200 of 4,812 lines" with a Show all control; (b) keep the cut and strike "everything" from the plan and the card copy. Recommendation (a). The binary-executable refusal (ELF, Mach-O, PE magic, or binary with mode `100755`) does not substitute: a Python or shell script can decode a base64 blob and run it, so call it a policy that keeps the obvious out, not a layer.
4. **S2 scope, before it is called shippable: which release carries the gh Update exclusion, and what keys the staging folder?** Two defects of the same kind.
   - *Exclusion.* See the table, row 2. Fold `ghSkillOfSelected` returning `null` for a name with a Hanger record into S2, and add `a_skill_with_preset_github_keys_and_a_hanger_record_gets_no_gh_update_button` there. S2b's "the inspector says nothing" is true only for skills without preset keys.
   - *Staging key.* 4.3 step 5 stages into `<data dir>/staging/<folder tree sha>/`, and 4.4 removes the folder when the proposal is declined, expires or is applied. Two proposals of the same skill (two runs, or two searches that return the same hit; nothing dedupes by tree) share that folder. The second pin's `create_new` fails on files the first left, and declining or expiring one deletes the bytes the other is about to be approved on (`staging_changed`). Key staging by proposal id (the installer already copies into a `uuid` folder), and add `two_proposals_of_one_skill_do_not_share_staging`.

## Plan claims found wrong or unverifiable

Wrong (checked this pass):

- **4.3 "the largest fitting folder is 1,126,340 bytes".** 1,126,340 is `tm7-threat-model`'s total, one of the four *refused* folders. The largest fitting folder is `skill-distribution-audit` at 592,185 bytes.
- **4.3 "465 fit (…, 12 hold a file with mode `100755`, and 49 hold a script or an executable file…)".** Those two counts are over all 469 folders. Among the 465 that fit they are 11 and 47.
- **"Of its 469 folders, 465 fit" ignores the plan's own name rule.** 4.2 drops any name over 40 characters or over 4 parts. Applied to the same listing it drops **49 of the 469** (`create-github-issues-feature-from-implementation-plan`, `creating-oracle-to-postgres-migration-bug-report`, `ai-prompt-engineering-safety-review`, `from-the-other-side-quinn` and others), so 416 are both searchable and installable. The rule is a heuristic against instruction-sentence names (scenario 16) and costs about a tenth of this repository. The plan says `dropped` is counted; it does not say the cost. Karthik should see the figure.
- **4.2 "A result whose name or description contains … `assistant` …".** `assistant` and `ignore` are ordinary words in skill descriptions. No fixture holds a description, so the drop rate is unmeasured; S1.2's recording should count it before the denylist is believed.
- **4.4 "no text a model wrote beyond that query, whose every word is the person's own".** True only if the word source is the person's *questions*. `PriorTurn` holds `question` and `answer` (`runner.rs:106`); 4.2 says "the questions of the thread's earlier turns". The listed tests include `a_query_word_from_an_earlier_turn_is_accepted` and no negative. Add `a_word_only_in_an_earlier_answer_is_refused`, and say how a "word" is split on `.`, `+`, `#` and `-`.
- **Sections 1, 10, 11 and S5: D3 undecided.** It was answered on 2026-12-01 (round 63, answer 1).

Unstated or open in the new pieces:

- **`folder` is validated after it is used.** 4.3 step 3 puts the parent of the result's `SKILL.md` path into `trees/{commit}:{folder}` and the raw URL; the component allowlist runs in step 4 on the *entries*. A hostile `folder` (`?`, `#`, `%2f`, `..`) can redirect a GET on an allowlisted host. Bytes would still have to hash-match, so the harm is small; validate `folder` with the same rules before any request and percent-encode it.
- **The install record forks three existing pieces.** `skill_switch::tree::fingerprint` (SHA-256, mode bits, link text, `.DS_Store` skipped) is the folder check; `keep.rs` already has a synced record writer (`write_synced`, `sync_folder`, `Stage`) and the receipt-by-uuid loader; `mcp::switch::vendor`'s stash is the pattern both copy. 4.4 builds `skill_source::{records,backup}` "on the keep's rules" and does not say why it cannot call or share them (`coding-guardrails.md`, item 2: "grep for the helper before writing one"). Name what is reused or why it is not; S2.4's file list should show the `keep.rs` and `tree.rs` edits if the helpers become shared.
- **Installed file modes are unspecified.** Staging is 0700 and 0600; 4.4 says the executable bit is set "only where the tree said `100755`" and the store parent is 0755, and says nothing of the other files. gh writes 0644. A skill read from a container mount or another account fails at 0600. Say 0644 and 0755.
- **Switched-off and linked states.** What does Update do for a Hanger-installed skill that is in the keep (the person switched it off)? What does the delete or move-aside Undo do when the folder is not at the store path? Neither is stated.
- **Record and receipt after a downgrade.** `load_command` skips receipts that do not parse (`apply.rs:791`), so an older Hanger shows no install row. Safe; say it.
- **`read_install_file` and the model.** `the_agent_cannot_reach_this_command` is listed for `propose_skill_update` only. The new read command is webview-only by construction; add the same guard.
- **IPC entries 69, 70, 71** are free today (`docs/ipc.md` ends at 68). Another plan that adds a command first will take them; the plan's own `ipc.md entr` grep rule applies at merge.

Unverifiable, correctly listed in section 11: any model call, the installer on real GitHub, `awesome-copilot`'s bytes, LFS, renamed repositories, the scanner on nested folders, the screens.

## The new pieces, checked

**The folder backup and Undo.** Receipt content: the install record holds repo, repo id, folder, commit, tree sha, time, query and every file with its hash; the receipt holds `install:<uuid>`. Good, and nothing in them is a secret or a path outside the data directory.

- *Hash-checked deletion:* sound for content, blind to mode, to `.DS_Store`, to links, and to a swapped directory component (the check is per file through `symlink_metadata`; a subdirectory replaced by a link between the check and the delete would make `remove` follow it, with the same file name and hash needed to do damage, so low). Replace with `fingerprint` and rename (blocker 1).
- *Edited between install and Undo:* refused with `changed_since_install`, nothing deleted; the person's only route is Off, which keeps the folder. Correct, but the Recent changes row keeps its Undo button and fails every time; say what the row shows afterwards.
- *Partial write crash:* install is one rename from a staged copy, so it is atomic; the record-before-move order leaves a harmless orphan (the provenance rule "files still there" handles it). The Update's two renames are not (blocker 2).
- *Symlinks and case collisions:* refused at pin time (symlink, submodule, lower-case collision, `.git*`, ASCII components), re-checked by `create_new` and the staging canonical-prefix check, and Undo's `symlink_metadata` regular-file test. Against the recorded listing: no symlink or submodule entry, no case collision, and no component outside the charset in any of the 469 folders. Holds.
- *Permissions:* see the unstated list.
- *Reuse or fork:* a fork of the keep's pattern; share `fingerprint` and the synced writer instead.
- *Other kinds:* skills only. Rules and subagents are untouched; the new `ReverseProgram::SkillInstall` is one more arm in `can_undo` and `undo` beside `Gh`, `Claude` and `SkillSwitch`, and the neighbour tests the plan names in section 9 cover them. `scanner.rs` and `count_assets` do not change; the live check moves `skill, global` by one (section 9, S4.1).

**The `sha1` dependency.** Verified: `Cargo.toml` has `sha2` and `hex` and no `sha1`; `Cargo.lock` has `sha1` 0.10.7, MIT OR Apache-2.0, RustCrypto authors, repository `RustCrypto/hashes` (its `Cargo.toml` in the local registry). It is already in the lock through `tokio-tungstenite`, which `tauri-plugin-mcp-bridge` pulls in, and that plugin is an unconditional dependency (`Cargo.toml:57`), so the package is already compiled into the release binary: the lock gains an edge, not a package, as the plan says. There is no `cargo deny` or audit step in `ci.yml`, so the licence check is this one. Why SHA-1: git's blob id is `sha1("blob <len>\0" + bytes)`, and the trees API gives that id and nothing stronger, so comparing the downloaded bytes with it needs SHA-1. Without a crate: only by hand-writing SHA-1 (worse) or by fetching each blob from the API (`git/blobs/{sha}`, 200 more calls from a 60-an-hour budget) or by skipping the check. What the check buys: consistency between the raw host and the tree API and detection of a substituted file (an LFS file, a rewritten CDN copy). It does not defend against the repository's author, who controls both, and SHA-1 is not collision-resistant. Recommendation: keep the dependency, use SHA-1 once (fetch time), and use SHA-256 (`sha2`, `tree::fingerprint`) for the install record, the approval-time re-check and Undo, so SHA-1 is not trusted for a local decision. Disclose it in the release notes; it is not a decision Karthik needs to make.

**The path-scoped tree and the caps against `awesome-copilot`.** Re-analysed the recorded listing (`c6c7ee0f`, 5,462 entries, tree sha matches the plan):

| Claim | Result |
|---|---|
| 469 folders directly under `skills/` | **469** |
| 465 fit, 4 refused | **465 and 4**, the same four |
| `azure-architecture-autopilot`: `scripts/icons.py` 2,144,733, total 2,994,470 | **yes** (also total over 2 MiB) |
| `tm7-threat-model`: `assets/example-minimal.tm7` 1,111,365 | **yes** (folder total 1,126,340) |
| `geofeed-tuner`: `assets/iso3166-2.json` 320,762 | **yes**, 313 KB |
| `quality-playbook`: `SKILL.md` 294,426 | **yes**, 288 KB |
| median 1 file, largest 55 files | **yes** |
| largest fitting folder 1,126,340 | **no**: 592,185 (`skill-distribution-audit`) |
| 12 with `100755`, 49 with a script or executable | **12 and 49 over all 469; 11 and 47 over the 465** |
| no symlink or submodule | **none** |
| (not in the plan) name rule | **drops 49 of 469** |
| (not in the plan) other `SKILL.md` locations | 484 `SKILL.md` folders under `skills/` at any depth, 15 of them nested inside another skill folder; 3 under `.github/skills/`, which the `.git*` rule refuses |

A folder that contains another skill (`skills/qdrant-scaling` holds `scaling-qps`, `scaling-data-volume` and others) installs as one skill with the others inside it, as `gh` would; the card should say so, and S4.2 should stage one.

## Attack scenarios, re-run against the revised design

"None" means no layer stops it; the person's click is the only control.

| First-pass # | Scenario | Now |
|---|---|---|
| 1 | Description or README tells the Agent to install another skill | Bounded: denylist (bypassable), the cap of 2 waiting, the card, no click-free install. Unchanged |
| 2 | Forged system block in a description | Holds (newline collapse, JSON field, unminted uuid `not_found`) |
| 3 | Instruction words in a name or repo | **Bounded.** Names at most 40 characters and 4 parts, a fixed note first; a paraphrase still passes. The cost is the 49 dropped names |
| 4 | Default branch moves before approval | Holds, and stronger: bytes are staged at proposal time and re-hashed at approval |
| 5 | `..`, absolute, symlink, submodule, case collision, huge | Holds at pin, staging and Undo. `folder` is validated late (above) |
| 6 | Benign `SKILL.md`, hostile script | **Bounded, not stopped.** Scripts are flagged and open, but only to 200 lines and 2,000 columns (blocker 3); a base64 payload in a text file is not a "binary" |
| 7 | Hostile text after line 40 of `SKILL.md` | **Closed** for `SKILL.md` (whole, up to 256 KiB). Open for any other text file past line 200 |
| 8 | Query exfiltration | **Mostly closed.** Every word must come from the person's own text, 4 searches, 80 characters. What remains: the person's words themselves, sent under their GitHub login, with the step line read after the request; and a negative test for earlier *answers* is missing |
| 9 | Forged or replayed `result_id` | Holds |
| 10 | Two approvals race | Holds (`DECIDING`, `install_slot`, `rename_no_replace`), and no network is held under the lock any more |
| 11 | Install target not Hanger's | Holds for collisions; `create_dir_all` for an empty store; cross-volume refused |
| 12 | Preset `github-*` keys steer gh Update | **Closed inside Hanger only when S2b.1's exclusion ships with S2** (blocker 4). Out of scope: a skill copied in by hand |
| 13 | Update after install is unreviewed | **Closed** (R2): a proposal with a per-file diff, a backup and an Undo |
| 14 | Hostile branch name into `github-ref` | **Gone** (no key is written) |
| 15 | Repo renamed or re-registered | Holds (nothing fetched after staging) |
| 16 | Inflated stars float a lookalike | **None** beyond the card |
| 17 | Frontmatter `name:` equals an installed skill's | **Bounded.** A flag, not a refusal |
| New | Dangling links after a delete-Undo | **None** (blocker 1) |
| New | `.DS_Store` makes Undo refuse | **None** (blocker 1) |
| New | Killed between the two renames of an Update | **None** (blocker 2) |
| New | Two proposals of one skill share staging | **None** (blocker 4) |
| New | A binary smuggled as text and run by a script | **None.** The ELF, Mach-O and PE refusal does not stop it; do not count it as a layer |

## Phases, sizes and the unproven list

- **Sizes:** 4 + 11 to 13 + 4 to 5 + 2 to 3 + 2 = 23 to 27 days, and the plan's arithmetic is right. S2's 11 to 13 holds a new pin and fetcher, an `Ask`, a card with a file reader and a new IPC command, a staging area with a sweep, an installer with records, a receipt program and Undo. It is the optimistic end; if blocker 1 chooses move-aside, Undo shrinks and S2 stays inside its range.
- **Each ships alone:**
  - **S1** yes.
  - **S2** only with S2b.1's exclusion folded in (blocker 4) and with the card truncation stated (blocker 3).
  - **S2b** yes after S2.
  - **S3** after S2's `--dev` gate; fine.
  - **S4** human-gated; its list now includes staging real `awesome-copilot` folders, an LFS skill, preset keys and the empty store, which is right. Add a folder containing nested skills, a `.DS_Store` appearing after install, a skill switched off after install, and a kill during an Update.
  - **S5** blocked on a documented, permitted way into skills.sh, not on a sign-off.
- **Red-first and able to fail:** S1.1 to S1.6 are specific and name planted-violation recoveries where a test cannot be seen failing first. S2's definition of done names five mutations. Missing: tests for each blocker above, and a *positive* test beside `an_install_proposal_holds_only_resolved_ids_hashes_and_the_checked_query` (an assertion of absence is decoration when its input cannot occur, `verification.md`).
- **Unproven, said plainly in section 11:** model behaviour (Gemini only has keyed runs; Anthropic and OpenAI none), the installer on real GitHub, the bytes of `awesome-copilot`, LFS, renamed repositories, the 60-an-hour budget under use (this machine read 28 of 60 left after this pass), `gh`'s authenticated search on the wire, the scanner on nested folders, and every screen. Add: delete or move-aside Undo with links, a killed Update, and two proposals of one skill.

## Decisions Karthik must make before building

| Decision | Reversible? | Needs his word? |
|---|---|---|
| Undo of a new install deletes (R5) or moves aside (blocker 1) | Delete is not; move-aside is | **Yes, before S2.5.** It is the first time Hanger deletes a skill folder, against reaping-off and "none deleted before 30 days" |
| New direct dependency `sha1` | Yes (one line) | No. Already in the lock and compiled in; MIT OR Apache-2.0. Tell him in the release notes |
| Update semantics (R2): two clicks, a diff card, only for skills with a Hanger record | Yes | **Tell him**; answer 4 said "keep Update", and this keeps it for gh-installed skills and gives Hanger-installed ones a better one, at 4 to 5 days. Not a block |
| Skills a name-rule drops (about a tenth of `awesome-copilot`) | Yes (constants) | Tell him the figure with the rule |
| Scripts shown whole vs cut (blocker 3) | Yes | Coordinator's call; his if the card gets a Show all control |
| skills.sh | Decided: not yet (round 63) | Update the plan's wording |
| The chip strings, the new copy, the `propose_skill_update` asker value | Yes | Yes, at the S2.6 and S3.3 copy gates (`ui-copy.md`), as the plan says |

## Addendum: blockers re-checked

Checked against `docs/plans/2026-12-01-agent-skill-search-and-install.md` as revised in `ba26aac3` (1,621 lines), merged into `k97/plan-gate-skills`, then `main`. A short check of the named points, not a second full gate.

**Verdict: Ready to build for S1 and S2** (and S2b, with the same fold-ins), with the four small items under "Fold in" below. No blocking question remains.

| Item | Closed? | Where, and whether the fix is enough |
|---|---|---|
| 1. Undo deletes | **Closed** | R6, S2.5. Undo runs `switch_off_with` against a backups-rooted `SkillPlaces` (the struct has a `keep` field, `ops.rs:88`), so links are found, recorded and removed, `.DS_Store` is skipped by `fingerprint`, a person's edits are moved aside and reported rather than refused, and nothing is deleted. Tests name links, `.DS_Store`, `chmod +x`, an edited file and a killed Undo at the three `Seams` steps. Sufficient |
| 2. Killed Update | **Closed** | R7, S2b.3, S2b.4. The recovery decides from the filesystem (`fingerprint` of the store path and the backup), not from the journal's `step`, in a five-row table whose last row is "leave it, mark `failed`, report". One rule: restore the old skill unless the new one is fully in place. The eight kill-point tests cover before the journal, after it, between rename 1 and `old_aside`, after `old_aside`, between rename 2 and `new_in`, and after `new_in`, the record and the receipt: before, between and after each rename. The same set is promised for `undo_update`, the install's record-move-receipt order and the move-aside Undo. Deterministic and sufficient. Two limits, below |
| 3. Preview wording | **Closed** | R8, section 1, R3, 5.2. One sentence everywhere: "each text file's first 200 lines, expandable to the full file up to the 256 KiB cap; binaries listed only". `SKILL.md` opens whole; other files carry "Showing 200 of N lines" and Show all; a line over 2,000 characters is whole in the full view; "everything" and "every script open" are struck (the only remaining "everything" in section 1.1 is R8's own quotation of the struck words). The binary-executable refusal is called a policy, not a layer. Sufficient |
| 4a. Gh Update exclusion with S2 | **Closed** | R9(a), S2.0, S2b header. It lands first with the preset-keys test, before `propose_install_skill` is registered. One weak point: "a test pins the order … until the exclusion's commit is an ancestor" is a commit-order rule, not a test a build can run (a shallow CI clone cannot see ancestry). Keep the behavioural tests and make the order a stated process step |
| 4b. Staging key | **Closed** | R9(b), 4.3 step 5, S2.1. `<key>-<nonce>`, a uuid minted per proposal and stored in the `Ask`; `two_proposals_of_one_skill_do_not_share_staging` and `the_staging_name_is_not_the_tree_sha`, and the S2 mutation list includes returning the tree sha as the key. Sufficient |
| 5. Stale D3 | **Closed** | Section 1 point 4, R1, 3.3, S5 heading ("not started: waits for a documented, permitted way in") and D3 in section 10 now say "decided: not yet" (round 63 answer 1). `grep` finds no remaining "needs his sign-off" for skills.sh. D10 is still marked open for Karthik, as it should be |

### The `sha1` fact: the plan's wording is wrong, its instruction is right

- **Is `sha1` in the release graph?** In the release *build* graph, yes; in the release *binary*, no. `cargo tree --offline -e normal,build -i sha1@0.10.7` gives `sha1 → tungstenite 0.28.0 → tokio-tungstenite → tauri-plugin-mcp-bridge 0.13.2 → tauri-app`. The plugin is an unconditional normal dependency (`Cargo.toml:57`), so Cargo builds it for a release; it is *registered* only under `#[cfg(debug_assertions)]` (`lib.rs:2877-2881`), so nothing in release code references it and its code is not linked. Checked on the installed release app: `nm` on `/Applications/Hanger AI.app/Contents/MacOS/Hanger AI` finds 0 symbols matching `sha1`, 0 matching `tungstenite`, and 20 matching `sha2`.
- **Corrections.** My first report said the package "is already compiled into the release binary"; that was too strong, and this check replaces it. The plan's "Dependencies" paragraph says the crate "is already compiled in … nothing new is linked … the licence is … already shipped". That is wrong for the shipped binary: declaring `sha1` directly **adds** SHA-1 code to the release binary for the first time (a few KiB; MIT OR Apache-2.0, RustCrypto, in the lock already, so no new package to resolve or audit). Reword to say the package is in the lock only through a debug-only plugin, that S2.1 must declare it directly so it does not depend on that plugin, and that the release binary gains it; keep "say so in the release notes".
- **Does the plan say S2 declares it directly?** Yes: "S2.1 adds one line, `sha1 = "0.10"`, to `[dependencies]`", and S2.1's file list names `Cargo.toml` and `Cargo.lock`. It does not rely on the transitive path, and no one needs to decide this.

### Fold in (small, none blocks building)

1. **`sha1` wording** (above): "nothing new is linked" and "already shipped" are false for the release binary.
2. **Kill points inside the journal write.** R7's assertion "no `.tmp` file or half-written journal remains" has no kill point that creates one: all eight points fall between steps. Add kill after the temp file is written and before its rename, and after the rename and before the folder sync, and make `recover` remove a stray temp.
3. **`abort()` is a process kill, not power loss.** R7 says a real abort "adds the fsync and rename semantics a returned error does not". A killed process keeps its page cache, so these tests prove recovery after a crash, not after a power cut; say so in R7 and section 11.
4. **`keep::write_synced` takes `&SkillReceipt`** (`keep.rs:232`), so "made `pub(crate)` and reused" for a `journal.json` needs a generic signature (bytes, or a `Serialize`), not only a visibility change. S2b.3's file list should say it.

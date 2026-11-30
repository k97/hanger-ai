# stage-gate --dev: feat/floating-ask

Artifact: `git diff main...HEAD` (docs/reviews excluded), pinned at 99d49a24, merge-base b542b130 (main's tip).
Reviewer: independent (fresh subagent, read-only). Author's final-tree gates at that ref: vitest exit 0 (249 files, 2542 tests), cargo test exit 0 (1972 passed, 0 failed, 27 ignored), tsc exit 0, gitleaks both "no leaks found". The reviewer reran gitleaks, tsc and seven guard test files.

Verdict: Trim first (findings 1 and 2 block; resolved in fix round 4, see the branch log after 99d49a24).

| # | Finding | Lens | Blocks push? |
|---|---|---|---|
| 1 | The setup login shell (`get_agent_setup`) is asked at every launch because the bar mounts at the shell; reverses a rule the deleted agent_rail_route test pinned, with no ruling | Surgical / Verification | Yes, unless accepted in writing |
| 2 | ipc.md entry 57 and the run.rs module doc say turn.json holds no provider text beyond the answer (a failed outcome's `detail` is provider text) and record.json "never the question" (its `title` is the first 60 characters) | Verification | Yes (doc fix) |
| 3 | Two tests added to the peer-owned AiKeysSection.test.tsx with no matching production change | Surgical | No |
| 4 | Comments say "Signed ... A11" for rulings that sit uncommitted in the main checkout and were not shown to Karthik | Verification | No |
| 5 | Forced `getByRole("status")` locator edits rode inside a feat commit | Verification | No |
| 6 | Sync filesystem walk (up to 300 stats and reads) inside async commands | Simplicity | No |
| 7 | `platform.ts` `isMac()` has one caller | Simplicity | No |
| 8 | Blocks dropped by MAX_BLOCKS or id validation do not set `shortened` | Verification | No |
| 9 | Orphans disclosed as debt (PromptInput, ConversationEmptyState, Conversation follow mode); the type name `AgentPanelHost` still names a deleted component | Surgical | No |
| 10 | `AskBarView` counts the question with `[...question].length` against a webview copy of the Rust cap; the stricter no-`.length` pin of AgentPanel is gone | Verification | No |

Clean checks: no key or header reaches turn.json, record.json, events or the webview (ai_key_leak_tests capture both files per provider with positive controls); `thread_id` is accepted only as the canonical uuid and never joined into a path; no scanner, store, schema or dependency change; the telemetry allowlist, screenName, docs and tests agree at ten; a stored `agent` item falls back to Global. Unverified, as briefed: placement, geometry and real clicks (no running build); the new markup-sink guard was not planted by the reviewer (the implementer's report has the plants).

Dispositions: 1, 2, 4 and 9 (the rename) fixed in round 4. 3, 5, 7, 8, 10 and 6 accepted and reported in the checkpoint (3: the tests pin a per-row act line the frame run asked about; 5: named in the Task 5 report; 6: the bound is 300 small files; 8: the schema's maxItems is 50; 10: the cap is a validation, not a displayed count, and the backend still enforces it).

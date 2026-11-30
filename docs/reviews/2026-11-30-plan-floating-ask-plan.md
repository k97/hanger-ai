# stage-gate --plan: floating-ask-plan

Artifact: docs/plans/2026-11-30-floating-ask-plan.md at 42529bc8 plus the uncommitted first draft.
Reviewer: independent (fresh subagent, read-only).

Verdict: Ready to build, conditional on plan edits for findings 1, 2, 4 and 5 (finding 3 as a note to Task 1).

Findings, as returned:
1. ipc.md entry 57 goes stale (it says the question is kept only as a SHA-256; it also gains the thread argument); DESIGN.md and copy must follow.
2. Nothing said who mints thread_id, or what a well-formed id with no runs does.
3. Listing and replay walk an unbounded run folder set; say what is read and how it is bounded.
4. AgentPanel.tsx holds helpers the bar needs (AssetRef, AgentPanelHost, setupState, startErrorLine, outcomeLine, Reference); AgentPanelView is used by DesignSystemPane and designSystemFixtures; AssetDetail and McpServerDetail import AgentTabPanel.
5. A hard-coded "eleven" outside SCREENS (telemetry.rs, screenName.ts, docs/telemetry.md, telemetry_session_tests.rs) needs updating when the list drops to 10.
6. Small: newThread while live is refused, R9 does not say what the person sees; the shell wrapper that excludes the inspector is unchecked; R8 overrides round 59 and says so.

Checked and matching: SCREENS is 11; ipc.md ends at entry 66; RunRecord, Wire::push_user and push_assistant, design-system-coverage, agentAnnotated, ui/dropdown-menu exist; Cmd+J and Cmd+N are unbound in src and menu.rs.

Answered in the plan: R3a (webview mints the id, bounded walk), R4 (ipc 57, DESIGN.md), R9 (live run: open only), Task 4 (moves the helpers), Task 6 (all importers, the "eleven" sites as forced guard edits).

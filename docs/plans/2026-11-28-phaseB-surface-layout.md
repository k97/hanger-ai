# Phase B: the agent surface layout (Task 12 result)

Options were rendered in `docs/design-ref-prototypes/2026-11-28-phaseB-agent-surface-options.html`
(with `...-option-{a,b,c}[-dark].png`, committed in `7639d2f1`) and put to Karthik as
round 53 (`docs/plans/2026-11-28-decisions-round-53.md`).

## Karthik's pick (2026-11-28)

**C.** An **Agent** tab in the inspector of the selected asset or engine, for asking
about that thing, started from ⌘K; plus an **Agent** screen on the icon rail for
asking about the whole machine. Every screen of its own gets a rail entry (his rule
of 2026-11-28), so the machine screen is on the rail.

## Labels signed as written

- **Agent**: the tab's and the screen's name.
- **Ask**: the button that starts a run.
- **About**: the line naming what the question is about.
- **Ask about {name}**: the ⌘K item, with the caption **Opens the Agent tab**.
- **Ask about my machine**: the entry on Global / the rail screen's subject.

All other strings are the naming draft's, decided in the "P8 (track B)" section of
`docs/plans/2026-11-28-naming-round.md`.

## What option C commits Task 14 to

- One shared panel component draws every state (picker, readiness, ready, running,
  waiting proposal, answered, budget, turns, cancelled, failed). The inspector tab
  and the rail screen both mount it, with a different subject.
- Readiness is requested when the panel opens or its subject changes, never on a
  timer (each call spawns a login shell to look for the key).
- The rail entry follows the house pattern: icon in the rail's 16px line style,
  `aria-current`, the `icon_weight` pin, the design-system specimen's `RAIL_MARKS`, a
  telemetry screen name in the Rust allowlist and in `screenNameFor`,
  `docs/telemetry.md`, and a `DESIGN.md` paragraph.
- The rail position is a ruling made by the controller in the ledger.

# Round 49: three test rows in your store, and the card's headline

Wave 1 so far: P1, P2 and P7 are merged. R (Recent changes and presets)
passed both live checks and is closing out. K (`gh skill` and the skill
budget) passed its screenshots and is in one last fix round. F (add and
remove servers) is building its form. You answered T23 with (b).

## 1. Three test rows left in your store

To photograph the "over the listing limit" note, K's screenshot run started
the dev app with `CLAUDE_CONFIG_DIR` pointing at a scratch folder holding
three made-up skills, `k-a`, `k-b` and `k-c`. Hanger scanned them into your
real store. Reaping is off by default, so they stay: Global now reads 576
skills instead of 573. Nothing else moved, and no engine config was touched.

The rows are ids 15165, 15166 and 15167. Their paths sit under this
session's scratch folder in `/private/tmp`, so they'll point at nothing once
that folder is cleared. Taking them out is a write to your store, so it's
your call.

:::question
What should happen to the three test rows (`k-a`, `k-b`, `k-c`)?

- [ ] Delete them — I copy `hanger.db` aside first, delete exactly those three rows and whatever rows reference them, then show you the counts are back to 573
- [ ] Leave them — they're harmless, and I note the 576 in every count check until reaping or a rebuild clears them
- [ ] Leave them for now; you'll handle them yourself

Recommended: Delete them, with the copy taken first. The 576 would otherwise sit in every later count proof as a known difference, and that's the kind of standing exception that hides a real one.
:::

## 2. Should the card's headline include skills?

On Claude Code's card, the headline reads **≈ 9,013 tokens every session**.
That's the MCP servers alone. The Skills row under it now reads **≈ 7.5k**,
which Claude Code also loads every session, but it isn't added in. That
matches the plan: a summed figure has to come from Rust, and the layout
round put the Skills figure in its own row. Seen next to each other, though,
the headline reads as the whole session cost, and it isn't.

:::question
What should the headline count?

- [ ] MCP servers and skills, summed in Rust, with the Skills part marked as an estimate — a follow-up for after wave 1
- [ ] Keep it MCP-only, and relabel it so it says so (for example "≈ 9,013 tokens from MCP servers")
- [ ] Leave it as it is

Recommended: MCP servers and skills, summed in Rust, as a follow-up after wave 1. The card exists to say what a session costs, so the headline should hold everything Hanger measures. Doing it after wave 1 keeps K's merge as reviewed.
:::

## Answers (Karthik, 2026-11-28)

1. **Delete them, with the copy taken first.** `hanger.db` is copied aside,
   then exactly the three rows (ids 15165–15167) and the rows that reference
   them are deleted, and the counts are shown back at 573. Done once no dev
   app holds the store.
2. **MCP servers and skills, summed in Rust, as a follow-up after wave 1.**
   The headline should hold everything Hanger measures, with the Skills part
   marked as an estimate. Filed as a TODO; K's merge stays as reviewed.

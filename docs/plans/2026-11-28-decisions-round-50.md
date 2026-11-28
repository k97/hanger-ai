# Round 50: Recent changes on the rail, and removing Discovery

You asked for two things: put Recent changes on the icon rail, and remove
the Discovery page now that search covers it. Two quick questions before I
build. Both changes land after track R merges, because R owns the Recent
changes screen and is editing `App.tsx` right now.

## 1. Where on the rail

Today the rail reads, top to bottom: the mark, Search, a rule, My machine,
Link map, Discovery, a rule, Needs review, then a spacer, and Design system
(dev builds only) and Settings at the foot.

```
 A: below Needs review      B: in Discovery's old slot    C: at the foot
 ┌──┐                       ┌──┐                          ┌──┐
 │◆ │ mark                  │◆ │                          │◆ │
 │⌕ │ Search                │⌕ │                          │⌕ │
 │──│                       │──│                          │──│
 │▭ │ My machine            │▭ │                          │▭ │
 │⇄ │ Link map              │⇄ │                          │⇄ │
 │──│                       │◷ │ Recent changes           │──│
 │⚠ │ Needs review          │──│                          │⚠ │
 │◷ │ Recent changes        │⚠ │                          │  │
 │  │                       │  │                          │◷ │ Recent changes
 │⚙ │ Settings              │⚙ │                          │⚙ │
 └──┘                       └──┘                          └──┘
```

The icon is a clock in the rail's existing 16px line style. The label is
"Recent changes", the name you already signed.

:::question
Where should Recent changes sit on the rail?

- [ ] A: below Needs review, in the same group
- [ ] B: in Discovery's old slot, with My machine and Link map
- [ ] C: at the foot, above Settings

Recommended: A, below Needs review. Neither one is a place where assets live. Needs review is what's wrong, and Recent changes is what Hanger changed, so they read as a pair, and "below" is where you pointed.
:::

## 2. How much of Discovery goes

Discovery is the curated list of outside directories (`data/directories.ts`)
with its own sidebar, favourites (the heart) and icons. Removing the page
leaves those pieces with no screen.

:::question
What should go with the Discovery page?

- [ ] All of it: the rail item, the pane and sidebar, the directory list, its icons, the favourites, and their tests and design-system specimens. A saved `selected_sidebar_item = discovery` opens My machine instead.
- [ ] Only the screen: remove the rail item, pane and sidebar, but keep the directory list and favourites in the code for later

Recommended: All of it. Code with no screen goes stale with nothing to catch it. If a directory list comes back, it'll come back through search, and that's a different design anyway.
:::

The telemetry screen names lose "discovery". I'll check `docs/telemetry.md`
and the GA4 screen list and change them in the same commit.

## Answers (Karthik, 2026-11-28)

1. **A:** Recent changes sits below Needs review, in the same group, with a
   clock icon and the signed label "Recent changes".
2. **All of it:** the Discovery rail item, pane, sidebar, directory list, its
   icons, the favourites, and their tests and design-system specimens go. A
   saved `selected_sidebar_item = discovery` opens My machine. Telemetry's
   screen names lose "discovery" in the same change.

Both land after track R merges into `main`.

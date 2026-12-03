import { useEffect, useRef, type ReactNode } from "react";
import { Tabs, TabsIndicator, TabsList, TabsTrigger } from "./ui/tabs";
import { LoaderCircleIcon } from "./icons";
import type { EngineKind } from "../types/engineKinds";

export type CategoryType = "Skills" | "Agents" | "Tools" | "Rules" | "Subagents";

/** Each tab's label. Display only: the `id` stays "Tools" -- it is the
 *  discriminant wired through filterPredicate and the count commands, and
 *  assets.category stays the literal 'tool' in the database. Rename is
 *  display-layer. Global's strip names its budget segments with these too. */
export const TAB_LABELS: Record<Exclude<CategoryType, "Agents">, string> = {
  Skills: "Skills",
  Tools: "MCP servers",
  Rules: "Rules",
  Subagents: "Subagents",
};

interface CategoryFilterCardsProps {
  /** Backend-owned total for the All chip. */
  allCount?: number;
  skillsCount?: number;
  toolsCount?: number;
  rulesCount?: number;
  subagentsCount?: number;
  /** One picked engine's tabs, from `get_engine_kinds`, in the backend's order.
   *  Present, they are the whole strip: every listed kind shows (a modelled
   *  kind at zero included) under its `label ?? TAB_LABELS`, with its backend
   *  count. `allCount` is the backend's `all`. Absent, the strip is the
   *  machine-wide one. */
  kinds?: EngineKind[];
  /** Whether the MCP servers tab stays at zero (default true). Global passes
   *  false: with no engine picked, zero servers is an empty kind like the rest. */
  mcpZeroExempt?: boolean;
  selectedCategory: CategoryType | null;
  onSelectCategory: (category: CategoryType | null) => void;
  loading: boolean;
  /** Drawn at the end of the tabs' row, outside the tablist: Global's unused filter chip. */
  trailing?: ReactNode;
}

const CATEGORY_TAB: Record<EngineKind["category"], Exclude<CategoryType, "Agents">> = {
  skill: "Skills",
  tool: "Tools",
  rule: "Rules",
  subagent: "Subagents",
};

/** The category decision line — M3 filter-chip behaviour on the mono palette.
 *
 *  Empty categories are not rendered. A chip reading `Subagents 0` spends the
 *  decision line on a choice that leads nowhere; absence says the same thing
 *  more quietly. This reverses the previous rule — "chips stay clickable at
 *  zero so filtering into an empty category shows its empty state rather than
 *  dead-ending the control" — which is owner-approved.
 *
 *  Exemption: Tools ("MCP servers") stays visible at zero. For a file-shaped
 *  category, zero means zero and the chip leads nowhere; for MCP, zero is a
 *  true and actionable reading — an engine installed with no server
 *  configured has no tool surface, and no other category can say that. MCP
 *  stage 3 spec §6.2 postdates the hide-at-zero rule above and rules the
 *  exemption for this one chip only; the rule stands unchanged for Skills,
 *  Rules and Subagents.
 *
 *  One piece of that reasoning survives: a chip the user has *selected* stays
 *  rendered even at zero, because otherwise the only control that can clear
 *  the filter disappears and the view is stranded.
 *
 *  There is no Engines tab: an engine is a lens on these tabs, chosen with the
 *  overview card's engines, not a kind beside them (Phase 1 of
 *  docs/plans/2026-11-25-ia-global-by-engine.md). */
export default function CategoryFilterCards({
  allCount,
  skillsCount,
  toolsCount,
  rulesCount,
  subagentsCount,
  kinds,
  mcpZeroExempt = true,
  selectedCategory,
  onSelectCategory,
  loading,
  trailing,
}: CategoryFilterCardsProps) {
  const chips: Array<{ id: CategoryType | null; label: string; count: number | undefined }> = kinds
    ? [
        { id: null, label: "All", count: allCount },
        ...kinds.map((k) => ({
          id: CATEGORY_TAB[k.category],
          label: k.label ?? TAB_LABELS[CATEGORY_TAB[k.category]],
          count: k.count,
        })),
      ]
    : [
        { id: null, label: "All", count: allCount },
        { id: "Skills", label: TAB_LABELS.Skills, count: skillsCount },
        { id: "Tools", label: TAB_LABELS.Tools, count: toolsCount },
        { id: "Rules", label: TAB_LABELS.Rules, count: rulesCount },
        { id: "Subagents", label: TAB_LABELS.Subagents, count: subagentsCount },
      ];

  // A picked engine's listed kinds all show, at zero too: the backend lists a
  // kind only where Hanger models it for that engine.
  const visibleChips = kinds ? [...chips] : chips.filter((chip) => {
    // "All" is the way back to an unfiltered view; it never hides.
    if (chip.id === null) return true;
    // A selected chip stays, or clearing the filter becomes impossible.
    if (selectedCategory === chip.id) return true;
    // undefined means "not counted yet", not "empty" — keep it while loading
    // so chips do not pop in after every scan.
    if (chip.count === undefined) return true;
    // Exemption (see the comment above): zero MCP servers is a finding, not
    // an empty category, so the Tools chip stays even at zero.
    if (chip.id === "Tools" && mcpZeroExempt) return true;
    return chip.count > 0;
  });
  // A selected kind the engine does not list stays, so the filter can be cleared.
  if (kinds && selectedCategory && !visibleChips.some((c) => c.id === selectedCategory)) {
    visibleChips.push({
      id: selectedCategory,
      label: TAB_LABELS[selectedCategory as Exclude<CategoryType, "Agents">] ?? selectedCategory,
      count: 0,
    });
  }

  /* A press on the selected tab clears the filter, as the chips always have.
     Base UI fires onValueChange only on a change, so the re-press is caught
     on the tab itself; every other press arrives through onValueChange. */
  const handleValueChange = (value: unknown) => {
    onSelectCategory(value === "all" ? null : (value as CategoryType));
  };
  const handleTabClick = (id: CategoryType | null) => {
    if (id !== null && selectedCategory === id) onSelectCategory(null);
  };

  /* When the track scrolls (a narrow pane), keep the selected tab in view,
     including a selection made from elsewhere. */
  const listRef = useRef<HTMLDivElement>(null);
  // Scrolls the list's own scrollLeft: scrollIntoView also scrolls every
  // scrollable ancestor, which slid the sideways-scrolling main column.
  useEffect(() => {
    const list = listRef.current;
    const tab = list?.querySelector<HTMLElement>("[data-active]");
    if (!list || !tab) return;
    const l = list.getBoundingClientRect();
    const t = tab.getBoundingClientRect();
    const delta = t.left < l.left ? t.left - l.left : t.right > l.right ? t.right - l.right : 0;
    if (delta !== 0) list.scrollTo?.({ left: list.scrollLeft + delta, behavior: "smooth" });
  }, [selectedCategory]);

  return (
    <Tabs
      value={selectedCategory ?? "all"}
      onValueChange={handleValueChange}
      render={<section />}
      className={`@container w-full min-w-0 font-sans select-none shrink-0${trailing ? " flex items-center gap-2" : ""}`}
    >
      <TabsList ref={listRef} aria-label="Filter by category" className={trailing ? "min-w-0" : undefined}>
        <TabsIndicator />
        {visibleChips.map((chip) => {
          const selected = chip.id === selectedCategory;
          return (
            <TabsTrigger
              key={chip.id ?? "all"}
              value={chip.id ?? "all"}
              onClick={() => handleTabClick(chip.id)}
              // The track scrolls as a last resort; counts stay visible so
              // the label retains the same width from the first measurement.
              className="px-3 @[576px]:px-4"
            >
              <span>{chip.label}</span>
              <span className={`text-micro tabular ${selected ? "text-ink-2" : "text-ink-3"}`}>
                {chip.count === undefined && loading ? <LoaderCircleIcon size={12} active /> : (chip.count ?? 0)}
              </span>
            </TabsTrigger>
          );
        })}
      </TabsList>
      {trailing}
    </Tabs>
  );
}

import type { CSSProperties } from "react";
import { useMessageScroller, useMessageScrollerVisibility } from "@shadcn/react/message-scroller";
import { HoverCard, HoverCardContent, HoverCardTrigger } from "./ui/hover-card";

export interface TickGroup {
  /** The group header's element id, `group-<key>`. */
  id: string;
  /** The header's own words. */
  label: string;
  /** The figure the header shows, or null where it shows none (an engine is
   *  picked, or the group has no backend count, as "Not loaded by" has not). */
  count: number | null;
}

/** A group header's words, as the header and its tick both print them. */
export function groupHead(label: string, count: number | null): string {
  return count === null ? label : `${label} · ${count}`;
}

/**
 * Tick marks beside Global's list, one per group on screen, at T3 Code's
 * place (its TimelineMinimap; Task 1 of docs/plans/2026-11-26-global-list.md)
 * and ChatGPT's turn navigator's behaviour: 24 × 2 bars 12px in from the list
 * area's left edge and centred down it, at rest half length and dim (the group
 * in view three-quarters and brighter), and the whole 48px rail is the hover
 * target: over it, or with a tick keyboard-focused, every bar grows to full
 * length in a short stagger on the spring, and the one under the pointer or
 * focus grows furthest. Scale and opacity only (Tailwind v4 scales through the `scale` property); the tick's own states are `!` so the rail's `has()` rule, which sorts later, cannot flatten the focused tick. ProfilePane draws them only while the lane's left
 * margin is wide enough to hold them (48px). A tick's name is the header's
 * own words, in a HoverCard, and a click jumps to the group's MessageScroller
 * item. With fewer than two groups there is nowhere to jump, so it draws
 * nothing. The first visible ticked item in MessageScroller's document-ordered
 * visibility list is current; before any ticked item is visible, the first
 * rendered group is current.
 */
export default function GroupTicks({ groups }: { groups: TickGroup[] }) {
  const { visibleMessageIds } = useMessageScrollerVisibility();
  const { scrollToMessage } = useMessageScroller();

  if (groups.length < 2) return null;
  const current =
    visibleMessageIds.find((id) => groups.some((group) => group.id === id)) ?? groups[0].id;

  return (
    <nav
      aria-label="Jump to a group"
      className="group/rail absolute left-0 top-1/2 -translate-y-1/2 z-[3] flex flex-col w-12 py-2"
    >
      {groups.map((g, i) => {
        const name = groupHead(g.label, g.count);
        const on = g.id === current;
        return (
          <HoverCard key={g.id}>
            <HoverCardTrigger
              delay={100}
              render={
                <button
                  type="button"
                  aria-label={name}
                  aria-current={on ? "true" : undefined}
                  onClick={() => {
                    scrollToMessage(g.id, { align: "start" });
                  }}
                  className="group/tick flex items-center w-12 h-2 pl-3 cursor-pointer"
                />
              }
            >
              <span
                style={{ "--i": i } as CSSProperties}
                className={`block w-6 h-0.5 rounded-pill bg-ink-2 origin-left transition-[scale,opacity] duration-hover ease-spring group-hover/rail:[transition-delay:calc(var(--i)*12ms)] group-hover/rail:scale-x-100 group-hover/rail:scale-y-100 group-has-[:focus-visible]/rail:scale-x-100 group-has-[:focus-visible]/rail:scale-y-100 group-hover/tick:scale-x-125! group-hover/tick:scale-y-150! group-hover/tick:opacity-100! group-focus-visible/tick:scale-x-125! group-focus-visible/tick:scale-y-150! group-focus-visible/tick:opacity-100! ${
                  on
                    ? "scale-x-75 opacity-90 group-hover/rail:opacity-100 group-has-[:focus-visible]/rail:opacity-100"
                    : "scale-x-50 scale-y-75 opacity-40 group-hover/rail:opacity-70 group-has-[:focus-visible]/rail:opacity-70"
                }`}
              />
            </HoverCardTrigger>
            <HoverCardContent
              side="right"
              align="center"
              sideOffset={8}
              className="whitespace-nowrap px-3 py-2 text-small font-medium text-ink-3"
            >
              {name}
            </HoverCardContent>
          </HoverCard>
        );
      })}
    </nav>
  );
}

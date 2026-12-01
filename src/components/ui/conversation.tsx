/*
 * Trimmed from Vercel AI Elements, conversation.tsx
 * https://github.com/vercel/ai-elements/blob/ca8be600bfd01b3131f9bf6134b51602a71f4374/packages/elements/src/conversation.tsx
 * Copyright 2023 Vercel, Inc.
 * Licensed under the Apache License, Version 2.0 (full text in
 * THIRD-PARTY-NOTICES.md). Copied 2026-11-30 and changed as listed below
 * (Apache-2.0 section 4).
 *
 * Kept: Conversation (a scroll region with role="log" that follows new
 * content), ConversationContent (the column inside it) and
 * ConversationEmptyState (a centred title, description and mark).
 *
 * Changed or removed:
 * - ConversationScrollButton, ConversationDownload, messagesToMarkdown, and
 *   the `ai`, lucide and Button imports they needed: the Ask bar shows
 *   short exchanges, so there is nothing to export and the list is short.
 * - `use-stick-to-bottom` (StickToBottom and its context): Conversation is
 *   the scroll node itself and keeps a small effect of its own. It stays
 *   pinned to the foot while the reader is within a few pixels of it, and
 *   lets go once they scroll up. It jumps rather than animating, so there is
 *   no motion to turn off. The effect runs after each render of the host,
 *   which is when streamed lines arrive; content that grows without a
 *   render (an image loading) is not followed.
 * - ConversationEmptyState has no default title or description: upstream's
 *   English defaults are not Hanger's words, so the host passes its own. The
 *   title is a div, not a heading, so a log does not add to the page outline.
 * - "use client", and the `@repo/shadcn-ui` imports: `cn` is Hanger's own
 *   (src/lib/utils). Spacing and text are Hanger's tokens and type roles.
 *
 * Changed again for the Ask bar (2026-11-30), as an opt-in (`follow={false}`)
 * so the behaviour above stays the default (only the Design system specimen draws it now):
 * - It does not follow the foot. `anchorKey` names the question to pin: when
 *   it changes, the element carrying `data-anchor-key` with that value is
 *   scrolled to the top of the list (a small gap above it), and nothing moves
 *   the list after that, so a long answer grows below the question and the
 *   reader scrolls. The old follow left a long answer at scrollTop 0 with its
 *   tail unseen in the frame run.
 * - A spacer at the foot (`data-conversation-spacer`) is sized on every
 *   render to leave exactly the room the pin needs under a short answer, and
 *   shrinks to nothing once the answer is long enough. It does not count as
 *   content below the view (`showsScrollPill`). It is measured by
 *   subtracting its own height from scrollHeight, never by zeroing it first:
 *   the zeroing made the browser clamp scrollTop, so a status line that
 *   shortened the list slid the pinned question to the foot.
 * - A scroll-to-bottom pill (ConversationScrollButton, upstream's idea in
 *   Hanger's tokens and icons) shows while more than 20px of content sit below the
 *   view, with a small static dot while the run is live. It is sticky inside the scroll node, so there is one element and
 *   `role="log"` stays on the node that scrolls. It jumps; nothing animates.
 */
import type { ComponentProps, ReactNode } from "react";
import { useLayoutEffect, useRef, useState } from "react";
import { cn } from "../../lib/utils";
import { ArrowDownIcon } from "../icons";
import { captionClass, sectionHeadClass } from "../typeRoles";
import { ASK_SCROLL_BOTTOM_LABEL } from "../../utils/agentCopy";

// How far from the foot still counts as being at the foot, in px.
const AT_FOOT = 8;
// How much of the list below the view makes the scroll-to-bottom pill worth showing, in px.
const PILL_BELOW = 20;
// The gap kept above a pinned question, in px.
const ANCHOR_GAP = 8;

/** Whether the scroll-to-bottom pill is worth showing: more than PILL_BELOW px of the content (not the spacer under it)
 *  lie below the view. A short thread has a tall spacer, so scrollHeight alone says "scrollable" when nothing is hidden. */
export const showsScrollPill = (m: { scrollHeight: number; clientHeight: number; scrollTop: number; spacerHeight: number }) =>
  m.scrollHeight - m.spacerHeight - m.clientHeight - m.scrollTop > PILL_BELOW;

export type ConversationProps = Omit<ComponentProps<"div">, "ref"> & {
  /** Stay at the foot while the reader is within a few pixels of it (the default; only the Design system specimen draws it). `false`: pin `anchorKey`
   *  and draw the spacer and the scroll-to-bottom pill (the Ask bar). */
  follow?: boolean;
  /** With `follow={false}`: the `data-anchor-key` of the message to put at the top when this changes. */
  anchorKey?: string;
  /** With `follow={false}`: whether the scroll-to-bottom pill may show. */
  scrollButton?: boolean;
  /** With `follow={false}`: content is still arriving, so the pill carries a small mark saying so. The pill is the only sign
   *  of text growing below the fold. */
  live?: boolean;
};

export const Conversation = ({ className, onScroll, follow = true, anchorKey, scrollButton = true, live = false, children, ...props }: ConversationProps) => {
  const node = useRef<HTMLDivElement>(null);
  const spacer = useRef<HTMLDivElement>(null);
  const pinned = useRef(true);
  const anchored = useRef<string | undefined>(undefined);
  const [below, setBelow] = useState(false);
  const pillShows = (el: HTMLElement) => showsScrollPill({ scrollHeight: el.scrollHeight, clientHeight: el.clientHeight, scrollTop: el.scrollTop, spacerHeight: spacer.current?.offsetHeight ?? 0 });

  // No dependency list on purpose: a streamed line changes the children, not
  // anything this component could name.
  useLayoutEffect(() => {
    const el = node.current;
    if (!el) return;
    if (follow) {
      if (pinned.current) el.scrollTop = el.scrollHeight;
      return;
    }
    const target = anchorKey === undefined ? null : el.querySelector(`[data-anchor-key="${CSS.escape(anchorKey)}"]`);
    if (target && spacer.current) {
      const at = target.getBoundingClientRect().top - el.getBoundingClientRect().top + el.scrollTop - ANCHOR_GAP;
      // The spacer is subtracted, not zeroed: shrinking it first makes the browser clamp scrollTop at the next read.
      const content = el.scrollHeight - spacer.current.offsetHeight;
      spacer.current.style.height = `${Math.max(0, el.clientHeight - (content - at))}px`;
      if (anchored.current !== anchorKey) el.scrollTop = at;
    }
    anchored.current = anchorKey;
    setBelow(pillShows(el));
  });

  return (
    <div
      ref={node}
      role="log"
      className={cn("relative flex-1 overflow-y-auto", className)}
      onScroll={(e) => {
        const el = e.currentTarget;
        pinned.current = el.scrollHeight - el.scrollTop - el.clientHeight <= AT_FOOT;
        if (!follow) setBelow(pillShows(el));
        onScroll?.(e);
      }}
      {...props}
    >
      {children}
      {!follow && (
        <>
          <div ref={spacer} data-conversation-spacer aria-hidden="true" className="shrink-0" />
          {below && scrollButton && (
            <div className="sticky bottom-4 h-0 shrink-0">
              <ConversationScrollButton live={live} onClick={() => node.current && (node.current.scrollTop = node.current.scrollHeight)} />
            </div>
          )}
        </>
      )}
    </div>
  );
};

/** The pill that takes the reader to the foot. Drawn by Conversation while content sits below the view. */
const ConversationScrollButton = ({ onClick, live }: { onClick: () => void; live: boolean }) => (
  <button
    type="button"
    aria-label={ASK_SCROLL_BOTTOM_LABEL}
    onClick={onClick}
    className="absolute bottom-0 left-1/2 flex h-8 w-12 -translate-x-1/2 cursor-pointer items-center justify-center rounded-pill border border-line bg-page text-ink-2 shadow-overlay transition-colors duration-hover hover:text-ink-1 animate-rise"
  >
    <ArrowDownIcon size={14} aria-hidden="true" />
    {/* Static: the mark says "more is coming", and a blinking one would compete with the caret. */}
    {live && <span data-live-dot aria-hidden="true" className="ml-1.5 size-1.5 rounded-pill bg-ink-2" />}
  </button>
);

export type ConversationContentProps = ComponentProps<"div">;

export const ConversationContent = ({ className, ...props }: ConversationContentProps) => (
  <div className={cn("flex flex-col gap-3 p-3", className)} {...props} />
);

export type ConversationEmptyStateProps = Omit<ComponentProps<"div">, "title"> & {
  title: string;
  description?: string;
  icon?: ReactNode;
};

export const ConversationEmptyState = ({
  className,
  title,
  description,
  icon,
  children,
  ...props
}: ConversationEmptyStateProps) => (
  <div
    className={cn("flex size-full flex-col items-center justify-center gap-3 p-8 text-center", className)}
    {...props}
  >
    {children ?? (
      <>
        {icon && <div className="text-ink-3">{icon}</div>}
        <div className="space-y-1">
          <div className={sectionHeadClass}>{title}</div>
          {description && <p className={captionClass}>{description}</p>}
        </div>
      </>
    )}
  </div>
);

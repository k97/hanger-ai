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
 *   the `ai`, lucide and Button imports they needed: the Agent screen shows
 *   one exchange, so there is nothing to export and the pane is short.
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
 */
import type { ComponentProps, ReactNode } from "react";
import { useLayoutEffect, useRef } from "react";
import { cn } from "../../lib/utils";
import { captionClass, sectionHeadClass } from "../typeRoles";

// How far from the foot still counts as being at the foot, in px.
const AT_FOOT = 8;

export type ConversationProps = Omit<ComponentProps<"div">, "ref">;

export const Conversation = ({ className, onScroll, ...props }: ConversationProps) => {
  const node = useRef<HTMLDivElement>(null);
  const pinned = useRef(true);

  // No dependency list on purpose: a streamed line changes the children, not
  // anything this component could name.
  useLayoutEffect(() => {
    const el = node.current;
    if (el && pinned.current) el.scrollTop = el.scrollHeight;
  });

  return (
    <div
      ref={node}
      role="log"
      className={cn("relative flex-1 overflow-y-auto", className)}
      onScroll={(e) => {
        const el = e.currentTarget;
        pinned.current = el.scrollHeight - el.scrollTop - el.clientHeight <= AT_FOOT;
        onScroll?.(e);
      }}
      {...props}
    />
  );
};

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

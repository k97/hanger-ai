/*
 * Trimmed from Vercel AI Elements, tool.tsx
 * https://github.com/vercel/ai-elements/blob/ca8be600bfd01b3131f9bf6134b51602a71f4374/packages/elements/src/tool.tsx
 * Copyright 2023 Vercel, Inc.
 * Licensed under the Apache License, Version 2.0 (full text in
 * THIRD-PARTY-NOTICES.md). Copied 2026-11-29 and changed as listed below
 * (Apache-2.0 section 4).
 *
 * Kept: Tool (the container) and ToolHeader (icon and title).
 *
 * Changed or removed:
 * - ToolContent, ToolInput, ToolOutput, the status badge with its labels and
 *   icons, the collapsible, the chevron, getStatusBadge, and the CodeBlock
 *   (shiki) and `ai` imports they needed. A tool line here is a name with no
 *   completion state, so ToolHeader takes no `state` and `type`.
 * - Tool is a plain div, and ToolHeader a plain div, not a trigger: nothing
 *   opens, so nothing becomes a tab stop.
 * - The title is required and arrives already worded by the host; upstream
 *   derives one from the part's type.
 * - "use client", and the `@repo/shadcn-ui` and lucide imports: `cn` is
 *   Hanger's own (src/lib/utils) and the mark is Hanger's icon set.
 * - Spacing, the radius and the border are Hanger's tokens; the title takes
 *   the caption role it had before this component.
 */
import type { ComponentProps } from "react";
import { cn } from "../../lib/utils";
import { WrenchScrewdriverIcon } from "../icons";
import { captionClass } from "../typeRoles";

export type ToolProps = ComponentProps<"div">;

export const Tool = ({ className, ...props }: ToolProps) => (
  <div className={cn("w-full rounded-control border border-line", className)} {...props} />
);

export type ToolHeaderProps = ComponentProps<"div"> & {
  title: string;
};

export const ToolHeader = ({ className, title, ...props }: ToolHeaderProps) => (
  <div className={cn("flex w-full items-center gap-2 px-2.5 py-1.5", className)} {...props}>
    <WrenchScrewdriverIcon size={14} className="shrink-0 text-ink-3" aria-hidden="true" />
    <span className={captionClass}>{title}</span>
  </div>
);

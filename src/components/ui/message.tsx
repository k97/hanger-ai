/*
 * Trimmed from Vercel AI Elements, message.tsx
 * https://github.com/vercel/ai-elements/blob/ca8be600bfd01b3131f9bf6134b51602a71f4374/packages/elements/src/message.tsx
 * Copyright 2023 Vercel, Inc.
 * Licensed under the Apache License, Version 2.0 (full text in
 * THIRD-PARTY-NOTICES.md). Copied 2026-11-30 and changed as listed below
 * (Apache-2.0 section 4).
 *
 * Kept: Message (the row, set apart by who it is from) and MessageContent
 * (the body, with the person's own message in a plate and the answer plain).
 *
 * Changed or removed:
 * - MessageActions, MessageAction, the version branches (MessageBranch and
 *   its parts), MessageResponse and its Streamdown, cjk, code, math and
 *   mermaid imports, MessageToolbar, and the Button, ButtonGroup, Tooltip,
 *   `ai` and lucide imports they needed. The Agent screen shows one exchange with no actions, and model
 *   text is drawn as plain text, never parsed as markup, so no markdown or
 *   highlighter dependency comes with this file.
 * - `from` is "user" or "assistant", not the `ai` UIMessage role.
 * - "use client", and the `@repo/shadcn-ui` imports: `cn` is Hanger's own
 *   (src/lib/utils). The plate takes Hanger's plane, radius and ink, and the
 *   text takes the body role; upstream's `is-user:dark` class is dropped
 *   because Hanger has no per-element dark theme.
 */
import type { HTMLAttributes } from "react";
import { cn } from "../../lib/utils";
import { rowValueClass } from "../typeRoles";

export type MessageProps = HTMLAttributes<HTMLDivElement> & {
  from: "user" | "assistant";
};

export const Message = ({ className, from, ...props }: MessageProps) => (
  <div
    className={cn(
      "group flex w-full max-w-[95%] flex-col gap-2",
      from === "user" ? "is-user ml-auto justify-end" : "is-assistant",
      className,
    )}
    {...props}
  />
);

export type MessageContentProps = HTMLAttributes<HTMLDivElement>;

export const MessageContent = ({ className, ...props }: MessageContentProps) => (
  <div
    className={cn(
      rowValueClass,
      "flex w-fit min-w-0 max-w-full flex-col gap-2 overflow-hidden",
      "group-[.is-user]:ml-auto group-[.is-user]:rounded-control group-[.is-user]:bg-plane-2 group-[.is-user]:px-3 group-[.is-user]:py-2",
      className,
    )}
    {...props}
  />
);

/*
 * Trimmed from Vercel AI Elements, prompt-input.tsx
 * https://github.com/vercel/ai-elements/blob/ca8be600bfd01b3131f9bf6134b51602a71f4374/packages/elements/src/prompt-input.tsx
 * Copyright 2023 Vercel, Inc.
 * Licensed under the Apache License, Version 2.0 (full text in
 * THIRD-PARTY-NOTICES.md). Copied 2026-11-29 and changed as listed below
 * (Apache-2.0 section 4).
 *
 * Kept: PromptInput (a form), PromptInputBody, PromptInputTextarea,
 * PromptInputFooter, PromptInputSubmit, with upstream's names and anatomy.
 *
 * Changed or removed:
 * - Everything else in the 1,463-line original: the attachment and
 *   referenced-source state, the provider and controller, drag-and-drop and
 *   paste, the file input, the header, tools, menus, select, hover card,
 *   command palette, speech button and model selector, and the nanoid and
 *   `ai` imports that served them.
 * - "use client", and the `@repo/shadcn-ui` imports: `cn` is Hanger's own
 *   (src/lib/utils).
 * - PromptInput hands the form event straight to `onSubmit` (upstream
 *   collects form data and attachments first), and keeps no input of its own.
 *   `groupClassName` styles the group inside the form (the Ask bar drops its
 *   border and padding at rest, when the group is the pill's one line).
 * - InputGroup, InputGroupAddon and InputGroupTextarea come from the shadcn
 *   registry upstream; their one-line roles are inlined here as the
 *   container, the footer and the field, in Hanger's tokens (the container
 *   carries the border, the field is borderless inside it).
 * - PromptInputTextarea drops the Enter-submits handler, the Backspace
 *   attachment removal, the paste handler, the default placeholder, the
 *   content-sizing field and its height bounds, and the form field name:
 *   Enter stays a newline, the host sets the rows, and the host owns the value.
 * - PromptInputSubmit drops the status icon, the stop handling and the
 *   variant and size props; the host passes its label as children and its
 *   look as className. Its type stays "submit", as upstream's own note says.
 */
import type { ComponentProps, HTMLAttributes } from "react";
import { cn } from "../../lib/utils";

export type PromptInputProps = Omit<HTMLAttributes<HTMLFormElement>, "onSubmit"> & {
  onSubmit: NonNullable<HTMLAttributes<HTMLFormElement>["onSubmit"]>;
  groupClassName?: string;
};

export const PromptInput = ({ className, groupClassName, onSubmit, children, ...props }: PromptInputProps) => (
  <form
    className={cn("w-full", className)}
    onSubmit={(event) => {
      event.preventDefault();
      onSubmit(event);
    }}
    {...props}
  >
    <div
      role="group"
      data-slot="input-group"
      className={cn("flex w-full min-w-0 flex-col rounded-control border border-line-2 bg-page p-1", groupClassName)}
    >
      {children}
    </div>
  </form>
);

export type PromptInputBodyProps = HTMLAttributes<HTMLDivElement>;

export const PromptInputBody = ({ className, ...props }: PromptInputBodyProps) => (
  <div className={cn("contents", className)} {...props} />
);

export type PromptInputTextareaProps = ComponentProps<"textarea">;

export const PromptInputTextarea = ({ className, ...props }: PromptInputTextareaProps) => (
  <textarea
    data-slot="input-group-control"
    className={cn(
      "w-full flex-1 resize-none rounded-inner border-0 bg-page px-2.5 py-1.5 font-sans text-base-app text-ink-1 placeholder:text-ink-3",
      className,
    )}
    {...props}
  />
);

export type PromptInputFooterProps = HTMLAttributes<HTMLDivElement>;

export const PromptInputFooter = ({ className, ...props }: PromptInputFooterProps) => (
  <div
    data-align="block-end"
    className={cn("order-last flex w-full items-center justify-between gap-1 px-1.5 pb-1.5", className)}
    {...props}
  />
);

export type PromptInputSubmitProps = ComponentProps<"button">;

export const PromptInputSubmit = ({ className, ...props }: PromptInputSubmitProps) => (
  <button type="submit" className={className} {...props} />
);

/*
 * Trimmed from Vercel AI Elements, confirmation.tsx
 * https://github.com/vercel/ai-elements/blob/ca8be600bfd01b3131f9bf6134b51602a71f4374/packages/elements/src/confirmation.tsx
 * Copyright 2023 Vercel, Inc.
 * Licensed under the Apache License, Version 2.0 (full text in
 * THIRD-PARTY-NOTICES.md). Copied 2026-11-29 and changed as listed below
 * (Apache-2.0 section 4).
 *
 * Kept: Confirmation, ConfirmationTitle, ConfirmationRequest,
 * ConfirmationActions, ConfirmationAction, and upstream's rules that
 * Confirmation draws nothing without an approval and that the request and
 * the actions show only while approval is requested.
 *
 * Changed or removed:
 * - ConfirmationAccepted and ConfirmationRejected: a decision here leaves
 *   the list, so no accepted or rejected state is drawn.
 * - The `ai` ToolUIPart state type: `state` is the two values this screen
 *   uses, and the approval type is cut to what it reads.
 * - Alert and AlertDescription, and Button: Confirmation is a plain group
 *   (not role "alert", which would announce each proposal as an interruption),
 *   ConfirmationTitle a span, and ConfirmationAction a plain button that
 *   takes the host's look as className (Hanger's mini button tier) in place
 *   of upstream's fixed size.
 * - "use client", and the `@repo/shadcn-ui` imports: `cn` is Hanger's own
 *   (src/lib/utils).
 */
import type { ComponentProps, ReactNode } from "react";
import { createContext, useContext, useMemo } from "react";
import { cn } from "../../lib/utils";

type Approval = { id: string; approved?: boolean; reason?: string } | undefined;

export type ConfirmationState = "approval-requested" | "approval-responded";

interface ConfirmationContextValue {
  approval: Approval;
  state: ConfirmationState;
}

const ConfirmationContext = createContext<ConfirmationContextValue | null>(null);

const useConfirmation = () => {
  const context = useContext(ConfirmationContext);

  if (!context) {
    throw new Error("Confirmation components must be used within Confirmation");
  }

  return context;
};

export type ConfirmationProps = ComponentProps<"div"> & {
  approval?: Approval;
  state: ConfirmationState;
};

export const Confirmation = ({ className, approval, state, ...props }: ConfirmationProps) => {
  const contextValue = useMemo(() => ({ approval, state }), [approval, state]);

  if (!approval) {
    return null;
  }

  return (
    <ConfirmationContext.Provider value={contextValue}>
      <div role="group" className={cn("flex flex-col gap-2", className)} {...props} />
    </ConfirmationContext.Provider>
  );
};

export type ConfirmationTitleProps = ComponentProps<"span">;

export const ConfirmationTitle = ({ className, ...props }: ConfirmationTitleProps) => (
  <span className={cn("inline", className)} {...props} />
);

export interface ConfirmationRequestProps {
  children?: ReactNode;
}

export const ConfirmationRequest = ({ children }: ConfirmationRequestProps) => {
  const { state } = useConfirmation();

  // Only show when approval is requested
  if (state !== "approval-requested") {
    return null;
  }

  return children;
};

export type ConfirmationActionsProps = ComponentProps<"div">;

export const ConfirmationActions = ({ className, ...props }: ConfirmationActionsProps) => {
  const { state } = useConfirmation();

  // Only show when approval is requested
  if (state !== "approval-requested") {
    return null;
  }

  return <div className={cn("flex items-center justify-end gap-2 self-end", className)} {...props} />;
};

export type ConfirmationActionProps = ComponentProps<"button">;

export const ConfirmationAction = (props: ConfirmationActionProps) => <button type="button" {...props} />;

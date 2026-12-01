import { useEffect, useRef, useState, type ReactNode } from "react";
import { ArrowPathRoundedSquareIcon, CheckIcon, Square2StackIcon } from "./icons";
import { miniIconBtnClass } from "./miniButton";
import { Tooltip, TooltipContent, TooltipTrigger } from "./ui/tooltip";
import { captionClass } from "./typeRoles";
import { cn } from "../lib/utils";
import type { Answer } from "../types/agent";
import * as copy from "../utils/agentCopy";
import { answerTimeLabel, answerTimeTitle } from "../utils/agentLines";

/** How long the button says "Copied" before it offers the copy again. */
const COPIED_MS = 2000;

/** An icon-only button: the label is its name, and the same words are its tip. */
export function ActionButton({ label, onClick, children }: { label: string; onClick: () => void; children: ReactNode }) {
  return (
    <Tooltip>
      <TooltipTrigger render={<span className="inline-flex shrink-0" />}>
        <button type="button" aria-label={label} className={miniIconBtnClass} onClick={onClick}>
          {children}
        </button>
      </TooltipTrigger>
      <TooltipContent side="top">{label}</TooltipContent>
    </Tooltip>
  );
}

/** The clipboard write and the "Copied" window after it: `copied` turns true only once the clipboard took the text. */
export function useCopy(onCopied?: () => void) {
  const [copied, setCopied] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const copyText = (text: string) => {
    navigator.clipboard?.writeText(text).then(
      () => {
        setCopied(true);
        onCopied?.();
        window.clearTimeout(timer.current);
        timer.current = window.setTimeout(() => setCopied(false), COPIED_MS);
      },
      () => {},
    );
  };
  return { copied, copyText };
}

/**
 * The row under the last answer: two icon buttons, copy its text or ask the same question again, and at the right
 * edge when the answer was produced (`at`, ms since the epoch; no time, no element). Copy puts the answer's text blocks
 * on the clipboard, joined by a blank line, exactly as the model wrote them; a reference (an asset, an engine or a
 * proposal) is not text and is left out. The icon turns into a check, and the button's name and a live region say
 * "Copied", only once the clipboard accepted the write. The answer is model text and is only ever handed on as a
 * string, never parsed.
 */
export function AskActions({ answer, at, onRetry, onCopied }: { answer: Answer; at?: number; onRetry: () => void; onCopied?: () => void }) {
  const { copied, copyText } = useCopy(onCopied);
  const text = answer.blocks.flatMap((b) => (b.kind === "text" ? [b.text] : [])).join("\n\n");

  return (
    <div data-testid="ask-actions" className="flex items-center gap-1.5">
      {text !== "" && (
        <ActionButton label={copied ? copy.ASK_COPIED : copy.ASK_COPY_ANSWER} onClick={() => copyText(text)}>
          {copied ? <CheckIcon size={14} aria-hidden="true" /> : <Square2StackIcon size={14} aria-hidden="true" />}
        </ActionButton>
      )}
      <ActionButton label={copy.ASK_TRY_AGAIN} onClick={onRetry}>
        <ArrowPathRoundedSquareIcon size={14} aria-hidden="true" />
      </ActionButton>
      {copied && <span role="status" className="sr-only">{copy.ASK_COPIED}</span>}
      {at !== undefined && (
        <time dateTime={new Date(at).toISOString()} title={answerTimeTitle(at)} className={cn(captionClass, "ml-auto")}>
          {answerTimeLabel(at)}
        </time>
      )}
    </div>
  );
}

import { useEffect, useRef, useState } from "react";
import { cn } from "../lib/utils";
import { miniBtnClass } from "./miniButton";
import type { Answer } from "../types/agent";
import * as copy from "../utils/agentCopy";

/** How long the button says "Copied" before it offers the copy again. */
const COPIED_MS = 2000;

/**
 * The row under the last answer: copy its text, or ask the same question again. Copy puts the answer's text blocks
 * on the clipboard, joined by a blank line, exactly as the model wrote them; a reference (an asset, an engine or a
 * proposal) is not text and is left out. "Copied" appears only once the clipboard accepted the write. The
 * answer is model text and is only ever handed on as a string, never parsed.
 */
export function AskActions({ answer, onRetry, onCopied }: { answer: Answer; onRetry: () => void; onCopied?: () => void }) {
  const [copied, setCopied] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);

  const text = answer.blocks.flatMap((b) => (b.kind === "text" ? [b.text] : [])).join("\n\n");
  const copyAnswer = () => {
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

  return (
    <div className="flex gap-1.5">
      {text !== "" && (
        <button type="button" className={miniBtnClass} onClick={copyAnswer}>
          {/* Both labels share one cell so the button holds the wider one's width; the one not showing is invisible and out of the name. */}
          <span className="inline-grid justify-items-center">
            <span aria-hidden={copied || undefined} className={cn("col-start-1 row-start-1", copied && "invisible")}>{copy.ASK_COPY_ANSWER}</span>
            <span aria-hidden={!copied || undefined} className={cn("col-start-1 row-start-1", !copied && "invisible")}>{copy.ASK_COPIED}</span>
          </span>
        </button>
      )}
      <button type="button" className={miniBtnClass} onClick={onRetry}>
        {copy.ASK_TRY_AGAIN}
      </button>
    </div>
  );
}

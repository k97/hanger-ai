import { Fragment, useState } from "react";
import { ChevronDownIcon } from "./icons";
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from "./ui/collapsible";
import { Tool, ToolHeader } from "./ui/tool";
import { captionClass } from "./typeRoles";
import { cn } from "../lib/utils";
import type { Narration } from "../hooks/useAgentRun";
import * as copy from "../utils/agentCopy";

/**
 * What a run did before it answered, as one group under the question (P1 of
 * docs/plans/2026-12-01-ask-streaming-and-ai-elements.md). While the run works the header is the shimmering
 * "Working" line, open, with a line for each tool step so far; once the answer starts it closes itself, and when the
 * run is over it reads "Worked for 12s" (the measured time) or, for a chat opened from disk, "2 steps". A click
 * on the header wins over all of that from then on. The steps are Hanger's own tool titles and, for a search, the words
 * the person used, as Hanger sent them (`details`, by position; checked in Rust, drawn as text), and between them the text
 * a reply said while it ran tools (`narration`, drawn as the plain text it is, at the step it came before). The header
 * cannot say which step is running: the stream reports a call when it starts and when it is done, and the line has no
 * state of its own yet.
 *
 * `answered` is "the answer has begun": text has started to stream or the validated answer is in. It closes the group and
 * stops the shimmer, which waits for the first word and is back when that text turns out to be narration.
 */
export function AskSteps({ calls, details, live, answered, workedMs, narration = [] }: { calls: readonly string[]; details?: readonly (string | null)[]; live: boolean; answered: boolean; workedMs?: number; narration?: readonly Narration[] }) {
  // null until the person clicks; then their choice stands.
  const [toggled, setToggled] = useState<boolean | null>(null);
  const hasSteps = calls.length > 0;
  if (!live && !hasSteps) return null;
  const open = toggled ?? (live && !answered);
  const label = live ? copy.AGENT_RUNNING : workedMs !== undefined ? copy.workedLine(workedMs) : copy.stepsLine(calls.length);
  const words = <span className={(!answered && live && "animate-shimmer") || undefined}>{label}</span>;
  const said = (from: number, to: number) =>
    narration.map((n, j) => (n.at >= from && n.at < to ? <p key={`said-${j}`} className={cn(captionClass, "whitespace-pre-wrap break-words py-0.5")}>{n.text}</p> : null));

  if (!hasSteps) {
    return (
      <div data-testid="ask-steps" className={captionClass}>
        {words}
      </div>
    );
  }
  return (
    <Collapsible data-testid="ask-steps" open={open} onOpenChange={setToggled}>
      <CollapsibleTrigger className={cn(captionClass, "inline-flex items-center gap-1 rounded-control hover:text-ink-1")}>
        {words}
        <ChevronDownIcon size={12} className={cn("shrink-0", !open && "-rotate-90")} aria-hidden="true" />
      </CollapsibleTrigger>
      <CollapsibleContent className="mt-1 flex flex-col">
        {calls.map((tool, i) => (
          <Fragment key={i}>
            {said(i, i + 1)}
            <Tool className="border-0">
              <ToolHeader className="px-0 py-0.5" title={copy.stepLine(tool, details?.[i])} />
            </Tool>
          </Fragment>
        ))}
        {said(calls.length, Infinity)}
      </CollapsibleContent>
    </Collapsible>
  );
}

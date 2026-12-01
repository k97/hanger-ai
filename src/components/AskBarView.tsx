import { Fragment, useLayoutEffect, useState, type ComponentProps, type CSSProperties, type KeyboardEvent, type ReactNode, type RefObject } from "react";
import { Reference, type AskHost } from "./AgentReference";
import { AskActions } from "./AskActions";
import { AskSteps } from "./AskSteps";
import { ArrowUpIcon, ChatBubbleOvalLeftIcon, ChevronDownIcon, ClockIcon, CollapseIcon, ExpandIcon, PencilSquareIcon, StopIcon } from "./icons";
import ModelPicker, { type ModelLists } from "./ModelPicker";
import OverflowMenu from "./OverflowMenu";
import ProposalBand from "./ProposalBand";
import { miniBtnClass } from "./miniButton";
import { Conversation, ConversationContent } from "./ui/conversation";
import { DropdownMenuItem } from "./ui/dropdown-menu";
import { Message, MessageContent } from "./ui/message";
import { PromptInput, PromptInputBody, PromptInputFooter, PromptInputSubmit, PromptInputTextarea } from "./ui/prompt-input";
import { Tooltip, TooltipContent, TooltipTrigger } from "./ui/tooltip";
import { captionClass, groupLabelClass, quietLineClass } from "./typeRoles";
import { cn } from "../lib/utils";
import type { Turn } from "../hooks/useAgentRun";
import type { AgentSetup, Answer, StartErrorCode, ThreadSummary } from "../types/agent";
import type { AiProvider } from "../utils/aiKeysClient";
import type { Suggestion } from "../utils/askSuggestions";
import * as copy from "../utils/agentCopy";
import { outcomeLine, providerText, startErrorLine, threadTimeLabel } from "../utils/agentLines";
import { APPROVE, DECLINE } from "../utils/proposalCopy";

/**
 * The floating Ask bar, drawn from what it is given (plan R1 to R15 of
 * docs/plans/2026-11-30-floating-ask-plan.md; AskBar.tsx wires it to the
 * thread hook, and the Design system page draws every state of it). One
 * elevated surface: at rest a pill holding the field alone; open, a card
 * with the field as its foot. The card shows suggested questions before a
 * thread exists and the conversation after. A model's text is drawn as text
 * and never parsed. Expanded, the bar is the full-screen chat of the content column (the same thread and field).
 * No key is typed here: with none saved the card sends
 * the person to Settings.
 */

/** Height of the list inside the floating card; full screen lets it fill the column instead. */
const LIST_CLASS = "h-80";
/** Full screen's reading column and its composer: one cap, centred. At 1024px the column is the width minus its gutters. */
const COLUMN_CLASS = "mx-auto w-full max-w-[44rem]";

/** Where the field's text begins: the form's padding (`px-1.25` in the card, `px-3` in full screen), the group's 1px border
 *  and the field's `p-3`. The status lines and the action buttons start here, so the no-key line reads as the field's
 *  own first line. */
const fieldInset = (full: boolean) => (full ? "px-[25px]" : "px-[18px]");

const warnClass = "font-sans text-small text-state-warning leading-caption";
const iconBtnClass =
  "size-7 shrink-0 inline-flex items-center justify-center rounded-pill text-ink-3 cursor-pointer transition-colors duration-hover hover:bg-plane-2 hover:text-ink-1 disabled:cursor-default disabled:opacity-50 disabled:hover:bg-transparent disabled:hover:text-ink-3";
const chipClass =
  "h-7 max-w-[22rem] gap-1.5 px-1.5 inline-flex items-center rounded-control font-sans text-small text-ink-2 cursor-pointer transition-colors duration-hover hover:text-ink-1 disabled:cursor-default disabled:opacity-50 disabled:hover:text-ink-2";

/** What full screen hands the left sidebar to draw in place of its own list: the same threads and the same load
 *  handler as the header menu, so the two cannot disagree. */
export interface AskHistory {
  threads: readonly ThreadSummary[];
  /** The chat on screen, if it is one of the listed. */
  currentId: string | null;
  /** A run is live: the menu is disabled then, and so are the rows. */
  disabled: boolean;
  onOpen: (id: string) => void;
}

export interface AskBarViewProps extends Pick<AskHost, "resolveAsset" | "resolveEngine" | "pending" | "onDecide" | "isBusy" | "onOpenSettings"> {
  /** The card is showing: the field is focused, or a thread is open. Closed is the pill alone. */
  open: boolean;
  /** Full screen (the Expand toggle): with `open`, the bar fills the content column instead of floating. */
  expanded: boolean;
  /** What a question is about, named by the host; the header says "About {name}". */
  subjectName: string;
  setup: AgentSetup | null;
  setupFailed: boolean;
  /** With `setupFailed`: the store holding the preferences would not open. */
  settingsUnreadable?: boolean;
  /** `set_agent_provider` refused the pick. */
  pickFailed?: boolean;
  /** A chat from the history list would not load. */
  threadFailed?: boolean;
  turns: readonly Turn[];
  startError: StartErrorCode | null;
  question: string;
  suggestions: readonly Suggestion[];
  allSuggestions: readonly Suggestion[];
  /** The newest threads the backend lists; the history icon shows only when there is one. */
  threads: readonly ThreadSummary[];
  /** The sidebar is open and lists the history while this bar is full screen, so the header drops its clock. */
  historyInSidebar?: boolean;
  /** For the history menu's relative times; the wired bar leaves it out. */
  now?: number;
  fieldRef: RefObject<HTMLTextAreaElement | null>;
  surfaceRef?: RefObject<HTMLDivElement | null>;
  /** The field took focus, or the surface was clicked while closed. */
  onOpen: () => void;
  onQuestion: (q: string) => void;
  /** A chip, the field's Enter and Send all come here with the text to ask. */
  onSend: (text: string) => void;
  onStop: () => void;
  onNewChat: () => void;
  onToggleExpand: () => void;
  onOpenThread: (id: string) => void;
  /** A row of the model menu: the vendor and the model together. */
  onPick: (provider: AiProvider, model: string) => void;
  /** The menu's Auto row: forget the pick and let the backend choose again. */
  onAuto?: () => void;
  /** The model menu opened: the host loads each keyed vendor's list the first time and keeps it. */
  onModels?: () => void;
  /** What the host has of each vendor's models; a vendor it has not asked for is drawn as loading. */
  models?: ModelLists;
  onRetry: () => void;
  /** The answer's text reached the clipboard (the host counts it; nothing about the text is passed). */
  onCopied?: () => void;
  onCheckAgain: () => void;
}

/** An icon-only button with its tooltip; the label is also its accessible name. */
function IconButton({ label, hint, children, className, submit, ...rest }: { label: string; hint?: string; children: ReactNode; className?: string; submit?: boolean } & Omit<ComponentProps<"button">, "aria-label" | "children" | "className">) {
  return (
    <Tooltip>
      <TooltipTrigger render={<span className="inline-flex shrink-0" />}>
        {submit ? (
          <PromptInputSubmit aria-label={label} className={className ?? iconBtnClass} {...rest}>
            {children}
          </PromptInputSubmit>
        ) : (
          <button type="button" aria-label={label} className={className ?? iconBtnClass} {...rest}>
            {children}
          </button>
        )}
      </TooltipTrigger>
      <TooltipContent side="top">{hint ? `${label} ${hint}` : label}</TooltipContent>
    </Tooltip>
  );
}

function HistoryMenu({ threads, now, disabled, onOpenThread, iconOnly }: { threads: readonly ThreadSummary[]; now: number; disabled: boolean; onOpenThread: (id: string) => void; iconOnly?: boolean }) {
  return (
    <OverflowMenu
      ariaLabel={copy.ASK_HISTORY_LABEL}
      align="left"
      className="w-72 rounded-plane p-1"
      trigger={(p) => (
        <button
          type="button"
          {...p}
          aria-label={copy.ASK_HISTORY_LABEL}
          disabled={disabled}
          className={cn(iconBtnClass, iconOnly ? "border border-line" : "w-auto gap-0.5 px-1.5")}
        >
          <ClockIcon size={14} aria-hidden="true" />
          {!iconOnly && <ChevronDownIcon size={12} aria-hidden="true" />}
        </button>
      )}
    >
      {() =>
        threads.length === 0 ? (
          <DropdownMenuItem disabled>{copy.ASK_NO_CHATS_LINE}</DropdownMenuItem>
        ) : (
          threads.slice(0, 30).map((t) => (
            <DropdownMenuItem key={t.threadId} onClick={() => onOpenThread(t.threadId)}>
              <span className="min-w-0 flex-1 truncate">{t.title}</span>
              <span className={`${captionClass} shrink-0`}>{threadTimeLabel(t.startedMs, now)}</span>
            </DropdownMenuItem>
          ))
        )
      }
    </OverflowMenu>
  );
}

/** The history as the left sidebar's body while the bar is full screen: the rows are the sidebar's own repository rows. */
export function AskHistoryList({ history, now = Date.now() }: { history: AskHistory; now?: number }) {
  return (
    <>
      <div className={`flex items-center px-2.5 pt-[11px] pb-[5px] ${groupLabelClass}`}>{copy.ASK_HISTORY_LABEL}</div>
      {history.threads.length === 0 ? (
        <div className="px-3 py-2 text-small leading-caption text-ink-3">{copy.ASK_NO_CHATS_LINE}</div>
      ) : (
        <div className="flex flex-col gap-px">
          {history.threads.slice(0, 30).map((t) => {
            const current = t.threadId === history.currentId;
            return (
              <button
                key={t.threadId}
                type="button"
                disabled={history.disabled}
                aria-disabled={history.disabled || undefined}
                aria-current={current ? "true" : undefined}
                onClick={() => history.onOpen(t.threadId)}
                className={`flex h-8 w-full items-center gap-2 rounded-pill px-3 text-left transition-colors duration-nav ease-spring disabled:cursor-default ${
                  current ? "bg-sidebar-sel text-sidebar-sel-ink" : "text-sidebar-ink hover:bg-sidebar-sel cursor-pointer disabled:opacity-50 disabled:hover:bg-transparent"
                }`}
              >
                <span className={`min-w-0 flex-1 truncate text-base-app ${current ? "font-medium" : ""}`}>{t.title}</span>
                <span className={`text-small tabular font-flex shrink-0 ${current ? "text-sidebar-sel-ink opacity-70" : "text-ink-3"}`}>{threadTimeLabel(t.startedMs, now)}</span>
              </button>
            );
          })}
        </div>
      )}
    </>
  );
}

/** The caret of a reply still arriving: drawn after the last word, hidden from a screen reader and from a copy. */
const Caret = () => <span data-ask-caret aria-hidden="true" className="animate-caret ml-0.5 inline-block h-[1em] w-0.5 bg-ink-1 align-baseline" />;

function AnswerBlocks({ answer, host, caret = false }: { answer: Answer; host: Pick<AskHost, "resolveAsset" | "resolveEngine" | "pending">; caret?: boolean }) {
  return (
    <Message from="assistant">
      <MessageContent data-testid="ask-answer">
        {answer.blocks.map((b, i) =>
          b.kind === "text" ? (
            <p key={i} className="whitespace-pre-wrap break-words">
              {b.text}
              {caret && i === answer.blocks.length - 1 && <Caret />}
            </p>
          ) : (
            <Reference key={i} block={b} host={host} />
          ),
        )}
      </MessageContent>
    </Message>
  );
}

export function AskBarView(props: AskBarViewProps) {
  const { open, expanded, setup, setupFailed, turns, startError, question, fieldRef } = props;
  const [scrolled, setScrolled] = useState(false);
  const full = open && expanded;
  const now = props.now ?? Date.now();

  const last = turns.length > 0 ? turns[turns.length - 1] : null;
  const run = last?.run ?? null;
  const live = run !== null && (run.phase === "starting" || run.phase === "running");
  // Text is arriving and the answer is not in yet: the log is busy, so a screen reader waits for it instead of reading each word.
  const streaming = run?.phase === "running" && run.answer === null && run.preview !== undefined && run.preview.text.trim() !== "";
  const noKey = !setupFailed && setup !== null && setup.selected === null;
  const ready = !setupFailed && setup !== null && !noKey;
  const tooLong = [...question].length > copy.QUESTION_CAP;
  const text = question.trim();
  const canSend = ready && !live && text !== "" && !tooLong;
  const send = () => {
    if (canSend) props.onSend(text);
  };

  // The field grows with its text up to a few lines. happy-dom has no layout, so this reads 0 there and stays out of the way.
  useLayoutEffect(() => {
    const el = fieldRef.current;
    if (!el) return;
    el.style.height = "auto";
    if (el.scrollHeight > 0) el.style.height = `${el.scrollHeight}px`;
  }, [fieldRef, question, open, full]);

  const onKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    // An IME's Enter confirms a composition; it is not a send.
    if (e.key !== "Enter" || e.shiftKey || e.nativeEvent.isComposing || e.keyCode === 229) return;
    e.preventDefault();
    send();
  };

  const filed = turns.flatMap((t) => (t.run.phase === "running" || t.run.phase === "finished" ? t.run.filedProposalIds : []));
  const waiting = props.pending?.proposals.filter((p) => filed.includes(p.id)) ?? [];
  const errLine = startError ? startErrorLine(startError, setup?.selected ?? null) : null;
  const lastProvider = last?.provider ?? setup?.selected ?? null;
  // Only a rejected key stays rejected on a second ask; any other failure (busy, a 500, a cut reply) may not.
  const outcome = run?.phase === "finished" ? run.outcome : null;
  const detail = outcome?.kind === "failed" ? outcome.detail : undefined;
  const retry = outcome?.kind === "cancelled" || (outcome?.kind === "failed" && outcome.code !== "authentication_failed");
  const providerSaid = providerText(detail);

  const statusLines: ReactNode[] = [];
  if (noKey) statusLines.push(<p key="nokey" className={captionClass}>{copy.NO_KEY_LINE}</p>);
  if (tooLong) statusLines.push(<p key="long" className={warnClass}>{copy.QUESTION_TOO_LONG_LINE}</p>);
  if (setupFailed) statusLines.push(<p key="setup" className={captionClass}>{props.settingsUnreadable ? copy.SETTINGS_UNREADABLE_LINE : copy.READINESS_FAILED_LINE}</p>);
  else if (setup === null) statusLines.push(<p key="setup" className={captionClass}>{copy.READINESS_PENDING_LINE}</p>);
  if (props.pickFailed) statusLines.push(<p key="pick" className={warnClass}>{copy.PICK_FAILED_LINE}</p>);
  if (props.threadFailed) statusLines.push(<p key="thread" className={warnClass}>{copy.ASK_THREAD_FAILED_LINE}</p>);
  if (errLine) statusLines.push(<p key="err" className={warnClass}>{errLine}</p>);
  if (run?.phase === "finished") {
    statusLines.push(
      <p key="outcome" className={run.outcome.kind === "failed" ? warnClass : captionClass}>
        {outcomeLine(run.outcome, run.turns, run.tokens, lastProvider)}
      </p>,
    );
    // The provider's text is untrusted: a text node, clamped, the whole of it in the title.
    if (providerSaid) {
      statusLines.push(
        <p key="provider" title={providerSaid} className={cn(quietLineClass, "line-clamp-2 break-words")}>
          {providerSaid}
        </p>,
      );
    }
  }

  const stopButton = (
    <IconButton
      label={copy.ASK_STOP_LABEL}
      className="size-8 shrink-0 inline-flex items-center justify-center rounded-pill bg-fill text-on-fill cursor-pointer transition-colors duration-hover aria-disabled:cursor-default aria-disabled:opacity-50"
      aria-disabled={run?.phase !== "running" ? true : undefined}
      onClick={() => run?.phase === "running" && props.onStop()}
    >
      <StopIcon size={14} aria-hidden="true" />
    </IconButton>
  );
  const sendButton = (
    <IconButton
      label={copy.ASK_SEND_LABEL}
      className="size-8 shrink-0 inline-flex items-center justify-center rounded-pill bg-fill text-on-fill cursor-pointer transition-colors duration-hover disabled:cursor-default disabled:opacity-50"
      disabled={!canSend}
      submit
    >
      <ArrowUpIcon size={16} aria-hidden="true" />
    </IconButton>
  );

  const picker = setup && !setupFailed ? (
    <ModelPicker setup={setup} models={props.models ?? {}} live={live} fieldRef={fieldRef} onOpen={() => props.onModels?.()} onPick={props.onPick} onAuto={() => props.onAuto?.()} onOpenSettings={props.onOpenSettings} />
  ) : null;

  const empty = turns.length === 0;
  const chipsRow = (
    <div data-testid="ask-chips" className="flex items-start gap-1.5 px-3 pb-1 pt-3">
      {/* Full screen's header already carries History. */}
      {props.threads.length > 0 && !full && <HistoryMenu threads={props.threads} now={now} disabled={false} onOpenThread={props.onOpenThread} iconOnly />}
      {/* One row and no measuring: the list wraps inside a one-chip height, so what does not fit is clipped, and "All suggestions" lists every question. */}
      <div className="flex h-7 min-w-0 flex-1 flex-wrap justify-between gap-x-1.5 overflow-hidden">
        {props.suggestions.map((s) => (
          <button key={s.id} type="button" className={chipClass} disabled={!ready} onClick={() => props.onSend(s.text)}>
            <ChatBubbleOvalLeftIcon size={14} className="shrink-0" aria-hidden="true" />
            <span className="truncate">{s.text}</span>
          </button>
        ))}
      </div>
      <OverflowMenu
        ariaLabel={copy.ASK_ALL_SUGGESTIONS}
        align="right"
        className="w-[24rem] rounded-plane p-1"
        trigger={(p) => (
          <button type="button" {...p} className={cn(chipClass, "shrink-0 gap-1 rounded-pill border border-line px-2.5")} disabled={!ready}>
            {copy.ASK_ALL_SUGGESTIONS}
            <ChevronDownIcon size={12} aria-hidden="true" />
          </button>
        )}
      >
        {() => props.allSuggestions.map((s) => (
          <DropdownMenuItem key={s.id} onClick={() => props.onSend(s.text)}>
            <span className="truncate">{s.text}</span>
          </DropdownMenuItem>
        ))}
      </OverflowMenu>
    </div>
  );

  const card = open && (
    <div data-testid="ask-card" className={cn("flex flex-col", full && "min-h-0 flex-1")}>
      {empty && !full ? (
        !noKey && chipsRow
      ) : (
        <>
          {/* Full screen: thick blur without the thick bottom shade (at 40px the 32px shade read as a gradient that stepped to the page), a page-toned fill (dark's glass fill is darker than the page) and a permanent --line bottom border. Inline so no utility order can lose. */}
          <div style={full ? ({ "--glass-depth": "transparent", "--glass-fill": "var(--glass-fill-bar)" } as CSSProperties) : undefined} className={cn("flex h-10 shrink-0 items-center gap-1 border-b px-2 transition-colors duration-hover", full && "ask-glass ask-glass-thick", full || scrolled ? "border-line" : "border-transparent")}>
            {!(full && props.historyInSidebar) && <HistoryMenu threads={props.threads} now={now} disabled={live} onOpenThread={props.onOpenThread} />}
            {full ? <span className="flex-1" /> : <span className={`${captionClass} min-w-0 flex-1 truncate`}>{copy.askSubjectLine(props.subjectName)}</span>}
            <IconButton label={copy.ASK_NEW_CHAT_LABEL} hint={copy.ASK_NEW_CHAT_KEY} disabled={live} onClick={props.onNewChat}>
              <PencilSquareIcon size={14} aria-hidden="true" />
            </IconButton>
            <IconButton label={expanded ? copy.ASK_COLLAPSE_LABEL : copy.ASK_EXPAND_LABEL} onClick={props.onToggleExpand}>
              {expanded ? <CollapseIcon size={14} aria-hidden="true" /> : <ExpandIcon size={14} aria-hidden="true" />}
            </IconButton>
          </div>
          <Conversation
            follow={false}
            live={live}
            anchorKey={last?.key}
            aria-busy={streaming || undefined}
            aria-label={copy.AGENT_LABEL}
            className={full ? "min-h-0 flex-1" : cn("flex-none", LIST_CLASS)}
            onScroll={(e) => setScrolled(e.currentTarget.scrollTop > 0)}
          >
            <ConversationContent className={cn("gap-3 px-4 pb-2 pt-3", full && COLUMN_CLASS)}>
              {turns.map((t, i) => {
                const calls = t.run.phase === "running" || t.run.phase === "finished" ? t.run.toolCalls : [];
                const details = t.run.phase === "running" || t.run.phase === "finished" ? t.run.toolDetails : undefined;
                const answer = t.run.phase === "running" || t.run.phase === "finished" ? t.run.answer : null;
                const narration = t.run.phase === "running" || t.run.phase === "finished" ? t.run.narration : undefined;
                // The reply still arriving, in the answer's own slot and element: the validated answer takes its place there, and
                // a paragraph with the same words is the same node, so nothing is redrawn.
                const previewText = t.run.phase === "running" && answer === null && t.run.preview && t.run.preview.text.trim() !== "" ? t.run.preview.text : null;
                const shown: Answer | null = answer ?? (previewText !== null ? { blocks: [{ kind: "text", text: previewText }], shortened: false } : null);
                const earlier = t.run.phase === "finished" && i < turns.length - 1 && t.run.outcome.kind !== "answered";
                const turnLive = t.run.phase === "starting" || t.run.phase === "running";
                const actionable = answer !== null && i === turns.length - 1 && t.run.phase === "finished" && t.run.outcome.kind === "answered";
                return (
                  <Fragment key={t.key}>
                    <Message from="user" data-anchor-key={t.key}>
                      <MessageContent>
                        <p className="whitespace-pre-wrap break-words">{t.question}</p>
                      </MessageContent>
                    </Message>
                    <AskSteps calls={calls} details={details} live={turnLive} answered={shown !== null} workedMs={t.workedMs} narration={narration} />
                    {shown && <AnswerBlocks answer={shown} host={props} caret={answer === null} />}
                    {answer?.shortened && <p className={captionClass}>{copy.ASK_SHORTENED_LINE}</p>}
                    {actionable && <AskActions answer={answer} at={t.answeredAt} onRetry={props.onRetry} onCopied={props.onCopied} />}
                    {earlier && t.run.phase === "finished" && (
                      <p className={t.run.outcome.kind === "failed" ? warnClass : captionClass}>
                        {outcomeLine(t.run.outcome, t.run.turns, t.run.tokens, t.provider ?? setup?.selected ?? null)}
                      </p>
                    )}
                  </Fragment>
                );
              })}
            </ConversationContent>
          </Conversation>
          {/* Nothing asked yet: the chips sit above the field so the column is not blank. */}
          {empty && !noKey && <div className={COLUMN_CLASS}>{chipsRow}</div>}
        </>
      )}
      {waiting.length > 0 && (
        <div className={cn("px-3 pb-2", full && COLUMN_CLASS)}>
          <ProposalBand proposals={waiting} onDecide={props.onDecide} isBusy={props.isBusy} approveLabel={APPROVE} declineLabel={DECLINE} />
        </div>
      )}
    </div>
  );
  const actions = open && (noKey || setupFailed || retry) && (
    <div className={cn("flex gap-1.5 pb-1.5", fieldInset(full), full && COLUMN_CLASS)}>
      {noKey && (
        <button type="button" className={miniBtnClass} onClick={props.onOpenSettings}>
          {copy.OPEN_SETTINGS_LABEL}
        </button>
      )}
      {setupFailed && (
        <button type="button" className={miniBtnClass} onClick={props.onCheckAgain}>
          {copy.CHECK_AGAIN}
        </button>
      )}
      {retry && (
        <button type="button" className={miniBtnClass} onClick={props.onRetry}>
          {copy.ASK_TRY_AGAIN}
        </button>
      )}
    </div>
  );
  // Mounted whether or not the card is: a live region that appears with its text is not reliably announced.
  const shown = open ? statusLines : null;

  return (
    <div
      data-testid="ask-bar"
      // Full screen sits exactly on the shell's sheet (same box, `sheetClass` in App.tsx) and takes its radius with a clip, so the
      // glass header cannot square the corners; the transparent 1px border keeps the sheet's own outline visible around it.
      className={full ? "pointer-events-auto absolute inset-x-0 bottom-0 top-9 z-20 flex overflow-hidden rounded-plane border border-transparent" : "pointer-events-none absolute inset-x-0 bottom-10 z-20 flex justify-center"}
    >
      <div
        ref={props.surfaceRef}
        data-testid="ask-surface"
        className={cn(
          "flex flex-col font-sans",
          // Full screen paints nothing: the shell's sheet is the ground, corners included, under the 36px cap.
          full
            ? "h-full w-full"
            : cn(
                "pointer-events-auto w-[min(100%-1rem,43rem)] border border-line ask-glass shadow-overlay transition-colors duration-hover",
                // Open, the field's own group shows focus; the pill has no group, so it steps its own border. The open card is the
                // thick material and materialises as it opens; the pill is the thin one.
                open ? "rounded-plane ask-glass-thick animate-materialize" : "rounded-pill focus-within:border-line-2",
              ),
        )}
        onClick={() => !open && props.onOpen()}
      >
        {card}
        <div role="status" aria-live="polite" className={cn("flex flex-col gap-0.5", open && statusLines.length > 0 && `${fieldInset(full)} pb-1 pt-2`, full && COLUMN_CLASS)}>
          {shown}
          {/* Said here for a screen reader; the sighted line is the steps group's shimmering header in the log. */}
          {open && live && <p className="sr-only">{copy.AGENT_RUNNING}</p>}
        </div>
        {actions}
        <PromptInput
          onSubmit={send}
          // Open in the card, the group's radius is the card's minus its border and this padding: 16 - 1 - 5 = 10, `rounded-soft`.
          className={open ? (full ? cn("px-3 pb-4 pt-1.5", COLUMN_CLASS) : "px-1.25 pb-1.25 pt-1.5") : "flex min-h-11 items-center px-4 py-1.5"}
          groupClassName={
            open
              ? cn("border-line p-0 transition-colors duration-hover focus-within:border-line-2", full ? "rounded-plane ask-glass ask-glass-thick" : "rounded-soft bg-plane")
              : "flex-row items-center gap-2 rounded-pill border-0 bg-transparent p-0"
          }
        >
          <PromptInputBody>
            <PromptInputTextarea
              ref={fieldRef}
              data-ask-field
              data-testid="ask-field"
              aria-label={copy.ASK_PLACEHOLDER}
              aria-keyshortcuts="Meta+J"
              rows={1}
              // Open, the group is an auto-height column, where a flex basis of 0 ignores the height the layout effect sets: the field
              // sizes from that height (`flex-none`) and scrolls past six lines. The pill is a row and fills it.
              // Paints nothing, so its radius is only the focus outline's: the group's, one border in.
              className={cn("min-w-0 max-h-36 bg-transparent leading-body aria-disabled:cursor-default", open ? cn("flex-none p-3", full ? "rounded-plane" : "rounded-soft") : "flex-1 rounded-pill px-0 py-1.5")}
              placeholder={live ? copy.ASK_LIVE_PLACEHOLDER : copy.ASK_PLACEHOLDER}
              value={question}
              // Not `disabled`: WKWebView sends no click to a disabled field, so a person with no key could never open the card.
              readOnly={noKey}
              aria-disabled={noKey || undefined}
              onFocus={props.onOpen}
              onChange={(e) => props.onQuestion(e.target.value)}
              onKeyDown={onKeyDown}
            />
          </PromptInputBody>
          {open ? (
            <PromptInputFooter>
              {picker}
              <span className="ml-auto inline-flex">{live ? stopButton : sendButton}</span>
            </PromptInputFooter>
          ) : (
            <kbd className="inline-flex h-5 shrink-0 items-center rounded-pill border border-line px-1.5 font-sans text-micro text-ink-3">{copy.ASK_OPEN_KEY}</kbd>
          )}
        </PromptInput>
      </div>
    </div>
  );
}

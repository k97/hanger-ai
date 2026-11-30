import { useEffect, useId, useState, type ReactNode } from "react";
import EngineLabel from "./EngineLabel";
import ListRow, { type ListRowKind } from "./ListRow";
import ProposalBand from "./ProposalBand";
import { miniBtnClass, miniBtnFillClass, miniSetClass } from "./miniButton";
import { Conversation, ConversationContent, ConversationEmptyState } from "./ui/conversation";
import { Message, MessageContent } from "./ui/message";
import { PromptInput, PromptInputBody, PromptInputFooter, PromptInputSubmit, PromptInputTextarea } from "./ui/prompt-input";
import { Tool, ToolHeader } from "./ui/tool";
import { captionClass, rowLabelClass, rowProseClass, sectionHeadClass } from "./typeRoles";
import { useAgentRun, type RunState } from "../hooks/useAgentRun";
import type { AgentSetup, Block, Outcome, StartErrorCode, Subject } from "../types/agent";
import type { PendingProposals, Preview } from "../types/mcpProposals";
import type { AiProvider } from "../utils/aiKeysClient";
import * as copy from "../utils/agentCopy";
import { APPROVE, DECLINE, askLine } from "../utils/proposalCopy";

/**
 * The Agent panel (Task 14b; option C of docs/plans/2026-11-28-phaseB-surface-layout.md,
 * revamped for providers in 0.9.2): one panel for every state of an ask, mounted by the
 * inspector's Agent tab and by the rail's Agent screen. It fills its container, so 384px
 * and 640px are the host's width, not a prop. `AgentPanelView` draws a state it is given
 * (the Design system page's specimens); `AgentPanel` wires it to `useAgentRun`. Names come
 * from the host's resolvers, which read the backend; a model's text is drawn as plain text
 * and never parsed. No key is typed here: with none saved the panel sends the person to
 * Settings (`onOpenSettings`).
 */

export interface AssetRef {
  name: string;
  kind: ListRowKind;
}

export interface AgentPanelHost {
  /** What the question is about, named by the host ("My machine", an engine, an asset). */
  subjectName: string;
  /** Backend names for the ids an answer carries; `null` is "not known". */
  resolveAsset: (id: string) => AssetRef | null;
  resolveEngine: (id: string) => { name: string } | null;
  /** The approval surface's waiting proposals and decision (the App's own). */
  pending: PendingProposals | null;
  onDecide: (p: Preview, approve: boolean) => void;
  isBusy: (id: string) => boolean;
  /** Settings' AI keys section, for the person with no key (the host routes; the panel does not). */
  onOpenSettings: () => void;
}

export interface AgentPanelViewProps extends AgentPanelHost {
  setup: AgentSetup | null;
  setupFailed: boolean;
  /** With `setupFailed`: the store holding the preferences would not open. */
  settingsUnreadable?: boolean;
  run: RunState;
  /** What was asked and of whom, as it was at Ask: the field and the picker are live again once a run ends. */
  asked: { question: string; provider: AiProvider } | null;
  startError: StartErrorCode | null;
  question: string;
  onQuestion: (q: string) => void;
  onAsk: () => void;
  onCancel: () => void;
  onPick: (provider: AiProvider) => void;
  onCheckAgain: () => void;
  /** `set_agent_provider` refused the pick. */
  pickFailed?: boolean;
  /** Cancel was clicked and the run has not finished yet. */
  cancelling?: boolean;
  /** The last run asked this very question: Ask waits for a different one. */
  askSpent?: boolean;
}

const warnClass = "font-sans text-small text-state-warning leading-caption";

/** The line, whether Ask may run, and whether no provider has a key, from one walk, so they cannot disagree.
 *  A provider with no model stored names itself alone: the run picks a default. */
function setupState(s: AgentSetup): { line: string | null; ready: boolean; noKey: boolean } {
  if (s.selected === null) return { line: copy.NO_KEY_LINE, ready: false, noKey: true };
  if (s.busy) return { line: copy.AGENT_BUSY_LINE, ready: false, noKey: false };
  const model = s.providers.find((p) => p.provider === s.selected)?.model ?? null;
  return { line: copy.readyLine(model, copy.providerName(s.selected)), ready: true, noKey: false };
}

/** `null` for the two codes the setup line already says (the wired panel asks it again). */
function startErrorLine(code: StartErrorCode, provider: AiProvider | null): string | null {
  switch (code) {
    case "empty_question":
      return copy.EMPTY_QUESTION_LINE;
    case "question_too_long":
      return copy.QUESTION_TOO_LONG_LINE;
    case "busy":
      return copy.AGENT_BUSY_LINE;
    case "not_found":
      return copy.NOT_FOUND_LINE;
    case "unknown_engine":
      return copy.UNKNOWN_ENGINE_LINE;
    case "not_scanned_yet":
      return copy.NOT_SCANNED_LINE;
    case "store_unreadable":
      return copy.STORE_UNREADABLE_LINE;
    case "not_saved":
      return copy.NOT_SAVED_LINE;
    case "no_executable":
      return copy.NO_EXECUTABLE_LINE;
    case "no_model":
      return copy.NO_MODEL_LINE;
    // `prepare` asked the provider for its models and was refused or could not reach it: the failed-run lines.
    case "authentication_failed":
    case "rate_limited":
    case "provider_error":
    case "unreachable":
      return provider ? copy.failedLine(code, copy.providerName(provider)) : copy.FAILED_LINE;
    case "no_key":
    case "settings_unreadable":
      return null;
    default:
      return copy.FAILED_LINE;
  }
}

function outcomeLine(o: Outcome, turns: number | null, tokens: number | null, provider: AiProvider | null): string {
  switch (o.kind) {
    case "answered":
      return copy.answeredLine(turns, tokens);
    case "tokens_reached":
      return copy.tokensReachedLine;
    case "turns_reached":
      return copy.turnsReachedLine;
    case "cancelled":
      return copy.CANCELLED_LINE;
    case "timed_out":
      return copy.TIMED_OUT_LINE;
    case "failed":
      return provider ? copy.failedLine(o.code, copy.providerName(provider)) : copy.FAILED_LINE;
  }
}

const selectClass = "h-[26px] max-w-56 px-2 rounded-control border border-line-2 bg-page text-small text-ink-1 font-sans cursor-pointer";

function Reference({ block, host }: { block: Exclude<Block, { kind: "text" }>; host: AgentPanelHost }) {
  if (block.kind === "asset") {
    const a = host.resolveAsset(block.asset_id);
    return a ? (
      <ListRow kind={a.kind} name={a.name} reach={null} testId="agent-ref-asset" />
    ) : (
      <span className={captionClass}>{copy.UNAVAILABLE_LINE}</span>
    );
  }
  if (block.kind === "engine") {
    const e = host.resolveEngine(block.engine_id);
    return e ? (
      <EngineLabel engineKey={block.engine_id} engineName={e.name} size={14} className="text-base-app text-ink-1">
        {e.name}
      </EngineLabel>
    ) : (
      <span className={captionClass}>{copy.UNAVAILABLE_LINE}</span>
    );
  }
  const p = host.pending?.proposals.find((q) => q.id === block.proposal_id);
  return <span className={p ? sectionHeadClass : captionClass}>{p ? askLine(p) : copy.UNAVAILABLE_LINE}</span>;
}

export function AgentPanelView(props: AgentPanelViewProps) {
  const { setup, setupFailed, run, asked, startError, question } = props;
  const questionId = useId();
  const pickerId = useId();
  const live = run.phase === "starting" || run.phase === "running";
  // A failed ask beats a stale answer: `setup` may still hold the last good one.
  const state = setup ? setupState(setup) : null;
  const failedLine = props.settingsUnreadable ? copy.SETTINGS_UNREADABLE_LINE : copy.READINESS_FAILED_LINE;
  // Pending is not a finding: until the first ask answers, the line says it is out.
  const line = setupFailed ? failedLine : (state?.line ?? (setup === null ? copy.READINESS_PENDING_LINE : null));
  const noKey = !setupFailed && state?.noKey === true;
  const ready = !setupFailed && state !== null && state.ready && props.askSpent !== true;
  // Run with: only a provider that holds a key can be picked, and only a person with two has a choice.
  const keyed = setup?.providers.filter((p) => p.state !== "none") ?? [];
  const picker = !setupFailed && setup !== null && keyed[1] !== undefined;
  const errLine = startError ? startErrorLine(startError, setup?.selected ?? null) : null;
  const filed = run.phase === "running" || run.phase === "finished" ? run.filedProposalIds : [];
  const waiting = props.pending?.proposals.filter((p) => filed.includes(p.id)) ?? [];
  const toolCalls = run.phase === "running" || run.phase === "finished" ? run.toolCalls : [];
  const answer = run.phase === "running" || run.phase === "finished" ? run.answer : null;
  const exchange = run.phase !== "idle";
  // The one submit, for the button and for Cmd+Enter: Cancel while a run can be cancelled, nothing while one is
  // live otherwise, Ask only when ready.
  const submit = () => {
    if (live) {
      if (run.phase === "running" && !props.cancelling) props.onCancel();
    } else if (ready) props.onAsk();
  };

  return (
    <div data-testid="agent-panel" className="flex flex-col gap-4 font-sans">
      <div className="flex flex-col gap-1">
        <span className={rowLabelClass}>{copy.AGENT_ABOUT_LABEL}</span>
        <span className={sectionHeadClass}>{props.subjectName}</span>
      </div>

      {picker && (
        <div className="flex items-center gap-2">
          <label htmlFor={pickerId} className={rowLabelClass}>
            {copy.AGENT_PICKER_LABEL}
          </label>
          <select
            id={pickerId}
            className={selectClass}
            value={setup.selected ?? ""}
            disabled={live}
            onChange={(e) => props.onPick(e.target.value as AiProvider)}
          >
            {keyed.map((p) => (
              <option key={p.provider} value={p.provider}>
                {copy.providerName(p.provider)}
              </option>
            ))}
          </select>
        </div>
      )}

      <Conversation className="max-h-96 min-h-24 flex-none rounded-control border border-line">
        {exchange ? (
          <ConversationContent>
            {asked && (
              <Message from="user">
                <span className={`${captionClass} self-end`}>{copy.YOU_LABEL}</span>
                <MessageContent>
                  <p className="whitespace-pre-wrap break-words">{asked.question}</p>
                </MessageContent>
              </Message>
            )}
            {toolCalls.map((t, i) => (
              <Tool key={i}>
                <ToolHeader title={copy.toolTitle(t)} />
              </Tool>
            ))}
            {answer && (
              <Message from="assistant">
                <span className={captionClass}>{copy.AGENT_LABEL}</span>
                <MessageContent data-testid="agent-answer">
                  {answer.blocks.map((b, i) =>
                    b.kind === "text" ? (
                      <p key={i} className={`${rowProseClass} whitespace-pre-wrap break-words`}>
                        {b.text}
                      </p>
                    ) : (
                      <Reference key={i} block={b} host={props} />
                    ),
                  )}
                </MessageContent>
              </Message>
            )}
          </ConversationContent>
        ) : (
          <ConversationEmptyState title={copy.EMPTY_CONVERSATION_TITLE} description={copy.EMPTY_CONVERSATION_LINE} />
        )}
      </Conversation>

      <ProposalBand proposals={waiting} onDecide={props.onDecide} isBusy={props.isBusy} approveLabel={APPROVE} declineLabel={DECLINE} />

      {/* The one status region: the setup, progress, a refused start and the outcome are all announced from here.
          The tool lines and the answer are the conversation's own log, so the two never nest. */}
      <div role="status" aria-live="polite" className="flex flex-col gap-1">
        {line && <p className={captionClass}>{line}</p>}
        {props.pickFailed && <p className={warnClass}>{copy.PICK_FAILED_LINE}</p>}
        {live && <span className={sectionHeadClass}>{copy.AGENT_RUNNING}</span>}
        {errLine && <p className={warnClass}>{errLine}</p>}
        {run.phase === "finished" && (
          <p className={run.outcome.kind === "failed" ? warnClass : captionClass}>
            {outcomeLine(run.outcome, run.turns, run.tokens, asked?.provider ?? setup?.selected ?? null)}
          </p>
        )}
      </div>
      {noKey && (
        <div className={miniSetClass}>
          <button type="button" className={miniBtnClass} onClick={props.onOpenSettings}>
            {copy.OPEN_SETTINGS_LABEL}
          </button>
        </div>
      )}
      {setupFailed && (
        <div className={miniSetClass}>
          <button type="button" className={miniBtnClass} onClick={props.onCheckAgain}>
            {copy.CHECK_AGAIN}
          </button>
        </div>
      )}

      <div className="flex flex-col gap-1">
        <label htmlFor={questionId} className={rowLabelClass}>
          {copy.AGENT_QUESTION_LABEL}
        </label>
        <PromptInput onSubmit={submit}>
          <PromptInputBody>
            <PromptInputTextarea
              id={questionId}
              rows={3}
              className="resize-y"
              placeholder={copy.AGENT_QUESTION_PLACEHOLDER}
              value={question}
              disabled={live}
              onChange={(e) => props.onQuestion(e.target.value)}
              // Enter is a newline: a keystroke that starts a billable run is not one a person means by accident.
              onKeyDown={(e) => {
                if (e.key === "Enter" && e.metaKey) {
                  e.preventDefault();
                  submit();
                }
              }}
            />
          </PromptInputBody>
          <PromptInputFooter>
            {/* One button through Ask, Cancel and the finish, so keyboard focus stays on it; aria-disabled
                (not disabled) while there is nothing to cancel yet, as a disabled button drops focus. */}
            <PromptInputSubmit
              className={`${live ? miniBtnClass : miniBtnFillClass} disabled:opacity-50 disabled:cursor-default aria-disabled:opacity-50 aria-disabled:cursor-default`}
              disabled={!live && !ready}
              aria-disabled={live && (run.phase !== "running" || props.cancelling === true) ? true : undefined}
            >
              {live ? copy.AGENT_CANCEL : copy.AGENT_ASK}
            </PromptInputSubmit>
          </PromptInputFooter>
        </PromptInput>
      </div>
    </div>
  );
}

/** Remounted when the subject changes: the hook no longer follows a subject, so this is what keeps the panel to
 *  one subject's answer (the unmount cancels the run, as a subject change did). Goes with the panel in Task 6. */
export default function AgentPanel(props: { subject: Subject } & AgentPanelHost) {
  return <AgentPanelBody key={JSON.stringify(props.subject)} {...props} />;
}

function AgentPanelBody({ subject, ...host }: { subject: Subject } & AgentPanelHost) {
  const { setup, setupFailed, settingsUnreadable, refreshSetup, pickProvider, turns, startError, ask, stop, newThread } = useAgentRun();
  // The panel shows the one run, as before: every ask is a thread of its own.
  const run: RunState = turns.slice(-1)[0]?.run ??{ phase: "idle" };
  const [question, setQuestion] = useState("");
  const [asked, setAsked] = useState<AgentPanelViewProps["asked"]>(null);
  const [pickFailed, setPickFailed] = useState(false);
  const [cancelling, setCancelling] = useState(false);

  useEffect(() => setCancelling(false), [run.phase]);

  // The Cancel button becomes Ask when the run ends, so the second click of a
  // double-click on Cancel would start a billable run with the same question.
  // Set while rendering, not in an effect, so there is no frame where it is live.
  const [spent, setSpent] = useState<string | null>(null);
  const [seenPhase, setSeenPhase] = useState(run.phase);
  if (run.phase !== seenPhase) {
    setSeenPhase(run.phase);
    if (run.phase === "finished") setSpent(question);
  }

  // The setup line a refused start names is already on screen once the setup is asked again.
  useEffect(() => {
    if (startError === "no_key" || startError === "settings_unreadable") void refreshSetup();
  }, [startError, refreshSetup]);

  const pick = (provider: AiProvider) => {
    setPickFailed(false);
    pickProvider(provider).catch(() => setPickFailed(true));
  };

  return (
    <AgentPanelView
      {...host}
      setup={setup}
      setupFailed={setupFailed}
      settingsUnreadable={settingsUnreadable}
      run={run}
      asked={asked}
      startError={startError}
      question={question}
      onQuestion={setQuestion}
      onAsk={() => {
        if (setup?.selected) setAsked({ question, provider: setup.selected });
        newThread();
        void ask(question, subject);
      }}
      onCancel={() => {
        setCancelling(true);
        void stop();
      }}
      cancelling={cancelling}
      askSpent={spent === question}
      pickFailed={pickFailed}
      onPick={pick}
      onCheckAgain={() => void refreshSetup()}
    />
  );
}

/**
 * The inspector's Agent tab body. Mounted on the first visit and then kept, only
 * hidden (until its subject changes): unmounting would cancel a live run and ask the setup again (a login
 * shell) every time a person glanced at Details.
 */
export function AgentTabPanel({ active, subjectKey, children }: { active: boolean; subjectKey?: string; children: ReactNode }) {
  // The subject the mounted panel was last visible for. A hidden panel whose
  // subject has moved on is dropped, not re-pointed: re-pointing would ask
  // the setup (and cancel its run) for a tab nobody is looking at.
  const [seen, setSeen] = useState<string | null | undefined>(null);
  useEffect(() => {
    if (active) setSeen(subjectKey);
  }, [active, subjectKey]);
  return (
    <div role="tabpanel" id="panel-agent" aria-labelledby="tab-agent" hidden={!active} className="px-[18px] py-3.5">
      {(active || (seen !== null && seen === subjectKey)) && children}
    </div>
  );
}

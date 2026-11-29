import { useEffect, useId, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import EngineLabel from "./EngineLabel";
import ListRow, { type ListRowKind } from "./ListRow";
import ProposalBand from "./ProposalBand";
import { miniBtnClass, miniBtnFillClass, miniSetClass } from "./miniButton";
import { PromptInput, PromptInputBody, PromptInputFooter, PromptInputSubmit, PromptInputTextarea } from "./ui/prompt-input";
import { Tool, ToolHeader } from "./ui/tool";
import { captionClass, rowLabelClass, rowProseClass, sectionHeadClass } from "./typeRoles";
import { useAgentRun, type RunState } from "../hooks/useAgentRun";
import type { AgentReadiness, Block, Outcome, StartErrorCode, Subject } from "../types/agent";
import type { PendingProposals, Preview } from "../types/mcpProposals";
import * as copy from "../utils/agentCopy";
import { APPROVE, DECLINE, askLine } from "../utils/proposalCopy";

/**
 * The Agent panel (Task 14b; option C of docs/plans/2026-11-28-phaseB-surface-layout.md):
 * one panel for every state of an ask, mounted by the inspector's Agent tab and
 * by the rail's Agent screen. It fills its container, so 384px and 640px are
 * the host's width, not a prop. `AgentPanelView` draws a state it is given
 * (the Design system page's specimens); `AgentPanel` wires it to
 * `useAgentRun`. Names come from the host's resolvers, which read the backend;
 * a model's text is drawn as plain text and never parsed.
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
}

export interface AgentPanelViewProps extends AgentPanelHost {
  readiness: AgentReadiness | null;
  readinessFailed: boolean;
  /** With `readinessFailed`: the store holding the engine pick would not open. */
  settingsUnreadable?: boolean;
  run: RunState;
  startError: StartErrorCode | null;
  question: string;
  onQuestion: (q: string) => void;
  onAsk: () => void;
  onCancel: () => void;
  onPick: (engineId: string) => void;
  onCheckAgain: () => void;
  /** `set_preference` refused the pick. */
  pickFailed?: boolean;
  /** Cancel was clicked and the run has not finished yet. */
  cancelling?: boolean;
  /** The last run asked this very question: Ask waits for a different one. */
  askSpent?: boolean;
}

const warnClass = "font-sans text-small text-state-warning leading-caption";

/** The line, whether Ask may run and whether a check could not be made (Check again), from one walk, so they cannot disagree. */
function readinessState(r: AgentReadiness): { line: string; ready: boolean; again: boolean; keyExport?: true } {
  const no = (line: string, again = false) => ({ line, ready: false, again });
  if (r.engine_id === null) return no(copy.AGENT_PICKER_EMPTY);
  const engine = copy.engineName(r.engine_id);
  if (!r.installed) return no(copy.notInstalledLine(engine));
  if (r.version.kind === "unknown") return no(copy.versionUnknownLine(engine), true);
  if (!r.version.ok) return no(copy.needsUpdateLine(engine, r.version.version));
  if (r.key === "none") {
    if (r.subscription === "unknown") return no(copy.subscriptionUnknownLine(engine), true);
    // Both no-key lines end in "Add this line", so the export line follows; Check again is for after they have.
    return { ...no(r.subscription === "yes" ? copy.subscriptionLine(engine) : copy.NO_KEY_LINE, true), keyExport: true };
  }
  return r.busy ? no(copy.AGENT_BUSY_LINE) : { line: copy.readyLine(engine), ready: true, again: false };
}

function startErrorLine(code: StartErrorCode): string | null {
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
    // The readiness line already says these, and the wired panel asks it again.
    case "no_engine":
    case "not_installed":
    case "needs_update":
    case "no_key":
    case "settings_unreadable":
    case "version_unknown":
      return null;
    default:
      return copy.FAILED_LINE;
  }
}

function outcomeLine(o: Outcome, turns: number | null, tokens: number | null, engine: string): string {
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
      return copy.failedLine(o.code, engine);
  }
}

/** The line a person adds to their shell profile, with Copy. It is a placeholder: nothing here reads, takes or shows a key. */
function KeyExport() {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const t = setTimeout(() => setCopied(false), 1500);
    return () => clearTimeout(t);
  }, [copied]);
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-start gap-2">
        <code className="min-w-0 flex-1 select-all break-all rounded-inner bg-plane px-2 py-1.5 font-mono text-small text-ink-1 leading-code">
          {copy.KEY_EXPORT_LINE}
        </code>
        <button
          type="button"
          className={`${miniBtnClass} shrink-0`}
          onClick={() => navigator.clipboard?.writeText(copy.KEY_EXPORT_LINE).then(() => setCopied(true), () => {})}
        >
          {copied ? copy.COPIED_LABEL : copy.COPY_LABEL}
        </button>
      </div>
      <p className={captionClass}>{copy.NO_KEY_NOTE}</p>
    </div>
  );
}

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
  const { readiness, readinessFailed, run, startError, question } = props;
  const questionId = useId();
  const picked = readiness?.engine_id ?? null;
  const engine = picked ? copy.engineName(picked) : copy.engineName(copy.AGENT_ENGINES[0].id);
  const live = run.phase === "starting" || run.phase === "running";
  // A failed ask beats a stale answer: `readiness` may still hold the last good one.
  const state = readiness ? readinessState(readiness) : null;
  const failedLine = props.settingsUnreadable ? copy.SETTINGS_UNREADABLE_LINE : copy.READINESS_FAILED_LINE;
  // Pending is not a finding: until the first ask answers, the line says it is out.
  const line = readinessFailed ? failedLine : (state?.line ?? (readiness === null ? copy.READINESS_PENDING_LINE : null));
  const checkAgain = readinessFailed || state?.again === true;
  const keyExport = !readinessFailed && state?.keyExport === true;
  const ready = !readinessFailed && state !== null && state.ready && props.askSpent !== true;
  const errLine = startError ? startErrorLine(startError) : null;
  const filed = run.phase === "running" || run.phase === "finished" ? run.filedProposalIds : [];
  const waiting = props.pending?.proposals.filter((p) => filed.includes(p.id)) ?? [];
  const answer = run.phase === "running" || run.phase === "finished" ? run.answer : null;
  // The one submit: Cancel while a run can be cancelled, nothing while one is live otherwise, Ask only when ready.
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

      <fieldset className="flex flex-col gap-1.5 min-w-0" disabled={live}>
        <legend className={`${rowLabelClass} mb-1.5`}>{copy.AGENT_PICKER_LABEL}</legend>
        {copy.AGENT_ENGINES.map((e) => (
          <label key={e.id} className="flex items-center gap-2 text-ink-1 cursor-pointer">
            <input type="radio" name="agent-engine" checked={picked === e.id} onChange={() => props.onPick(e.id)} />
            <EngineLabel engineKey={e.id} engineName={e.name} size={14} className="text-base-app">
              {e.name}
            </EngineLabel>
          </label>
        ))}
      </fieldset>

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

      {/* The one live region: readiness, progress, a refused start and the outcome are all announced from here. */}
      <div role="status" aria-live="polite" className="flex flex-col gap-1">
        {line && <p className={captionClass}>{line}</p>}
        {props.pickFailed && <p className={warnClass}>{copy.PICK_FAILED_LINE}</p>}
        {live && <span className={sectionHeadClass}>{copy.AGENT_RUNNING}</span>}
        {run.phase === "running" &&
          run.toolCalls.map((t, i) => (
            <Tool key={i}>
              <ToolHeader title={copy.toolTitle(t)} />
            </Tool>
          ))}
        {errLine && <p className={warnClass}>{errLine}</p>}
        {run.phase === "finished" && (
          <p className={run.outcome.kind === "failed" ? warnClass : captionClass}>
            {outcomeLine(run.outcome, run.turns, run.tokens, engine)}
          </p>
        )}
      </div>
      {keyExport && <KeyExport />}
      {checkAgain && (
        <div className={miniSetClass}>
          <button type="button" className={miniBtnClass} onClick={props.onCheckAgain}>
            {copy.CHECK_AGAIN}
          </button>
        </div>
      )}

      <ProposalBand proposals={waiting} onDecide={props.onDecide} isBusy={props.isBusy} approveLabel={APPROVE} declineLabel={DECLINE} />

      {answer && (
        <div data-testid="agent-answer" className="flex flex-col gap-2">
          {answer.blocks.map((b, i) =>
            b.kind === "text" ? (
              <p key={i} className={`${rowProseClass} whitespace-pre-wrap`}>
                {b.text}
              </p>
            ) : (
              <Reference key={i} block={b} host={props} />
            ),
          )}
        </div>
      )}
    </div>
  );
}

export default function AgentPanel({ subject, ...host }: { subject: Subject } & AgentPanelHost) {
  const { readiness, readinessFailed, settingsUnreadable, refreshReadiness, run, startError, start, cancel } = useAgentRun(subject);
  const [question, setQuestion] = useState("");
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

  // The readiness line a refused start names is already on screen; asking again
  // makes it current.
  useEffect(() => {
    if (startError && startErrorLine(startError) === null) void refreshReadiness();
  }, [startError, refreshReadiness]);

  const pick = (engineId: string) => {
    setPickFailed(false);
    invoke("set_preference", { key: "agent_engine", value: engineId })
      .catch(() => setPickFailed(true))
      .finally(() => void refreshReadiness());
  };

  return (
    <AgentPanelView
      {...host}
      readiness={readiness}
      readinessFailed={readinessFailed}
      settingsUnreadable={settingsUnreadable}
      run={run}
      startError={startError}
      question={question}
      onQuestion={setQuestion}
      onAsk={() => void start(question)}
      onCancel={() => {
        setCancelling(true);
        void cancel();
      }}
      cancelling={cancelling}
      askSpent={spent === question}
      pickFailed={pickFailed}
      onPick={pick}
      onCheckAgain={() => void refreshReadiness()}
    />
  );
}

/**
 * The inspector's Agent tab body. Mounted on the first visit and then kept, only
 * hidden (until its subject changes): unmounting would cancel a live run and ask readiness again (a login
 * shell) every time a person glanced at Details.
 */
export function AgentTabPanel({ active, subjectKey, children }: { active: boolean; subjectKey?: string; children: ReactNode }) {
  // The subject the mounted panel was last visible for. A hidden panel whose
  // subject has moved on is dropped, not re-pointed: re-pointing would ask
  // readiness (and cancel its run) for a tab nobody is looking at.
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

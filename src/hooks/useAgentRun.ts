import { useCallback, useEffect, useReducer, useRef, useState } from "react";
import { cancelAgentRun, getAgentSetup, getAgentThread, listAgentThreads, setAgentProvider, startAgentRun } from "../utils/agentClient";
import { liveAiKeysApi, type AiProvider } from "../utils/aiKeysClient";
import { captureAsk } from "../askTelemetry";
import { SETTINGS_UNREADABLE, THREAD_UNREADABLE, startErrorCode, type AgentEvent, type AgentSetup, type Answer, type Outcome, type StartErrorCode, type Subject, type ThreadTurn } from "../types/agent";

/** The text of a reply while it arrives (P2b-1, docs/plans/2026-12-01-ask-streaming-and-ai-elements.md): not the answer, and
 *  never kept. `at` is how many tool calls the run had made when it began, which is where the steps group places it
 *  should the reply turn out to be narration. */
export interface Preview {
  turn: number;
  text: string;
  at: number;
}
/** A reply's text that came with tool calls, shown in the steps group among them. Never persisted. */
export interface Narration {
  at: number;
  text: string;
}

/** One run, reduced from its events. `toolCalls` are Hanger's own tool names. `preview` and `narration` are absent
 *  until a reply streams text, and in a run read back from disk (which holds only the validated answer); neither
 *  is ever a name or a count the person is shown, so a missing one is the same as an empty one. */
export type RunState =
  | { phase: "idle" }
  | { phase: "starting" }
  | { phase: "running"; runId: string; toolCalls: string[]; toolDetails?: (string | null)[]; filedProposalIds: string[]; answer: Answer | null; preview?: Preview; narration?: Narration[] }
  | { phase: "finished"; outcome: Outcome; turns: number | null; tokens: number | null; toolCalls: string[]; toolDetails?: (string | null)[]; filedProposalIds: string[]; answer: Answer | null; narration?: Narration[] };

type Action = AgentEvent | { kind: "starting" } | { kind: "not_started" };

export function reduceRun(state: RunState, action: Action): RunState {
  switch (action.kind) {
    case "starting":
      return { phase: "starting" };
    case "not_started":
      return { phase: "idle" };
    case "started":
      return state.phase === "starting" ? { phase: "running", runId: action.run_id, toolCalls: [], filedProposalIds: [], answer: null } : state;
    case "turn_started":
    case "tool_finished":
      // Read at the boundary and drawn by nothing yet: a state icon on the tool line is the view's to add.
      return state;
    case "text_delta": {
      // After the answer there is nothing to preview, and an older turn's text never writes over a newer one's.
      if (state.phase !== "running" || state.answer !== null || (state.preview && action.turn < state.preview.turn)) return state;
      const next: Preview = state.preview?.turn === action.turn ? { ...state.preview, text: state.preview.text + action.text } : { turn: action.turn, text: action.text, at: state.toolCalls.length };
      return { ...state, preview: next };
    }
    case "turn_ended": {
      // Tools ran, so that reply's text was narration: it leaves the answer's slot for the steps group. With none it stays,
      // because it may be the answer (or a reply to be replaced if the model never called `submit_answer`).
      if (state.phase !== "running" || action.calls === 0 || state.preview?.turn !== action.turn) return state;
      const { preview, ...rest } = state;
      return preview.text.trim() === "" ? rest : { ...rest, narration: [...(state.narration ?? []), { at: preview.at, text: preview.text }] };
    }
    case "tool_called": {
      if (state.phase !== "running") return state;
      const next = { ...state, toolCalls: [...state.toolCalls, action.tool] };
      // The words are kept beside the tools only once a call has some, so a run that never searched has no extra list.
      return action.detail === undefined && !state.toolDetails ? next : { ...next, toolDetails: [...(state.toolDetails ?? state.toolCalls.map(() => null)), action.detail ?? null] };
    }
    case "proposal_filed":
      return state.phase === "running" ? { ...state, filedProposalIds: [...state.filedProposalIds, action.proposal_id] } : state;
    case "answered": {
      // The validated blocks replace the preview in the same update: one state, never the two side by side.
      if (state.phase !== "running") return state;
      const { preview: _gone, ...rest } = state;
      return { ...rest, answer: action.answer };
    }
    case "finished":
      if (state.phase !== "starting" && state.phase !== "running") return state;
      return {
        phase: "finished",
        outcome: action.outcome,
        turns: action.turns,
        tokens: action.tokens,
        // Kept so the conversation still shows what the run read, and the panel what it filed: a cancelled run leaves it waiting.
        toolCalls: state.phase === "running" ? state.toolCalls : [],
        ...(state.phase === "running" && state.toolDetails ? { toolDetails: state.toolDetails } : {}),
        filedProposalIds: state.phase === "running" ? state.filedProposalIds : [],
        answer: state.phase === "running" ? state.answer : null,
        // The preview does not outlive the run: a stopped or failed one shows only what was validated.
        ...(state.phase === "running" && state.narration ? { narration: state.narration } : {}),
      };
  }
}

/** One question and the run that answers it. `provider` is the one that was picked when it was asked (`null` for a
 *  turn read back from disk, which does not record it). */
export interface Turn {
  key: string;
  question: string;
  provider: AiProvider | null;
  run: RunState;
  /** When the `started` event arrived (ms since the epoch), and how long the run then took, set when `finished`
   *  arrives. Both are absent for a turn read back from disk and for a run that ended before it started. */
  startedAt?: number;
  workedMs?: number;
  /** When the answer was produced: the moment the `answered` event arrived in the webview, or for a turn read back from
   *  disk the backend's `ended_ms`. Absent for a run with no answer and for a stored turn whose run has no end time. */
  answeredAt?: number;
}

type ThreadAction =
  | { type: "ask"; turn: Turn }
  | { type: "event"; key: string; action: Action; at: number }
  | { type: "drop"; key: string }
  | { type: "replace"; turns: Turn[] };

function reduceThread(turns: Turn[], action: ThreadAction): Turn[] {
  switch (action.type) {
    case "ask":
      return [...turns, action.turn];
    case "event":
      return turns.map((t) => {
        if (t.key !== action.key) return t;
        const run = reduceRun(t.run, action.action);
        if (action.action.kind === "started" && run !== t.run) return { ...t, run, startedAt: action.at };
        if (action.action.kind === "answered" && run !== t.run) return { ...t, run, answeredAt: action.at };
        if (action.action.kind === "finished" && run !== t.run) {
          // The backend's own figure when it sends one; otherwise the span between the two events' arrivals.
          const worked = action.action.worked_ms ?? (t.startedAt !== undefined ? action.at - t.startedAt : undefined);
          return worked === undefined ? { ...t, run } : { ...t, run, workedMs: worked };
        }
        return { ...t, run };
      });
    case "drop":
      return turns.filter((t) => t.key !== action.key);
    case "replace":
      return action.turns;
  }
}

/** A turn read back from `get_agent_thread`: a run that is over, with the figures a live one reports left unknown
 *  (its time is the one the backend kept, when it kept one). */
function persisted(t: ThreadTurn, key: string): Turn {
  return {
    key,
    question: t.question,
    provider: null,
    ...(t.workedMs !== undefined ? { workedMs: t.workedMs } : {}),
    ...(t.endedMs !== undefined ? { answeredAt: t.endedMs } : {}),
    run: { phase: "finished", outcome: t.outcome, turns: null, tokens: null, toolCalls: t.toolCalls, filedProposalIds: [], answer: t.answer },
  };
}

const IDLE: RunState = { phase: "idle" };

/**
 * Hanger's agent as a thread of turns. The setup (which providers hold a key, the pick, whether a run is live)
 * is never asked on mount: the caller asks it with `refreshSetup` (which shares an ask already in flight) when
 * the person first needs it, and `pickProvider` (a person's act) always asks afresh. Each ask runs the login shell
 * once, so there is no timer or poll, and a run starting or ending never asks it or touches the pick. The subject is the caller's, handed to `ask`: a run does not follow it, so a change of row
 * never cancels one; only unmounting does.
 */
export function useAgentRun() {
  const [setup, setSetup] = useState<AgentSetup | null>(null);
  const [setupFailed, setSetupFailed] = useState(false);
  const [settingsUnreadable, setSettingsUnreadable] = useState(false);
  const [turns, dispatch] = useReducer(reduceThread, []);
  const [threadId, setThreadId] = useState<string | null>(null);
  const [startError, setStartError] = useState<StartErrorCode | null>(null);

  const last = turns.length > 0 ? turns[turns.length - 1].run : IDLE;
  const live = last.phase === "starting" || last.phase === "running";
  // Read in callbacks and set before the render that follows, so a second call in the same tick sees them.
  const runRef = useRef<RunState>(last);
  runRef.current = last;
  const threadRef = useRef<string | null>(null);
  const setupRef = useRef(setup);
  setupRef.current = setup;
  const asked = useRef(0);
  const liveGen = useRef(0);
  // Bumped by every act that moves the thread, so a slow `openThread` does not land over a newer one.
  const moves = useRef(0);
  const turnSeq = useRef(0);
  const nextKey = () => `turn-${++turnSeq.current}`;
  const isLive = () => runRef.current.phase === "starting" || runRef.current.phase === "running";

  const askSetup = useCallback(async () => {
    const mine = ++asked.current;
    try {
      const next = await getAgentSetup();
      if (mine !== asked.current) return;
      setSetup(next);
      setSetupFailed(next === null);
      setSettingsUnreadable(false);
    } catch (err) {
      if (mine !== asked.current) return;
      setSetup(null);
      setSetupFailed(true);
      setSettingsUnreadable(err === SETTINGS_UNREADABLE);
    }
  }, []);

  // The ask in flight, if any. Each ask runs the login shell, and the bar asks again on a change of screen, so a call
  // that finds one pending shares it instead of starting another.
  const inFlight = useRef<Promise<void> | null>(null);
  const askFresh = useCallback(() => {
    const p: Promise<void> = askSetup().finally(() => {
      if (inFlight.current === p) inFlight.current = null;
    });
    inFlight.current = p;
    return p;
  }, [askSetup]);
  const refreshSetup = useCallback(() => inFlight.current ?? askFresh(), [askFresh]);

  useEffect(() => {
    return () => {
      asked.current++;
      inFlight.current = null;
      // The unmount: the run in flight is cancelled (what it filed stays waiting until it expires) and nothing it
      // sends reaches a hook that is gone.
      const current = runRef.current;
      if (current.phase === "running") void cancelAgentRun(current.runId).catch(() => {});
      liveGen.current++;
    };
  }, []);

  /** Rejects with the backend's code when the pick is refused; the setup is asked again either way. */
  const pickProvider = useCallback(
    // Always a fresh ask: an answer already in flight was asked before the pick landed.
    (provider: AiProvider | "auto") =>
      setAgentProvider(provider)
        // Auto names no provider, and the event's one field is a provider.
        .then(() => provider !== "auto" && captureAsk("ai_provider_picked", { provider }))
        .finally(() => void askFresh()),
    [askFresh],
  );

  /** The same for a vendor's model (`set_ai_model`); the model menu calls it after `pickProvider` when the vendor changed. */
  const pickModel = useCallback(
    (provider: AiProvider, model: string) =>
      liveAiKeysApi
        .setModel(provider, model)
        .then(() => captureAsk("ai_model_picked", { provider, model }))
        .finally(() => void askFresh()),
    [askFresh],
  );

  const ask = useCallback(async (question: string, subject: Subject) => {
    // One run at a time; a second ask would only come back `busy`.
    if (isLive()) return;
    const mine = ++liveGen.current;
    moves.current++;
    runRef.current = { phase: "starting" };
    if (threadRef.current === null) {
      threadRef.current = crypto.randomUUID();
      setThreadId(threadRef.current);
    }
    const key = nextKey();
    setStartError(null);
    const provider = setupRef.current?.selected ?? null;
    dispatch({ type: "ask", turn: { key, question, provider, run: { phase: "starting" } } });
    // What the finish event reports about the run, never its text: the model is the one stored for the provider.
    const model = setupRef.current?.providers.find((p) => p.provider === provider)?.model ?? undefined;
    let shortened = false;
    let finished = false;
    // Preview text is applied once a frame: deltas collect here, and the first one asks for the frame. Any other event
    // applies what is waiting first, so text never lands after the event that followed it.
    let waiting: { turn: number; text: string } | null = null;
    let frame: number | null = null;
    const flush = () => {
      if (frame !== null) cancelAnimationFrame(frame);
      frame = null;
      const batch = waiting;
      waiting = null;
      if (batch && mine === liveGen.current) dispatch({ type: "event", key, action: { kind: "text_delta", ...batch }, at: Date.now() });
    };
    try {
      await startAgentRun(subject, question, threadRef.current, (event) => {
        if (mine !== liveGen.current) return;
        if (event.kind === "text_delta") {
          if (waiting && waiting.turn !== event.turn) flush();
          waiting = waiting ? { turn: event.turn, text: waiting.text + event.text } : { turn: event.turn, text: event.text };
          frame ??= requestAnimationFrame(flush);
          return;
        }
        flush();
        if (event.kind === "answered") shortened = event.answer.shortened;
        if (event.kind === "finished") {
          finished = true;
          const o = event.outcome;
          captureAsk("ask_finished", {
            provider: provider ?? undefined,
            model,
            outcome: o.kind,
            failure: o.kind === "failed" ? o.code : undefined,
            http_status: o.kind === "failed" ? o.detail?.http_status : undefined,
            turns: event.turns ?? undefined,
            tokens: event.tokens ?? undefined,
            shortened,
          });
        }
        dispatch({ type: "event", key, action: event, at: Date.now() });
      });
    } catch (err) {
      if (mine !== liveGen.current) return;
      const code = startErrorCode(err);
      // A start the backend refuses has no finish event, so the run is closed out here.
      if (!finished) captureAsk("ask_finished", { provider: provider ?? undefined, model, outcome: "failed", failure: code });
      setStartError(code);
      dispatch({ type: "drop", key });
    }
  }, []);

  const stop = useCallback(async () => {
    const current = runRef.current;
    if (current.phase !== "running") return;
    captureAsk("ask_stopped", {});
    // `not_running`: the run ended first, and its `finished` event says so.
    await cancelAgentRun(current.runId).catch(() => {});
  }, []);

  /** A fresh thread: `false`, and nothing changes, while a run is live. */
  const newThread = useCallback(() => {
    if (isLive()) return false;
    // Only a thread with something in it is a chat that was left.
    if (threadRef.current !== null) captureAsk("ask_new_chat", {});
    moves.current++;
    threadRef.current = null;
    setThreadId(null);
    setStartError(null);
    dispatch({ type: "replace", turns: [] });
    return true;
  }, []);

  /** Shows a past thread and makes the next ask continue it. Does nothing while a run is live. Rejects with the
   *  backend's code, or `thread_unreadable`, and then leaves the current thread as it was. */
  const openThread = useCallback(async (id: string) => {
    if (isLive()) return;
    const mine = ++moves.current;
    const loaded = await getAgentThread(id);
    if (loaded === null) throw THREAD_UNREADABLE;
    // Something else moved the thread while this was loading, or a run started: that act wins.
    if (mine !== moves.current || isLive()) return;
    threadRef.current = id;
    setThreadId(id);
    setStartError(null);
    dispatch({ type: "replace", turns: loaded.map((t) => persisted(t, nextKey())) });
    captureAsk("ask_history_opened", {});
  }, []);

  return { setup, setupFailed, settingsUnreadable, refreshSetup, pickProvider, pickModel, turns, threadId, live, startError, ask, stop, newThread, openThread, listThreads: listAgentThreads };
}

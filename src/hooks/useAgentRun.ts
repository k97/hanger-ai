import { useCallback, useEffect, useReducer, useRef, useState } from "react";
import { cancelAgentRun, getAgentSetup, setAgentProvider, startAgentRun } from "../utils/agentClient";
import type { AiProvider } from "../utils/aiKeysClient";
import { SETTINGS_UNREADABLE, startErrorCode, type AgentEvent, type AgentSetup, type Answer, type Outcome, type StartErrorCode, type Subject } from "../types/agent";

/** One run, reduced from its events. `toolCalls` are Hanger's own tool names. */
export type RunState =
  | { phase: "idle" }
  | { phase: "starting" }
  | { phase: "running"; runId: string; toolCalls: string[]; filedProposalIds: string[]; answer: Answer | null }
  | { phase: "finished"; outcome: Outcome; turns: number | null; tokens: number | null; toolCalls: string[]; filedProposalIds: string[]; answer: Answer | null };

type Action = AgentEvent | { kind: "starting" } | { kind: "not_started" };

export function reduceRun(state: RunState, action: Action): RunState {
  switch (action.kind) {
    case "starting":
      return { phase: "starting" };
    case "not_started":
      return { phase: "idle" };
    case "started":
      return state.phase === "starting" ? { phase: "running", runId: action.run_id, toolCalls: [], filedProposalIds: [], answer: null } : state;
    case "tool_called":
      return state.phase === "running" ? { ...state, toolCalls: [...state.toolCalls, action.tool] } : state;
    case "proposal_filed":
      return state.phase === "running" ? { ...state, filedProposalIds: [...state.filedProposalIds, action.proposal_id] } : state;
    case "answered":
      return state.phase === "running" ? { ...state, answer: action.answer } : state;
    case "finished":
      if (state.phase !== "starting" && state.phase !== "running") return state;
      return {
        phase: "finished",
        outcome: action.outcome,
        turns: action.turns,
        tokens: action.tokens,
        // Kept so the conversation still shows what the run read, and the panel what it filed: a cancelled run leaves it waiting.
        toolCalls: state.phase === "running" ? state.toolCalls : [],
        filedProposalIds: state.phase === "running" ? state.filedProposalIds : [],
        answer: state.phase === "running" ? state.answer : null,
      };
  }
}

/**
 * Hanger's agent for one subject. The setup (which providers hold a key, the
 * pick, whether a run is live) is asked when the hook mounts and when the
 * subject changes, and again only on `refreshSetup` and after `pickProvider`
 * (a person's act): each ask runs the login shell once, so there is no timer
 * or poll.
 */
export function useAgentRun(subject: Subject) {
  const [setup, setSetup] = useState<AgentSetup | null>(null);
  const [setupFailed, setSetupFailed] = useState(false);
  const [settingsUnreadable, setSettingsUnreadable] = useState(false);
  const [run, dispatch] = useReducer(reduceRun, { phase: "idle" });
  const [startError, setStartError] = useState<StartErrorCode | null>(null);

  const subjectRef = useRef(subject);
  subjectRef.current = subject;
  const subjectKey = JSON.stringify(subject);
  const runRef = useRef(run);
  runRef.current = run;
  const asked = useRef(0);
  const live = useRef(0);

  const refreshSetup = useCallback(async () => {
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

  useEffect(() => {
    void refreshSetup();
    return () => {
      asked.current++;
      // Also the unmount: the old subject's run is cancelled (what it filed stays waiting until it expires) and
      // nothing it sends reaches the new subject.
      const current = runRef.current;
      if (current.phase === "running") void cancelAgentRun(current.runId).catch(() => {});
      live.current++;
      runRef.current = { phase: "idle" };
      dispatch({ kind: "not_started" });
      setStartError(null);
    };
  }, [subjectKey, refreshSetup]);

  /** Rejects with the backend's code when the pick is refused; the setup is asked again either way. */
  const pickProvider = useCallback(
    (provider: AiProvider) => setAgentProvider(provider).then(() => undefined).finally(() => void refreshSetup()),
    [refreshSetup],
  );

  const start = useCallback(async (question: string) => {
    // One run at a time; a second ask would only come back `busy` and reset this one's state.
    if (runRef.current.phase === "starting" || runRef.current.phase === "running") return;
    const mine = ++live.current;
    runRef.current = { phase: "starting" }; // before the render, so a second call in this tick sees it
    setStartError(null);
    dispatch({ kind: "starting" });
    try {
      await startAgentRun(subjectRef.current, question, null, (event) => {
        if (mine === live.current) dispatch(event);
      });
    } catch (err) {
      if (mine !== live.current) return;
      setStartError(startErrorCode(err));
      dispatch({ kind: "not_started" });
    }
  }, []);

  const cancel = useCallback(async () => {
    const current = runRef.current;
    if (current.phase !== "running") return;
    // `not_running`: the run ended first, and its `finished` event says so.
    await cancelAgentRun(current.runId).catch(() => {});
  }, []);

  return { setup, setupFailed, settingsUnreadable, refreshSetup, pickProvider, run, startError, start, cancel };
}

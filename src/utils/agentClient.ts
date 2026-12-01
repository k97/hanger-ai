import { Channel, invoke } from "@tauri-apps/api/core";
import { parseAgentEvent, parseAgentSetup, parseThreadList, parseThreadTurns, type AgentEvent, type AgentSetup, type Subject, type ThreadSummary, type ThreadTurn } from "../types/agent";
import type { AiProvider } from "./aiKeysClient";

/** `get_agent_setup` (entry 66). Each call asks the login shell once, so callers ask when the Ask card first opens,
 *  on a subject change and after a person's act, never on mount or on a timer. `null` for a reply that is not a shape the backend builds. */
export async function getAgentSetup(): Promise<AgentSetup | null> {
  return parseAgentSetup(await invoke<unknown>("get_agent_setup"));
}

/** `set_agent_provider` (entry 65): rejects with `unknown_provider`, `no_key` or `settings_unreadable`. */
export function setAgentProvider(provider: AiProvider | "auto"): Promise<null> {
  return invoke<null>("set_agent_provider", { provider });
}

/** `start_agent_run` (entry 57): resolves with the run id; rejects with a code (`bad_thread` among them).
 *  `threadId` names the thread the question belongs to, or is `null` for none; the backend replays the earlier
 *  turns itself. `onEvent` gets only events that parse; an unknown kind is dropped. */
export function startAgentRun(subject: Subject, question: string, threadId: string | null, onEvent: (e: AgentEvent) => void): Promise<string> {
  const channel = new Channel<unknown>();
  channel.onmessage = (raw) => {
    const event = parseAgentEvent(raw);
    if (event) onEvent(event);
  };
  return invoke<string>("start_agent_run", { subject, question, threadId, onEvent: channel });
}

/** `list_agent_threads` (entry 67): the history list, newest first. `[]` for a reply that is not a list. */
export async function listAgentThreads(): Promise<ThreadSummary[]> {
  return parseThreadList(await invoke<unknown>("list_agent_threads"));
}

/** `get_agent_thread` (entry 68): one thread's turns, oldest first. `null` for a reply the backend does not
 *  build; rejects with `bad_thread` when the id is not a uuid. */
export async function getAgentThread(threadId: string): Promise<ThreadTurn[] | null> {
  return parseThreadTurns(await invoke<unknown>("get_agent_thread", { threadId }));
}

/** `cancel_agent_run` (entry 58): rejects with `not_running` when the run has already ended. */
export function cancelAgentRun(runId: string): Promise<null> {
  return invoke<null>("cancel_agent_run", { runId });
}

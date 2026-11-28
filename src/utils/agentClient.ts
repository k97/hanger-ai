import { Channel, invoke } from "@tauri-apps/api/core";
import { parseAgentEvent, parseReadiness, type AgentEvent, type AgentReadiness, type Subject } from "../types/agent";

/** `get_agent_readiness` (docs/ipc.md entry 56). Each call spawns a login
 *  shell on the backend, so callers ask on open and on a subject change, never
 *  on a timer. `null` for a reply that is not a shape the backend builds. */
export async function getAgentReadiness(): Promise<AgentReadiness | null> {
  return parseReadiness(await invoke<unknown>("get_agent_readiness"));
}

/** `start_agent_run` (entry 57): resolves with the run id; rejects with a code.
 *  `onEvent` gets only events that parse; an unknown kind is dropped. */
export function startAgentRun(subject: Subject, question: string, onEvent: (e: AgentEvent) => void): Promise<string> {
  const channel = new Channel<unknown>();
  channel.onmessage = (raw) => {
    const event = parseAgentEvent(raw);
    if (event) onEvent(event);
  };
  return invoke<string>("start_agent_run", { subject, question, onEvent: channel });
}

/** `cancel_agent_run` (entry 58): rejects with `not_running` when the run has already ended. */
export function cancelAgentRun(runId: string): Promise<null> {
  return invoke<null>("cancel_agent_run", { runId });
}

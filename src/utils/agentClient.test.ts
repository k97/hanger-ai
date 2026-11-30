import { describe, it, expect, vi, beforeEach } from "vitest";
import { getAgentThread, listAgentThreads, startAgentRun } from "./agentClient";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: unknown) => invoke(cmd, args),
  Channel: class {
    onmessage: (raw: unknown) => void = () => {};
  },
}));

beforeEach(() => invoke.mockReset());

describe("startAgentRun", () => {
  it("sends the thread id under the name Tauri maps to start_agent_run's threadId", async () => {
    invoke.mockResolvedValue("run-1");
    await startAgentRun({ kind: "machine" }, "q", "7f0e6d8a-0000-4000-8000-000000000001", () => {});
    expect(invoke).toHaveBeenCalledWith("start_agent_run", expect.objectContaining({ subject: { kind: "machine" }, question: "q", threadId: "7f0e6d8a-0000-4000-8000-000000000001" }));
  });
});

describe("listAgentThreads", () => {
  it("maps the rows, answers [] for a reply that is not a list, and rejects with the backend's code", async () => {
    invoke.mockResolvedValueOnce([{ thread_id: "t", title: "T", started_ms: 3 }]);
    expect(await listAgentThreads()).toEqual([{ threadId: "t", title: "T", startedMs: 3 }]);
    expect(invoke).toHaveBeenCalledWith("list_agent_threads", undefined);
    invoke.mockResolvedValueOnce({ nope: 1 });
    expect(await listAgentThreads()).toEqual([]);
    invoke.mockRejectedValueOnce("store_unreadable");
    await expect(listAgentThreads()).rejects.toBe("store_unreadable");
  });
});

describe("getAgentThread", () => {
  it("asks by threadId, answers null for an unparsable reply, and rejects with bad_thread", async () => {
    invoke.mockResolvedValueOnce([]);
    expect(await getAgentThread("t")).toEqual([]);
    expect(invoke).toHaveBeenCalledWith("get_agent_thread", { threadId: "t" });
    invoke.mockResolvedValueOnce([{ run_id: 1 }]);
    expect(await getAgentThread("t")).toBeNull();
    invoke.mockRejectedValueOnce("bad_thread");
    await expect(getAgentThread("t")).rejects.toBe("bad_thread");
  });
});

// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent, act } from "@testing-library/react";
import * as fs from "fs";
import * as path from "path";
import AgentPanel, { AgentPanelView } from "./AgentPanel";
import type { AgentReadiness, Subject } from "../types/agent";
import type { PendingProposals, Preview } from "../types/mcpProposals";
import * as copy from "../utils/agentCopy";
import { SAMPLE_AGENT_STATES } from "../data/designSystemFixtures";

// A unit-level mock of the Tauri API: logic only, not UI evidence.
const invoke = vi.fn();
let channel: { onmessage: (raw: unknown) => void } | null = null;
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: unknown) => invoke(cmd, args),
  Channel: class {
    onmessage: (raw: unknown) => void = () => {};
    constructor() {
      // eslint-disable-next-line @typescript-eslint/no-this-alias
      channel = this;
    }
  },
}));

const READY: AgentReadiness = {
  engine_id: "claude-code", installed: true, version: "2.1.340", version_ok: true, key: "shell", signed_in_with_subscription: false, busy: false,
};
const UNREACHED = { installed: false, version: null, version_ok: false, key: "none", signed_in_with_subscription: false, busy: false } as const;
const MACHINE: Subject = { kind: "machine" };
const flush = () => act(async () => {});
const emit = (raw: unknown) => act(() => channel!.onmessage(raw));

const proposal = (id: string): Preview => ({
  id, at_ms: 1, expires_at_ms: 2, asked_by: "Claude Code", undo: false, name: "Claude Code", to: "off",
  target: { kind: "read", tool: "engine_context", engine_id: "claude-code" },
  change: { type: "nothing" },
});
const pending = (...ids: string[]): PendingProposals => ({ proposals: ids.map(proposal), count: ids.length });

const base = {
  subjectName: "My machine",
  resolveAsset: () => null,
  resolveEngine: () => null,
  pending: null as PendingProposals | null,
  onDecide: () => {},
  isBusy: () => false,
};

function backend(readiness: unknown = READY) {
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "get_agent_readiness") return readiness;
    if (cmd === "start_agent_run") return "run-1";
    return null;
  });
}
const mount = async (over: Partial<Parameters<typeof AgentPanel>[0]> = {}, subject: Subject = MACHINE) => {
  render(<AgentPanel subject={subject} {...base} {...over} />);
  await flush();
};
const runStarted = async () => {
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "What reads this?" } });
  fireEvent.click(screen.getByRole("button", { name: "Ask" }));
  await flush();
  emit({ kind: "started", run_id: "run-1" });
};

beforeEach(() => {
  invoke.mockReset();
  channel = null;
  backend();
});
afterEach(cleanup);

describe("readiness", () => {
  it("with no engine picked, shows the picker with nothing chosen and Ask disabled", async () => {
    backend({ engine_id: null, ...UNREACHED });
    await mount();
    expect(screen.getByText(copy.AGENT_PICKER_EMPTY)).toBeTruthy();
    const radio = screen.getByRole("radio", { name: "Claude Code" }) as HTMLInputElement;
    expect(radio.checked).toBe(false);
    expect((screen.getByRole("button", { name: "Ask" }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("picking an engine sets agent_engine through set_preference, then asks readiness again", async () => {
    backend({ engine_id: null, ...UNREACHED });
    await mount();
    fireEvent.click(screen.getByRole("radio", { name: "Claude Code" }));
    await flush();
    expect(invoke).toHaveBeenCalledWith("set_preference", { key: "agent_engine", value: "claude-code" });
    expect(invoke.mock.calls.filter(([c]) => c === "get_agent_readiness")).toHaveLength(2);
  });

  it.each([
    ["not installed", { engine_id: "claude-code", ...UNREACHED }, copy.notInstalledLine("Claude Code")],
    ["too old", { ...READY, version: "2.0.1", version_ok: false }, copy.needsUpdateLine("Claude Code", "2.0.1")],
    ["no key", { ...READY, key: "none" }, copy.NO_KEY_LINE],
    ["subscription, no key", { ...READY, key: "none", signed_in_with_subscription: true }, copy.subscriptionLine("Claude Code")],
    ["ready", READY, copy.readyLine("Claude Code")],
    ["busy", { ...READY, busy: true }, copy.AGENT_BUSY_LINE],
  ])("%s renders its signed-off line", async (_n, readiness, line) => {
    backend(readiness);
    await mount();
    expect(screen.getByText(line)).toBeTruthy();
  });

  it("Ask is disabled unless the agent is ready", async () => {
    backend({ ...READY, key: "none" });
    await mount();
    expect((screen.getByRole("button", { name: "Ask" }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("a failed readiness ask beats a stale ready", async () => {
    const view = (readinessFailed: boolean) => (
      <AgentPanelView {...base} readiness={READY} readinessFailed={readinessFailed} run={{ phase: "idle" }} startError={null}
        question="" onQuestion={() => {}} onAsk={() => {}} onCancel={() => {}} onPick={() => {}} onCheckAgain={() => {}} />
    );
    const { rerender } = render(view(false));
    expect(screen.getByText(copy.readyLine("Claude Code"))).toBeTruthy();
    rerender(view(true));
    expect(screen.queryByText(copy.readyLine("Claude Code"))).toBeNull();
    expect(screen.getByText(copy.READINESS_FAILED_LINE)).toBeTruthy();
    expect((screen.getByRole("button", { name: "Ask" }) as HTMLButtonElement).disabled).toBe(true);
  });
});

describe("asking", () => {
  it("names the subject in the About line", async () => {
    await mount({ subjectName: "writing-great-skills" });
    expect(screen.getByText("About")).toBeTruthy();
    expect(screen.getByText("writing-great-skills")).toBeTruthy();
  });

  it("Ask calls start_agent_run with the subject, the question and a Channel", async () => {
    const subject: Subject = { kind: "asset", asset_id: "a-1" };
    await mount({}, subject);
    await runStarted();
    const call = invoke.mock.calls.find(([c]) => c === "start_agent_run")!;
    expect(call[1]).toMatchObject({ subject, question: "What reads this?" });
    expect((call[1] as { onEvent: unknown }).onEvent).toBe(channel);
  });

  it("shows the backend's question_too_long line and does not cap the field", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_agent_readiness") return READY;
      if (cmd === "start_agent_run") throw "question_too_long";
      return null;
    });
    await mount();
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "x".repeat(2001) } });
    expect(screen.getByRole("textbox").getAttribute("maxlength")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Ask" }));
    await flush();
    expect(screen.getByText(copy.QUESTION_TOO_LONG_LINE)).toBeTruthy();
  });

  it("shows the empty_question line from the backend", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_agent_readiness") return READY;
      if (cmd === "start_agent_run") throw "empty_question";
      return null;
    });
    await mount();
    fireEvent.click(screen.getByRole("button", { name: "Ask" }));
    await flush();
    expect(screen.getByText(copy.EMPTY_QUESTION_LINE)).toBeTruthy();
  });
});

describe("running", () => {
  it("draws a tool call by Hanger's title, never the raw id", async () => {
    await mount();
    await runStarted();
    emit({ kind: "tool_called", tool: "engine_context" });
    expect(screen.getByText("An engine's MCP servers")).toBeTruthy();
    expect(screen.queryByText("engine_context")).toBeNull();
    expect(screen.getByText(copy.AGENT_RUNNING)).toBeTruthy();
  });

  it("Cancel calls cancel_agent_run with the run id", async () => {
    await mount();
    await runStarted();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    await flush();
    expect(invoke).toHaveBeenCalledWith("cancel_agent_run", { runId: "run-1" });
  });

  it("a filed proposal draws the approval band for that id only", async () => {
    await mount({ pending: pending("p-1", "p-other") });
    await runStarted();
    emit({ kind: "proposal_filed", proposal_id: "p-1" });
    expect(screen.getByTestId("proposal-band")).toBeTruthy();
    expect(screen.getByTestId("proposal-band").querySelectorAll("li")).toHaveLength(1);
  });

  it("keeps the band after the run is cancelled, as the cancelled line promises", async () => {
    await mount({ pending: pending("p-1") });
    await runStarted();
    emit({ kind: "proposal_filed", proposal_id: "p-1" });
    emit({ kind: "finished", outcome: { kind: "cancelled" }, turns: 1, cost_usd_estimate: null });
    expect(screen.getByText(copy.CANCELLED_LINE)).toBeTruthy();
    expect(screen.getByTestId("proposal-band")).toBeTruthy();
  });
});

describe("outcomes", () => {
  const finish = async (outcome: unknown, turns: number | null = null, cost: number | null = null) => {
    await mount();
    await runStarted();
    emit({ kind: "finished", outcome, turns, cost_usd_estimate: cost });
  };

  it.each([
    ["budget_reached", copy.budgetReachedLine],
    ["turns_reached", copy.turnsReachedLine],
    ["cancelled", copy.CANCELLED_LINE],
    ["timed_out", copy.TIMED_OUT_LINE],
  ])("%s renders its line", async (kind, line) => {
    await finish({ kind });
    expect(screen.getByText(line)).toBeTruthy();
  });

  it.each([
    ["unexpected_tool", "Stopped because Claude Code tried a tool Hanger didn't offer."],
    ["unreadable_stream", "Hanger couldn't read what Claude Code sent back."],
    ["unreadable_answer", "The answer didn't match the format Hanger accepts, so it isn't shown."],
    ["spawn_failed", copy.FAILED_LINE],
  ])("failed with %s renders its code line", async (code, line) => {
    await finish({ kind: "failed", code });
    expect(screen.getByText(line)).toBeTruthy();
    expect(screen.queryByText(code)).toBeNull();
  });

  it("answered says the backend's turns and cost", async () => {
    await finish({ kind: "answered" }, 4, 0.1234);
    expect(screen.getByText("Answered. 4 turns, about $0.12.")).toBeTruthy();
  });
});

describe("the answer", () => {
  const answerOf = (blocks: unknown[]) => ({ kind: "answered", answer: { blocks } });
  const answered = async (blocks: unknown[], props: Partial<Parameters<typeof AgentPanel>[0]> = {}) => {
    await mount(props);
    await runStarted();
    emit(answerOf(blocks));
    emit({ kind: "finished", outcome: { kind: "answered" }, turns: 2, cost_usd_estimate: 0.05 });
  };

  it("draws text as plain text, never parsed", async () => {
    await answered([{ kind: "text", text: "<b>bold</b> **star** [x](http://e.com)" }]);
    expect(screen.getByText("<b>bold</b> **star** [x](http://e.com)")).toBeTruthy();
    expect(document.querySelector("b, a, strong")).toBeNull();
  });

  it("draws asset and engine references with the backend's names", async () => {
    await answered(
      [{ kind: "asset", asset_id: "a-1" }, { kind: "engine", engine_id: "claude-code" }],
      {
        resolveAsset: (id) => (id === "a-1" ? { name: "writing-great-skills", kind: "skill" } : null),
        resolveEngine: (id) => (id === "claude-code" ? { name: "Claude Code" } : null),
      },
    );
    expect(screen.getByText("writing-great-skills")).toBeTruthy();
    expect(screen.getAllByText("Claude Code").length).toBeGreaterThan(0);
  });

  it("an id that resolves to nothing is unavailable, never the raw id", async () => {
    await answered([
      { kind: "asset", asset_id: "ghost-asset" },
      { kind: "engine", engine_id: "ghost-engine" },
      { kind: "proposal", proposal_id: "ghost-proposal" },
    ]);
    expect(screen.getAllByText(copy.UNAVAILABLE_LINE)).toHaveLength(3);
    for (const id of ["ghost-asset", "ghost-engine", "ghost-proposal"]) expect(document.body.textContent).not.toContain(id);
  });

  it("draws a proposal reference as the band's ask line when the proposal still waits", async () => {
    await answered([{ kind: "proposal", proposal_id: "p-1" }], { pending: pending("p-1") });
    expect(screen.getByText("Hanger's agent asks to read Claude Code's MCP servers")).toBeTruthy();
  });
});

describe("the specimen's states", () => {
  it("draws every sample state without a raw id and covers every outcome", () => {
    for (const s of SAMPLE_AGENT_STATES) {
      const { container, unmount } = render(
        <AgentPanelView {...base} readiness={s.readiness} readinessFailed={s.readinessFailed ?? false} run={s.run ?? { phase: "idle" }}
          startError={s.startError ?? null} question={s.question ?? ""} onQuestion={() => {}} onAsk={() => {}} onCancel={() => {}}
          onPick={() => {}} onCheckAgain={() => {}} />,
      );
      expect(container.textContent, s.label).not.toContain("agent-sample-gone");
      unmount();
    }
    const kinds = SAMPLE_AGENT_STATES.map((s) => (s.run?.phase === "finished" ? s.run.outcome.kind : null));
    for (const k of ["answered", "budget_reached", "turns_reached", "cancelled", "timed_out", "failed"]) expect(kinds).toContain(k);
  });
});

describe("guards", () => {
  const src = fs.readFileSync(path.resolve(__dirname, "AgentPanel.tsx"), "utf8");
  it("computes no figure from .length and opens no blocking dialog", () => {
    expect(src).not.toMatch(/\.length/);
    expect(src).not.toMatch(/\bconfirm\(|window\.(alert|prompt)/);
  });
});

// Not provable here (happy-dom lays nothing out, verification.md): the 384px and 640px
// layouts, truncation of long names, and wrapping of the answer. Those go to the screenshots stage.

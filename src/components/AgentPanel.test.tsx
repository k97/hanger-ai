// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent, act } from "@testing-library/react";
import * as fs from "fs";
import * as path from "path";
import AgentPanel, { AgentPanelView } from "./AgentPanel";
import type { AgentReadiness, Subject } from "../types/agent";
import type { PendingProposals, Preview } from "../types/mcpProposals";
import * as copy from "../utils/agentCopy";
import { SAMPLE_AGENT_STATES, SAMPLE_AGENT_ASSETS, SAMPLE_AGENT_PENDING, sampleAgentEngine } from "../data/designSystemFixtures";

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
  engine_id: "claude-code", installed: true, version: { kind: "known", version: "2.1.340", ok: true }, key: "shell", subscription: "no", busy: false,
};
const UNREACHED = { installed: false, version: null, key: "none", subscription: null, busy: false } as const;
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
    ["too old", { ...READY, version: { kind: "known", version: "2.0.1", ok: false } }, copy.needsUpdateLine("Claude Code", "2.0.1")],
    ["no key", { ...READY, key: "none" }, copy.NO_KEY_LINE],
    ["subscription, no key", { ...READY, key: "none", subscription: "yes" }, copy.subscriptionLine("Claude Code")],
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
    emit({ kind: "finished", outcome: { kind: "cancelled" }, turns: 1, tokens: null });
    expect(screen.getByText(copy.CANCELLED_LINE)).toBeTruthy();
    expect(screen.getByTestId("proposal-band")).toBeTruthy();
  });
});

describe("outcomes", () => {
  const finish = async (outcome: unknown, turns: number | null = null, tokens: number | null = null) => {
    await mount();
    await runStarted();
    emit({ kind: "finished", outcome, turns, tokens });
  };

  it.each([
    ["tokens_reached", copy.tokensReachedLine],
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

  it("answered says the backend's turns and tokens", async () => {
    await finish({ kind: "answered" }, 4, 12345);
    expect(screen.getByText("Answered. 4 turns, 12,345 tokens.")).toBeTruthy();
  });
});

describe("the answer", () => {
  const answerOf = (blocks: unknown[]) => ({ kind: "answered", answer: { blocks } });
  const answered = async (blocks: unknown[], props: Partial<Parameters<typeof AgentPanel>[0]> = {}) => {
    await mount(props);
    await runStarted();
    emit(answerOf(blocks));
    emit({ kind: "finished", outcome: { kind: "answered" }, turns: 2, tokens: 5100 });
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
    expect(screen.getByText("Hanger's Agent asks to read Claude Code's MCP servers")).toBeTruthy();
  });
});

describe("the specimen's states", () => {
  // Each state is paired with the string only it can draw, so a state drawn as another fails.
  const EXPECT: Record<string, string> = {
    "Checking readiness": copy.READINESS_PENDING_LINE,
    "Version couldn't be checked": copy.versionUnknownLine("Claude Code"),
    "Sign-in couldn't be checked": copy.subscriptionUnknownLine("Claude Code"),
    "Settings couldn't be read": copy.SETTINGS_UNREADABLE_LINE,
    "No engine picked": copy.AGENT_PICKER_EMPTY,
    "Not installed": copy.notInstalledLine("Claude Code"),
    "Needs an update": copy.needsUpdateLine("Claude Code", "2.0.1"),
    "No key": copy.NO_KEY_LINE,
    "No key, signed in with a subscription": copy.subscriptionLine("Claude Code"),
    "Readiness failed": copy.READINESS_FAILED_LINE,
    "Setting the engine failed": copy.PICK_FAILED_LINE,
    Ready: copy.readyLine("Claude Code"),
    "Another run is live": copy.AGENT_BUSY_LINE,
    "Question too long": copy.QUESTION_TOO_LONG_LINE,
    "Question empty": copy.EMPTY_QUESTION_LINE,
    "Refused as busy": copy.AGENT_BUSY_LINE,
    Running: "Find skills, rules, subagents and servers",
    "A change waits for approval": "Hanger will change ~/.codex/config.toml:",
    Answered: "Two engines read it, through the shared skills folder.",
    "Answered, with a change": "I asked to read the engine's servers.",
    "Token limit reached": copy.tokensReachedLine,
    "Turns reached": copy.turnsReachedLine,
    Cancelled: copy.CANCELLED_LINE,
    "Timed out": copy.TIMED_OUT_LINE,
    "Failed, unexpected tool": copy.failedLine("unexpected_tool", "Claude Code"),
    "Failed, unreadable stream": copy.failedLine("unreadable_stream", "Claude Code"),
    "Failed, unreadable answer": copy.failedLine("unreadable_answer", "Claude Code"),
    "Failed, any other code": copy.FAILED_LINE,
  };
  const draw = (s: (typeof SAMPLE_AGENT_STATES)[number]) =>
    render(
      <AgentPanelView {...base} pending={SAMPLE_AGENT_PENDING} resolveAsset={(id) => SAMPLE_AGENT_ASSETS[id] ?? null}
        resolveEngine={sampleAgentEngine} readiness={s.readiness} readinessFailed={s.readinessFailed ?? false}
        settingsUnreadable={s.settingsUnreadable ?? false}
        run={s.run ?? { phase: "idle" }} startError={s.startError ?? null} pickFailed={s.pickFailed ?? false}
        question={s.question ?? ""} onQuestion={() => {}} onAsk={() => {}} onCancel={() => {}}
        onPick={() => {}} onCheckAgain={() => {}} />,
    );

  it("every state draws its own line, and the samples are exactly the expected set", () => {
    expect(SAMPLE_AGENT_STATES.map((s) => s.label).sort()).toEqual(Object.keys(EXPECT).sort());
    for (const s of SAMPLE_AGENT_STATES) {
      const { container, unmount } = draw(s);
      expect(container.textContent, s.label).toContain(EXPECT[s.label]);
      expect(container.textContent, s.label).not.toContain("agent-sample-gone");
      unmount();
    }
  });

  it("the answer's proposal reference draws the waiting change's ask line, with no band", () => {
    const { container } = draw(SAMPLE_AGENT_STATES.find((s) => s.label === "Answered, with a change")!);
    expect(container.textContent).toContain("Claude Code asks to switch chrome-devtools off for Codex");
    expect(screen.queryByTestId("proposal-band")).toBeNull();
  });

  it("a state does not draw another state's line", () => {
    const only = SAMPLE_AGENT_STATES.find((s) => s.label === "Cancelled")!;
    const { container } = draw(only);
    expect(container.textContent).not.toContain(copy.TIMED_OUT_LINE);
    expect(container.textContent).not.toContain(copy.tokensReachedLine);
  });

  it("the too-long sample really is over the backend's cap", () => {
    const s = SAMPLE_AGENT_STATES.find((x) => x.label === "Question too long")!;
    expect((s.question ?? "").length > copy.QUESTION_CAP).toBe(true);
  });
});

describe("announcing", () => {
  it("keeps one status region, before the run and after it", async () => {
    await mount();
    const region = screen.getByRole("status");
    expect(region.getAttribute("aria-live")).toBe("polite");
    expect(region.textContent).toContain(copy.readyLine("Claude Code"));
    await runStarted();
    emit({ kind: "finished", outcome: { kind: "cancelled" }, turns: 1, tokens: null });
    expect(screen.getByRole("status")).toBe(region);
    expect(region.textContent).toContain(copy.CANCELLED_LINE);
  });

  it("announces a refused start in the region", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_agent_readiness") return READY;
      if (cmd === "start_agent_run") throw "empty_question";
      return null;
    });
    await mount();
    fireEvent.click(screen.getByRole("button", { name: "Ask" }));
    await flush();
    expect(screen.getByRole("status").textContent).toContain(copy.EMPTY_QUESTION_LINE);
  });

  it("keeps keyboard focus on one button through Ask, Cancel and the finish", async () => {
    await mount();
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "Q" } });
    const button = screen.getByRole("button", { name: "Ask" });
    button.focus();
    fireEvent.click(button);
    await flush();
    expect(document.activeElement).not.toBe(document.body);
    expect(document.activeElement).toBe(button);
    emit({ kind: "started", run_id: "run-1" });
    expect(document.activeElement).toBe(button);
    expect(button.textContent).toBe("Cancel");
  });

  it("Cancel is inert after one click", async () => {
    await mount();
    await runStarted();
    const cancel = screen.getByRole("button", { name: "Cancel" });
    fireEvent.click(cancel);
    fireEvent.click(cancel);
    await flush();
    expect(invoke.mock.calls.filter(([c]) => c === "cancel_agent_run")).toHaveLength(1);
    expect(cancel.getAttribute("aria-disabled")).toBe("true");
  });

  it("after a finish, Ask is inert until the question changes", async () => {
    await mount();
    await runStarted();
    emit({ kind: "finished", outcome: { kind: "cancelled" }, turns: null, tokens: null });
    // The button that read Cancel now reads Ask, and a second click of a double-click lands on it.
    const ask = screen.getByRole("button", { name: "Ask" }) as HTMLButtonElement;
    fireEvent.click(ask);
    await flush();
    expect(invoke.mock.calls.filter(([c]) => c === "start_agent_run")).toHaveLength(1);
    expect(ask.disabled).toBe(true);
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "What reads this, again?" } });
    expect((screen.getByRole("button", { name: "Ask" }) as HTMLButtonElement).disabled).toBe(false);
  });

  it.each([
    ["not_found", copy.NOT_FOUND_LINE],
    ["unknown_engine", copy.UNKNOWN_ENGINE_LINE],
    ["not_scanned_yet", copy.NOT_SCANNED_LINE],
    ["store_unreadable", copy.STORE_UNREADABLE_LINE],
    ["not_saved", copy.NOT_SAVED_LINE],
    ["no_executable", copy.NO_EXECUTABLE_LINE],
    ["no_model", copy.NO_MODEL_LINE],
  ])("a refused start with %s says what is true, not that it didn't finish", async (code, line) => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_agent_readiness") return READY;
      if (cmd === "start_agent_run") throw code;
      return null;
    });
    await mount();
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "Q" } });
    fireEvent.click(screen.getByRole("button", { name: "Ask" }));
    await flush();
    expect(screen.getByText(line)).toBeTruthy();
    expect(screen.queryByText(copy.FAILED_LINE)).toBeNull();
  });

  it("shows a line when the engine choice could not be saved", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_agent_readiness") return { engine_id: null, ...UNREACHED };
      if (cmd === "set_preference") throw "nope";
      return null;
    });
    await mount();
    fireEvent.click(screen.getByRole("radio", { name: "Claude Code" }));
    await flush();
    expect(screen.getByRole("status").textContent).toContain(copy.PICK_FAILED_LINE);
  });

  it("keeps the turn count when the token count is unknown", () => {
    expect(copy.answeredLine(4, null)).toBe("Answered. 4 turns.");
    expect(copy.answeredLine(null, 1200)).toBe("Answered.");
    expect(copy.answeredLine(4, 12400)).toBe("Answered. 4 turns, 12,400 tokens.");
  });
});

describe("what readiness could not tell (0.9.1)", () => {
  const checkAgain = () => screen.queryByRole("button", { name: copy.CHECK_AGAIN });
  const askBtn = () => screen.getByRole("button", { name: "Ask" }) as HTMLButtonElement;

  it("says so while the first ask is out, and Ask waits", async () => {
    invoke.mockImplementation((cmd: string) => (cmd === "get_agent_readiness" ? new Promise(() => {}) : Promise.resolve(null)));
    await mount();
    expect(screen.getByText(copy.READINESS_PENDING_LINE)).toBeTruthy();
    expect(askBtn().disabled).toBe(true);
    expect(screen.queryByText(copy.READINESS_FAILED_LINE)).toBeNull();
  });

  it("drops the pending line when the answer lands", async () => {
    await mount();
    expect(screen.queryByText(copy.READINESS_PENDING_LINE)).toBeNull();
    expect(screen.getByText(copy.readyLine("Claude Code"))).toBeTruthy();
  });

  it("a store that will not open reads as settings, not as no engine, and offers Check again", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_agent_readiness") throw "settings_unreadable";
      return null;
    });
    await mount();
    expect(screen.getByText(copy.SETTINGS_UNREADABLE_LINE)).toBeTruthy();
    expect(screen.queryByText(copy.READINESS_FAILED_LINE)).toBeNull();
    expect(screen.queryByText(copy.AGENT_PICKER_EMPTY)).toBeNull();
    expect(askBtn().disabled).toBe(true);
    fireEvent.click(checkAgain()!);
    await flush();
    expect(invoke.mock.calls.filter(([c]) => c === "get_agent_readiness")).toHaveLength(2);
  });

  it("a version that could not be read is not too old, and offers Check again", async () => {
    backend({ ...READY, version: { kind: "unknown" } });
    await mount();
    expect(screen.getByText(copy.versionUnknownLine("Claude Code"))).toBeTruthy();
    expect(screen.queryByText(copy.needsUpdateLine("Claude Code", null))).toBeNull();
    expect(askBtn().disabled).toBe(true);
    expect(checkAgain()).toBeTruthy();
  });

  it("a sign-in check that gave no result is not no key, and offers Check again", async () => {
    backend({ ...READY, key: "none", subscription: "unknown" });
    await mount();
    expect(screen.getByText(copy.subscriptionUnknownLine("Claude Code"))).toBeTruthy();
    expect(screen.queryByText(copy.NO_KEY_LINE)).toBeNull();
    expect(askBtn().disabled).toBe(true);
    expect(checkAgain()).toBeTruthy();
  });

  it("an unchecked sign-in does not matter once a key is there", async () => {
    backend({ ...READY, subscription: "unknown" });
    await mount();
    expect(screen.getByText(copy.readyLine("Claude Code"))).toBeTruthy();
    expect(askBtn().disabled).toBe(false);
    expect(checkAgain()).toBeNull();
  });

  it.each(["settings_unreadable", "version_unknown"])("a start refused as %s asks readiness again and draws its own line", async (code) => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_agent_readiness") return READY;
      if (cmd === "start_agent_run") throw code;
      return null;
    });
    await mount();
    fireEvent.click(askBtn());
    await flush();
    expect(invoke.mock.calls.filter(([c]) => c === "get_agent_readiness")).toHaveLength(2);
    expect(screen.queryByText(copy.FAILED_LINE)).toBeNull();
  });
});

describe("the no-key instructions (0.9.1)", () => {
  const writeText = vi.fn();
  const noKey = (subscription: "yes" | "no") => ({ ...READY, key: "none", subscription });
  beforeEach(() => {
    writeText.mockReset().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
  });

  it.each([
    ["no key", noKey("no"), copy.NO_KEY_LINE],
    ["subscription, no key", noKey("yes"), copy.subscriptionLine("Claude Code")],
  ])("%s: the line, the export line verbatim, the note and Check again", async (_n, readiness, line) => {
    backend(readiness);
    await mount();
    expect(screen.getByText(line)).toBeTruthy();
    expect(screen.getByText(copy.KEY_EXPORT_LINE)).toBeTruthy();
    expect(screen.getByText(copy.NO_KEY_NOTE)).toBeTruthy();
    expect(screen.getByRole("button", { name: copy.CHECK_AGAIN })).toBeTruthy();
    // Nothing on the screen accepts a key: the question box is the only field, and the line is the placeholder.
    expect(screen.getAllByRole("textbox").map((t) => t.getAttribute("placeholder"))).toEqual([copy.AGENT_QUESTION_PLACEHOLDER]);
  });

  it("Copy writes exactly the export line to the clipboard, then reads Copied", async () => {
    backend(noKey("no"));
    await mount();
    fireEvent.click(screen.getByRole("button", { name: copy.COPY_LABEL }));
    await flush();
    expect(writeText).toHaveBeenCalledTimes(1);
    expect(writeText).toHaveBeenCalledWith(copy.KEY_EXPORT_LINE);
    expect(screen.getByRole("button", { name: copy.COPIED_LABEL })).toBeTruthy();
  });

  it("a refused clipboard leaves the label alone and throws nothing", async () => {
    writeText.mockRejectedValue(new Error("denied"));
    backend(noKey("no"));
    await mount();
    fireEvent.click(screen.getByRole("button", { name: copy.COPY_LABEL }));
    await flush();
    expect(screen.getByRole("button", { name: copy.COPY_LABEL })).toBeTruthy();
  });

  it("Check again asks readiness once more", async () => {
    backend(noKey("no"));
    await mount();
    fireEvent.click(screen.getByRole("button", { name: copy.CHECK_AGAIN }));
    await flush();
    expect(invoke.mock.calls.filter(([c]) => c === "get_agent_readiness")).toHaveLength(2);
  });

  it.each([
    ["ready", READY],
    ["version could not be read", { ...READY, key: "none", version: { kind: "unknown" } }],
    ["sign-in could not be read", { ...READY, key: "none", subscription: "unknown" }],
    ["too old", { ...READY, key: "none", version: { kind: "known", version: "2.0.1", ok: false } }],
  ])("%s: no export line", async (_n, readiness) => {
    backend(readiness);
    await mount();
    expect(screen.queryByText(copy.KEY_EXPORT_LINE)).toBeNull();
    expect(screen.queryByText(copy.NO_KEY_NOTE)).toBeNull();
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

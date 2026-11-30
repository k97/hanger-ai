// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent, act, within } from "@testing-library/react";
import * as fs from "fs";
import * as path from "path";
import AgentPanel, { AgentPanelView } from "./AgentPanel";
import type { AgentSetup, Subject } from "../types/agent";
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

const NONE = [
  { provider: "anthropic", state: "none", model: null },
  { provider: "openai", state: "none", model: null },
  { provider: "gemini", state: "none", model: null },
] as const;
const ONE: AgentSetup = {
  providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, NONE[1], NONE[2]],
  selected: "anthropic",
  busy: false,
};
const TWO: AgentSetup = {
  providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, { provider: "openai", state: "shell", model: "model-b" }, NONE[2]],
  selected: "openai",
  busy: false,
};
const NO_KEY: AgentSetup = { providers: [...NONE], selected: null, busy: false };
const MACHINE: Subject = { kind: "machine" };
const flush = () => act(async () => {});
const emit = (raw: unknown) => act(() => channel!.onmessage(raw));

const proposal = (id: string): Preview => ({
  id, at_ms: 1, expires_at_ms: 2, asked_by: "Claude Code", undo: false, name: "Claude Code", to: "off",
  target: { kind: "read", tool: "engine_context", engine_id: "claude-code" },
  change: { type: "nothing" },
});
const pending = (...ids: string[]): PendingProposals => ({ proposals: ids.map(proposal), count: ids.length });

const onOpenSettings = vi.fn();
const base = {
  subjectName: "My machine",
  resolveAsset: () => null,
  resolveEngine: () => null,
  pending: null as PendingProposals | null,
  onDecide: () => {},
  isBusy: () => false,
  onOpenSettings,
};

function backend(setup: unknown = ONE) {
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "get_agent_setup") return setup;
    if (cmd === "start_agent_run") return "run-1";
    return null;
  });
}
const mount = async (over: Partial<Parameters<typeof AgentPanel>[0]> = {}, subject: Subject = MACHINE) => {
  render(<AgentPanel subject={subject} {...base} {...over} />);
  await flush();
};
const ask = (q = "What reads this?") => {
  fireEvent.change(screen.getByRole("textbox"), { target: { value: q } });
  fireEvent.click(screen.getByRole("button", { name: "Ask" }));
};
const runStarted = async (q?: string) => {
  ask(q);
  await flush();
  emit({ kind: "started", run_id: "run-1" });
};
const askBtn = () => screen.getByRole("button", { name: "Ask" }) as HTMLButtonElement;
const setupCalls = () => invoke.mock.calls.filter(([c]) => c === "get_agent_setup");

beforeEach(() => {
  invoke.mockReset();
  onOpenSettings.mockReset();
  channel = null;
  backend();
});
afterEach(cleanup);

describe("the setup", () => {
  it("says it is checking while the first ask is out, and Ask waits", async () => {
    invoke.mockImplementation((cmd: string) => (cmd === "get_agent_setup" ? new Promise(() => {}) : Promise.resolve(null)));
    await mount();
    expect(screen.getByText(copy.READINESS_PENDING_LINE)).toBeTruthy();
    expect(askBtn().disabled).toBe(true);
    expect(screen.queryByText(copy.READINESS_FAILED_LINE)).toBeNull();
    expect(screen.queryByText(copy.NO_KEY_LINE)).toBeNull();
  });

  it("with no key in any provider draws the signed line and Open Settings, and no way to type a key", async () => {
    backend(NO_KEY);
    await mount();
    expect(screen.getByText(copy.NO_KEY_LINE)).toBeTruthy();
    expect(askBtn().disabled).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: copy.OPEN_SETTINGS_LABEL }));
    expect(onOpenSettings).toHaveBeenCalledTimes(1);
    // The question box is the only field, and nothing on the screen accepts a key or draws the old shell-profile advice.
    expect(screen.getAllByRole("textbox").map((t) => t.getAttribute("placeholder"))).toEqual([copy.AGENT_QUESTION_PLACEHOLDER]);
    expect(document.querySelector("input[type=password]")).toBeNull();
    expect(document.body.textContent).not.toMatch(/ANTHROPIC_API_KEY|shell profile|export /);
    expect(screen.queryByRole("button", { name: /^Copy/ })).toBeNull();
    expect(screen.queryByRole("combobox", { name: copy.AGENT_PICKER_LABEL })).toBeNull();
  });

  it("with one provider says which model from which provider, and offers no picker", async () => {
    await mount();
    expect(screen.getByText("Using model-a from Anthropic.")).toBeTruthy();
    expect(screen.queryByRole("combobox", { name: copy.AGENT_PICKER_LABEL })).toBeNull();
    expect(screen.queryByRole("button", { name: copy.OPEN_SETTINGS_LABEL })).toBeNull();
    expect(askBtn().disabled).toBe(false);
  });

  it("with two providers offers Run with over the providers that have a key, on the backend's pick", async () => {
    backend(TWO);
    await mount();
    const picker = screen.getByRole("combobox", { name: copy.AGENT_PICKER_LABEL }) as HTMLSelectElement;
    expect([...picker.options].map((o) => o.textContent)).toEqual(["Anthropic", "OpenAI"]);
    expect(picker.value).toBe("openai");
    expect(screen.getByText("Using model-b from OpenAI.")).toBeTruthy();
  });

  it("picking a provider writes through set_agent_provider, then asks the setup again", async () => {
    backend(TWO);
    await mount();
    fireEvent.change(screen.getByRole("combobox", { name: copy.AGENT_PICKER_LABEL }), { target: { value: "anthropic" } });
    await flush();
    expect(invoke).toHaveBeenCalledWith("set_agent_provider", { provider: "anthropic" });
    expect(setupCalls()).toHaveLength(2);
  });

  it("draws a line when the provider pick could not be saved", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_agent_setup") return TWO;
      if (cmd === "set_agent_provider") throw "no_key";
      return null;
    });
    await mount();
    fireEvent.change(screen.getByRole("combobox", { name: copy.AGENT_PICKER_LABEL }), { target: { value: "anthropic" } });
    await flush();
    expect(screen.getByRole("status").textContent).toContain(copy.PICK_FAILED_LINE);
  });

  it("with no model stored yet says only the provider, and Ask is still open (the run picks a default)", async () => {
    backend({ ...ONE, providers: [{ ...ONE.providers[0], model: null }, NONE[1], NONE[2]] });
    await mount();
    expect(screen.getByText("Using Anthropic.")).toBeTruthy();
    expect(document.body.textContent).not.toMatch(/Using \S+ from /);
    expect(screen.queryByText(copy.READINESS_PENDING_LINE)).toBeNull();
    expect(askBtn().disabled).toBe(false);
  });

  it("a live run elsewhere reads as busy, and Ask waits", async () => {
    backend({ ...ONE, busy: true });
    await mount();
    expect(screen.getByText(copy.AGENT_BUSY_LINE)).toBeTruthy();
    expect(askBtn().disabled).toBe(true);
  });

  it("a setup that could not be read says so and offers Check again, which asks once more", async () => {
    backend(null);
    await mount();
    expect(screen.getByText(copy.READINESS_FAILED_LINE)).toBeTruthy();
    expect(askBtn().disabled).toBe(true);
    fireEvent.click(screen.getByRole("button", { name: copy.CHECK_AGAIN }));
    await flush();
    expect(setupCalls()).toHaveLength(2);
  });

  it("a store that will not open reads as settings, not as a failed check", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_agent_setup") throw "settings_unreadable";
      return null;
    });
    await mount();
    expect(screen.getByText(copy.SETTINGS_UNREADABLE_LINE)).toBeTruthy();
    expect(screen.queryByText(copy.READINESS_FAILED_LINE)).toBeNull();
    expect(screen.getByRole("button", { name: copy.CHECK_AGAIN })).toBeTruthy();
  });

  it("a failed ask beats a stale ready", () => {
    const view = (setupFailed: boolean) => (
      <AgentPanelView {...base} setup={ONE} setupFailed={setupFailed} run={{ phase: "idle" }} asked={null} startError={null}
        question="" onQuestion={() => {}} onAsk={() => {}} onCancel={() => {}} onPick={() => {}} onCheckAgain={() => {}} />
    );
    const { rerender } = render(view(false));
    expect(screen.getByText("Using model-a from Anthropic.")).toBeTruthy();
    rerender(view(true));
    expect(screen.queryByText("Using model-a from Anthropic.")).toBeNull();
    expect(screen.getByText(copy.READINESS_FAILED_LINE)).toBeTruthy();
    expect(askBtn().disabled).toBe(true);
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

  it("Cmd+Enter asks, and Enter alone does not (it is a newline)", async () => {
    await mount();
    const field = screen.getByRole("textbox");
    fireEvent.change(field, { target: { value: "What reads this?" } });
    fireEvent.keyDown(field, { key: "Enter" });
    await flush();
    expect(invoke.mock.calls.filter(([c]) => c === "start_agent_run")).toHaveLength(0);
    fireEvent.keyDown(field, { key: "Enter", metaKey: true });
    await flush();
    expect(invoke.mock.calls.filter(([c]) => c === "start_agent_run")).toHaveLength(1);
  });

  it("Cmd+Enter cannot start a run where Ask is disabled", async () => {
    backend(NO_KEY);
    await mount();
    const field = screen.getByRole("textbox");
    fireEvent.change(field, { target: { value: "q" } });
    fireEvent.keyDown(field, { key: "Enter", metaKey: true });
    await flush();
    expect(invoke.mock.calls.filter(([c]) => c === "start_agent_run")).toHaveLength(0);
  });

  it("shows the backend's question_too_long line and does not cap the field", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_agent_setup") return ONE;
      if (cmd === "start_agent_run") throw "question_too_long";
      return null;
    });
    await mount();
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "x".repeat(2001) } });
    expect(screen.getByRole("textbox").getAttribute("maxlength")).toBeNull();
    fireEvent.click(askBtn());
    await flush();
    expect(screen.getByText(copy.QUESTION_TOO_LONG_LINE)).toBeTruthy();
  });

  it("shows the empty_question line from the backend", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_agent_setup") return ONE;
      if (cmd === "start_agent_run") throw "empty_question";
      return null;
    });
    await mount();
    fireEvent.click(askBtn());
    await flush();
    expect(screen.getByText(copy.EMPTY_QUESTION_LINE)).toBeTruthy();
  });

  it.each([
    ["not_found", copy.NOT_FOUND_LINE],
    ["unknown_engine", copy.UNKNOWN_ENGINE_LINE],
    ["not_scanned_yet", copy.NOT_SCANNED_LINE],
    ["store_unreadable", copy.STORE_UNREADABLE_LINE],
    ["not_saved", copy.NOT_SAVED_LINE],
    ["no_executable", copy.NO_EXECUTABLE_LINE],
    ["no_model", copy.NO_MODEL_LINE],
    ["busy", copy.AGENT_BUSY_LINE],
    // `prepare` refused on the provider's own answer to its model list: the same lines a failed run draws.
    ["authentication_failed", "Anthropic didn't accept the key. Check it in Settings."],
    ["rate_limited", "Anthropic is limiting requests. Try again in a minute."],
    ["provider_error", "Anthropic returned an error."],
    ["unreachable", "Hanger couldn't reach Anthropic."],
  ])("a refused start with %s says what is true, not that it didn't finish", async (code, line) => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_agent_setup") return ONE;
      if (cmd === "start_agent_run") throw code;
      return null;
    });
    await mount();
    ask("Q");
    await flush();
    expect(screen.getByText(line)).toBeTruthy();
    expect(screen.queryByText(copy.FAILED_LINE)).toBeNull();
    // Nothing started, so no conversation: the person's message is not drawn.
    expect(screen.queryByText(copy.YOU_LABEL)).toBeNull();
  });

  it.each(["no_key", "settings_unreadable"])("a start refused as %s asks the setup again and draws that line once", async (code) => {
    let answer: unknown = ONE;
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_agent_setup") {
        if (answer === "settings_unreadable") throw answer;
        return answer;
      }
      if (cmd === "start_agent_run") {
        answer = code === "no_key" ? NO_KEY : "settings_unreadable";
        throw code;
      }
      return null;
    });
    await mount();
    ask("Q");
    await flush();
    expect(setupCalls()).toHaveLength(2);
    const line = code === "no_key" ? copy.NO_KEY_LINE : copy.SETTINGS_UNREADABLE_LINE;
    expect(screen.getAllByText(line)).toHaveLength(1);
    expect(screen.queryByText(copy.FAILED_LINE)).toBeNull();
  });
});

describe("the conversation", () => {
  it("is a log that says what to do before anything is asked", async () => {
    await mount();
    const log = screen.getByRole("log");
    expect(within(log).getByText(copy.EMPTY_CONVERSATION_TITLE)).toBeTruthy();
    expect(within(log).getByText(copy.EMPTY_CONVERSATION_LINE)).toBeTruthy();
    expect(screen.queryByText(copy.YOU_LABEL)).toBeNull();
  });

  it("holds the question as the person's message, as it was sent, not as the field reads now", async () => {
    await mount();
    await runStarted("What reads this?");
    const log = screen.getByRole("log");
    expect(within(log).getByText(copy.YOU_LABEL)).toBeTruthy();
    expect(within(log).getByText("What reads this?")).toBeTruthy();
    expect(within(log).queryByText(copy.EMPTY_CONVERSATION_TITLE)).toBeNull();
    emit({ kind: "finished", outcome: { kind: "cancelled" }, turns: 1, tokens: null });
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "Something else" } });
    expect(within(log).getByText("What reads this?")).toBeTruthy();
    expect(within(log).queryByText("Something else")).toBeNull();
  });

  it("draws a tool call by Hanger's title, never the raw id, and keeps it once the run finishes", async () => {
    await mount();
    await runStarted();
    emit({ kind: "tool_called", tool: "engine_context" });
    const log = screen.getByRole("log");
    expect(within(log).getByText("An engine's MCP servers")).toBeTruthy();
    expect(screen.queryByText("engine_context")).toBeNull();
    expect(screen.getByText(copy.AGENT_RUNNING)).toBeTruthy();
    emit({ kind: "finished", outcome: { kind: "answered" }, turns: 2, tokens: 100 });
    expect(within(screen.getByRole("log")).getByText("An engine's MCP servers")).toBeTruthy();
    expect(screen.queryByText(copy.AGENT_RUNNING)).toBeNull();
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
    ["authentication_failed", "Anthropic didn't accept the key. Check it in Settings."],
    ["rate_limited", "Anthropic is limiting requests. Try again in a minute."],
    ["provider_error", "Anthropic returned an error."],
    ["unreachable", "Hanger couldn't reach Anthropic."],
    ["refused", "Anthropic declined to answer that."],
    ["no_answer", "Anthropic ended without an answer."],
    ["no_model", copy.NO_MODEL_LINE],
    ["unexpected_tool", "Stopped because Anthropic tried a tool Hanger didn't offer."],
    ["unreadable_answer", "The answer didn't match the format Hanger accepts, so it isn't shown."],
    // The claude path's line is retired, and an MCP child's code is not one the person can act on.
    ["unreadable_stream", copy.FAILED_LINE],
    ["mcp_closed", copy.FAILED_LINE],
  ])("failed with %s renders its code line", async (code, line) => {
    await finish({ kind: "failed", code });
    expect(screen.getByText(line)).toBeTruthy();
    expect(screen.queryByText(code)).toBeNull();
  });

  it("a failure names the provider the run used, not the one the picker holds afterwards", async () => {
    let selected: "openai" | "anthropic" = "openai";
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_agent_setup") return { ...TWO, selected };
      if (cmd === "set_agent_provider") {
        selected = "anthropic";
        return null;
      }
      return cmd === "start_agent_run" ? "run-1" : null;
    });
    await mount();
    await runStarted();
    emit({ kind: "finished", outcome: { kind: "failed", code: "authentication_failed" }, turns: null, tokens: null });
    expect(screen.getByText("OpenAI didn't accept the key. Check it in Settings.")).toBeTruthy();
    fireEvent.change(screen.getByRole("combobox", { name: copy.AGENT_PICKER_LABEL }), { target: { value: "anthropic" } });
    await flush();
    expect((screen.getByRole("combobox", { name: copy.AGENT_PICKER_LABEL }) as HTMLSelectElement).value).toBe("anthropic");
    expect(screen.getByText("OpenAI didn't accept the key. Check it in Settings.")).toBeTruthy();
    expect(screen.queryByText(/Anthropic didn't accept/)).toBeNull();
  });

  it("answered says the backend's turns and tokens", async () => {
    await finish({ kind: "answered" }, 4, 12345);
    expect(screen.getByText("Answered. 4 turns, 12,345 tokens.")).toBeTruthy();
  });

  it("keeps the turn count when the token count is unknown", () => {
    expect(copy.answeredLine(4, null)).toBe("Answered. 4 turns.");
    expect(copy.answeredLine(null, 1200)).toBe("Answered.");
    expect(copy.answeredLine(4, 12400)).toBe("Answered. 4 turns, 12,400 tokens.");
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

  it("is the Agent's message in the log, labelled Agent", async () => {
    await answered([{ kind: "text", text: "Two." }]);
    const answer = screen.getByTestId("agent-answer");
    expect(within(screen.getByRole("log")).getByTestId("agent-answer")).toBe(answer);
    expect(within(answer.parentElement!).getByText(copy.AGENT_LABEL)).toBeTruthy();
  });

  it("draws model text as literal text: no element is made from markup, a link or an emphasis mark", async () => {
    // Built at run time so this file's source holds no dialog call for the dialog guard to read.
    const img = "<img src=x onerror=" + "ale" + "rt(1)>";
    const bold = "**bold**";
    const link = "[a](javascript:x)";
    await answered([{ kind: "text", text: img }, { kind: "text", text: bold }, { kind: "text", text: link }]);
    const answer = screen.getByTestId("agent-answer");
    for (const literal of [img, bold, link]) expect(within(answer).getByText(literal)).toBeTruthy();
    expect(answer.querySelector("img, a, strong, b, em, script, [onerror]")).toBeNull();
    expect(document.body.querySelector("img, a[href], strong")).toBeNull();
    expect(answer.textContent).toBe(img + bold + link);
  });

  it("draws the person's question as literal text too", async () => {
    const q = "<b>x</b> **y**";
    await mount();
    await runStarted(q);
    expect(within(screen.getByRole("log")).getByText(q)).toBeTruthy();
    expect(document.querySelector("b, strong")).toBeNull();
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
    "Checking setup": copy.READINESS_PENDING_LINE,
    "Setup failed": copy.READINESS_FAILED_LINE,
    "Settings couldn't be read": copy.SETTINGS_UNREADABLE_LINE,
    "No key": copy.NO_KEY_LINE,
    "Ready, one provider": "Using sample-model-a from Anthropic.",
    "Ready, two providers": "Using sample-model-b from OpenAI.",
    "Ready, no model stored yet": "Using Anthropic.",
    "Setting the provider failed": copy.PICK_FAILED_LINE,
    "Another run is live": copy.AGENT_BUSY_LINE,
    "Question too long": copy.QUESTION_TOO_LONG_LINE,
    "Question empty": copy.EMPTY_QUESTION_LINE,
    "Refused as busy": copy.AGENT_BUSY_LINE,
    "Refused, key not accepted": "Anthropic didn't accept the key. Check it in Settings.",
    "Refused, no model": copy.NO_MODEL_LINE,
    Running: "Find skills, rules, subagents and servers",
    "A change waits for approval": "Hanger will change ~/.codex/config.toml:",
    Answered: "Two engines read it, through the shared skills folder.",
    "Answered, with a change": "I asked to read the engine's servers.",
    "Token limit reached": copy.tokensReachedLine,
    "Turns reached": copy.turnsReachedLine,
    Cancelled: copy.CANCELLED_LINE,
    "Timed out": copy.TIMED_OUT_LINE,
    "Failed, key not accepted": "Anthropic didn't accept the key. Check it in Settings.",
    "Failed, unexpected tool": "Stopped because Anthropic tried a tool Hanger didn't offer.",
    "Failed, unreadable answer": copy.failedLine("unreadable_answer", "Anthropic"),
    "Failed, any other code": copy.FAILED_LINE,
  };
  const draw = (s: (typeof SAMPLE_AGENT_STATES)[number]) =>
    render(
      <AgentPanelView {...base} pending={SAMPLE_AGENT_PENDING} resolveAsset={(id) => SAMPLE_AGENT_ASSETS[id] ?? null}
        resolveEngine={sampleAgentEngine} setup={s.setup} setupFailed={s.setupFailed ?? false}
        settingsUnreadable={s.settingsUnreadable ?? false}
        run={s.run ?? { phase: "idle" }} asked={s.asked ?? null} startError={s.startError ?? null} pickFailed={s.pickFailed ?? false}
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

  it("the no-model sample names the provider alone, and only the two-provider samples draw a picker", () => {
    for (const s of SAMPLE_AGENT_STATES) {
      const { container, unmount } = draw(s);
      if (s.label.startsWith("Ready, ")) expect(/Using \S+ from /.test(container.textContent ?? ""), s.label).toBe(s.label !== "Ready, no model stored yet");
      expect(screen.queryByRole("combobox", { name: copy.AGENT_PICKER_LABEL }) !== null, s.label).toBe(
        s.label === "Ready, two providers" || s.label === "Setting the provider failed",
      );
      unmount();
    }
  });

  it("the too-long sample really is over the backend's cap", () => {
    const s = SAMPLE_AGENT_STATES.find((x) => x.label === "Question too long")!;
    expect((s.question ?? "").length > copy.QUESTION_CAP).toBe(true);
  });
});

describe("announcing", () => {
  it("keeps one status region, before the run and after it, with the log outside it", async () => {
    await mount();
    const region = screen.getByRole("status");
    expect(region.getAttribute("aria-live")).toBe("polite");
    expect(region.textContent).toContain("Using model-a from Anthropic.");
    await runStarted();
    emit({ kind: "tool_called", tool: "reach" });
    emit({ kind: "finished", outcome: { kind: "cancelled" }, turns: 1, tokens: null });
    expect(screen.getByRole("status")).toBe(region);
    expect(region.textContent).toContain(copy.CANCELLED_LINE);
    // Two live regions never nest: the tool lines and the answer are the log's, the lines are the status's.
    expect(region.querySelector("[role=log]")).toBeNull();
    expect(screen.getByRole("log").querySelector("[role=status]")).toBeNull();
    expect(region.textContent).not.toContain("Which engines read an asset");
  });

  it("announces a refused start in the region", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_agent_setup") return ONE;
      if (cmd === "start_agent_run") throw "empty_question";
      return null;
    });
    await mount();
    fireEvent.click(askBtn());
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

  it("after a finish, Ask is inert until the question changes, for the button and for Cmd+Enter", async () => {
    await mount();
    await runStarted();
    emit({ kind: "finished", outcome: { kind: "cancelled" }, turns: null, tokens: null });
    // The button that read Cancel now reads Ask, and a second click of a double-click lands on it.
    const ask = askBtn();
    fireEvent.click(ask);
    fireEvent.keyDown(screen.getByRole("textbox"), { key: "Enter", metaKey: true });
    await flush();
    expect(invoke.mock.calls.filter(([c]) => c === "start_agent_run")).toHaveLength(1);
    expect(ask.disabled).toBe(true);
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "What reads this, again?" } });
    expect(askBtn().disabled).toBe(false);
  });
});

describe("guards", () => {
  const read = (...f: string[]) => fs.readFileSync(path.resolve(__dirname, ...f), "utf8");
  it("computes no figure from .length and opens no blocking dialog", () => {
    const src = read("AgentPanel.tsx");
    expect(src).not.toMatch(/\.length/);
    expect(src).not.toMatch(/\bconfirm\(|window\.(alert|prompt)/);
  });

  it("model text never reaches a markup sink: the panel and the conversation parts hold none", () => {
    for (const f of ["AgentPanel.tsx", "ui/message.tsx", "ui/conversation.tsx", "ui/tool.tsx"]) {
      expect(read(f), f).not.toMatch(/dangerouslySetInnerHTML|\.innerHTML|insertAdjacentHTML/);
    }
  });
});

// Not provable here (happy-dom lays nothing out, verification.md): the 384px and 640px
// layouts, truncation of long names, wrapping of the answer, and the conversation staying at its foot.
// Those go to the screenshots stage.

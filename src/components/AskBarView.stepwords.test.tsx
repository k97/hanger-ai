// @vitest-environment happy-dom
import { createRef } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { AskBarView, type AskBarViewProps } from "./AskBarView";
import type { Turn } from "../hooks/useAgentRun";
import type { AgentSetup } from "../types/agent";
import * as copy from "../utils/agentCopy";

afterEach(cleanup);

// The wiring from a run's details to the step line (plan 2026-12-01 S1.4): AskSteps has its own test; this one
// proves AskBarView hands it the turn's details.
const SETUP: AgentSetup = {
  providers: [
    { provider: "anthropic", state: "keychain", model: "model-a" },
    { provider: "openai", state: "none", model: null },
    { provider: "gemini", state: "none", model: null },
  ],
  selected: "anthropic",
  auto: false,
  busy: false,
};

function draw(turns: Turn[]) {
  const p: AskBarViewProps = {
    open: true,
    expanded: false,
    subjectName: "my machine",
    setup: SETUP,
    setupFailed: false,
    turns,
    startError: null,
    question: "",
    suggestions: [],
    allSuggestions: [],
    threads: [],
    now: new Date(2026, 10, 30, 12).getTime(),
    fieldRef: createRef<HTMLTextAreaElement>(),
    resolveAsset: () => null,
    resolveEngine: () => null,
    pending: null,
    onDecide: vi.fn(),
    isBusy: () => false,
    onOpenSettings: vi.fn(),
    onOpen: vi.fn(),
    onQuestion: vi.fn(),
    onSend: vi.fn(),
    onStop: vi.fn(),
    onNewChat: vi.fn(),
    onToggleExpand: vi.fn(),
    onOpenThread: vi.fn(),
    onPick: vi.fn(),
    onRetry: vi.fn(),
    onCheckAgain: vi.fn(),
  };
  render(<AskBarView {...p} />);
}

describe("AskBarView, a search's words", () => {
  it("shows the words beside the title while the run works", () => {
    draw([{ key: "t", question: "find a skill for terraform", provider: "anthropic", run: { phase: "running", runId: "r", toolCalls: ["list_engines", "search_skills"], toolDetails: [null, "terraform"], filedProposalIds: [], answer: null } }]);
    const steps = screen.getByTestId("ask-steps");
    expect(within(steps).getByText("Search for skills · terraform")).toBeTruthy();
    expect(within(steps).getByText("Engines on this Mac")).toBeTruthy();
  });

  it("keeps them once the run is over, in the group the person can open", () => {
    draw([{ key: "t", question: "q", provider: "anthropic", run: { phase: "finished", outcome: { kind: "answered" }, turns: 2, tokens: 9, toolCalls: ["search_skills"], toolDetails: ["pdf"], filedProposalIds: [], answer: { blocks: [{ kind: "text", text: "ok" }], shortened: false } } }]);
    fireEvent.click(screen.getByRole("button", { name: copy.stepsLine(1) }));
    expect(within(screen.getByTestId("ask-steps")).getByText("Search for skills · pdf")).toBeTruthy();
  });
});

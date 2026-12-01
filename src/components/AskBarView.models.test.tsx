// @vitest-environment happy-dom
import { createRef } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AskBarView, type AskBarViewProps } from "./AskBarView";
import type { ModelLists } from "./ModelPicker";
import type { Turn } from "../hooks/useAgentRun";
import type { AgentSetup } from "../types/agent";

// The model picker: the toolbar's chip opens one menu that lists each keyed vendor's models. happy-dom lays nothing out,
// so these pin the DOM contract (names, roles, checks, calls). That the menu opens upward from the bar, scrolls past its
// cap, tints the hovered row and shimmers while loading needs a screenshot of the real app.

afterEach(cleanup);

const NONE = [
  { provider: "anthropic", state: "none", model: null },
  { provider: "openai", state: "none", model: null },
  { provider: "gemini", state: "none", model: null },
] as const;
const ONE: AgentSetup = { providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, NONE[1], NONE[2]], selected: "anthropic", auto: false, busy: false };
const TWO: AgentSetup = {
  providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, { provider: "openai", state: "shell", model: "model-b" }, NONE[2]],
  selected: "openai",
  auto: false,
  busy: false,
};
const LISTS: ModelLists = {
  anthropic: { models: ["model-a", "model-a2"], selected: "model-a" },
  openai: { models: ["model-b", "model-b2"], selected: "model-b" },
};
const running: Turn = {
  key: "turn-1",
  question: "q",
  provider: "openai",
  run: { phase: "running", runId: "r1", toolCalls: [], filedProposalIds: [], answer: null },
};

function props(over: Partial<AskBarViewProps> = {}): AskBarViewProps {
  return {
    open: true,
    expanded: false,
    subjectName: "my machine",
    setup: TWO,
    setupFailed: false,
    turns: [],
    startError: null,
    question: "",
    suggestions: [],
    allSuggestions: [],
    threads: [],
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
    onModels: vi.fn(),
    models: LISTS,
    onRetry: vi.fn(),
    onCheckAgain: vi.fn(),
    ...over,
  };
}
const draw = (over: Partial<AskBarViewProps> = {}) => {
  const p = props(over);
  render(<AskBarView {...p} />);
  return p;
};
const trigger = (name: string) => screen.getByRole("button", { name });
const open = (name = "Run with OpenAI") => {
  fireEvent.click(trigger(name));
  return screen.getByRole("menu");
};

describe("AskBarView, the model picker's chip", () => {
  it("is a button for one keyed vendor too: the vendor's mark, the stored model, a chevron", () => {
    draw({ setup: ONE });
    const chip = trigger("Run with Anthropic");
    expect(chip.getAttribute("data-testid")).toBe("ask-provider");
    expect(chip.textContent).toContain("model-a");
    expect(chip.querySelector("svg[data-brand='claude_ai']")).not.toBeNull();
    expect(chip.querySelectorAll("svg")).toHaveLength(2);
  });

  it("reads Select model with no key saved, where it used to be absent", () => {
    draw({ setup: { providers: [NONE[0], NONE[1], NONE[2]], selected: null, auto: true, busy: false } });
    expect(screen.getByTestId("ask-provider").textContent).toBe("Select model");
  });

  it("is disabled while a run is live, so the menu cannot open", () => {
    draw({ turns: [running] });
    const chip = trigger("Run with OpenAI") as HTMLButtonElement;
    expect(chip.disabled).toBe(true);
    fireEvent.click(chip);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("asks the host for the lists when the menu opens, not before", () => {
    const p = draw();
    expect(p.onModels).not.toHaveBeenCalled();
    open();
    expect(p.onModels).toHaveBeenCalledTimes(1);
  });
});

describe("AskBarView, the model menu", () => {
  it("lists a group per keyed vendor, named for the vendor, with that vendor's models as radio rows", () => {
    draw();
    open();
    const anthropic = screen.getByRole("group", { name: "Anthropic" });
    const openai = screen.getByRole("group", { name: "OpenAI" });
    expect(within(anthropic).getAllByRole("menuitemradio").map((r) => r.textContent)).toEqual(["model-a", "model-a2"]);
    expect(within(openai).getAllByRole("menuitemradio").map((r) => r.textContent)).toEqual(["model-b", "model-b2"]);
    expect(screen.queryByRole("group", { name: "Gemini" })).toBeNull();
  });

  it("checks exactly one row: the stored model of the selected vendor", () => {
    draw();
    open();
    const checked = screen.getAllByRole("menuitemradio").filter((r) => r.getAttribute("aria-checked") === "true");
    expect(checked.map((r) => r.textContent)).toEqual(["model-b"]);
  });

  it("falls back to the list's own selection when the setup has no stored model yet", () => {
    draw({ setup: { ...TWO, providers: [TWO.providers[0], { ...TWO.providers[1], model: null }, NONE[2]] } });
    open();
    const checked = screen.getAllByRole("menuitemradio").filter((r) => r.getAttribute("aria-checked") === "true");
    expect(checked.map((r) => r.textContent)).toEqual(["model-b"]);
  });

  it("draws no vendor heading for one keyed vendor, and still lists its models", () => {
    draw({ setup: ONE });
    const menu = open("Run with Anthropic");
    expect(within(menu).queryByText("Anthropic")).toBeNull();
    expect(within(menu).getAllByRole("menuitemradio").map((r) => r.textContent)).toEqual(["model-a", "model-a2"]);
  });

  it("picks another vendor's model with both names, and closes", () => {
    const p = draw();
    open();
    fireEvent.click(screen.getByRole("menuitemradio", { name: "model-a2" }));
    expect(p.onPick).toHaveBeenCalledTimes(1);
    expect(p.onPick).toHaveBeenCalledWith("anthropic", "model-a2");
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("picks another model of the selected vendor the same way", () => {
    const p = draw();
    open();
    fireEvent.click(screen.getByRole("menuitemradio", { name: "model-b2" }));
    expect(p.onPick).toHaveBeenCalledWith("openai", "model-b2");
  });

  it("follows a pick: the chip and the check move with the setup", () => {
    const p = props();
    const { rerender } = render(<AskBarView {...p} />);
    rerender(<AskBarView {...p} setup={{ ...TWO, providers: [{ ...TWO.providers[0], model: "model-a2" }, TWO.providers[1], NONE[2]], selected: "anthropic" }} />);
    const chip = trigger("Run with Anthropic");
    expect(chip.textContent).toContain("model-a2");
    fireEvent.click(chip);
    const checked = screen.getAllByRole("menuitemradio").filter((r) => r.getAttribute("aria-checked") === "true");
    expect(checked.map((r) => r.textContent)).toEqual(["model-a2"]);
  });

  it("shows a few aria-hidden placeholder rows, no words and no radio, while a vendor's list loads", () => {
    draw({ models: { anthropic: "loading", openai: LISTS.openai } });
    open();
    const group = screen.getByRole("group", { name: "Anthropic" });
    expect(within(group).queryAllByRole("menuitemradio")).toHaveLength(0);
    const rows = group.querySelectorAll("[data-testid='model-skeleton']");
    expect(rows.length).toBeGreaterThanOrEqual(3);
    rows.forEach((r) => {
      expect(r.getAttribute("aria-hidden")).toBe("true");
      expect(r.textContent).toBe("");
    });
  });

  it("treats a list nobody has asked for yet as loading", () => {
    draw({ models: {} });
    open();
    expect(screen.getByRole("group", { name: "Anthropic" }).querySelectorAll("[data-testid='model-skeleton']").length).toBeGreaterThanOrEqual(3);
  });

  it("says the Settings section's failure line for a vendor whose list failed, and keeps its stored model as the one row", () => {
    const p = draw({ models: { anthropic: "failed", openai: LISTS.openai } });
    open();
    const group = screen.getByRole("group", { name: "Anthropic" });
    expect(within(group).getByText("Hanger couldn't load Anthropic's models.")).toBeTruthy();
    expect(within(group).getAllByRole("menuitemradio").map((r) => r.textContent)).toEqual(["model-a"]);
    fireEvent.click(within(group).getByRole("menuitemradio", { name: "model-a" }));
    expect(p.onPick).toHaveBeenCalledWith("anthropic", "model-a");
  });

  it("offers no row for a failed vendor that has no stored model", () => {
    draw({ setup: { ...TWO, providers: [{ ...TWO.providers[0], model: null }, TWO.providers[1], NONE[2]] }, models: { anthropic: "failed", openai: LISTS.openai } });
    open();
    const group = screen.getByRole("group", { name: "Anthropic" });
    expect(within(group).getByText("Hanger couldn't load Anthropic's models.")).toBeTruthy();
    expect(within(group).queryAllByRole("menuitemradio")).toHaveLength(0);
  });

  it("says the empty-list line when a vendor lists no models", () => {
    draw({ models: { anthropic: { models: [], selected: null }, openai: LISTS.openai } });
    open();
    expect(within(screen.getByRole("group", { name: "Anthropic" })).getByText("Anthropic listed no models Hanger can use.")).toBeTruthy();
  });

  it("closes on Escape and returns focus to the field", async () => {
    const p = draw();
    open();
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
    expect(screen.queryByRole("menu")).toBeNull();
    await waitFor(() => expect(document.activeElement).toBe(p.fieldRef.current));
  });
});

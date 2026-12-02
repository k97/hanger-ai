// @vitest-environment happy-dom
import { createRef } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { AskBarView, type AskBarViewProps } from "./AskBarView";
import type { ModelLists } from "./ModelPicker";
import type { Turn } from "../hooks/useAgentRun";
import type { AgentSetup } from "../types/agent";

// The model picker: the toolbar's chip opens one popover (a vendor rail, a search field, one list) of each keyed vendor's
// models. happy-dom lays nothing out, so these pin the DOM contract (names, roles, checks, calls, keys). That the popover
// opens upward and 420px wide, scrolls past its cap, keeps its rail in view, tints the highlighted row and shimmers while
// loading needs a screenshot of the real app. A row is a cmdk `option`: cmdk spends `aria-selected` on the highlight, so
// the check is `aria-checked`.

afterEach(cleanup);

// Base UI's Positioner keeps its collision padding in JS, not in the DOM, so the test reads the props the popover hands it.
const positioned = vi.hoisted(() => ({ props: [] as Record<string, unknown>[] }));
vi.mock("@base-ui/react/popover", async (orig) => {
  const real = await orig<typeof import("@base-ui/react/popover")>();
  const Real = real.Popover.Positioner;
  const Spy = (p: Record<string, unknown>) => {
    positioned.props.push(p);
    return <Real {...(p as object)} />;
  };
  return { ...real, Popover: { ...real.Popover, Positioner: Spy } };
});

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
// Nothing picked: `selected` is only the first keyed vendor, and the chip says Auto.
const AUTO: AgentSetup = { ...TWO, selected: "anthropic", auto: true };
const NO_KEY: AgentSetup = { providers: [NONE[0], NONE[1], NONE[2]], selected: null, auto: true, busy: false };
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
    onAuto: vi.fn(),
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
  return screen.getByRole("dialog");
};
const options = () => screen.getAllByRole("option");
const checked = () => options().filter((r) => r.getAttribute("aria-checked") === "true");
const search = () => screen.getByRole("combobox", { name: "Search models" }) as HTMLInputElement;
const type = (q: string) => fireEvent.change(search(), { target: { value: q } });
const names = (rows: HTMLElement[]) => rows.map((r) => r.textContent);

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

  it("is disabled while a run is live, so the popover cannot open", () => {
    draw({ turns: [running] });
    const chip = trigger("Run with OpenAI") as HTMLButtonElement;
    expect(chip.disabled).toBe(true);
    fireEvent.click(chip);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("asks the host for the lists when the popover opens, not before, and on every open", () => {
    const p = draw();
    expect(p.onModels).not.toHaveBeenCalled();
    open();
    expect(p.onModels).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(search(), { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    open();
    expect(p.onModels).toHaveBeenCalledTimes(2);
  });
});

describe("AskBarView, the model popover", () => {
  it("is a dialog named for the picker, with a search field that takes focus when it opens", async () => {
    draw();
    const dialog = open();
    expect(dialog.getAttribute("aria-label")).toBe("Run with");
    expect(search().getAttribute("placeholder")).toBe("Search models");
    await waitFor(() => expect(document.activeElement).toBe(search()));
  });

  it("lists a group per keyed vendor, named for the vendor, with that vendor's models as options", () => {
    draw();
    open();
    const anthropic = screen.getByRole("group", { name: "Anthropic" });
    const openai = screen.getByRole("group", { name: "OpenAI" });
    expect(names(within(anthropic).getAllByRole("option"))).toEqual(["model-a", "model-a2"]);
    expect(names(within(openai).getAllByRole("option"))).toEqual(["model-b", "model-b2"]);
    expect(screen.queryByRole("group", { name: "Gemini" })).toBeNull();
  });

  it("checks exactly one row: the stored model of the selected vendor", () => {
    draw();
    open();
    expect(names(checked())).toEqual(["model-b"]);
  });

  it("draws the check mark on the checked model row, and on no other row", () => {
    draw();
    open();
    const withMark = options().filter((r) => r.querySelector("svg") !== null);
    expect(names(withMark)).toEqual(["model-b"]);
    expect(withMark[0].getAttribute("aria-checked")).toBe("true");
  });

  it("draws the check mark on the Auto row while Auto is chosen, and on no model row", () => {
    draw({ setup: AUTO });
    open("Run with Auto");
    const withMark = options().filter((r) => r.querySelector("svg") !== null);
    expect(names(withMark)).toEqual(["AutoUses model-a"]);
    expect(withMark[0].getAttribute("aria-checked")).toBe("true");
  });

  it("falls back to the list's own selection when the setup has no stored model yet", () => {
    draw({ setup: { ...TWO, providers: [TWO.providers[0], { ...TWO.providers[1], model: null }, NONE[2]] } });
    open();
    expect(names(checked())).toEqual(["model-b"]);
  });

  it("draws no vendor heading and no rail for one keyed vendor, and still lists its models", () => {
    draw({ setup: ONE });
    const dialog = open("Run with Anthropic");
    expect(within(dialog).queryByText("Anthropic")).toBeNull();
    expect(within(dialog).queryByRole("button", { name: "All" })).toBeNull();
    expect(names(options())).toEqual(["AutoUses model-a", "model-a", "model-a2"]);
  });

  it("picks another vendor's model with both names, and closes", () => {
    const p = draw();
    open();
    fireEvent.click(screen.getByRole("option", { name: "model-a2" }));
    expect(p.onPick).toHaveBeenCalledTimes(1);
    expect(p.onPick).toHaveBeenCalledWith("anthropic", "model-a2");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("picks another model of the selected vendor the same way", () => {
    const p = draw();
    open();
    fireEvent.click(screen.getByRole("option", { name: "model-b2" }));
    expect(p.onPick).toHaveBeenCalledWith("openai", "model-b2");
  });

  it("follows a pick: the chip and the check move with the setup", () => {
    const p = props();
    const { rerender } = render(<AskBarView {...p} />);
    rerender(<AskBarView {...p} setup={{ ...TWO, providers: [{ ...TWO.providers[0], model: "model-a2" }, TWO.providers[1], NONE[2]], selected: "anthropic" }} />);
    const chip = trigger("Run with Anthropic");
    expect(chip.textContent).toContain("model-a2");
    fireEvent.click(chip);
    expect(names(checked())).toEqual(["model-a2"]);
  });

  it("shows a few aria-hidden placeholder rows, no words and no option, while a vendor's list loads", () => {
    draw({ models: { anthropic: "loading", openai: LISTS.openai } });
    open();
    const group = screen.getByRole("group", { name: "Anthropic" });
    expect(within(group).queryAllByRole("option")).toHaveLength(0);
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
    expect(names(within(group).getAllByRole("option"))).toEqual(["model-a"]);
    fireEvent.click(within(group).getByRole("option", { name: "model-a" }));
    expect(p.onPick).toHaveBeenCalledWith("anthropic", "model-a");
  });

  it("offers no row for a failed vendor that has no stored model", () => {
    draw({ setup: { ...TWO, providers: [{ ...TWO.providers[0], model: null }, TWO.providers[1], NONE[2]] }, models: { anthropic: "failed", openai: LISTS.openai } });
    open();
    const group = screen.getByRole("group", { name: "Anthropic" });
    expect(within(group).getByText("Hanger couldn't load Anthropic's models.")).toBeTruthy();
    expect(within(group).queryAllByRole("option")).toHaveLength(0);
  });

  it("says the empty-list line when a vendor lists no models", () => {
    draw({ models: { anthropic: { models: [], selected: null }, openai: LISTS.openai } });
    open();
    expect(within(screen.getByRole("group", { name: "Anthropic" })).getByText("Anthropic listed no models Hanger can use.")).toBeTruthy();
  });

  it("closes on Escape and returns focus to the field", async () => {
    const p = draw();
    open();
    fireEvent.keyDown(search(), { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
    await waitFor(() => expect(document.activeElement).toBe(p.fieldRef.current));
  });
});

// The rail: an All slot, then one button per keyed vendor. It filters the list to a vendor; with All the list is grouped.
describe("AskBarView, the vendor rail", () => {
  const rail = (name: string) => within(screen.getByRole("dialog")).getByRole("button", { name });

  it("holds All first, then a button per keyed vendor, with All pressed to begin with", () => {
    draw();
    open();
    const buttons = within(screen.getByRole("dialog")).getAllByRole("button").filter((b) => b.hasAttribute("aria-pressed"));
    expect(buttons.map((b) => b.getAttribute("aria-label") ?? b.textContent)).toEqual(["All", "Anthropic", "OpenAI"]);
    expect(buttons.map((b) => b.getAttribute("aria-pressed"))).toEqual(["true", "false", "false"]);
  });

  it("narrows the list to one vendor and drops the vendor labels, keeping Auto", () => {
    draw();
    open();
    fireEvent.click(rail("OpenAI"));
    expect(rail("OpenAI").getAttribute("aria-pressed")).toBe("true");
    expect(rail("All").getAttribute("aria-pressed")).toBe("false");
    expect(names(options())).toEqual(["AutoUses model-a", "model-b", "model-b2"]);
    expect(within(screen.getByRole("dialog")).queryByText("Anthropic")).toBeNull();
  });

  it("returns to the grouped list on All", () => {
    draw();
    open();
    fireEvent.click(rail("OpenAI"));
    fireEvent.click(rail("All"));
    expect(names(options())).toEqual(["AutoUses model-a", "model-a", "model-a2", "model-b", "model-b2"]);
    expect(within(screen.getByRole("dialog")).getByText("Anthropic")).toBeTruthy();
  });

  it("starts on All every time it opens", () => {
    draw();
    open();
    fireEvent.click(rail("OpenAI"));
    fireEvent.keyDown(search(), { key: "Escape" });
    open();
    expect(rail("All").getAttribute("aria-pressed")).toBe("true");
  });
});

describe("AskBarView, searching the models", () => {
  it("keeps the rows whose id contains the text, any case, across vendors", () => {
    draw();
    open();
    type("A2");
    expect(names(options())).toEqual(["model-a2"]);
    type("MODEL-B");
    expect(names(options())).toEqual(["model-b", "model-b2"]);
  });

  it("matches a vendor's name too, and lists all its models", () => {
    draw();
    open();
    type("openai");
    expect(names(options())).toEqual(["model-b", "model-b2"]);
  });

  it("hides Auto unless the text could be it", () => {
    draw();
    open();
    type("au");
    expect(names(options())).toEqual(["AutoUses model-a"]);
  });

  it("narrows within the vendor the rail picked", () => {
    draw();
    open();
    fireEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "OpenAI" }));
    type("2");
    expect(names(options())).toEqual(["model-b2"]);
  });

  it("says the search palette's own line when nothing matches", () => {
    draw();
    open();
    type("zzz");
    expect(screen.queryAllByRole("option")).toHaveLength(0);
    expect(screen.getByText("Nothing matches \u201Czzz\u201D.")).toBeTruthy();
  });

  it("says nothing of the kind while something matches", () => {
    draw();
    open();
    type("model");
    expect(screen.queryByText(/Nothing matches/)).toBeNull();
  });
});

// Typing goes to the search field, which keeps focus. Arrow keys move the highlight through the rows, Enter picks it.
describe("AskBarView, the keys", () => {
  const highlighted = () => options().filter((r) => r.getAttribute("data-selected") === "true").map((r) => r.textContent);

  it("opens with the highlight on the checked row", () => {
    draw();
    open();
    expect(highlighted()).toEqual(["model-b"]);
  });

  it("moves the highlight down and up through the rows, Auto first", () => {
    draw();
    open();
    fireEvent.keyDown(search(), { key: "ArrowDown" });
    expect(highlighted()).toEqual(["model-b2"]);
    fireEvent.keyDown(search(), { key: "ArrowUp" });
    fireEvent.keyDown(search(), { key: "ArrowUp" });
    expect(highlighted()).toEqual(["model-a2"]);
  });

  it("wraps: ArrowDown on the last row lands on the first, ArrowUp on the first lands on the last", () => {
    draw();
    open();
    // Auto, model-a, model-a2, model-b (checked), model-b2.
    fireEvent.keyDown(search(), { key: "ArrowDown" });
    expect(highlighted()).toEqual(["model-b2"]);
    fireEvent.keyDown(search(), { key: "ArrowDown" });
    expect(highlighted()).toEqual(["AutoUses model-a"]);
    fireEvent.keyDown(search(), { key: "ArrowUp" });
    expect(highlighted()).toEqual(["model-b2"]);
  });

  it("picks the highlighted row on Enter, and closes", () => {
    const p = draw();
    open();
    fireEvent.keyDown(search(), { key: "ArrowDown" });
    fireEvent.keyDown(search(), { key: "Enter" });
    expect(p.onPick).toHaveBeenCalledWith("openai", "model-b2");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("puts the highlight on the first match as the text changes, so Enter picks it", () => {
    const p = draw();
    open();
    type("a2");
    expect(highlighted()).toEqual(["model-a2"]);
    fireEvent.keyDown(search(), { key: "Enter" });
    expect(p.onPick).toHaveBeenCalledWith("anthropic", "model-a2");
  });

  it("starts the highlight on Auto while Auto is what is chosen, and Enter picks it", () => {
    const p = draw({ setup: AUTO });
    open("Run with Auto");
    expect(highlighted()).toEqual(["AutoUses model-a"]);
    fireEvent.keyDown(search(), { key: "ArrowDown" });
    fireEvent.keyDown(search(), { key: "ArrowUp" });
    fireEvent.keyDown(search(), { key: "Enter" });
    expect(p.onAuto).toHaveBeenCalledTimes(1);
  });
});

// Auto: the chip before any pick, the popover's first row, and the empty state with no key. happy-dom lays nothing out, so
// the chip's width beside a long model id and the mark's alignment are for the screenshot.
describe("AskBarView, Auto", () => {
  it("reads Auto before any pick, with no vendor mark, and says so to a screen reader", () => {
    draw({ setup: AUTO });
    const chip = trigger("Run with Auto");
    expect(chip.getAttribute("data-testid")).toBe("ask-provider");
    expect(chip.textContent).toBe("Auto");
    expect(chip.querySelector("svg[data-brand]")).toBeNull();
    expect(chip.querySelectorAll("svg")).toHaveLength(1);
  });

  it("shows the vendor's mark beside the model's name once a model is picked", () => {
    draw({ setup: { ...AUTO, auto: false } });
    const chip = trigger("Run with Anthropic");
    expect(chip.textContent).toBe("model-a");
    expect(chip.querySelector("svg[data-brand='claude_ai']")).not.toBeNull();
  });

  it("puts Auto first, outside the vendor groups, checked while nothing is picked", () => {
    draw({ setup: AUTO });
    const dialog = open("Run with Auto");
    expect(options().map((r) => r.textContent?.split("Uses")[0])).toEqual(["Auto", "model-a", "model-a2", "model-b", "model-b2"]);
    expect(dialog.contains(options()[0])).toBe(true);
    expect(within(screen.getByRole("group", { name: "Anthropic" })).queryByText("Auto")).toBeNull();
    expect(checked().map((r) => r.textContent?.split("Uses")[0])).toEqual(["Auto"]);
  });

  it("checks no model row of its own while Auto is chosen, even the one it resolves to", () => {
    draw({ setup: AUTO });
    open("Run with Auto");
    expect(checked()).toHaveLength(1);
    expect(screen.getByRole("option", { name: "model-a" }).getAttribute("aria-checked")).toBe("false");
  });

  it("leaves Auto unchecked once a model is picked, and checks that model", () => {
    draw({ setup: { ...AUTO, auto: false } });
    open("Run with Anthropic");
    expect(options()[0].textContent).toContain("Auto");
    expect(options()[0].getAttribute("aria-checked")).toBe("false");
    expect(names(checked())).toEqual(["model-a"]);
  });

  it("names the model Auto resolves to on its row: the first keyed vendor's, whichever is picked", () => {
    draw({ setup: { ...AUTO, selected: "openai", auto: false } });
    open("Run with OpenAI");
    expect(options()[0].textContent).toBe("AutoUses model-a");
  });

  it("names the stored model on the Auto row when the vendor still lists it, though the cached list's own selection is older", () => {
    // The host keeps each list for the session; a model picked since is stored, and a run keeps a stored model its vendor lists.
    draw({ setup: { ...AUTO, providers: [{ ...AUTO.providers[0], model: "model-a2" }, AUTO.providers[1], NONE[2]] } });
    open("Run with Auto");
    expect(options()[0].textContent).toBe("AutoUses model-a2");
  });

  it("falls back to the list's own selection on the Auto row when the stored model is no longer listed", () => {
    draw({ setup: { ...AUTO, providers: [{ ...AUTO.providers[0], model: "model-gone" }, AUTO.providers[1], NONE[2]] } });
    open("Run with Auto");
    expect(options()[0].textContent).toBe("AutoUses model-a");
  });

  it("names no model on the Auto row while that vendor's list loads or has failed", () => {
    draw({ setup: AUTO, models: { anthropic: "loading", openai: LISTS.openai } });
    open("Run with Auto");
    expect(options()[0].textContent).toBe("Auto");
    cleanup();
    draw({ setup: AUTO, models: { anthropic: "failed", openai: LISTS.openai } });
    open("Run with Auto");
    expect(options()[0].textContent).toBe("Auto");
  });

  it("picking Auto tells the host once, without a model, and closes", () => {
    const p = draw({ setup: { ...AUTO, auto: false } });
    open("Run with Anthropic");
    fireEvent.click(options()[0]);
    expect(p.onAuto).toHaveBeenCalledTimes(1);
    expect(p.onPick).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("picking a model while Auto is chosen is still a pick of that vendor and model", () => {
    const p = draw({ setup: AUTO });
    open("Run with Auto");
    fireEvent.click(screen.getByRole("option", { name: "model-a" }));
    expect(p.onPick).toHaveBeenCalledWith("anthropic", "model-a");
    expect(p.onAuto).not.toHaveBeenCalled();
  });

  it("with no key, opens to the empty line and a way to Settings: no search, no rail, no Auto, no models", () => {
    const p = draw({ setup: NO_KEY });
    const chip = trigger("Select model");
    expect(chip.textContent).toBe("Select model");
    fireEvent.click(chip);
    const dialog = screen.getByRole("dialog");
    expect(within(dialog).getByText("Add an AI key in Settings to use the Agent.")).toBeTruthy();
    expect(screen.queryAllByRole("option")).toHaveLength(0);
    expect(screen.queryByRole("combobox")).toBeNull();
    expect(within(dialog).queryByRole("button", { name: "All" })).toBeNull();
    fireEvent.click(within(dialog).getByRole("button", { name: "Open Settings" }));
    expect(p.onOpenSettings).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("is not drawn while the setup is pending or failed, as before", () => {
    draw({ setup: null });
    expect(screen.queryByTestId("ask-provider")).toBeNull();
    cleanup();
    draw({ setup: NO_KEY, setupFailed: true });
    expect(screen.queryByTestId("ask-provider")).toBeNull();
  });
});

// The popover opens upward from a chip at the right edge of a field at the window's foot, and lists every model a key can
// see. Base UI's `--available-height` runs from the anchor to the window's top edge minus its padding, so uncapped by the
// band it once grew over the title band and the traffic lights (frame 09, 2026-12-02). What it then does on screen needs
// a frame from the running app: happy-dom lays out nothing, so these pin the props and classes that make it so.
describe("AskBarView, the model popover's height", () => {
  const BAND = 36; // the title band, `h-9`
  const last = () => positioned.props[positioned.props.length - 1];

  it("is 420 wide and keeps the room it has: capped at 360 or the space Base UI reports, the list scrolling inside", () => {
    draw();
    const cls = open().className.split(/\s+/);
    expect(cls).toContain("w-[420px]");
    expect(cls).toContain("max-h-[min(360px,var(--available-height))]");
    expect(screen.getByRole("listbox").className.split(/\s+/)).toContain("overflow-y-auto");
  });

  it("stops below the title band: the positioner pads its top edge by at least the band", () => {
    positioned.props.length = 0;
    draw();
    open();
    const padding = last()?.collisionPadding as { top?: number } | number | undefined;
    const top = typeof padding === "number" ? padding : (padding?.top ?? 0);
    expect(top).toBeGreaterThanOrEqual(BAND);
  });

  it("opens upward, hanging from the chip's right edge", () => {
    positioned.props.length = 0;
    draw();
    open();
    expect(last()?.side).toBe("top");
    expect(last()?.align).toBe("end");
  });

  it("marks itself for the bar, which must not read a press or an Esc inside it as its own", () => {
    draw();
    expect(open().hasAttribute("data-model-picker")).toBe(true);
  });

  it("scrolls the checked row to the middle of the list when the popover opens, after cmdk's own nearest-edge scroll", async () => {
    const scroll = vi.fn();
    const had = Object.getOwnPropertyDescriptor(Element.prototype, "scrollIntoView");
    Element.prototype.scrollIntoView = scroll;
    try {
      draw();
      open();
      // cmdk scrolls the highlighted row itself with `block: "nearest"` (the highlight opens on the checked row), so a bare
      // "was it scrolled" passes with the picker's own call gone. The row must end on `center`, and last. A frame left over
      // from an earlier test's popover may land here too; it names a row that is gone.
      const ofChecked = () =>
        scroll.mock.calls
          .map((args, i) => ({ row: scroll.mock.contexts[i] as HTMLElement, block: (args[0] as ScrollIntoViewOptions | undefined)?.block }))
          .filter(({ row }) => row.isConnected && row.getAttribute("aria-checked") === "true");
      await waitFor(() => expect(ofChecked().some((c) => c.block === "center")).toBe(true));
      const seen = ofChecked();
      const last = seen[seen.length - 1];
      expect(last.block).toBe("center");
      expect(last.row.textContent).toBe("model-b");
    } finally {
      if (had) Object.defineProperty(Element.prototype, "scrollIntoView", had);
      else delete (Element.prototype as { scrollIntoView?: unknown }).scrollIntoView;
    }
  });
});

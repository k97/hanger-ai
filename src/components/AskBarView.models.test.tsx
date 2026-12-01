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

// Base UI's Positioner keeps its collision padding in JS, not in the DOM, so the test reads the props the menu hands it.
const positioned = vi.hoisted(() => ({ props: [] as Record<string, unknown>[] }));
vi.mock("@base-ui/react/menu", async (orig) => {
  const real = await orig<typeof import("@base-ui/react/menu")>();
  const Real = real.Menu.Positioner;
  const Spy = (p: Record<string, unknown>) => {
    positioned.props.push(p);
    return <Real {...(p as object)} />;
  };
  return { ...real, Menu: { ...real.Menu, Positioner: Spy } };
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
    expect(within(menu).getAllByRole("menuitemradio").map((r) => r.textContent)).toEqual(["AutoUses model-a", "model-a", "model-a2"]);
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

// Auto: the chip before any pick, the menu's first row, and the empty state with no key. happy-dom lays nothing out, so the
// chip's width beside a long model id and the mark's alignment are for the screenshot.
describe("AskBarView, Auto", () => {
  const radios = () => screen.getAllByRole("menuitemradio");
  const checked = () => radios().filter((r) => r.getAttribute("aria-checked") === "true");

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

  it("puts Auto first in the menu, outside the vendor groups, checked while nothing is picked", () => {
    draw({ setup: AUTO });
    const menu = open("Run with Auto");
    expect(radios().map((r) => r.textContent?.split("Uses")[0])).toEqual(["Auto", "model-a", "model-a2", "model-b", "model-b2"]);
    expect(menu.contains(radios()[0])).toBe(true);
    expect(within(screen.getByRole("group", { name: "Anthropic" })).queryByText("Auto")).toBeNull();
    expect(checked().map((r) => r.textContent?.split("Uses")[0])).toEqual(["Auto"]);
  });

  it("checks no model row of its own while Auto is chosen, even the one it resolves to", () => {
    draw({ setup: AUTO });
    open("Run with Auto");
    expect(checked()).toHaveLength(1);
    expect(screen.getByRole("menuitemradio", { name: "model-a" }).getAttribute("aria-checked")).toBe("false");
  });

  it("leaves Auto unchecked once a model is picked, and checks that model", () => {
    draw({ setup: { ...AUTO, auto: false } });
    open("Run with Anthropic");
    expect(radios()[0].textContent).toContain("Auto");
    expect(radios()[0].getAttribute("aria-checked")).toBe("false");
    expect(checked().map((r) => r.textContent)).toEqual(["model-a"]);
  });

  it("names the model Auto resolves to on its row: the first keyed vendor's, whichever is picked", () => {
    draw({ setup: { ...AUTO, selected: "openai", auto: false } });
    open("Run with OpenAI");
    expect(radios()[0].textContent).toBe("AutoUses model-a");
  });

  it("names the stored model on the Auto row when the vendor still lists it, though the cached list's own selection is older", () => {
    // The host keeps each list for the session; a model picked since is stored, and a run keeps a stored model its vendor lists.
    draw({ setup: { ...AUTO, providers: [{ ...AUTO.providers[0], model: "model-a2" }, AUTO.providers[1], NONE[2]] } });
    open("Run with Auto");
    expect(radios()[0].textContent).toBe("AutoUses model-a2");
  });

  it("falls back to the list's own selection on the Auto row when the stored model is no longer listed", () => {
    draw({ setup: { ...AUTO, providers: [{ ...AUTO.providers[0], model: "model-gone" }, AUTO.providers[1], NONE[2]] } });
    open("Run with Auto");
    expect(radios()[0].textContent).toBe("AutoUses model-a");
  });

  it("names no model on the Auto row while that vendor's list loads or has failed", () => {
    draw({ setup: AUTO, models: { anthropic: "loading", openai: LISTS.openai } });
    open("Run with Auto");
    expect(radios()[0].textContent).toBe("Auto");
    cleanup();
    draw({ setup: AUTO, models: { anthropic: "failed", openai: LISTS.openai } });
    open("Run with Auto");
    expect(radios()[0].textContent).toBe("Auto");
  });

  it("picking Auto tells the host once, without a model, and closes", () => {
    const p = draw({ setup: { ...AUTO, auto: false } });
    open("Run with Anthropic");
    fireEvent.click(radios()[0]);
    expect(p.onAuto).toHaveBeenCalledTimes(1);
    expect(p.onPick).not.toHaveBeenCalled();
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("picking a model while Auto is chosen is still a pick of that vendor and model", () => {
    const p = draw({ setup: AUTO });
    open("Run with Auto");
    fireEvent.click(screen.getByRole("menuitemradio", { name: "model-a" }));
    expect(p.onPick).toHaveBeenCalledWith("anthropic", "model-a");
    expect(p.onAuto).not.toHaveBeenCalled();
  });

  it("with no key, opens the same menu to the empty line and a way to Settings, with no Auto row and no models", () => {
    const p = draw({ setup: NO_KEY });
    const chip = trigger("Select model");
    expect(chip.textContent).toBe("Select model");
    fireEvent.click(chip);
    const menu = screen.getByRole("menu");
    expect(within(menu).getByText("Add an AI key in Settings to use the Agent.")).toBeTruthy();
    expect(screen.queryAllByRole("menuitemradio")).toHaveLength(0);
    fireEvent.click(within(menu).getByRole("menuitem", { name: "Open Settings" }));
    expect(p.onOpenSettings).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("is not drawn while the setup is pending or failed, as before", () => {
    draw({ setup: null });
    expect(screen.queryByTestId("ask-provider")).toBeNull();
    cleanup();
    draw({ setup: NO_KEY, setupFailed: true });
    expect(screen.queryByTestId("ask-provider")).toBeNull();
  });
});

// The model menu opens upward from a field at the window's foot and lists every model a key can see. Base UI's
// `--available-height` runs from the anchor to the window's top edge minus a 5px padding, so uncapped by the band it
// grew to 646px in a 748px window, over the title band and the traffic lights (frame 09, 2026-12-02). What the menu
// then does on screen needs a frame from the running app: happy-dom lays out nothing, so these pin the props and
// classes that make it so.
describe("AskBarView, the model menu's height", () => {
  const BAND = 36; // the title band, `h-9`

  it("keeps the room it has: capped to the space Base UI reports, scrolling inside", () => {
    draw();
    const cls = open().className.split(/\s+/);
    expect(cls).toContain("max-h-(--available-height)");
    expect(cls).toContain("overflow-y-auto");
  });

  it("stops below the title band: the positioner pads its top edge by at least the band", () => {
    positioned.props.length = 0;
    draw();
    open();
    const padding = positioned.props[positioned.props.length - 1]?.collisionPadding as { top?: number } | number | undefined;
    const top = typeof padding === "number" ? padding : (padding?.top ?? 0);
    expect(top).toBeGreaterThanOrEqual(BAND);
  });

  it("opens upward still", () => {
    positioned.props.length = 0;
    draw();
    open();
    expect(positioned.props[positioned.props.length - 1]?.side).toBe("top");
  });

  it("scrolls the checked row into view when the menu opens", async () => {
    const scroll = vi.fn();
    const had = Object.getOwnPropertyDescriptor(Element.prototype, "scrollIntoView");
    Element.prototype.scrollIntoView = scroll;
    try {
      draw();
      open();
      // A frame left over from an earlier test's menu may land here too; it names a row that is gone.
      const drawn = () => (scroll.mock.contexts as HTMLElement[]).filter((row) => row.isConnected);
      await waitFor(() => expect(drawn()).toHaveLength(1));
      expect(drawn()[0].getAttribute("aria-checked")).toBe("true");
      expect(drawn()[0].textContent).toBe("model-b");
    } finally {
      if (had) Object.defineProperty(Element.prototype, "scrollIntoView", had);
      else delete (Element.prototype as { scrollIntoView?: unknown }).scrollIntoView;
    }
  });
});

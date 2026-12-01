// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import { render, screen, fireEvent, cleanup, within } from "@testing-library/react";
import DesignSystemPane from "../components/DesignSystemPane";
import DesignSystemSidebar from "../components/DesignSystemSidebar";
import { DESIGN_SECTIONS, SAMPLE_PROPOSALS } from "../data/designSystemFixtures";
import * as copy from "../utils/agentCopy";
import { outcomeLine } from "../utils/agentLines";
import { askLine } from "../utils/proposalCopy";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => null),
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));

/** Every component the page promises to render, by the caption it wears.
 *  A component added to the app and not to this list is not on the page —
 *  that is the omission this pins, and the reason the list is explicit. */
const INVENTORY = [
  "LinkStateLegend",
  "ReviewPillActions",
  "GelMeter",
  "MechanismGlyph",
  "EngineReachTiles",
  "EngineLabel · BrandIcon",
  "DisclosureBanner",
  "GroupHead · a repository's rows",
  "ScanStatusIndicator",
  "HangerMark",
  "CategoryFilterCards",
  "Tooltip",
  "HoverCard",
  "GroupTicks",
  "Tabs",
  "UnderlineTabs",
  "ViewControl",
  "OverflowMenu",
  "InfoPopover",
  "Mini button",
  "LayerSwitch",
  "FindingChip",
  "FindingPopover",
  "InspectorCap",
  "ListCard · ListCardRow",
  "ReachCard",
  "OriginValue",
  "ScanStamp",
  "OverlayThumb",
  "SearchPalette",
  "SwitchNotice",
  "AskBarView",
  "AgentReference",
];

describe("Design system — the system, rendered by the app that uses it", () => {
  beforeEach(() => cleanup());

  it("renders every section the sidebar lists, in order, under its anchor", () => {
    render(<DesignSystemPane section="colour" />);
    const headings = screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
    expect(headings).toEqual(DESIGN_SECTIONS.map((s) => s.label));
    for (const s of DESIGN_SECTIONS) {
      expect(document.getElementById(`ds-${s.id}`), `anchor ds-${s.id}`).toBeTruthy();
    }
  });

  it("renders the real component inventory, each captioned by name", () => {
    render(<DesignSystemPane section="components" />);
    for (const name of INVENTORY) {
      expect(screen.getByText(name), `${name} specimen`).toBeTruthy();
    }
  });

  it("marks fixture-fed specimens as sample, and says so in the foot", () => {
    render(<DesignSystemPane section="components" />);
    // A 142 on this page must never read as the store. The strip and the
    // GelMeter specimen share the split, so both meters carry the label;
    // every figure that holds one must be marked.
    const meters = screen.getAllByRole("img", { name: /105 linked, 6 drifted, 2 broken, 29 local only/ });
    expect(meters.length).toBeGreaterThan(0);
    for (const meter of meters) {
      const figure = meter.closest("figure")!;
      expect(within(figure).getByText("sample")).toBeTruthy();
    }
    expect(screen.getByText(/every figure on this page is sample data/)).toBeTruthy();
  });

  it("opens the HoverCard specimen on focus and shows only its group title and count", async () => {
    render(<DesignSystemPane section="components" />);
    const trigger = screen.getByRole("button", { name: "Skills · 7" });

    fireEvent.focus(trigger);

    const preview = await screen.findByTestId("ds-hover-card-content");
    expect(preview.textContent).toBe("Skills · 7");
    expect(preview.textContent).not.toContain("zoom-out");
  });

  it("opens the HoverCard specimen on pointer hover", async () => {
    render(<DesignSystemPane section="components" />);
    const trigger = screen.getByRole("button", { name: "Skills · 7" });

    // Base UI's native mouseenter handler opens the preview; pointerenter
    // establishes that this is a mouse rather than a touch interaction.
    fireEvent.pointerEnter(trigger, { pointerType: "mouse" });
    fireEvent.mouseEnter(trigger);

    expect(await screen.findByTestId("ds-hover-card-content")).toBeTruthy();
  });

  it("keeps the GroupTicks specimen inside a static MessageScroller list", () => {
    render(<DesignSystemPane section="components" />);
    const nav = screen.getByRole("navigation", { name: "Jump to a group" });
    const items = Array.from(document.querySelectorAll('[data-message-id^="ds-ticks-"]'));
    const content = items[0]?.parentElement;
    const children = Array.from(content?.children ?? []);
    const spacers = children.filter((child) => child.hasAttribute("data-message-scroller-spacer"));
    const contentItems = children.filter((child) => !child.hasAttribute("data-message-scroller-spacer"));

    expect(within(nav).getAllByRole("button")).toHaveLength(4);
    expect(content?.getAttribute("role")).toBe("list");
    expect(content?.getAttribute("aria-live")).toBe("off");
    expect(spacers).toHaveLength(1);
    expect(spacers[0]?.getAttribute("aria-hidden")).toBe("true");
    expect(spacers[0]?.hasAttribute("hidden")).toBe(true);
    expect(contentItems.every((item) => item.getAttribute("role") === "listitem")).toBe(true);
    expect(items.map((item) => item.getAttribute("data-message-id"))).toEqual([
      "ds-ticks-skills",
      "ds-ticks-tools",
      "ds-ticks-rules",
      "ds-ticks-subagents",
    ]);
    expect(items.every((item) => item.getAttribute("role") === "listitem")).toBe(true);
    expect(screen.getByRole("region", { name: "Design system" })).toBeTruthy();
  });

  it("names tokens rather than values in source; values are read at runtime", () => {
    render(<DesignSystemPane section="colour" />);
    // The swatch labels are the CSS custom property names.
    for (const token of ["--page", "--plane", "--ink-1", "--fill", "--brand", "--gel-aqua", "--scrim"]) {
      expect(screen.getByText(token), token).toBeTruthy();
    }
  });

  it("interactive specimens interact: a category chip presses, a legend toggles", () => {
    render(<DesignSystemPane section="controls" />);
    const chips = screen.getByRole("tablist", { name: "Filter by category" });
    fireEvent.click(within(chips).getByRole("tab", { name: /^Skills/ }));
    expect(within(chips).getByRole("tab", { name: /^Skills/ }).getAttribute("aria-selected")).toBe("true");

    // The link-state legend draws twice on the page since the overview
    // card's All engines specimen (2026-11-26): the strip's is the first.
    fireEvent.click(screen.getAllByText("drifted")[0]);
    expect(screen.getAllByText("drifted")[0].closest("button")!.getAttribute("aria-pressed")).toBe("true");
  });

  it("the switch specimen is a pressable button whose decorative track follows its state", () => {
    render(<DesignSystemPane section="controls" />);
    const button = screen.getByRole("button", { name: "Sample switch" });
    const track = button.querySelector('[data-testid="layer-switch"]')!;
    expect(track.getAttribute("aria-hidden")).toBe("true");
    const knob = () => (track.firstElementChild as Element).getAttribute("class")!.split(/\s+/);
    const fill = () => track.getAttribute("class")!.split(/\s+/);

    expect(button.getAttribute("aria-pressed")).toBe("false");
    expect(fill()).toContain("gel-track");
    expect(knob()).not.toContain("translate-x-2.5");

    fireEvent.click(button);
    expect(button.getAttribute("aria-pressed")).toBe("true");
    expect(fill()).toContain("gel-fill");
    expect(knob()).toEqual(expect.arrayContaining(["bg-on-fill", "translate-x-2.5"]));
  });

  it("the sidebar lists the same sections and reports a choice rather than owning it", () => {
    const onSelectSection = vi.fn();
    render(
      <DesignSystemSidebar
        width={216}
        setWidth={() => {}}
        collapsed={false}
        setCollapsed={() => {}}
        section="colour"
        onSelectSection={onSelectSection}
      />
    );
    const rows = screen.getAllByRole("button").map((r) => r.textContent);
    expect(rows).toEqual(DESIGN_SECTIONS.map((s) => s.label));
    // The TOC is layered: one eyebrow per group, in reading order, each
    // directly above its own rows — Typography and Iconography under Styles.
    const list = screen.getByTestId("design-sidebar");
    const texts = Array.from(list.querySelectorAll("[data-testid='design-toc-group'], [role='button']")).map(
      (el) => el.textContent
    );
    expect(texts).toEqual([
      "Foundations", "Colour", "Geometry", "Motion",
      "Styles", "Typography", "Iconography",
      "Components", "Controls", "Composites",
    ]);
    fireEvent.click(screen.getByRole("button", { name: "Motion" }));
    expect(onSelectSection).toHaveBeenCalledWith("motion");
  });
});

/* Typography and Iconography — Karthik's ask, 2026-08-28: the Type section
 * takes its full name and covers the font families; the icon system (§4 of
 * DESIGN.md) gets a section of its own, between Motion and Controls where
 * §4 sits between §3 and §5. */
describe("Design system — Typography and Iconography", () => {
  beforeEach(() => cleanup());

  /* Grouped, Karthik's ruling 2026-08-28 after the atomic-design read:
   * Material's three words. Tokens read from the theme are Foundations;
   * fonts and marks — the first things you can see — are Styles; what is
   * built from them is Components, and the section that used to carry the
   * group's own name is Composites so the group does not name one member. */
  it("the sections read Typography and Iconography, grouped Foundations · Styles · Components", () => {
    const labels = DESIGN_SECTIONS.map((s) => s.label);
    expect(labels).toEqual(["Colour", "Geometry", "Motion", "Typography", "Iconography", "Controls", "Composites"]);
    expect(DESIGN_SECTIONS.map((s) => s.group)).toEqual([
      "Foundations", "Foundations", "Foundations", "Styles", "Styles", "Components", "Components",
    ]);
    render(<DesignSystemPane section="colour" />);
    expect(screen.getByRole("heading", { level: 2, name: "Typography" })).toBeTruthy();
    expect(screen.getByRole("heading", { level: 2, name: "Iconography" })).toBeTruthy();
    expect(screen.queryByRole("heading", { level: 2, name: "Type" })).toBeNull();
    expect(document.getElementById("ds-iconography")).toBeTruthy();
  });

  it("Typography names the three font stacks and says the two sans stacks are one", () => {
    render(<DesignSystemPane section="type" />);
    const section = document.getElementById("ds-type")!;
    for (const token of ["--font-sans", "--font-flex", "--font-mono"]) {
      expect(within(section).getByText(token), token).toBeTruthy();
    }
    // tokens.css:65-66 declare --font-flex with the same stack as --font-sans;
    // the page states it rather than implying a second face exists.
    expect(within(section).getByText(/same stack/i)).toBeTruthy();
    // The scale rows carry the role §2's table gives each size.
    expect(within(section).getByText("display")).toBeTruthy();
    expect(within(section).getByText("body")).toBeTruthy();
  });

  it("Iconography rosters the marks by export name, shows the stroke per size band, and the brand sprite", () => {
    render(<DesignSystemPane section="iconography" />);
    const section = document.getElementById("ds-iconography")!;
    // Rendered from the module, so a mark added to icons.tsx appears here
    // without anyone listing it: one Heroicons mark, one lucide static mark,
    // one animated mark, the hand-drawn one.
    for (const name of ["FolderIcon", "GitMergeIcon", "GitPullRequestClosedIcon", "RevealInFileManagerIcon"]) {
      expect(within(section).getByText(name), name).toBeTruthy();
    }
    // strokeFor (icons.tsx) is one continuous rule; the ladder's six bands
    // (12/13/14/16/20/24) render four distinct values, 2, 1.85, 1.71 and
    // 1.5 — 1.5 repeats across three bands (16, 20, 24). A bare stroke
    // value cannot fail here: the size label sits beside it in the same
    // string ("12 · 2"), so a query for "2" with exact:false matches the
    // "12" alone regardless of what the stroke renders. Assert the whole
    // label instead. getAllByText, not getByText, because "16 · 1.5"
    // repeats at 20 and 24.
    for (const label of ["12 · 2", "13 · 1.85", "14 · 1.71", "16 · 1.5"]) {
      expect(within(section).getAllByText(label).length, label).toBeGreaterThan(0);
    }
    // Every BrandId draws from the sprite; Codex carries its dark twin.
    expect(section.querySelector('use[href="#brand-devin"]')).toBeTruthy();
    expect(section.querySelector('use[href="#brand-codex-dark"]')).toBeTruthy();
  });
});

/* The floating Ask bar (plan 2026-11-30-floating-ask-plan.md, Task 7). Every state is the real
 * AskBarView in a fixed-size box standing in for the main column; each box carries a testid and
 * the copy constants the real bar draws from, so a state that stopped drawing what it names fails
 * here. happy-dom lays out nothing, so what these cannot see is placement and size. */
describe("Design system — the Ask bar's specimens", () => {
  beforeEach(() => cleanup());
  const state = (id: string) => within(screen.getByTestId(`ask-state-${id}`));

  it("draws the bar at rest: the pill with the field and the shortcut, no card", () => {
    render(<DesignSystemPane section="components" />);
    expect(state("idle").getByTestId("ask-surface")).toBeTruthy();
    expect(state("idle").queryByTestId("ask-card")).toBeNull();
    expect(state("idle").getByText(copy.ASK_OPEN_KEY)).toBeTruthy();
  });

  it("draws the card before a thread: chips, All suggestions and the history icon", () => {
    render(<DesignSystemPane section="components" />);
    expect(state("chips").getByTestId("ask-chips")).toBeTruthy();
    expect(state("chips").getByRole("button", { name: copy.ASK_HISTORY_LABEL })).toBeTruthy();
    expect(state("chips").getByRole("button", { name: copy.ASK_ALL_SUGGESTIONS })).toBeTruthy();
  });

  it("draws the expanded card with its closed steps group, an answer, its references and its actions", () => {
    render(<DesignSystemPane section="components" />);
    expect(state("expanded").getByRole("button", { name: copy.ASK_COLLAPSE_LABEL })).toBeTruthy();
    // P1: a finished run's tool lines sit in a group that is closed until it is clicked.
    expect(state("expanded").queryByText(copy.toolTitle("find_assets"))).toBeNull();
    fireEvent.click(state("expanded").getByRole("button", { name: copy.workedLine(12_400) }));
    expect(state("expanded").getByText(copy.toolTitle("find_assets"))).toBeTruthy();
    expect(state("expanded").getByTestId("ask-answer")).toBeTruthy();
    expect(state("expanded").getByTestId("agent-ref-asset")).toBeTruthy();
    expect(state("expanded").getByRole("button", { name: copy.ASK_COPY_ANSWER })).toBeTruthy();
    expect(state("expanded").getByRole("button", { name: copy.ASK_TRY_AGAIN })).toBeTruthy();
  });

  it("draws a working run with its steps open, and Stop in place of Send", () => {
    render(<DesignSystemPane section="components" />);
    expect(state("streaming").getByRole("button", { name: copy.ASK_STOP_LABEL })).toBeTruthy();
    expect(state("streaming").queryByRole("button", { name: copy.ASK_SEND_LABEL })).toBeNull();
    expect(state("streaming").getByRole("button", { name: copy.AGENT_RUNNING }).getAttribute("aria-expanded")).toBe("true");
    expect(state("streaming").getByText(copy.toolTitle("reach"))).toBeTruthy();
  });

  it("draws the Working line alone before the first step", () => {
    render(<DesignSystemPane section="components" />);
    expect(state("working").getByTestId("ask-steps").textContent).toBe(copy.AGENT_RUNNING);
    expect(state("working").queryByRole("button", { name: copy.AGENT_RUNNING })).toBeNull();
  });

  it("draws the steps group and the actions row as specimens of their own", () => {
    render(<DesignSystemPane section="components" />);
    const steps = within(screen.getByTestId("ask-steps-specimen"));
    expect(steps.getByRole("button", { name: copy.workedLine(12_400) })).toBeTruthy();
    expect(steps.getByRole("button", { name: copy.workedLine(65_000) })).toBeTruthy();
    expect(steps.getByRole("button", { name: copy.stepsLine(2) })).toBeTruthy();
    expect(within(screen.getByTestId("ask-actions-specimen")).getByRole("button", { name: copy.ASK_COPY_ANSWER })).toBeTruthy();
  });

  it("draws a waiting proposal in the approval band", () => {
    render(<DesignSystemPane section="components" />);
    expect(state("proposal").getByTestId("proposal-band")).toBeTruthy();
  });

  it("draws no key as a line and a way to Settings", () => {
    render(<DesignSystemPane section="components" />);
    expect(state("no-key").getByText(copy.NO_KEY_LINE)).toBeTruthy();
    expect(state("no-key").getByRole("button", { name: copy.OPEN_SETTINGS_LABEL })).toBeTruthy();
  });

  it("draws a refusal and a busy provider with Try again", () => {
    render(<DesignSystemPane section="components" />);
    expect(state("refused").getByText(outcomeLine({ kind: "failed", code: "refused" }, null, null, "anthropic"))).toBeTruthy();
    expect(state("refused").getByRole("button", { name: copy.ASK_TRY_AGAIN })).toBeTruthy();
    expect(state("busy").getByText(copy.providerBusyLine(503, copy.providerName("anthropic")))).toBeTruthy();
  });

  it("draws the shortened line under an answer that ran too long", () => {
    render(<DesignSystemPane section="components" />);
    expect(state("shortened").getByText(copy.ASK_SHORTENED_LINE)).toBeTruthy();
  });

  it("opens an empty history menu on a thread with no earlier chats", () => {
    render(<DesignSystemPane section="components" />);
    fireEvent.click(state("empty-history").getByRole("button", { name: copy.ASK_HISTORY_LABEL }));
    expect(screen.getByText(copy.ASK_NO_CHATS_LINE)).toBeTruthy();
  });

  it("gives each state a box of its own that is the positioning context for the bar", () => {
    render(<DesignSystemPane section="components" />);
    // Class contract: happy-dom has no layout, so this is all it can say about `absolute`.
    const boxes = screen.getAllByTestId(/^ask-state-/);
    expect(boxes.length).toBeGreaterThan(1);
    for (const box of boxes) {
      const id = box.getAttribute("data-testid");
      expect(box.className, id!).toMatch(/\brelative\b/);
      // A fixed height: the bar is absolute at the foot and a box with none would collapse around it.
      expect(box.className, id!).toMatch(/(^|\s)h-/);
      expect(box.querySelector('[data-testid="ask-bar"]'), id!).not.toBeNull();
    }
  });

  it("draws an asset, an engine and a proposal reference, and replaces the retired AgentPanel specimen", () => {
    render(<DesignSystemPane section="components" />);
    const refs = within(screen.getByTestId("agent-reference-specimen"));
    expect(refs.getByTestId("agent-ref-asset")).toBeTruthy();
    expect(refs.getByText("Claude Code")).toBeTruthy();
    expect(refs.getByText(askLine(SAMPLE_PROPOSALS[0]))).toBeTruthy();
    expect(screen.queryByText("AgentPanel")).toBeNull();
  });

  it("shows the Conversation that does not follow the foot, with its spacer", () => {
    render(<DesignSystemPane section="components" />);
    const log = screen.getByTestId("conversation-ask-specimen").querySelector('[role="log"]')!;
    expect(log.querySelector("[data-conversation-spacer]")).toBeTruthy();
  });
});

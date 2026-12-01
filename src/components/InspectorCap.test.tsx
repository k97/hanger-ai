// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent, within } from "@testing-library/react";
import { createRef } from "react";
import InspectorCap, { type InspectorCapProps } from "./InspectorCap";
import type { AssetFindings, ReviewIssue } from "../utils/reviewIssues";

afterEach(cleanup);

function makeIssue(overrides: Partial<ReviewIssue> = {}): ReviewIssue {
  return {
    id: "Skills:broken:/repo/.claude/skills/code-review/SKILL.md",
    name: "code-review",
    category: "Skills",
    kind: "broken",
    problem: "Target missing",
    path: "/repo/.claude/skills/code-review/SKILL.md",
    whereLabel: "Global",
    whereKeys: ["global"],
    crossRepo: false,
    ...overrides,
  };
}

const ASSET = {
  name: "code-review",
  category: "Skills" as const,
  path: "/repo/.claude/skills/code-review/SKILL.md",
};

const NO_FINDINGS: AssetFindings = { issues: [], count: 0, severity: "warning" };
const ONE_FINDING: AssetFindings = { issues: [makeIssue()], count: 1, severity: "warning" };

/** The callbacks the cap keeps; `hasActions` is on for a selected asset, off for a kept server. */
function renderCap(over: Partial<InspectorCapProps> = {}) {
  const host = createRef<HTMLDivElement>();
  const callbacks = {
    onReview: vi.fn(),
    onToggleExpanded: vi.fn(),
    onToggleInspector: vi.fn(),
  };
  render(
    <div ref={host}>
      <InspectorCap
        asset={ASSET}
        place="Global"
        findings={NO_FINDINGS}
        inspectorExpanded={false}
        clampTo={host}
        hasActions
        {...callbacks}
        {...over}
      />
    </div>
  );
  return callbacks;
}

/** aria-label when the control is icon-only, otherwise its visible text. */
function accessibleName(el: Element): string {
  return el.getAttribute("aria-label") ?? el.textContent?.trim() ?? "";
}

describe("InspectorCap", () => {
  it("renders the eyebrow as kind · place, sentence case in caption ink", () => {
    renderCap({ place: "Global" });
    const eyebrow = screen.getByTestId("inspector-cap-eyebrow");
    expect(eyebrow.textContent).toBe("Skill · Global");
    expect(eyebrow.className).toContain("text-small");
    expect(eyebrow.className).toContain("text-ink-3");
    expect(eyebrow.className).not.toContain("uppercase");
  });

  // The dot is the chip's understudy, not its echo: while `1 flagged` is on
  // the surface the dot said the same thing twice, which read as noise
  // (Karthik, 2026-08-28). It appears only at the shed width, where the chip
  // has gone into the menu and nothing else on the surface says a finding
  // exists.
  it("marks the kind glyph with a state dot only when the chip has shed off the surface", () => {
    renderCap({ findings: NO_FINDINGS });
    expect(screen.queryByTestId("inspector-cap-glyph-dot")).toBeNull();
    cleanup();
    renderCap({ findings: ONE_FINDING });
    expect(screen.queryByTestId("inspector-cap-glyph-dot")).toBeNull();
    cleanup();
    renderCap({ findings: NO_FINDINGS, forceShed: 2 });
    expect(screen.queryByTestId("inspector-cap-glyph-dot")).toBeNull();
    cleanup();
    renderCap({ findings: ONE_FINDING, forceShed: 2 });
    expect(screen.getByTestId("inspector-cap-glyph-dot").className).toContain("bg-state-warning");
  });

  it("wires the finding chip to the asset's issues: count, and popover lines from problem", () => {
    renderCap({ findings: ONE_FINDING });
    const chip = screen.getByRole("button", { name: "1 flagged" });
    fireEvent.click(chip);
    const pop = screen.getByRole("dialog", { name: "1 flagged" });
    expect(pop.querySelector("li")?.textContent).toBe("Target missing");
  });

  /* Important 1 (final review, 2026-08-28): the chip took ONE severity for
     every line. `AssetFindings.severity` is the asset's AGGREGATE — danger
     if ANY issue is broken-or-parse — so an asset
     holding a broken link and a drifted copy painted both dots danger,
     while the hero pill, which severities each issue on its own, painted
     the drifted one warning. Two surfaces, one issue, two colours.

     Wrong implementation this catches: passing the aggregate down to every
     line (`lines.map((text) => ({ severity, text }))`), which makes the
     second dot danger. */
  it("severities each popover line on its own issue, not on the asset's aggregate", () => {
    const broken = makeIssue({ id: "Skills:broken:/a", kind: "broken", problem: "Target missing" });
    const drifted = makeIssue({ id: "Skills:drifted:/b", kind: "drifted", problem: "Copy has diverged" });
    renderCap({ findings: { issues: [broken, drifted], count: 2, severity: "danger" } });
    fireEvent.click(screen.getByRole("button", { name: "2 flagged" }));
    const lines = screen.getAllByTestId("finding-popover-line");
    expect(lines[0].textContent).toBe("Target missing");
    expect(lines[0].querySelector("i")!.className).toContain("bg-state-danger");
    expect(lines[1].textContent).toBe("Copy has diverged");
    expect(lines[1].querySelector("i")!.className).toContain("bg-state-warning");
  });

  it("routes the chip's Needs review action to onReview with the first issue", () => {
    const { onReview } = renderCap({ findings: ONE_FINDING });
    fireEvent.click(screen.getByRole("button", { name: "1 flagged" }));
    fireEvent.click(screen.getByRole("button", { name: "Needs review →" }));
    expect(onReview).toHaveBeenCalledTimes(1);
    expect(onReview).toHaveBeenCalledWith(ONE_FINDING.issues[0]);
  });

  it("orders the trailing cluster Expand inspector, Toggle inspector: no Open, no ⋮", () => {
    renderCap();
    const trailing = screen.getByTestId("inspector-cap-trailing");
    const names = within(trailing)
      .getAllByRole("button")
      .map((b) => accessibleName(b));
    expect(names).toEqual(["Expand inspector", "Toggle inspector"]);
  });

  // Open and the ⋮ moved to the inspector header (AssetActions, round 61).
  // They leave at every shed level, not just at rest.
  it("draws no Open and no ⋮ at any shed level", () => {
    for (const forceShed of [0, 1, 2] as const) {
      renderCap({ forceShed, findings: ONE_FINDING });
      expect(screen.queryByRole("button", { name: /^Open/ }), `Open at shed ${forceShed}`).toBeNull();
      expect(screen.queryByRole("button", { name: "More actions" }), `⋮ at shed ${forceShed}`).toBeNull();
      cleanup();
    }
  });

  it("takes the chip off the surface for the glyph dot at forceShed=2, and the chip stays at 0 and 1", () => {
    renderCap({ forceShed: 1, findings: ONE_FINDING });
    expect(screen.getByRole("button", { name: "1 flagged" })).toBeTruthy();
    cleanup();
    renderCap({ forceShed: 2, findings: ONE_FINDING });
    expect(screen.queryByRole("button", { name: "1 flagged" })).toBeNull();
    expect(screen.getByTestId("inspector-cap-glyph-dot")).toBeTruthy();
  });

  it("renders only Expand and Hide with no asset selected", () => {
    renderCap({ asset: null });
    const buttons = screen.getAllByRole("button");
    expect(buttons.map((b) => b.getAttribute("aria-label"))).toEqual(["Expand inspector", "Toggle inspector"]);
  });

  it("gives the kind glyph an accessible tooltip only for a project-scoped asset", () => {
    renderCap({ place: "Global" });
    expect(screen.queryByRole("img", { name: "Skill · Global" })).toBeNull();
    cleanup();
    renderCap({ place: "hanger-ai" });
    expect(screen.getByRole("img", { name: "Skill · hanger-ai" })).toBeTruthy();
  });

  // A mark takes the ink of the text it sits beside: the kind icon matches
  // the caption ink of the eyebrow next to it (Karthik, 2026-08-28, I3).
  it("the kind icon takes the caption's ink", () => {
    renderCap({ place: "hanger-ai" });
    const icon = screen.getByRole("img", { name: "Skill · hanger-ai" });
    expect(icon.getAttribute("class")).toContain("text-ink-3");
    expect(icon.getAttribute("class")).not.toContain("text-ink-2");
  });

  // The Global-scope branch (place: "Global") has no Tooltip and no
  // role="img" — the icon is plain aria-hidden — so it is reached through
  // the row's own structure, not getByRole, which has nothing to find here.
  it("the kind icon takes the caption's ink in the aria-hidden Global branch too", () => {
    renderCap({ place: "Global" });
    const eyebrow = screen.getByTestId("inspector-cap-eyebrow");
    const iconWrapper = eyebrow.previousElementSibling as HTMLElement;
    const icon = iconWrapper?.querySelector("svg");
    expect(icon).toBeTruthy();
    expect(icon!.getAttribute("class")).toContain("text-ink-3");
    expect(icon!.getAttribute("class")).not.toContain("text-ink-2");
  });

  it("never sheds a cap with no header actions: findings keep their chip (forceShed=2)", () => {
    renderCap({ asset: { category: "Tools" }, hasActions: false, findings: ONE_FINDING, forceShed: 2 });
    expect(screen.getByRole("button", { name: "1 flagged" })).toBeTruthy();
  });

  /**
   * `1 flagged` once sat beside the Open CTA (26px both); the CTA has left the
   * cap for the header, and the chip's baseline fix stays.
   *
   * The chip's wrapper was a plain block, so FindingChip's `inline-flex` root
   * sat on its baseline — measured in the running app at 2x, the chip spanned
   * y 15..66 against Link to…'s y 14..65. One device pixel, on both edges,
   * enough to see. As a flex item the wrapper blockifies to `flex`, which
   * takes the child off the baseline; both now span y 14..65.
   *
   *
   * A CLASS CONTRACT, and only that. happy-dom lays nothing out, so no
   * assertion here can see a pixel of either problem — `getBoundingClientRect`
   * is 0 and there is no baseline (`verification.md`, on geometry). The
   * geometry is verified by screenshot; this keeps the two classes that
   * produce it from being quietly dropped.
   */
  it("[class contract] keeps the chip off the baseline", () => {
    renderCap({ findings: ONE_FINDING });

    const chip = screen.getByRole("button", { name: /1 flagged/ });
    const wrapper = chip.closest("div") as HTMLElement;
    expect(wrapper, "the chip's wrapper").toBeTruthy();
    expect(
      wrapper.className.split(/\s+/),
      "a block wrapper puts FindingChip's inline-flex root back on the baseline",
    ).toContain("inline-flex");
  });


});

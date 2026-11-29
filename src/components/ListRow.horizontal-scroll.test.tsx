// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, cleanup } from "@testing-library/react";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => undefined) }));

import ListRow from "./ListRow";
import { INSPECTOR_MIN_WIDTH, MAIN_MIN_WIDTH } from "../utils/inspectorLayout";
import { laneClass, LIST_INSET } from "../utils/listLane";

/**
 * Class-contract guard standing in for a screenshot. happy-dom measures
 * nothing (offsetWidth and friends are 0, ResizeObserver never fires), so the
 * defect is pinned by arithmetic from the real constants plus a stubbed
 * scrollIntoView, not by layout.
 *
 * At a 1024px window with the source list open (rail column 56 + 216) and the
 * inspector at its 384 floor, <main> is 1024 - 272 - 384 = 368px. App.tsx
 * gives the panes an overflow-x-auto column floored at MAIN_MIN_WIDTH (520),
 * so the list is laid out 520 wide inside a 368 scrollport: 152px of
 * horizontal scroll. A selected row's scrollIntoView ({block}, inline
 * defaulting to "nearest") scrolls EVERY ancestor, that column included: the
 * row is wider than the scrollport and ends past it, so the browser aligns
 * the row's left edge to the scrollport's, and the list's 18px inset and the
 * lane's 12px padding leave the screen on the left. Opening the inspector
 * selects a row, which is when it showed.
 */
describe("a selected row's scrollIntoView does not slide the main column sideways", () => {
  let restore = () => {};
  afterEach(() => {
    restore();
    cleanup();
  });

  it("the arithmetic: main is narrower than the floor, so main scrolls sideways", () => {
    const main = 1024 - (56 + 216) - INSPECTOR_MIN_WIDTH;
    expect(main).toBe(368);
    expect(MAIN_MIN_WIDTH - main).toBe(152);
    // The lane's own left offset that the nearest-edge scroll would eat.
    expect(LIST_INSET).toBe(18);
    expect(laneClass(false)).toContain("px-3");
  });

  it("restores every ancestor's scrollLeft after bringing the row into view", () => {
    const scroller = document.createElement("div");
    document.body.appendChild(scroller);
    scroller.scrollLeft = 0;
    // The browser's nearest-edge result: row left (18 + 12) aligned to the scrollport.
    const spy = vi.fn(() => {
      scroller.scrollLeft = LIST_INSET + 12;
    });
    const original = Element.prototype.scrollIntoView;
    Element.prototype.scrollIntoView = spy;
    restore = () => {
      Element.prototype.scrollIntoView = original;
    };

    render(
      <ListRow kind="skill" name="a" reach={null} selected={true} onSelect={() => {}} />,
      { container: scroller.appendChild(document.createElement("div")) }
    );

    expect(spy).toHaveBeenCalled();
    expect(scroller.scrollLeft).toBe(0);
  });
});

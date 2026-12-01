import { describe, it, expect } from "vitest";
import { thumbGeometry, MIN_THUMB } from "./overlayThumb";

// Pure arithmetic only: happy-dom lays nothing out, so where the thumb lands
// on screen is measured in the running app, not here.
describe("thumbGeometry", () => {
  it("is not visible when the content fits", () => {
    expect(thumbGeometry({ clientHeight: 500, scrollHeight: 500, scrollTop: 0 }).visible).toBe(false);
  });

  it("ignores a 1px rounding overflow", () => {
    // The live inspector read scrollHeight 533 against clientHeight 532.
    expect(thumbGeometry({ clientHeight: 532, scrollHeight: 533, scrollTop: 0 }).visible).toBe(false);
  });

  it("sizes the thumb by the share of the content in view", () => {
    const g = thumbGeometry({ clientHeight: 400, scrollHeight: 1600, scrollTop: 0 });
    expect(g.visible).toBe(true);
    expect(g.height).toBe(100);
  });

  it("never draws a thumb shorter than the minimum", () => {
    const g = thumbGeometry({ clientHeight: 400, scrollHeight: 40000, scrollTop: 0 });
    expect(g.height).toBe(MIN_THUMB);
  });

  it("sits at the top at scrollTop 0", () => {
    expect(thumbGeometry({ clientHeight: 400, scrollHeight: 1600, scrollTop: 0 }).top).toBe(0);
  });

  it("ends flush with the track at the maximum scrollTop", () => {
    const g = thumbGeometry({ clientHeight: 400, scrollHeight: 1600, scrollTop: 1200 });
    expect(g.top + g.height).toBe(400);
  });

  it("is proportional between the ends", () => {
    const g = thumbGeometry({ clientHeight: 400, scrollHeight: 1600, scrollTop: 600 });
    expect(g.top).toBe(150);
  });

  it("clamps an overscrolled position into the track", () => {
    const g = thumbGeometry({ clientHeight: 400, scrollHeight: 1600, scrollTop: 1500 });
    expect(g.top + g.height).toBe(400);
    const h = thumbGeometry({ clientHeight: 400, scrollHeight: 1600, scrollTop: -40 });
    expect(h.top).toBe(0);
  });
});

// @vitest-environment happy-dom
import { describe, it, expect, afterEach } from "vitest";
import { render, screen, cleanup } from "@testing-library/react";
import LayerSwitch from "./LayerSwitch";

afterEach(cleanup);

/** Class-contract only: happy-dom lays nothing out and resolves no token, so
 *  the look itself needs light and dark captures of the running app. */
function parts(on: boolean) {
  render(<LayerSwitch on={on} />);
  const track = screen.getByTestId("layer-switch");
  const thumb = track.firstElementChild as HTMLElement;
  return { track, thumb, t: track.className.split(/\s+/), k: thumb.className.split(/\s+/) };
}

describe("LayerSwitch wears the shared Switch's gel", () => {
  it("is a decorative 26x16 span that keeps its box in the row", () => {
    const { track, t } = parts(true);
    expect(track.tagName).toBe("SPAN");
    expect(track.getAttribute("aria-hidden")).toBe("true");
    expect(t).toEqual(expect.arrayContaining(["shrink-0", "w-6.5", "h-4", "rounded-pill", "border"]));
  });

  it("on: the aqua gel, no edge colour, the thumb in on-fill moved 10px", () => {
    const { t, k } = parts(true);
    expect(t).toContain("gel-fill");
    expect(t).toContain("border-transparent");
    expect(t).not.toContain("gel-track");
    expect(k).toEqual(expect.arrayContaining(["bg-on-fill", "translate-x-2.5"]));
    expect(k).not.toContain("bg-ink-3");
  });

  it("off: the recessed track with a line-2 edge, the thumb in ink-3 at the left", () => {
    const { t, k } = parts(false);
    expect(t).toContain("gel-track");
    expect(t).toContain("border-line-2");
    expect(t).not.toContain("gel-fill");
    expect(k).toContain("bg-ink-3");
    expect(k).not.toContain("translate-x-2.5");
  });

  it("thumb: 10px with a 2px inset, the Switch's transition tokens, never the retired SVG fills", () => {
    for (const on of [true, false]) {
      const { track, thumb, t, k } = parts(on);
      expect(k).toEqual(expect.arrayContaining(["size-2.5", "ml-0.5", "rounded-pill", "duration-hover", "ease-spring"]));
      expect(t).toEqual(expect.arrayContaining(["duration-hover", "ease-spring"]));
      for (const c of [...t, ...k]) expect(c).not.toMatch(/^(bg-fill|fill-fill|fill-plane-2|fill-page|fill-on-fill)$/);
      expect(track.querySelector("svg")).toBeNull();
      expect(thumb.getAttribute("aria-hidden")).toBeNull();
      cleanup();
    }
  });
});

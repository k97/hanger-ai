// @vitest-environment happy-dom
import { describe, it, expect, afterEach } from "vitest";
import { render, screen, cleanup } from "@testing-library/react";
import LayerSwitch from "./LayerSwitch";
import AllEnginesSwitch from "./AllEnginesSwitch";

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

// 2026-12-01 pass (m10, m03/m07): "On in some" was drawn exactly like On, and
// the off switch's hover equalled its rest. Class contracts only; how either
// reads on a real track needs light and dark captures with a real pointer.
describe("LayerSwitch mixed and hover", () => {
  it("mixed: the aqua gel with the thumb resting mid-track, half of On's 10px travel", () => {
    render(<LayerSwitch on mixed />);
    const track = screen.getByTestId("layer-switch");
    const t = track.className.split(/\s+/);
    const k = (track.firstElementChild as HTMLElement).className.split(/\s+/);
    expect(t).toContain("gel-fill");
    expect(t).not.toContain("gel-track");
    expect(k).toEqual(expect.arrayContaining(["bg-on-fill", "translate-x-1.25"]));
    expect(k).not.toContain("translate-x-2.5");
  });

  it("mixed draws the lit track even when the caller's on is false", () => {
    render(<LayerSwitch on={false} mixed />);
    expect(screen.getByTestId("layer-switch").className).toContain("gel-fill");
  });

  it("every state lifts on a hovered enclosing button, from existing tokens, with no new colour or shadow", () => {
    const hover = (c: string) => c.startsWith("[button:hover");
    for (const [name, el] of [
      ["on", <LayerSwitch on />],
      ["mixed", <LayerSwitch on mixed />],
      ["off", <LayerSwitch on={false} />],
    ] as const) {
      render(el);
      const track = screen.getByTestId("layer-switch");
      const all = [...track.className.split(/\s+/), ...(track.firstElementChild as HTMLElement).className.split(/\s+/)];
      const lifts = all.filter(hover);
      expect(lifts.length, name).toBeGreaterThan(0);
      for (const c of lifts) {
        expect(c, name).toMatch(/:(brightness-110|border-ink-3|bg-ink-2)$/);
        expect(c, name).not.toMatch(/shadow|#|\[rgb/);
        expect(c, name).toContain(":not(:disabled)");
      }
      cleanup();
    }
  });

  it("the header's all-engines switch draws On in some as mixed and keeps its aria", () => {
    const thumb = (state: "on" | "off" | "some") => {
      const { container } = render(<AllEnginesSwitch server="cua" state={state} pending={false} onToggle={() => {}} />);
      const btn = container.querySelector("button")!;
      const k = (screen.getByTestId("layer-switch").firstElementChild as HTMLElement).className.split(/\s+/);
      const pressed = btn.getAttribute("aria-pressed");
      cleanup();
      return { k, pressed };
    };
    expect(thumb("some").pressed).toBe("mixed");
    expect(thumb("some").k).toContain("translate-x-1.25");
    expect(thumb("on").k).toContain("translate-x-2.5");
    expect(thumb("on").pressed).toBe("true");
    expect(thumb("off").k).not.toContain("translate-x-1.25");
    expect(thumb("off").pressed).toBe("false");
  });
});


// The same L5 glass as ui/switch.tsx (2026-12-02 ruling), drawn at 26x16. Class
// contracts only: no paint, no pointer, no layout runs in happy-dom.
describe("LayerSwitch draws through the Switch's two utilities", () => {
  const sets = (on: boolean, mixed = false) => {
    render(<LayerSwitch on={on} mixed={mixed} />);
    const track = screen.getByTestId("layer-switch");
    const out = { t: track.className.split(/\s+/), k: (track.firstElementChild as HTMLElement).className.split(/\s+/) };
    cleanup();
    return out;
  };

  it("the track and thumb take glass-switch and glass-switch-thumb in every state, and the 26x16 geometry as variables", () => {
    for (const [on, mixed] of [[true, false], [false, false], [false, true]] as const) {
      const { t, k } = sets(on, mixed);
      expect(t, `${on} ${mixed}`).toEqual(expect.arrayContaining(["glass-switch", "w-6.5", "h-4", "shrink-0", "rounded-pill", "[--sw-thumb:10px]", "[--sw-travel:10px]"]));
      expect(k, `${on} ${mixed}`).toEqual(expect.arrayContaining(["glass-switch-thumb", "ml-0.5", "rounded-pill"]));
    }
  });

  it("the state is the one number: on is 1, mixed 0.5, off sets none", () => {
    expect(sets(true).t).toContain("[--sw-p:1]");
    expect(sets(false, true).t).toContain("[--sw-p:0.5]");
    expect(sets(true, true).t).toContain("[--sw-p:0.5]");
    const off = sets(false).t;
    expect(off.some((c) => c.startsWith("[--sw-p:"))).toBe(false);
  });

  it("the thumb has no transform or transition class: the track's number moves it", () => {
    for (const [on, mixed] of [[true, false], [false, false], [false, true]] as const) {
      expect(sets(on, mixed).k.join(" ")).not.toMatch(/translate-x|transition|bg-on-fill|bg-ink-3/);
    }
  });

  it("no gel, in any state: that stays GelMeter's", () => {
    for (const [on, mixed] of [[true, false], [false, false], [false, true]] as const) {
      expect(sets(on, mixed).t.join(" ")).not.toMatch(/gel-fill|gel-track/);
    }
  });
});

describe("LayerSwitch: disabled is grayscale, pending is only the button's dim", () => {
  it("a disabled track is grayscale; an enabled one is not", () => {
    render(<LayerSwitch on disabled />);
    expect(screen.getByTestId("layer-switch").className.split(/\s+/)).toContain("grayscale");
    cleanup();
    render(<LayerSwitch on />);
    expect(screen.getByTestId("layer-switch").className.split(/\s+/)).not.toContain("grayscale");
  });

  it("the header switch while a request runs is disabled and busy, dims through the button, and is not grayscale", () => {
    for (const state of ["on", "off", "some"] as const) {
      const { container } = render(<AllEnginesSwitch server="cua" state={state} pending onToggle={() => {}} />);
      const btn = container.querySelector("button")!;
      expect(btn.disabled).toBe(true);
      expect(btn.getAttribute("aria-busy")).toBe("true");
      expect(btn.className).toContain("disabled:opacity-50");
      expect(screen.getByTestId("layer-switch").className.split(/\s+/), state).not.toContain("grayscale");
      cleanup();
    }
  });
});

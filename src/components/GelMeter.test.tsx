// @vitest-environment happy-dom
import { describe, it, expect, afterEach } from "vitest";
import { render, screen, cleanup } from "@testing-library/react";
import GelMeter from "./GelMeter";

afterEach(cleanup);

/** The painted segments: the meter's own children. */
function segmentsOf(label: string): HTMLElement[] {
  return Array.from(screen.getByRole("img", { name: label }).children) as HTMLElement[];
}

describe("GelMeter's tones", () => {
  it("keeps the gel tone the default, with its gloss", () => {
    render(<GelMeter label="gel" segments={[{ key: "a", value: 5 }]} />);
    const [seg] = segmentsOf("gel");
    expect(seg.style.backgroundImage).toBe("var(--gel-gloss)");
    expect(seg.className).not.toContain("bg-ink-1");
  });

  it("draws the bare track for an empty segments array", () => {
    render(<GelMeter tone="line" label="empty" segments={[]} />);
    expect(segmentsOf("empty")).toEqual([]);
  });
});

describe("GelMeter's max", () => {
  it("sizes a segment as its share of max, not of the other segments", () => {
    render(<GelMeter tone="line" max={13598} label="codex" segments={[{ key: "codex", value: 9951 }]} />);
    const [seg] = segmentsOf("codex");
    expect(parseFloat(seg.style.width)).toBeCloseTo((9951 / 13598) * 100, 3);
    expect(seg.style.flex).toBe("");
  });

  it("fills the track for the heaviest figure", () => {
    render(<GelMeter tone="line" max={13598} label="top" segments={[{ key: "top", value: 13598 }]} />);
    expect(segmentsOf("top")[0].style.width).toBe("100%");
  });

  it("still shares the track by flex without a max", () => {
    render(<GelMeter label="split" segments={[{ key: "a", value: 3 }, { key: "b", value: 1 }]} />);
    const [a, b] = segmentsOf("split");
    expect(a.style.flex).toMatch(/^3/);
    expect(b.style.flex).toMatch(/^1/);
    expect(a.style.width).toBe("");
  });
});

/* Task 2 of docs/plans/2026-11-26-global-list.md: the overview card's kind
   rows, after T3's usage meter (ThreadDetailsUsage.tsx): a 3px bar on a
   line track, its fill in ink, and a 1px tick at the fill's end. */
describe("GelMeter's line tone (Task 2)", () => {
  it("is a 3px track; one ink fill sized against max; a tick at its end", () => {
    render(<GelMeter tone="line" max={200} label="line" segments={[{ key: "a", value: 50, aqua: true }]} />);
    const meter = screen.getByRole("img", { name: "line" });
    for (const c of ["h-[3px]", "rounded-pill", "bg-line-2"]) expect(meter.className.split(/\s+/)).toContain(c);
    const fill = meter.querySelector("[data-meter-fill]") as HTMLElement;
    expect(fill.className).toContain("bg-ink-1");
    expect(fill.style.width).toBe("25%");
    expect(fill.style.backgroundImage).toBe("");
    const tick = meter.querySelector("[data-meter-tick]") as HTMLElement;
    for (const c of ["w-px", "h-[9px]", "bg-ink-1"]) expect(tick.className.split(/\s+/)).toContain(c);
    expect(tick.style.left).toBe("25%");
  });

  it("is the bare track, with no tick, for no figure", () => {
    render(<GelMeter tone="line" label="bare" segments={[]} />);
    const meter = screen.getByRole("img", { name: "bare" });
    expect(meter.querySelector("[data-meter-fill]")).toBeNull();
    expect(meter.querySelector("[data-meter-tick]")).toBeNull();
  });
});

/* T14. A class contract, not motion: happy-dom runs no transitions, so that
   the bar actually glides between scopes is a screenshot or screen-recording
   question. What this pins is the vocabulary (the nav beat on the spring) on
   the property each sizing mode moves, and that a zero-count segment is never
   drawn, so there is no sliver to flash while a segment grows from nothing. */
describe("GelMeter's motion", () => {
  const classesOf = (el: HTMLElement) => el.className.split(/\s+/);

  it("moves a flex-sized segment on the nav beat and the spring", () => {
    render(<GelMeter label="flex" segments={[{ key: "a", value: 3 }, { key: "b", value: 1 }]} />);
    for (const seg of segmentsOf("flex")) {
      expect(classesOf(seg)).toEqual(expect.arrayContaining(["transition-[flex-grow,width]", "duration-nav", "ease-spring"]));
    }
  });

  it("moves a width-sized segment the same way", () => {
    render(<GelMeter label="max" max={10} segments={[{ key: "a", value: 4 }]} />);
    expect(classesOf(segmentsOf("max")[0])).toEqual(
      expect.arrayContaining(["transition-[flex-grow,width]", "duration-nav", "ease-spring"])
    );
  });

  it("draws no segment for a zero count, so nothing is there to flash", () => {
    render(<GelMeter label="zero" segments={[{ key: "a", value: 3 }, { key: "b", value: 0 }]} />);
    expect(segmentsOf("zero")).toHaveLength(1);
  });
});

describe("GelMeter's progress", () => {
  it("a line meter marked progress is a progressbar with the value", () => {
    const meter = (value: number) => <GelMeter tone="line" progress max={100} label="read" segments={[{ key: "read", value }]} />;
    const { rerender } = render(meter(38));
    const bar = screen.getByRole("progressbar", { name: "read" });
    expect(["aria-valuenow", "aria-valuemin", "aria-valuemax"].map((a) => bar.getAttribute(a))).toEqual(["38", "0", "100"]);
    expect((bar.querySelector("[data-meter-fill]") as HTMLElement).style.width).toBe("38%");
    expect(screen.queryByRole("img")).toBeNull();
    // A later read starts at 0: the value is 0, over the bare track.
    rerender(meter(0));
    expect(bar.getAttribute("aria-valuenow")).toBe("0");
    expect(bar.querySelector("[data-meter-fill]")).toBeNull();
  });

  it("a line meter not marked progress stays an image with no value", () => {
    render(<GelMeter tone="line" max={100} label="plain" segments={[{ key: "a", value: 38 }]} />);
    expect(screen.getByRole("img", { name: "plain" }).hasAttribute("aria-valuenow")).toBe(false);
    expect(screen.queryByRole("progressbar")).toBeNull();
  });
});

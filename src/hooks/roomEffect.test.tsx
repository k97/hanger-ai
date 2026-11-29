// @vitest-environment happy-dom
import { useLayoutEffect, useRef, useState } from "react";
import { describe, it, expect, vi, afterEach, beforeEach } from "vitest";
import { render, cleanup, act } from "@testing-library/react";

// Mirrors App's `room` effect: the column ref is null until a gate state
// leaves the loading early-return. happy-dom measures nothing, so the
// observer is a recording class and this pins WHEN the column is observed.
const observed: Element[] = [];
beforeEach(() => {
  observed.length = 0;
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe(el: Element) {
        observed.push(el);
      }
      disconnect() {}
    },
  );
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

let finish = () => {};
function Harness({ gated }: { gated: boolean }) {
  const [gate, setGate] = useState<boolean | null>(null);
  finish = () => setGate(true);
  const ref = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    const column = ref.current;
    if (!column) return;
    const observer = new ResizeObserver(() => {});
    observer.observe(column);
    return () => observer.disconnect();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, gated ? [gate] : []);
  if (gate === null) return <div>loading</div>;
  return <main ref={ref} />;
}

describe("room effect gate", () => {
  it("observes the column once the gate opens when the gate is a dependency", () => {
    render(<Harness gated />);
    act(() => finish());
    expect(observed).toHaveLength(1);
  });
  it("never observes it without the dependency (the old list)", () => {
    render(<Harness gated={false} />);
    act(() => finish());
    expect(observed).toHaveLength(0);
  });
});

// The mirror above cannot see App.tsx, so this reads the real dependency
// list: delete `onboardingComplete` from it and this fails.
describe("App's room effect source", () => {
  it("depends on onboardingComplete", async () => {
    const { readFileSync } = await import("node:fs");
    const src = readFileSync("src/App.tsx", "utf8");
    expect(src).toMatch(/\[inspectorExpanded, measureRoom, onboardingComplete\]/);
  });
});

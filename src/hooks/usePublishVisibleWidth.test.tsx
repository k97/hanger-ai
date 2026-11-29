// @vitest-environment happy-dom
import { useState } from "react";
import { describe, it, expect, vi, afterEach, beforeEach } from "vitest";
import { render, cleanup, act } from "@testing-library/react";
import { usePublishVisibleWidth } from "./usePublishVisibleWidth";

// happy-dom measures nothing, so clientWidth is stubbed and the observer is a
// recording class: this pins WHEN the column is observed, not geometry.
const observed: Element[] = [];
const disconnect = vi.fn();
beforeEach(() => {
  observed.length = 0;
  disconnect.mockClear();
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe(el: Element) {
        observed.push(el);
      }
      disconnect = disconnect;
    },
  );
  Object.defineProperty(HTMLElement.prototype, "clientWidth", { configurable: true, get: () => 368 });
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  delete (HTMLElement.prototype as { clientWidth?: number }).clientWidth;
});

// Mirrors App: the column is absent on the first render (the loading
// early-return while onboardingComplete is null) and mounts later.
let finish = () => {};
function Harness() {
  const [ready, setReady] = useState(false);
  finish = () => setReady(true);
  const ref = usePublishVisibleWidth();
  if (!ready) return <div>loading</div>;
  return <div ref={ref} data-testid="col" />;
}

describe("usePublishVisibleWidth", () => {
  it("publishes --main-visible when the column mounts after the first render", () => {
    const { getByTestId } = render(<Harness />);
    expect(observed).toHaveLength(0);
    act(() => finish());
    const col = getByTestId("col");
    expect(observed).toEqual([col]);
    expect(col.style.getPropertyValue("--main-visible")).toBe("368px");
  });

  it("disconnects when the column unmounts", () => {
    const { unmount } = render(<Harness />);
    act(() => finish());
    unmount();
    expect(disconnect).toHaveBeenCalled();
  });
});

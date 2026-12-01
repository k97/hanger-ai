// @vitest-environment happy-dom
import { createRef } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { AskBarView, type AskBarViewProps } from "./AskBarView";
import type { AgentSetup } from "../types/agent";

// Class contracts only. happy-dom paints nothing and clips nothing: that the glass header no longer squares the
// sheet's corners, and that the sheet's 1px outline still shows through the layer, needs a real-app capture
// (light and dark, source list open and closed, 1024 and 1500 wide).

afterEach(cleanup);

const ONE: AgentSetup = {
  providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, { provider: "openai", state: "none", model: null }, { provider: "gemini", state: "none", model: null }],
  selected: "anthropic",
  auto: false,
  busy: false,
};

function draw(over: Partial<AskBarViewProps> = {}) {
  const p: AskBarViewProps = {
    open: true, expanded: true, subjectName: "my machine", setup: ONE, setupFailed: false, turns: [], startError: null, question: "",
    suggestions: [], allSuggestions: [], threads: [{ threadId: "t1", title: "Earlier", startedMs: 0 }], now: 0, fieldRef: createRef<HTMLTextAreaElement>(),
    resolveAsset: () => null, resolveEngine: () => null, pending: null, onDecide: vi.fn(), isBusy: () => false, onOpenSettings: vi.fn(),
    onOpen: vi.fn(), onQuestion: vi.fn(), onSend: vi.fn(), onStop: vi.fn(), onNewChat: vi.fn(), onToggleExpand: vi.fn(), onOpenThread: vi.fn(),
    onPick: vi.fn(), onRetry: vi.fn(), onCheckAgain: vi.fn(), ...over,
  };
  return render(<AskBarView {...p} />);
}
const tokens = (el: Element) => el.className.toString().split(/\s+/).filter(Boolean);

describe("AskBarView, full screen follows the sheet's corners", () => {
  it("clips to the sheet's radius on all four corners and keeps a transparent 1px border for the sheet's outline", () => {
    draw();
    const root = tokens(screen.getByTestId("ask-bar"));
    for (const c of ["rounded-plane", "overflow-hidden", "border", "border-transparent"]) expect(root).toContain(c);
  });

  it("leaves the header, now plain page ground, with no radius of its own, so the layer's clip is the only curve", () => {
    draw();
    const header = screen.getByRole("button", { name: "New chat" }).closest("div.h-10") as HTMLElement;
    expect(tokens(header)).not.toContain("ask-glass");
    expect(tokens(header).filter((c) => c.startsWith("rounded"))).toEqual([]);
  });

  it("does not clip the floating card or pill, which have their own radii and shadow", () => {
    draw({ expanded: false });
    expect(tokens(screen.getByTestId("ask-bar"))).not.toContain("overflow-hidden");
  });
});

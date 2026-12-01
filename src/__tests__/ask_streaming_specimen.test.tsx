// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import DesignSystemPane from "../components/DesignSystemPane";
import * as copy from "../utils/agentCopy";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => null) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));

afterEach(cleanup);

// The Design system page draws the answer arriving (design-system-coverage wants a specimen for what the Ask bar draws).
// The claim here is structure; how the caret and the text look is a screenshot of the page.
describe("the Design system page, the answer arriving", () => {
  it("draws the preview with its caret, a narrated step, and no Copy answer", () => {
    render(<DesignSystemPane section="components" />);
    const state = within(screen.getByTestId("ask-state-typing"));
    expect(state.getByTestId("ask-answer").textContent).toContain("Claude Code reads it from");
    expect(state.getByTestId("ask-answer").querySelector("[data-ask-caret]")).not.toBeNull();
    expect(state.queryByRole("button", { name: copy.ASK_COPY_ANSWER })).toBeNull();
    expect(state.getByRole("log").getAttribute("aria-busy")).toBe("true");
    fireEvent.click(state.getByRole("button", { name: copy.AGENT_RUNNING }));
    expect(state.getByText("Now the engines that read it.")).toBeTruthy();
  });

  it("draws a live group with narration among its steps, on its own", () => {
    render(<DesignSystemPane section="components" />);
    const group = within(screen.getByTestId("ask-steps-specimen"));
    expect(group.getByText("Now the engines that read it.")).toBeTruthy();
  });
});

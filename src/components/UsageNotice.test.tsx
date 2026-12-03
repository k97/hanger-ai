// @vitest-environment happy-dom
/** The one-time usage notice on its own. Logic only: happy-dom lays nothing out. */
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup } from "@testing-library/react";
import UsageNotice from "./UsageNotice";

afterEach(() => cleanup());

describe("UsageNotice", () => {
  it("shows the body and both buttons without a click", () => {
    render(<UsageNotice onKeep={vi.fn()} onTurnOff={vi.fn()} />);
    expect(screen.getByText("Hanger now counts calls to your skills, MCP servers and subagents.")).toBeTruthy();
    expect(
      screen.getByText(
        "It reads Claude Code and Codex session files and keeps names, ids, times, whether a subagent made the call and the folder the session ran in. All of it stays on your Mac. Reading starts when you press OK.",
      ),
    ).toBeTruthy();
    expect(screen.getByRole("button", { name: "OK" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Turn off" })).toBeTruthy();
  });

  it("each button calls its own handler", () => {
    const onKeep = vi.fn();
    const onTurnOff = vi.fn();
    render(<UsageNotice onKeep={onKeep} onTurnOff={onTurnOff} />);
    fireEvent.click(screen.getByRole("button", { name: "OK" }));
    expect([onKeep.mock.calls.length, onTurnOff.mock.calls.length]).toEqual([1, 0]);
    fireEvent.click(screen.getByRole("button", { name: "Turn off" }));
    expect([onKeep.mock.calls.length, onTurnOff.mock.calls.length]).toEqual([1, 1]);
  });
});

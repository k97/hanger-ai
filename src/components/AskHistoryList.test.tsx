// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { AskHistoryList, type AskHistory } from "./AskBarView";

// A disabled row (a run is live) takes the app's one disabled treatment, the same classes the bar's own buttons carry.
// happy-dom paints nothing: that the row reads as unavailable and shows no hover fill needs a capture of the real
// sidebar during a live run.

afterEach(cleanup);
const threads = [
  { threadId: "a", title: "Current chat", startedMs: 0 },
  { threadId: "b", title: "Another chat", startedMs: 0 },
];
const draw = (disabled: boolean) => {
  const history: AskHistory = { threads, currentId: "a", disabled, onOpen: vi.fn() };
  render(<AskHistoryList history={history} now={0} />);
};
const row = (name: RegExp) => screen.getByRole("button", { name });
const tokens = (el: Element) => el.className.toString().split(/\s+/);

describe("the sidebar's chat rows during a live run", () => {
  it("dim the rows that cannot be opened, drop their hover fill and say so to assistive tech", () => {
    draw(true);
    const other = row(/Another chat/);
    expect(other.getAttribute("aria-disabled")).toBe("true");
    expect(tokens(other)).toContain("disabled:opacity-50");
    expect(tokens(other)).toContain("disabled:hover:bg-transparent");
    expect(tokens(other)).toContain("disabled:cursor-default");
  });

  it("leave the chat on screen at full strength, as the filled pill that says where you are", () => {
    draw(true);
    const current = row(/Current chat/);
    expect(current.getAttribute("aria-disabled")).toBe("true");
    expect(tokens(current)).not.toContain("disabled:opacity-50");
  });

  it("are plain rows when nothing runs", () => {
    draw(false);
    expect(row(/Another chat/).getAttribute("aria-disabled")).toBeNull();
  });
});

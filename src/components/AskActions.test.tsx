// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { AskActions } from "./AskActions";
import type { Answer } from "../types/agent";
import * as copy from "../utils/agentCopy";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const ANSWER: Answer = { blocks: [{ kind: "text", text: "Three." }], shortened: false };
const REFS_ONLY: Answer = { blocks: [{ kind: "asset", asset_id: "a1" }], shortened: false };
/** Built from local parts, so "2:14 pm" holds on any machine's zone. */
const AT = new Date(2026, 11, 2, 14, 14, 7).getTime();

const writeText = vi.fn();
const withClipboard = (impl: () => Promise<void> = () => Promise.resolve()) => {
  writeText.mockReset();
  writeText.mockImplementation(impl);
  Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
};
const draw = (over: Partial<Parameters<typeof AskActions>[0]> = {}) =>
  render(<AskActions answer={ANSWER} onRetry={() => {}} {...over} />);
const row = () => screen.getByTestId("ask-actions");

describe("the Ask action row's buttons are icons", () => {
  it("has two buttons, each named by today's words and showing no text, only an icon", () => {
    draw();
    for (const name of [copy.ASK_COPY_ANSWER, copy.ASK_TRY_AGAIN]) {
      const b = screen.getByRole("button", { name });
      expect(b.textContent).toBe("");
      expect(b.querySelector("svg")).not.toBeNull();
    }
    expect(screen.getAllByRole("button")).toHaveLength(2);
  });

  it("asks again from the retry icon", () => {
    const onRetry = vi.fn();
    draw({ onRetry });
    fireEvent.click(screen.getByRole("button", { name: copy.ASK_TRY_AGAIN }));
    expect(onRetry).toHaveBeenCalledTimes(1);
  });

  it("offers no copy for an answer made only of references, and still the retry", () => {
    draw({ answer: REFS_ONLY });
    expect(screen.queryByRole("button", { name: copy.ASK_COPY_ANSWER })).toBeNull();
    expect(screen.getByRole("button", { name: copy.ASK_TRY_AGAIN })).toBeTruthy();
  });
});

describe("Copied is the icon turning into a check", () => {
  it("swaps the icon for a check and renames the button Copied once the clipboard took the write, and says it in a live region", async () => {
    withClipboard();
    const onCopied = vi.fn();
    draw({ onCopied });
    const before = screen.getByRole("button", { name: copy.ASK_COPY_ANSWER }).querySelector("svg")!.innerHTML;
    expect(screen.queryByRole("status")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: copy.ASK_COPY_ANSWER }));
    const copied = await screen.findByRole("button", { name: copy.ASK_COPIED });
    expect(copied.textContent).toBe("");
    expect(copied.querySelector("svg")!.innerHTML).not.toBe(before);
    expect(screen.getByRole("status").textContent).toBe(copy.ASK_COPIED);
    expect(onCopied).toHaveBeenCalledTimes(1);
  });

  it("goes back to the copy icon and its name after two seconds", async () => {
    withClipboard();
    vi.useFakeTimers();
    draw();
    const before = screen.getByRole("button", { name: copy.ASK_COPY_ANSWER }).querySelector("svg")!.innerHTML;
    fireEvent.click(screen.getByRole("button", { name: copy.ASK_COPY_ANSWER }));
    await act(async () => {});
    expect(screen.getByRole("button", { name: copy.ASK_COPIED })).toBeTruthy();
    act(() => void vi.advanceTimersByTime(1900));
    expect(screen.getByRole("button", { name: copy.ASK_COPIED })).toBeTruthy();
    act(() => void vi.advanceTimersByTime(200));
    const back = screen.getByRole("button", { name: copy.ASK_COPY_ANSWER });
    expect(back.querySelector("svg")!.innerHTML).toBe(before);
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("stays the copy icon, never named Copied, when the clipboard refuses", async () => {
    withClipboard(() => Promise.reject(new Error("denied")));
    const onCopied = vi.fn();
    draw({ onCopied });
    const before = screen.getByRole("button", { name: copy.ASK_COPY_ANSWER }).querySelector("svg")!.innerHTML;
    fireEvent.click(screen.getByRole("button", { name: copy.ASK_COPY_ANSWER }));
    await waitFor(() => expect(writeText).toHaveBeenCalled());
    await act(async () => {});
    expect(screen.queryByRole("button", { name: copy.ASK_COPIED })).toBeNull();
    expect(screen.queryByRole("status")).toBeNull();
    expect(screen.getByRole("button", { name: copy.ASK_COPY_ANSWER }).querySelector("svg")!.innerHTML).toBe(before);
    expect(onCopied).not.toHaveBeenCalled();
  });
});

describe("the time the answer was produced, at the row's right edge", () => {
  it("is a <time> carrying the instant, a title with the full local date and time, and the short local time as its text", () => {
    draw({ at: AT });
    const t = row().querySelector("time")!;
    expect(t).not.toBeNull();
    expect(t.getAttribute("datetime")).toBe(new Date(AT).toISOString());
    expect(t.textContent).toBe("2:14 pm");
    const title = t.getAttribute("title")!;
    expect(title).toContain("December 2, 2026");
    expect(title).toContain("2:14");
  });

  it("is the row's last child, pushed to the right with ml-auto, in the quiet caption role", () => {
    draw({ at: AT });
    const last = row().lastElementChild!;
    expect(last.tagName).toBe("TIME");
    expect(last.className).toContain("ml-auto");
    expect(last.className).toContain("text-ink-3");
    expect(last.className).toContain("text-small");
  });

  it("is absent when the answer has no time: no element, no dash, no invented clock", () => {
    draw();
    expect(row().querySelector("time")).toBeNull();
    expect(row().textContent).toBe("");
    cleanup();
    draw({ at: undefined, answer: REFS_ONLY });
    expect(row().querySelector("time")).toBeNull();
  });
});

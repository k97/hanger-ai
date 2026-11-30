// @vitest-environment happy-dom
import { readFileSync } from "node:fs";
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent, within } from "@testing-library/react";
import SwitchNotice from "./SwitchNotice";
import type { SwitchNoticeState } from "../hooks/useMcpSwitch";

/**
 * The line under the main column after a switch: what happened, Undo when
 * there is a receipt, and a way to put it away. The hook decides the words;
 * this decides what can be pressed.
 */

const DONE: SwitchNoticeState = {
  kind: "done",
  line: "alpha is off for Codex.",
  receiptEngineId: "codex",
  receiptId: "file:r1",
  undoable: true,
  pending: false,
};

function show(notice: SwitchNoticeState | null) {
  const onUndo = vi.fn();
  const onDismiss = vi.fn();
  render(<SwitchNotice notice={notice} onUndo={onUndo} onDismiss={onDismiss} />);
  return { onUndo, onDismiss };
}

describe("SwitchNotice", () => {
  afterEach(() => cleanup());

  it("keeps an empty status region while there is nothing to say, so the next line is announced", () => {
    show(null);
    const status = screen.getByRole("status");
    expect(status.textContent).toBe("");
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("a switch with a receipt shows its line, Undo and Dismiss, each wired", () => {
    const { onUndo, onDismiss } = show(DONE);
    const status = screen.getByRole("status");
    expect(within(status).getByText("alpha is off for Codex.")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    expect(onUndo).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });

  it("shows no Undo when the switch is not undoable", () => {
    show({ ...DONE, receiptId: null, undoable: false });
    expect(screen.getByText("alpha is off for Codex.")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
    expect(screen.getByRole("button", { name: "Dismiss" })).toBeTruthy();
  });

  it("a failure shows its line and no Undo", () => {
    show({ kind: "failed", line: "This can't be undone now. The file has changed since." });
    expect(screen.getByText("This can't be undone now. The file has changed since.")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
    expect(screen.getByRole("button", { name: "Dismiss" })).toBeTruthy();
  });

  it("Undo cannot be pressed again while it runs", () => {
    const { onUndo } = show({ ...DONE, pending: true });
    const undo = screen.getByRole("button", { name: "Undo" }) as HTMLButtonElement;
    expect(undo.disabled).toBe(true);
    fireEvent.click(undo);
    expect(onUndo).not.toHaveBeenCalled();
  });

  // A class contract, not geometry: happy-dom lays nothing out and has no
  // hit-testing, so whether Undo is clickable over the pane is a screenshot's
  // question. What this pins is the pair of classes that makes it possible.
  it("the band lets clicks through to the pane, and the pill takes them", () => {
    show(DONE);
    const status = screen.getByRole("status");
    expect(status.className.split(/\s+/)).toContain("pointer-events-none");
    const pill = screen.getByText("alpha is off for Codex.").closest("[data-testid='switch-notice']")!;
    expect(pill.className.split(/\s+/)).toEqual(
      expect.arrayContaining(["pointer-events-auto", "bg-fill", "text-on-fill", "rounded-pill", "animate-rise"])
    );
  });
  // D11: the toast sat at the window's foot, across the idle Ask pill. A class contract, not geometry (happy-dom lays
  // nothing out); whether the toast clears the pill is a screenshot's question.
  describe("on a screen with the Ask bar", () => {
    const bottom = () => screen.getByRole("status").className.split(/\s+/).filter((c) => c.startsWith("bottom-"));

    it("stays 22px up where there is no bar", () => {
      show(DONE);
      expect(bottom()).toEqual(["bottom-[22px]"]);
    });

    it("lifts by the bar's clearance, plus the 8px border under the column the bar is measured from", () => {
      render(<SwitchNotice notice={DONE} onUndo={vi.fn()} onDismiss={vi.fn()} aboveAsk />);
      expect(bottom()).toEqual(["bottom-[calc(var(--ask-clearance)+0.5rem)]"]);
    });

    it("is switched on by App exactly where the bar is drawn", () => {
      const app = readFileSync("src/App.tsx", "utf8");
      expect(app).toContain("hidden={askHidden}");
      expect(app).toContain("aboveAsk={!askHidden}");
    });
  });

  // T27: an Undo's "is back on" line stayed on screen under the next proposal
  // pill. A pill arriving replaces the notice; a notice arriving while a pill
  // is already up stays, because it is the newer thing and sits under it.
  describe("when a proposal pill appears", () => {
    function mount(notice: SwitchNoticeState | null, waitingCount: number) {
      const onDismiss = vi.fn();
      const view = render(
        <SwitchNotice notice={notice} onUndo={vi.fn()} onDismiss={onDismiss} waitingCount={waitingCount} />
      );
      const set = (n: SwitchNoticeState | null, count: number) =>
        view.rerender(<SwitchNotice notice={n} onUndo={vi.fn()} onDismiss={onDismiss} waitingCount={count} />);
      return { onDismiss, set };
    }

    it("dismisses the notice when the waiting count rises from zero", () => {
      const { onDismiss, set } = mount(DONE, 0);
      set(DONE, 1);
      expect(onDismiss).toHaveBeenCalledTimes(1);
    });

    it("dismisses it when a second proposal joins the first", () => {
      const { onDismiss, set } = mount(null, 1);
      set(DONE, 1);
      expect(onDismiss).not.toHaveBeenCalled();
      set(DONE, 2);
      expect(onDismiss).toHaveBeenCalledTimes(1);
    });

    it("leaves a notice that arrives while a pill is already waiting", () => {
      const { onDismiss, set } = mount(null, 1);
      set(DONE, 1);
      expect(onDismiss).not.toHaveBeenCalled();
    });

    it("leaves a notice that is already on screen at mount, and one when the count falls", () => {
      const { onDismiss, set } = mount(DONE, 2);
      expect(onDismiss).not.toHaveBeenCalled();
      set(DONE, 1);
      set(DONE, 0);
      expect(onDismiss).not.toHaveBeenCalled();
    });

    it("has nothing to dismiss when no notice is showing", () => {
      const { onDismiss, set } = mount(null, 0);
      set(null, 1);
      expect(onDismiss).not.toHaveBeenCalled();
    });
  });
});

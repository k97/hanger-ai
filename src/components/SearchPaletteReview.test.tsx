// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent } from "@testing-library/react";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => ({ hits: [], total: 0 })) }));

import SearchPalette from "./SearchPalette";

afterEach(cleanup);

/** ⌘K's "Review waiting changes", in the Switch group, only while the
 *  backend's count of waiting proposals is above 0 (Gate N). */
const palette = (count: number, onRun = vi.fn()) =>
  render(
    <SearchPalette
      open
      scannedAt={new Date(0)}
      onClose={() => {}}
      onPick={() => {}}
      reviewWaiting={{ count, onRun }}
    />
  );

describe("SearchPalette — Review waiting changes", () => {
  it("is absent when nothing waits", () => {
    palette(0);
    expect(screen.queryByText("Review waiting changes")).toBeNull();
  });

  it("is in the Switch group when something waits, and runs", () => {
    const onRun = vi.fn();
    palette(2, onRun);
    const group = document.querySelector('[cmdk-group][aria-label="Switch"]') as HTMLElement;
    const row = screen.getByText("Review waiting changes");
    expect(group.contains(row)).toBe(true);
    fireEvent.click(row);
    expect(onRun).toHaveBeenCalledTimes(1);
  });

  it("stays while the query names it, and goes when it does not", () => {
    palette(1);
    const input = screen.getByRole("combobox");
    fireEvent.change(input, { target: { value: "waiting" } });
    expect(screen.getByText("Review waiting changes")).toBeTruthy();
    fireEvent.change(input, { target: { value: "zzz" } });
    expect(screen.queryByText("Review waiting changes")).toBeNull();
  });
});

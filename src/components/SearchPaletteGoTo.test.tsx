// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup } from "@testing-library/react";
import SearchPalette, { type PaletteAction, type SearchHit } from "./SearchPalette";
import { invoke } from "@tauri-apps/api/core";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const hit = (name: string, i: number): SearchHit => ({
  kind: "skill", id: `/s/${name}`, path: `/s/${name}`, name, server: null, place: "global", snippet: name, rank: -i,
});
// Many hits, the first of them starting with the query's letters.
const manyHits = [hit("recent-work", 0), hit("recipe", 1), ...Array.from({ length: 20 }, (_, i) => hit(`skill-${i}`, i + 2))];

/** Go-to actions as App builds them: found by a prefix of each word, never `exact`. */
const goTo = (onRecent: () => void, onPresets: () => void) => (query: string): PaletteAction[] => {
  const q = query.toLowerCase();
  const finds = (label: string) => {
    const words = label.toLowerCase().split(" ");
    return q !== "" && (label.toLowerCase().startsWith(q) || q.split(/\s+/).every((p) => words.some((w) => w.startsWith(p))));
  };
  return [
    { id: "goto:recent", label: "Recent changes", onRun: onRecent },
    { id: "goto:presets", label: "Presets", onRun: onPresets },
  ]
    .filter((a) => finds(a.label))
    .map((a) => ({ ...a, group: "Go to" }));
};

describe("SearchPalette — an exact title match leads", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
    vi.mocked(invoke).mockImplementation(async () => ({ hits: manyHits, total: manyHits.length }));
  });
  afterEach(cleanup);

  const enterOn = async (typed: string) => {
    const onRecent = vi.fn();
    const onPresets = vi.fn();
    const onPick = vi.fn();
    render(
      <SearchPalette open scannedAt={new Date(0)} onClose={() => {}} onPick={onPick}
        scanFreeActionsFor={goTo(onRecent, onPresets)} />,
    );
    const input = screen.getByLabelText("Search assets");
    fireEvent.change(input, { target: { value: typed } });
    await waitFor(() => expect(vi.mocked(invoke)).toHaveBeenCalled());
    await waitFor(() => expect(screen.getAllByRole("option").length).toBeGreaterThan(5));
    fireEvent.keyDown(input, { key: "Enter" });
    return { onRecent, onPresets, onPick };
  };

  it.each(["recent changes", "Recent Changes "])("Enter on %j runs Recent changes, not the first hit", async (typed) => {
    const { onRecent, onPick } = await enterOn(typed);
    expect(onRecent).toHaveBeenCalledTimes(1);
    expect(onPick).not.toHaveBeenCalled();
  });

  it.each(["presets", " PRESETS"])("Enter on %j runs Presets, not the first hit", async (typed) => {
    const { onPresets, onPick } = await enterOn(typed);
    expect(onPresets).toHaveBeenCalledTimes(1);
    expect(onPick).not.toHaveBeenCalled();
  });

  it("a partial query keeps the fixed order: Enter still opens the first hit", async () => {
    const { onRecent, onPick } = await enterOn("recent");
    expect(onRecent).not.toHaveBeenCalled();
    expect(onPick).toHaveBeenCalledTimes(1);
  });

  it("'load preset' matches no action, so it offers none and leads with nothing", async () => {
    render(<SearchPalette open scannedAt={new Date(0)} onClose={() => {}} onPick={() => {}} scanFreeActionsFor={goTo(vi.fn(), vi.fn())} />);
    fireEvent.change(screen.getByLabelText("Search assets"), { target: { value: "load preset" } });
    await waitFor(() => expect(screen.getAllByRole("option").length).toBeGreaterThan(5));
    expect(screen.queryByRole("option", { name: "Presets" })).toBeNull();
  });
});

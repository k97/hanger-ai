// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach, beforeEach } from "vitest";
import { render, screen, cleanup, fireEvent } from "@testing-library/react";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => undefined) }));

import ListRow from "./ListRow";
import type { EngineReachInfo } from "./EngineReachTiles";
import { SelectionOriginContext } from "./selectionOrigin";
import { cardSecondLine, type McpServerRow } from "../utils/serverRows";

/**
 * Global's two-line row (Task 1 of docs/plans/2026-11-26-global-list.md),
 * after T3 Code's PullRequestListRow: line 1 is the name, then the chip and
 * the engine marks on the right; line 2 is the muted detail, then one figure
 * on the right.
 *
 * happy-dom lays nothing out, so truncation and the right slot holding its
 * width are pinned here as class contracts only; the screenshots check them.
 */

afterEach(cleanup);

const reach: EngineReachInfo[] = [
  { engine_id: 1, engine_key: "claude_code", engine_name: "Claude Code", reached: true },
];

function renderRow(over: Partial<Parameters<typeof ListRow>[0]> = {}) {
  const onSelect = vi.fn();
  render(
    <ListRow
      kind="server"
      name="a-very-long-server-name-that-should-truncate-before-the-right-slot-moves"
      chip="stdio"
      detail="Registered in 2 engines"
      figure="12 tools"
      reach={reach}
      selected={false}
      onSelect={onSelect}
      {...over}
    />
  );
  return { onSelect, row: screen.getByTestId("list-row") };
}

describe("ListRow", () => {
  it("puts the chip's title on hover, and none when not given", () => {
    renderRow({ chipTitle: "~/.agents/skills/synced/73ef0845/writing-great-skills" });
    expect(screen.getByTestId("list-row-chip").getAttribute("title")).toBe("~/.agents/skills/synced/73ef0845/writing-great-skills");
    cleanup();
    renderRow();
    expect(screen.getByTestId("list-row-chip").hasAttribute("title")).toBe(false);
  });

  it("lets a folder chip widen to 240px before it cuts, where a transport chip stops at 160px (class contract; the dev app measures it)", () => {
    renderRow({ chip: "skills/synced/73ef…be05", chipTitle: "~/.agents/skills/synced/73ef0845/x" });
    expect(screen.getByTestId("list-row-chip").className).toContain("max-w-60");
    cleanup();
    renderRow();
    expect(screen.getByTestId("list-row-chip").className).toContain("max-w-40");
  });

  it("shows name, chip, marks, detail and figure, in that order", () => {
    const { row } = renderRow();
    const order = ["list-row-name", "list-row-chip", "engine-reach-tiles", "list-row-detail", "list-row-figure"].map(
      (id) => screen.getByTestId(id)
    );
    for (let i = 1; i < order.length; i++) {
      expect(order[i - 1].compareDocumentPosition(order[i]) & Node.DOCUMENT_POSITION_FOLLOWING, `${i}`).toBeTruthy();
    }
    expect(row.textContent).toContain("stdio");
    expect(row.textContent).toContain("Registered in 2 engines");
    expect(row.textContent).toContain("12 tools");
  });

  it("renders only what exists on line 2, and no dash in its place", () => {
    const { row } = renderRow({ kind: "rule", chip: undefined, detail: undefined, figure: undefined });
    expect(screen.queryByTestId("list-row-detail")).toBeNull();
    expect(screen.queryByTestId("list-row-figure")).toBeNull();
    expect(screen.queryByTestId("list-row-chip")).toBeNull();
    expect(row.textContent).not.toContain("—");
  });

  it("truncates the name, and keeps the right slot from wrapping or shrinking (Review Focus 1)", () => {
    renderRow();
    expect(screen.getByTestId("list-row-name").className).toContain("truncate");
    const trail = screen.getByTestId("list-row-trail").className;
    expect(trail).toContain("shrink-0");
    expect(trail).toContain("whitespace-nowrap");
    const figure = screen.getByTestId("list-row-figure").className;
    expect(figure).toContain("shrink-0");
    expect(figure).toContain("whitespace-nowrap");
  });

  it("names at 13px medium, details at 12px in ink-3 (round 18 q3)", () => {
    renderRow();
    expect(screen.getByTestId("list-row-name").className).toContain("text-base-app");
    expect(screen.getByTestId("list-row-name").className).toContain("font-medium");
    expect(screen.getByTestId("list-row-detail").className).toContain("text-small");
    expect(screen.getByTestId("list-row-detail").className).toContain("text-ink-3");
  });

  it("is focusable, and Enter or a click selects it (Review Focus 4)", () => {
    const { row, onSelect } = renderRow();
    expect(row.tabIndex).toBe(0);
    fireEvent.keyDown(row, { key: "Enter" });
    expect(onSelect).toHaveBeenCalledTimes(1);
    fireEvent.click(row);
    expect(onSelect).toHaveBeenCalledTimes(2);
    // Focus shows through index.css's unlayered `:focus-visible` ring, so
    // the row must not opt out of it.
    expect(row.className).not.toContain("outline-none");
  });

  // The design changed on Karthik's feedback (2026-12-02): "the select state is
  // a bit harsh with borders", wanted a pale macOS fill. T3's page colour and
  // inset ring is gone. Class contracts only: happy-dom paints nothing, so how
  // the fill reads on the lane is a screenshot's to say.
  it("draws selection as a quiet tint fill: no ring, no border, no page colour", () => {
    const { row } = renderRow({ selected: true });
    expect(row.getAttribute("data-selected")).toBe("true");
    const tokens = row.className.split(/\s+/);
    expect(tokens).toContain("bg-tint");
    expect(tokens).toContain("rounded-[6px]");
    expect(tokens).not.toContain("bg-page");
    expect(tokens.filter((t) => /^(ring|border|outline|shadow)/.test(t))).toEqual([]);
    // Focus still shows through index.css's unlayered `:focus-visible` ring.
    expect(tokens).not.toContain("outline-none");
  });

  it("a selected row takes no hover fill, so hovering it cannot change its colour", () => {
    const { row } = renderRow({ selected: true });
    expect(row.className.split(/\s+/).filter((t) => t.startsWith("hover:"))).toEqual([]);
  });

  it("an unselected row still hovers to plane, a different fill from the selected tint", () => {
    const { row } = renderRow({ selected: false });
    expect(row.className.split(/\s+/)).toContain("hover:bg-plane");
    expect(row.className.split(/\s+/)).not.toContain("bg-tint");
  });

  // --ink-3 on --tint is 4.15:1 in dark (4.90 in light), under the 4.5 the
  // token comment promises; --ink-2 is 6.44 / 6.90.
  it("a selected row's secondary text steps up from ink-3 to ink-2", () => {
    renderRow({ selected: true });
    for (const id of ["list-row-detail", "list-row-figure"]) {
      const t = screen.getByTestId(id).className.split(/\s+/);
      expect(t, id).toContain("text-ink-2");
      expect(t, id).not.toContain("text-ink-3");
    }
  });

  it("toggling a tile does not select the row", () => {
    const onToggle = vi.fn();
    const { onSelect } = renderRow({
      switchFor: () => ({
        engineName: "Claude Code",
        serverName: "lint",
        file: "~/.claude.json",
        state: "on",
        readOnly: null,
        busy: false,
        onToggle,
      }),
    });
    fireEvent.click(screen.getByTestId("reach-tile-claude_code"));
    expect(onToggle).toHaveBeenCalledTimes(1);
    expect(onSelect).not.toHaveBeenCalled();
  });
});

// Moved from AssetRow.test.tsx with Task 4 of
// docs/plans/2026-11-26-global-list.md, when AssetRow was retired: a
// selection made elsewhere (the search palette's pick, a restored selection
// on mount) must scroll its row into view; a plain click never needs to,
// because the row is already on screen when it's clicked.
describe("scrolls a selected row into view", () => {
  let scrollIntoViewSpy: ReturnType<typeof vi.spyOn>;

  beforeEach(() => {
    scrollIntoViewSpy = vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
  });

  afterEach(() => {
    scrollIntoViewSpy.mockRestore();
  });

  it("calls scrollIntoView({ block: 'nearest' }) on the selected row", () => {
    const { row } = renderRow({ selected: true });
    expect(scrollIntoViewSpy).toHaveBeenCalledTimes(1);
    expect(scrollIntoViewSpy).toHaveBeenCalledWith({ block: "nearest" });
    expect(scrollIntoViewSpy.mock.instances[0]).toBe(row);
  });

  it("scrolls exactly once when a row becomes selected after mounting unselected", () => {
    const props = { kind: "skill" as const, name: "deploy-helper", reach: null, onSelect: () => {} };
    const { rerender } = render(<ListRow {...props} selected={false} />);
    expect(scrollIntoViewSpy).not.toHaveBeenCalled();
    rerender(<ListRow {...props} selected />);
    expect(scrollIntoViewSpy).toHaveBeenCalledTimes(1);
    expect(scrollIntoViewSpy).toHaveBeenCalledWith({ block: "nearest" });
  });

  it("never scrolls a row that is not selected", () => {
    renderRow({ selected: false });
    expect(scrollIntoViewSpy).not.toHaveBeenCalled();
  });

  // A search-palette pick centres its row instead of the click default of
  // "nearest" (Karthik's ruling, 2026-08-29).
  it("calls scrollIntoView({ block: 'center' }) when the selection's origin is search", () => {
    render(
      <SelectionOriginContext.Provider value="search">
        <ListRow kind="skill" name="deploy-helper" reach={null} selected onSelect={() => {}} />
      </SelectionOriginContext.Provider>
    );
    expect(scrollIntoViewSpy).toHaveBeenCalledTimes(1);
    expect(scrollIntoViewSpy).toHaveBeenCalledWith({ block: "center" });
  });
});

// Moved from AssetRow.test.tsx with Task 4: a server's line 2 is the whole
// sentence `cardSecondLine` builds, the way ProfilePane builds
// `item.agreementLine`, reach clause last.
describe("a server's line 2 carries the ancestor-reach clause", () => {
  function serverRow(overrides: Partial<McpServerRow> & Pick<McpServerRow, "name">): McpServerRow {
    return {
      transport: "stdio",
      registration_count: 1,
      distinct_spec_count: 1,
      file_count: 1,
      agreement: "Consistent",
      aliased_with: [],
      plugin: null,
      registrations: [`/test/config.json:${overrides.name}`],
      ...overrides,
    };
  }

  it("as the third clause, after agreement and override", () => {
    const detail = cardSecondLine(
      serverRow({
        name: "tauri",
        registration_count: 2,
        distinct_spec_count: 1,
        file_count: 1,
        agreement: "Duplicate",
        project_override: "/Users/karthik/Work/hanger-ai",
      }),
      { kind: "ancestor_reach", count: 3, using_count: 2 }
    );
    renderRow({ name: "tauri", detail });
    expect(screen.getByTestId("list-row-detail").textContent).toBe(
      "Declared in 1 file by one engine · also declared for /Users/karthik/Work/hanger-ai — the version used there · Reaches 2 of 3 projects"
    );
  });

  it("alone, when there is no agreement line and no override", () => {
    const detail = cardSecondLine(serverRow({ name: "lonely-tool", registration_count: 1 }), {
      kind: "ancestor_reach",
      count: 3,
      using_count: 3,
    });
    renderRow({ name: "lonely-tool", detail });
    expect(screen.getByTestId("list-row-detail").textContent).toBe("Reaches 3 projects");
  });
});

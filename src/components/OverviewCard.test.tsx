// @vitest-environment happy-dom
import { quietLineClass } from "./typeRoles";
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup, within } from "@testing-library/react";
import OverviewCard, { type OverviewCardProps } from "./OverviewCard";
import type { EngineContext } from "../types/engineContext";
import type { EngineStripFigures } from "./OverviewCard";
import type { StateCounts } from "../utils/linkStateCounts";
import { appliesTitle, engineStripHeadline, MEASURE_ALL_CAPTION, NO_TOKEN_FIGURE } from "../utils/switchCopy";
import { compactTokens } from "../utils/overviewCopy";
import type { SkillBudget } from "../types/skillBudget";
import type { EngineStatusReply } from "../types/engineStatus";
import fixture from "../__tests__/fixtures/engineStatusReply.json";
import type { RepoUsage } from "../types/usage";
import { usageAlsoLoads, usageDay } from "../utils/usageCopy";

afterEach(cleanup);

function engine(id: string, name: string, tokens: number, counts: { on: number; measured: number; off?: number }): EngineContext {
  return {
    engine_id: id,
    engine_key: id.replace(/-/g, "_"),
    engine_name: name,
    applies: null,
    switches_by_name: false, can_add_servers: false, can_add_servers_in_project: false,
    items: [],
    on_count: counts.on,
    off_count: counts.off ?? 0,
    measured_on_count: counts.measured,
    on_tokens_measured: tokens,
  };
}

const CLAUDE_CODE = engine("claude-code", "Claude Code", 13598, { on: 17, measured: 11 });
const CODEX = engine("codex", "Codex", 9951, { on: 9, measured: 9 });
const CLAUDE_AI = engine("claude-ai", "Claude.ai", 0, { on: 3, measured: 0 });

const COUNTS: StateCounts = { linked: 9, drifted: 2, broken: 1, local: 109, total: 121 };

/** Engine figures as ProfilePane builds them for Claude Code today. */
function figures(overrides: Partial<EngineStripFigures> = {}): EngineStripFigures {
  return {
    segments: [
      { key: "Tools", label: "MCP servers", value: "≈ 13,598", measured: true, caption: "11 of 17 servers measured", pressed: false, onSelect: vi.fn() },
      { key: "Skills", label: "Skills", value: NO_TOKEN_FIGURE, measured: false, pressed: false, onSelect: vi.fn() },
      { key: "Rules", label: "Rules", value: NO_TOKEN_FIGURE, measured: false, pressed: false, onSelect: vi.fn() },
      { key: "Subagents", label: "Subagents", value: NO_TOKEN_FIGURE, measured: false, pressed: false, onSelect: vi.fn() },
    ],
    measuring: false,
    onMeasure: vi.fn(),
    measureCaption: MEASURE_ALL_CAPTION,
    ...overrides,
  };
}

function props(overrides: Partial<OverviewCardProps> = {}): OverviewCardProps {
  return {
    // Unsorted, as App holds them: the card ranks.
    engines: [CLAUDE_AI, CODEX, CLAUDE_CODE],
    selectedEngineId: null,
    onSelectEngine: vi.fn(),
    storeTotal: 892,
    linkLegend: { counts: COUNTS, active: null, onFilter: vi.fn() },
    engineFigures: null,
    review: { count: 2, lines: [{ severity: "danger", text: "Target is gone", detail: "CLAUDE.md" }, { severity: "warning", text: "Diverged from its source", detail: "math" }] },
    scan: { scannedAt: Date.now() - 2 * 60_000, scanning: false, onRescan: vi.fn() },
    ...overrides,
  };
}

function engineRows(): HTMLElement {
  return screen.getByRole("group", { name: "Engines" });
}

describe("OverviewCard · Engines", () => {
  it("heads the section 'Engines · tokens every session'", () => {
    render(<OverviewCard {...props()} />);
    expect(screen.getByText("Engines")).toBeTruthy();
    expect(screen.getAllByText("tokens every session").length).toBeGreaterThan(0);
  });

  it("lists All engines first, then the engines by rank, heaviest first", () => {
    render(<OverviewCard {...props()} />);
    const names = within(engineRows())
      .getAllByRole("button")
      .map((b) => b.getAttribute("data-engine-name"));
    expect(names).toEqual(["All engines", "Claude Code", "Codex", "Claude.ai"]);
  });

  it("prints each engine's figure compact, and the store total on All engines", () => {
    render(<OverviewCard {...props()} />);
    const rows = within(engineRows());
    expect(rows.getByRole("button", { name: /^All engines/ }).textContent).toContain("892 assets");
    expect(rows.getByRole("button", { name: /^Claude Code/ }).textContent).toContain("≈ 13.6k");
    expect(rows.getByRole("button", { name: /^Codex/ }).textContent).toContain("≈ 10.0k");
    expect(rows.getByRole("button", { name: /^Claude\.ai/ }).textContent).toContain("Not measured");
  });

  it("picks an engine, or All engines, on a click", () => {
    const p = props();
    render(<OverviewCard {...p} />);
    fireEvent.click(within(engineRows()).getByRole("button", { name: /^Codex/ }));
    expect(p.onSelectEngine).toHaveBeenCalledWith("codex");
    fireEvent.click(within(engineRows()).getByRole("button", { name: /^All engines/ }));
    expect(p.onSelectEngine).toHaveBeenCalledWith(null);
  });

  it("marks the selected row aria-current, and only that one", () => {
    render(<OverviewCard {...props({ selectedEngineId: "codex", engineFigures: figures() })} />);
    const current = within(engineRows())
      .getAllByRole("button")
      .filter((b) => b.getAttribute("aria-current") === "true");
    expect(current.map((b) => b.getAttribute("data-engine-name"))).toEqual(["Codex"]);
  });

  it("marks All engines current when no engine is picked", () => {
    render(<OverviewCard {...props()} />);
    expect(within(engineRows()).getByRole("button", { name: /^All engines/ }).getAttribute("aria-current")).toBe("true");
  });

  it("draws no Engines head before the first scan has listed any (Review Focus 1)", () => {
    render(<OverviewCard {...props({ engines: [] })} />);
    expect(screen.queryByText("Engines")).toBeNull();
    expect(screen.queryByRole("group", { name: "Engines" })).toBeNull();
    // The store section and the actions are still there.
    expect(screen.getByText("The global store")).toBeTruthy();
    expect(screen.getByRole("button", { name: /^Rescan/ })).toBeTruthy();
  });
});

describe("OverviewCard · the chosen engine", () => {
  it("shows the engine's head, its headline figure, Measure all and four kind rows", () => {
    const fig = figures();
    render(<OverviewCard {...props({ selectedEngineId: "claude-code", engineFigures: fig })} />);
    const section = screen.getByRole("region", { name: "Claude Code" });
    const s = within(section);
    expect(s.getByText("11 of 17 servers measured")).toBeTruthy();
    // The headline, and the MCP servers row: Phase 1 measures MCP alone, so
    // the two figures are one.
    expect(s.getAllByText(engineStripHeadline(CLAUDE_CODE, "Claude Code").figure!)).toHaveLength(2);
    expect(s.getByText("tokens every session")).toBeTruthy();
    const measure = s.getByRole("button", { name: "Measure all" });
    expect(measure.getAttribute("title")).toBe(MEASURE_ALL_CAPTION);
    fireEvent.click(measure);
    expect(fig.onMeasure).toHaveBeenCalledTimes(1);

    const kinds = within(s.getByTestId("overview-kinds")).getAllByRole("button");
    expect(kinds.map((k) => k.getAttribute("data-kind"))).toEqual(["Tools", "Skills", "Rules", "Subagents"]);
    // Skills has no budget loaded here, so it is pending ("Not measured");
    // Rules and Subagents have no token figure for this engine at all.
    expect(kinds.filter((k) => k.textContent?.includes(NO_TOKEN_FIGURE)).map((k) => k.getAttribute("data-kind"))).toEqual([
      "Rules",
      "Subagents",
    ]);
    expect(kinds[1].textContent).toContain("Not measured");
    expect(kinds[0].textContent).toContain("MCP servers");
    expect(kinds[0].textContent).toContain("≈ 13,598");
    // The one measured kind fills its track; the rest are bare.
    expect((kinds[0].querySelector("[role='img']")!.firstElementChild as HTMLElement).style.width).toBe("100%");
    expect(kinds[1].querySelector("[role='img']")!.children).toHaveLength(0);
  });

  it("opens a kind's tab from its row", () => {
    const fig = figures();
    render(<OverviewCard {...props({ selectedEngineId: "claude-code", engineFigures: fig })} />);
    fireEvent.click(screen.getByRole("button", { name: /^Skills/ }));
    expect(fig.segments[1].onSelect).toHaveBeenCalledTimes(1);
  });

  it("says Measuring… while it measures, and draws no Measure all where there is nothing to measure", () => {
    const { rerender } = render(
      <OverviewCard {...props({ selectedEngineId: "claude-code", engineFigures: figures({ measuring: true }) })} />
    );
    expect((screen.getByRole("button", { name: "Measuring…" }) as HTMLButtonElement).disabled).toBe(true);
    rerender(<OverviewCard {...props({ selectedEngineId: "claude-code", engineFigures: figures({ onMeasure: undefined }) })} />);
    expect(screen.queryByRole("button", { name: /^Measur/ })).toBeNull();
  });

  it("says Not measured in place of the figure for an engine with none", () => {
    render(<OverviewCard {...props({ selectedEngineId: "claude-ai", engineFigures: figures() })} />);
    const s = within(screen.getByRole("region", { name: "Claude.ai" }));
    expect(s.queryByText("tokens every session")).toBeNull();
    expect(s.getAllByText("Not measured").length).toBeGreaterThan(0);
  });

  it("leaves the store section and its legend out", () => {
    render(<OverviewCard {...props({ selectedEngineId: "claude-code", engineFigures: figures() })} />);
    expect(screen.queryByText("The global store")).toBeNull();
    expect(screen.queryByRole("button", { name: /local only/ })).toBeNull();
  });
});

describe("OverviewCard · All engines (round 14 q2)", () => {
  it("shows 'The global store · {n} assets' and the link-state legend", () => {
    render(<OverviewCard {...props()} />);
    const s = within(screen.getByRole("region", { name: "The global store" }));
    expect(s.getByText("892 assets")).toBeTruthy();
    expect(s.getByRole("img", { name: "9 linked, 2 drifted, 1 broken, 109 local only" })).toBeTruthy();
    for (const label of ["linked", "drifted", "broken", "local only"]) {
      expect(s.getByRole("button", { name: new RegExp(`${label}$`) })).toBeTruthy();
    }
  });

  it("filters the list from the legend, and a second click clears it", () => {
    const onFilter = vi.fn();
    const { rerender } = render(<OverviewCard {...props({ linkLegend: { counts: COUNTS, active: null, onFilter } })} />);
    fireEvent.click(screen.getByRole("button", { name: /drifted$/ }));
    expect(onFilter).toHaveBeenLastCalledWith("drifted");
    rerender(<OverviewCard {...props({ linkLegend: { counts: COUNTS, active: "drifted", onFilter } })} />);
    expect(screen.getByRole("button", { name: /drifted$/ }).getAttribute("aria-pressed")).toBe("true");
    fireEvent.click(screen.getByRole("button", { name: /drifted$/ }));
    expect(onFilter).toHaveBeenLastCalledWith(null);
  });
});

describe("OverviewCard · actions", () => {
  it("opens the review's FindingPopover from Needs review and its count", () => {
    render(<OverviewCard {...props()} />);
    const row = screen.getByRole("button", { name: /^Needs review/ });
    expect(row.textContent).toContain("2");
    expect(row.getAttribute("aria-expanded")).toBe("false");
    fireEvent.click(row);
    expect(row.getAttribute("aria-expanded")).toBe("true");
    const pop = screen.getByRole("dialog", { name: "Needs review 2" });
    expect(within(pop).getByText("Target is gone")).toBeTruthy();
  });

  // Task 6 of docs/plans/2026-12-03-usage-slice2-show.md.
  it("draws the signed row with the backend's total and opens the filter", () => {
    const onOpen = vi.fn();
    render(<OverviewCard {...props({ unused: { total: 6, onOpen } })} />);
    const row = screen.getByRole("button", { name: "Review unused assets · 6" });
    // Under Needs review, above Rescan.
    const after = (a: Element, b: Element) => Boolean(a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING);
    expect(after(screen.getByRole("button", { name: /^Needs review/ }), row)).toBe(true);
    expect(after(row, screen.getByRole("button", { name: /^Rescan/ }))).toBe(true);
    // The card's one action row, as Needs review and Rescan draw it.
    expect(row.className).toBe(screen.getByRole("button", { name: /^Rescan/ }).className);
    fireEvent.click(row);
    expect(onOpen).toHaveBeenCalledTimes(1);
  });

  it("draws no row without the prop", () => {
    render(<OverviewCard {...props()} />);
    expect(screen.queryByRole("button", { name: /^Review unused assets/ })).toBeNull();
  });

  it("draws no Needs review row with nothing to review", () => {
    render(<OverviewCard {...props({ review: null })} />);
    expect(screen.queryByRole("button", { name: /^Needs review/ })).toBeNull();
    cleanup();
    render(<OverviewCard {...props({ review: { count: 0, lines: [] } })} />);
    expect(screen.queryByRole("button", { name: /^Needs review/ })).toBeNull();
  });

  it("rescans, with the scan stamp beside it, and says Scanning while one runs", () => {
    const p = props();
    const { rerender } = render(<OverviewCard {...p} />);
    const rescan = screen.getByRole("button", { name: /^Rescan/ });
    expect(rescan.textContent).toContain("Scanned 2 min ago");
    fireEvent.click(rescan);
    expect(p.scan.onRescan).toHaveBeenCalledTimes(1);
    rerender(<OverviewCard {...props({ scan: { ...p.scan, scanning: true } })} />);
    expect((screen.getByRole("button", { name: /^Scanning/ }) as HTMLButtonElement).disabled).toBe(true);
  });

  it("says Not scanned yet before the first scan", () => {
    render(<OverviewCard {...props({ scan: { scannedAt: null, scanning: false, onRescan: vi.fn() } })} />);
    expect(screen.getByRole("button", { name: /^Rescan/ }).textContent).toContain("Not scanned yet");
  });
});

describe("OverviewCard · a narrow window (Review Focus 5)", () => {
  // happy-dom lays nothing out (verification.md), so wrapping cannot be
  // measured here. This is a class contract: the names truncate and the
  // values never wrap. The 384px inspector is checked in the running app.
  it("truncates names and keeps every value on one line", () => {
    render(
      <div style={{ width: 384 }}>
        <OverviewCard {...props({ engines: [engine("long", "A very long engine name that cannot fit", 120, { on: 1, measured: 1 }), CODEX] })} />
      </div>
    );
    const rows = within(engineRows()).getAllByRole("button");
    for (const row of rows) {
      expect(row.querySelector("[data-cell='name']")?.className).toContain("truncate");
      expect(row.querySelector("[data-cell='value']")?.className).toContain("whitespace-nowrap");
    }
  });

  it("does the same for the kind rows", () => {
    render(<OverviewCard {...props({ selectedEngineId: "claude-code", engineFigures: figures() })} />);
    for (const row of within(screen.getByTestId("overview-kinds")).getAllByRole("button")) {
      expect(row.querySelector("[data-cell='name']")?.className).toContain("truncate");
      expect(row.querySelector("[data-cell='value']")?.className).toContain("whitespace-nowrap");
    }
  });
});

/* Task 2 of docs/plans/2026-11-26-global-list.md: T3's size and anatomy
   (ThreadDetailsCard, ThreadDetailsSection, ThreadDetailsUsage), drawn in
   Hanger's tokens, matched against approved-HI.png. happy-dom lays nothing
   out, so these are class contracts; the sizes are a screenshot claim. */
describe("OverviewCard · T3's size and anatomy (Task 2)", () => {
  it("is a 280px frosted card: the page token at 86%, a backdrop blur, a line border, the plane radius, no elevation", () => {
    render(<OverviewCard {...props()} />);
    const cls = screen.getByTestId("overview-card").className.split(/\s+/);
    for (const c of ["w-[280px]", "rounded-plane", "border", "border-line", "bg-page/86", "backdrop-blur-frost"]) expect(cls).toContain(c);
    expect(cls.some((c) => c.startsWith("shadow"))).toBe(false);
  });

  it("heads each section in 11px muted type, 32px tall", () => {
    render(<OverviewCard {...props({ selectedEngineId: "claude-code", engineFigures: figures() })} />);
    const heads = Array.from(document.querySelectorAll("[data-section-head]"));
    expect(heads.length).toBeGreaterThan(1);
    for (const h of heads) for (const c of ["min-h-8", "text-micro", "font-medium", "text-ink-3"]) expect(h.className.split(/\s+/)).toContain(c);
  });

  it("draws the engines as 32px rows with an 8px radius, and no bar", () => {
    render(<OverviewCard {...props()} />);
    for (const row of within(engineRows()).getAllByRole("button")) {
      for (const c of ["h-8", "rounded-control"]) expect(row.className.split(/\s+/)).toContain(c);
      expect(row.querySelector("[role='img']")).toBeNull();
    }
  });

  it("draws the kinds as 24px meter rows: a 3px bar, and an end tick on a measured one", () => {
    render(<OverviewCard {...props({ selectedEngineId: "claude-code", engineFigures: figures() })} />);
    const rows = within(screen.getByTestId("overview-kinds")).getAllByRole("button");
    for (const row of rows) {
      expect(row.className.split(/\s+/)).toContain("h-6");
      const meter = row.querySelector("[role='img']") as HTMLElement;
      expect(meter.className.split(/\s+/)).toContain("h-[3px]");
    }
    const mcp = rows.find((r) => r.getAttribute("data-kind") === "Tools")!;
    expect(mcp.querySelector("[data-meter-tick]")).not.toBeNull();
    const skills = rows.find((r) => r.getAttribute("data-kind") === "Skills")!;
    expect(skills.querySelector("[data-meter-tick]")).toBeNull();
  });

  it("draws Needs review and Rescan as 32px rows with an 8px radius", () => {
    render(<OverviewCard {...props()} />);
    for (const name of [/^Needs review/, /^Rescan/]) {
      const row = screen.getByRole("button", { name });
      for (const c of ["h-8", "rounded-control"]) expect(row.className.split(/\s+/)).toContain(c);
    }
  });

  it("carries no pin, with engines or without", () => {
    render(<OverviewCard {...props()} />);
    expect(screen.queryByRole("button", { name: /pin/i })).toBeNull();
    cleanup();
    render(<OverviewCard {...props({ engines: [] })} />);
    expect(screen.queryByRole("button", { name: /pin/i })).toBeNull();
  });
  describe("carrying a repository's figures", () => {
    const rows = [
      { key: "a", engineKey: "claude_code", engineName: "Claude Code", value: 96 },
      { key: "b", engineKey: "codex", engineName: "Codex", value: 1 },
      { key: "none", engineKey: "none", engineName: "none", value: 4 },
    ];

    it("with engineCounts, lists each engine's asset count and offers no engine to pick", () => {
      const { container } = render(<OverviewCard {...props({ engineCounts: rows, onSelectEngine: undefined })} />);
      expect(container.querySelector("[aria-current]")).toBeNull();
      expect(screen.queryByText("All engines")).toBeNull();
      expect(screen.getByText("By engine")).toBeTruthy();
      const names = Array.from(container.querySelectorAll("[data-engine-name]")).map((e) => e.getAttribute("data-engine-name"));
      expect(names).toEqual(["Claude Code", "Codex", "none"]);
      expect(screen.getByText("96 assets")).toBeTruthy();
      expect(screen.getByText("1 asset")).toBeTruthy();
    });

    /* Task 6 fix round 1: the repository card drew "Any agent" as "A..".
       BrandIcon draws nothing for any-agent, so the row's grid lost its
       first cell and the name fell into the 14px mark column. happy-dom lays
       nothing out, so this pins the cause, not the pixels: every row keeps
       three cells, the name in the second, whether or not a mark draws. */
    it("keeps an Any agent row's name in the name column, though it has no mark", () => {
      const { container } = render(
        <OverviewCard
          {...props({
            engineCounts: [
              { key: "a", engineKey: "claude_code", engineName: "Claude Code", value: 96 },
              { key: "none", engineKey: "none", engineName: "Any agent", value: 89 },
            ],
          })}
        />
      );
      for (const row of Array.from(container.querySelectorAll<HTMLElement>("[data-engine-name]"))) {
        expect(row.children, row.dataset.engineName).toHaveLength(3);
        expect(row.children[1].getAttribute("data-cell"), row.dataset.engineName).toBe("name");
        expect(row.children[1].textContent).toBe(row.dataset.engineName);
      }
    });

    it("heads the store section with storeHead in place of The global store", () => {
      render(<OverviewCard {...props({ storeHead: "hanger-ai" })} />);
      expect(screen.getByText("hanger-ai")).toBeTruthy();
      expect(screen.queryByText("The global store")).toBeNull();
    });

    it("captions the store section with storeCaption when given", () => {
      render(<OverviewCard {...props({ storeCaption: "48 skills", engines: [] })} />);
      expect(screen.getByText("48 skills")).toBeTruthy();
      expect(screen.queryByText("892 assets")).toBeNull();
    });

    it("draws the notice between the store section and the actions", () => {
      render(<OverviewCard {...props({ notice: <p>Not scanned yet</p> })} />);
      const notice = screen.getByText("Not scanned yet");
      const store = screen.getByText("The global store");
      const rescan = screen.getByRole("button", { name: /^Rescan/ });
      expect(store.compareDocumentPosition(notice) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
      expect(notice.compareDocumentPosition(rescan) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });

    it("pending, prints no asset figure anywhere, and still draws the head, the legend and Rescan", () => {
      render(<OverviewCard {...props({ pending: true, storeTotal: 0, storeCaption: "0 skills" })} />);
      expect(screen.queryByText(/\d+ assets?/)).toBeNull();
      expect(screen.queryByText("0 skills")).toBeNull();
      cleanup();
      render(<OverviewCard {...props({ pending: true, storeTotal: 0, engineCounts: rows })} />);
      expect(screen.queryByText(/\d+ assets?/)).toBeNull();
      expect(screen.getByText("The global store")).toBeTruthy();
      expect(screen.getByRole("button", { name: /^Rescan/ })).toBeTruthy();
    });

    it("renders with no onSelectEngine", () => {
      render(<OverviewCard {...props({ engineCounts: rows, onSelectEngine: undefined })} />);
      const card = screen.getByTestId("overview-card");
      expect(card.querySelector("[data-engine-name]")!.tagName).not.toBe("BUTTON");
      cleanup();
      render(<OverviewCard {...props({ onSelectEngine: undefined })} />);
      fireEvent.click(screen.getByText("Codex"));
    });
  });
});

// Task 7 of docs/plans/2026-12-03-usage-slice2-show.md: a repository's own assets and the calls made in it (frame repo-A2).
describe("OverviewCard · Its assets, called here", () => {
  const SINCE = Date.UTC(2026, 10, 3);
  const BY_ENGINE = [{ key: "a", engineKey: "claude_code", engineName: "Claude Code", value: 5 }];
  function reply(overrides: Partial<RepoUsage> = {}): RepoUsage {
    return {
      since_ms: SINCE,
      later: [],
      nothing_held: [],
      unread: [],
      rows: [
        { name: "changelog-formatter", calls: 31 },
        { name: "migration-notes", calls: 1 },
        { name: "pr-checklist", calls: 0 },
      ],
      also: null,
      nested: false,
      ...overrides,
    };
  }
  const NOTE = "Calls recorded with a working folder in this repository, on this Mac.";
  const NESTED = "Calls in a repository linked inside it are counted there.";
  const section = () => screen.getByText("Its assets, called here").closest("section")!;

  it("draws two rows that share a name, a skill and a server, without a key clash", () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    try {
      render(<OverviewCard {...props({ engineCounts: BY_ENGINE, calledHere: reply({ rows: [{ name: "docs", calls: 4 }, { name: "docs", calls: 2 }] }) })} />);
      const rows = Array.from(section().querySelectorAll<HTMLElement>("[data-row-name]"));
      expect(rows.map((r) => r.querySelector("[data-cell=value]")!.textContent)).toEqual(["4 calls", "2 calls"]);
      expect(error.mock.calls.some((c) => String(c[0]).includes("same key"))).toBe(false);
    } finally {
      error.mockRestore();
    }
  });

  it("draws the section with calls, 1 call and No calls, and the note", () => {
    render(<OverviewCard {...props({ engineCounts: BY_ENGINE, storeHead: "ledger-web", calledHere: reply() })} />);
    const s = section();
    expect(within(s).getByText(`since ${usageDay(SINCE)}`)).toBeTruthy();
    const rows = Array.from(s.querySelectorAll<HTMLElement>("[data-row-name]"));
    expect(rows.map((r) => [r.dataset.rowName, r.querySelector("[data-cell=value]")!.textContent])).toEqual([
      ["changelog-formatter", "31 calls"],
      ["migration-notes", "1 call"],
      ["pr-checklist", "No calls"],
    ]);
    // Three cells, the name in the second, as on By engine; No calls recedes.
    for (const r of rows) expect(r.children[1].getAttribute("data-cell")).toBe("name");
    expect(within(s).getByText("No calls").className).toContain("text-ink-3");
    expect(within(s).getByText("31 calls").className).toContain("text-ink-2");
    expect(within(s).getByText(NOTE)).toBeTruthy();
    expect(screen.queryByText(NESTED)).toBeNull();
    // Between By engine and the link-state section.
    const byEngine = screen.getByText("By engine");
    const store = screen.getByText("ledger-web");
    expect(byEngine.compareDocumentPosition(s) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(s.compareDocumentPosition(store) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(store.closest("section")!.className).toContain("border-t");
  });

  it("adds the linked-inside sentence only when nested", () => {
    render(<OverviewCard {...props({ engineCounts: BY_ENGINE, calledHere: reply({ nested: true }) })} />);
    const note = within(section()).getByText(NOTE);
    const nested = within(section()).getByText(NESTED);
    expect(note.compareDocumentPosition(nested) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("says which engine's calls start later, and which has none held", () => {
    const later = Date.UTC(2026, 10, 28);
    render(
      <OverviewCard
        {...props({
          engineCounts: BY_ENGINE,
          calledHere: reply({
            later: [{ name: "Claude Code", since_ms: later }],
            nothing_held: ["Codex"],
            also: { engines: ["VS Code"], names: ["migration-notes"] },
          }),
        })}
      />
    );
    const lines = Array.from(section().querySelectorAll("p")).map((p) => p.textContent);
    expect(lines).toEqual([
      `Hanger holds Claude Code calls only since ${usageDay(later)}.`,
      "Hanger holds no calls from Codex yet.",
      "VS Code also loads migration-notes. Hanger does not count those calls.",
      NOTE,
    ]);
    cleanup();
    const names = ["a", "b", "c"];
    render(<OverviewCard {...props({ engineCounts: BY_ENGINE, calledHere: reply({ also: { engines: ["VS Code", "Cursor"], names } }) })} />);
    expect(within(section()).getByText("VS Code and Cursor also load some of these. Hanger does not count those calls.")).toBeTruthy();
  });

  it("names the rows also loaded only where one engine has two or fewer, or the row is the only one", () => {
    const cases: [string[], string[], string][] = [
      [["VS Code"], ["a", "b"], "VS Code also loads a and b."],
      [["VS Code"], ["a", "b", "c"], "VS Code also loads some of these."],
      [["VS Code", "Cursor"], ["a"], "VS Code and Cursor also load a."],
      [["VS Code", "Cursor"], ["a", "b"], "VS Code and Cursor also load some of these."],
    ];
    for (const [engines, names, sentence] of cases) {
      expect(usageAlsoLoads(engines, names)).toBe(`${sentence} Hanger does not count those calls.`);
    }
  });

  it("says which engines' calls may be incomplete, after the nothing-held line and before also-loads", () => {
    const also = { engines: ["VS Code"], names: ["migration-notes"] };
    const notes = () => Array.from(section().querySelectorAll("p")).map((p) => p.textContent);
    render(<OverviewCard {...props({ engineCounts: BY_ENGINE, calledHere: reply({ nothing_held: ["Codex"], unread: ["Claude Code"], also }) })} />);
    expect(notes()).toEqual([
      "Hanger holds no calls from Codex yet.",
      "Calls from Claude Code may be incomplete.",
      "VS Code also loads migration-notes. Hanger does not count those calls.",
      NOTE,
    ]);
    cleanup();
    render(<OverviewCard {...props({ engineCounts: BY_ENGINE, calledHere: reply({ unread: ["Claude Code", "Codex"] }) })} />);
    expect(notes()).toEqual(["Calls from Claude Code and Codex may be incomplete.", NOTE]);
  });

  it("says nothing is unread when every engine is read now", () => {
    render(<OverviewCard {...props({ engineCounts: BY_ENGINE, calledHere: reply() })} />);
    expect(screen.queryByText(/may be incomplete/)).toBeNull();
  });

  it("draws nothing without the reply", () => {
    render(<OverviewCard {...props({ engineCounts: BY_ENGINE, storeHead: "ledger-web" })} />);
    expect(screen.queryByText("Its assets, called here")).toBeNull();
    expect(screen.queryByText(NOTE)).toBeNull();
  });
});

// Gate L2 of docs/plans/2026-11-28-slice4-recent-profiles-plan.md: the preset
// menu sits right-aligned in the chosen engine's section footer, on Global's
// card only.
describe("OverviewCard · preset menu", () => {
  const menu = <button type="button">Presets</button>;

  it("draws the menu in the chosen engine's section, after its kinds", () => {
    render(<OverviewCard {...props({ selectedEngineId: "claude-code", engineFigures: figures(), presetMenu: menu })} />);
    const section = screen.getByTestId("overview-kinds").closest("section")!;
    const button = within(section).getByRole("button", { name: "Presets" });
    expect(screen.getByTestId("overview-kinds").compareDocumentPosition(button) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(button.parentElement!.className).toContain("justify-end");
  });

  it("draws no menu on a repository's card", () => {
    render(
      <OverviewCard
        {...props({
          selectedEngineId: "claude-code",
          engineFigures: figures(),
          presetMenu: menu,
          engineCounts: [{ key: "claude-code", engineKey: "claude_code", engineName: "Claude Code", value: 12 }],
        })}
      />
    );
    expect(screen.queryByRole("button", { name: "Presets" })).toBeNull();
  });
});

describe("OverviewCard · Skills figure", () => {
  const budget = (o: Partial<SkillBudget> = {}): SkillBudget => ({
    engine_id: "claude-code",
    skills_counted: 2,
    estimated_tokens: 385,
    over_cap: false,
    at_most: false,
    ...o,
  });
  const skillsRow = () => document.querySelector('[data-kind="Skills"]') as HTMLElement;
  const value = () => skillsRow().querySelector('[data-cell="value"]')!.textContent;
  const NOTE = "Some descriptions are left out.";
  const renderWith = (skillBudgets: SkillBudget[], selected = "claude-code") =>
    render(<OverviewCard {...props({ selectedEngineId: selected, engineFigures: figures(), skillBudgets })} />);

  it("shows the figure in the Skills value cell with no note", () => {
    renderWith([budget()]);
    expect(value()).toBe(`≈ ${compactTokens(385)}`);
    expect(screen.queryByText(NOTE)).toBeNull();
  });

  it("explains the figure in a tooltip", () => {
    renderWith([budget()]);
    expect(skillsRow().querySelector('[data-cell="value"]')!.getAttribute("title")).toBe(
      "What Claude Code lists for your skills at the start of a session. Skill bodies load only when a skill is used."
    );
  });

  it("adds the over-cap note with the drifted dot", () => {
    renderWith([budget({ over_cap: true })]);
    const note = screen.getByText(NOTE);
    expect(note.parentElement!.querySelector(".bg-state-warning")).not.toBeNull();
  });

  it("says 'at most' when the model is not in the table", () => {
    renderWith([budget({ at_most: true })]);
    expect(value()).toBe(`at most ≈ ${compactTokens(385)}`);
  });

  it("is Not measured for a null figure, even with at_most set", () => {
    renderWith([budget({ estimated_tokens: null, at_most: true })]);
    expect(value()).toBe("Not measured");
    expect(screen.queryByText(NOTE)).toBeNull();
  });

  it("is Not measured when there is no budget entry", () => {
    renderWith([]);
    expect(value()).toBe("Not measured");
  });

  it("says No token figure for another engine once the budgets are loaded, and says why", () => {
    renderWith([budget()], "codex");
    expect(value()).toBe(NO_TOKEN_FIGURE);
    expect(skillsRow().querySelector('[data-cell="value"]')!.getAttribute("title")).toBe(
      "Hanger doesn't measure the token cost of Codex's skills."
    );
  });

  it("gives Rules and Subagents the same line and reason", () => {
    renderWith([budget()], "codex");
    for (const [kind, noun] of [["Rules", "rules"], ["Subagents", "subagents"]] as const) {
      const cell = document.querySelector(`[data-kind="${kind}"] [data-cell="value"]`)!;
      expect(cell.textContent).toBe(NO_TOKEN_FIGURE);
      expect(cell.getAttribute("title")).toBe(`Hanger doesn't measure the token cost of Codex's ${noun}.`);
    }
  });

  it("keeps Claude Code's own failed estimate at Not measured, with no tooltip", () => {
    renderWith([budget({ estimated_tokens: null })]);
    expect(value()).toBe("Not measured");
    expect(skillsRow().querySelector('[data-cell="value"]')!.getAttribute("title")).toBeNull();
  });
});

/* The Status line and rows (T19), from the producer-captured reply. */
function reply(adjust?: (r: EngineStatusReply) => void): EngineStatusReply {
  const r = structuredClone(fixture) as EngineStatusReply;
  adjust?.(r);
  return r;
}

function renderStatus(id: string, r: EngineStatusReply, extra: Partial<OverviewCardProps> = {}) {
  return render(
    <OverviewCard
      {...props({
        selectedEngineId: id,
        engineFigures: figures(),
        statuses: r.engines,
        checksOn: r.checks_on,
        onRefreshStatus: vi.fn(),
        onOpenSettings: vi.fn(),
        ...extra,
      })}
    />
  );
}

const statusToggle = () => screen.getByTestId("engine-status").querySelector("button[aria-expanded]") as HTMLElement;
const openStatus = () => fireEvent.click(statusToggle());

describe("OverviewCard · Status", () => {
  it("is closed on mount and its closed line reads the version and the update", () => {
    renderStatus("codex", reply());
    expect(statusToggle().getAttribute("aria-expanded")).toBe("false");
    expect(statusToggle().textContent).toBe("0.171.0 · 0.172.0 is available");
    expect(screen.queryByText("Sign-in")).toBeNull();
  });

  it("opens to Version with the command as copyable text, Sign-in and Settings", () => {
    renderStatus("codex", reply());
    openStatus();
    expect(statusToggle().getAttribute("aria-expanded")).toBe("true");
    expect(screen.getByText("Version")).toBeTruthy();
    expect(screen.getByText("npm install -g @openai/codex@latest")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Copy this command" })).toBeTruthy();
    expect(screen.getByText("Not signed in")).toBeTruthy();
    expect(screen.getByText("/Users/someone/.codex/config.toml")).toBeTruthy();
    expect(screen.getByText("No file yet")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Refresh" })).toBeTruthy();
  });

  it("copies the update command", () => {
    const writeText = vi.fn(() => Promise.resolve());
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    renderStatus("codex", reply());
    openStatus();
    fireEvent.click(screen.getByRole("button", { name: "Copy this command" }));
    expect(writeText).toHaveBeenCalledWith("npm install -g @openai/codex@latest");
  });

  it("says how to update when an install has no command", () => {
    renderStatus("codex", reply((r) => { r.engines[1].update_command = null; }));
    openStatus();
    expect(screen.getByText("0.172.0 is available. Update it the way you installed it.")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Copy this command" })).toBeNull();
  });

  it("closes again when the picked engine changes", () => {
    const r = reply();
    const { rerender } = renderStatus("codex", r);
    openStatus();
    rerender(<OverviewCard {...props({ selectedEngineId: "claude-code", engineFigures: figures(), statuses: r.engines })} />);
    expect(statusToggle().getAttribute("aria-expanded")).toBe("false");
  });

  it("marks the engine row that has an update, and no other", () => {
    renderStatus("codex", reply());
    const marks = screen.getAllByLabelText("Update available", { selector: "[data-engine-name] *" });
    expect(marks).toHaveLength(1);
    expect(marks[0].closest("[data-engine-name]")?.getAttribute("data-engine-name")).toBe("Codex");
  });

  it("shows Not found for a CLI that is not installed, with no finding styling anywhere in the block", () => {
    renderStatus("claude-code", reply());
    expect(statusToggle().textContent).toBe("Not found");
    openStatus();
    expect(screen.getByText("Not reported")).toBeTruthy();
    const block = screen.getByTestId("engine-status");
    expect(block.querySelectorAll("[class*='danger'], [class*='warning']")).toHaveLength(0);
  });

  it("reads a missing version as Not reported, in the row and on the closed line", () => {
    const missing = reply((r) => { r.engines[1].version = null; r.engines[1].update_available = false; });
    renderStatus("codex", missing);
    expect(statusToggle().textContent).toMatch(/^Version not reported/);
    openStatus();
    expect(within(screen.getByText("Version").parentElement as HTMLElement).getByText("Not reported")).toBeTruthy();
  });

  it("says the engine didn't report sign-in, for every engine", () => {
    renderStatus("claude-code", reply());
    openStatus();
    expect(screen.getByTitle("Claude Code didn't say whether you're signed in.")).toBeTruthy();
  });

  it("draws the update mark on the closed line when checks are on", () => {
    renderStatus("codex", reply());
    expect(within(statusToggle()).getByLabelText("Update available")).toBeTruthy();
  });

  it("draws no mark on the closed line when checks are off", () => {
    renderStatus("codex", reply((r) => { r.checks_on = false; }));
    expect(within(statusToggle()).queryByLabelText("Update available")).toBeNull();
  });

  it("keeps the engine row's mark outside the truncated name", () => {
    renderStatus("codex", reply());
    const mark = screen.getByLabelText("Update available", { selector: "[data-engine-name] *" });
    expect(mark.closest("[data-cell='name']")).toBeNull();
  });

  it("opens a settings file that exists in the editor", () => {
    const onOpenSettings = vi.fn();
    renderStatus("codex", reply((r) => { r.engines[1].settings[0].health = "ok"; r.engines[1].settings[0].modified_ms = 1_700_000_000_000; }), { onOpenSettings });
    openStatus();
    fireEvent.click(screen.getByRole("button", { name: "Open in editor" }));
    expect(onOpenSettings).toHaveBeenCalledWith("/Users/someone/.codex/config.toml");
  });

  it("says Can't open for an unreadable file", () => {
    renderStatus("codex", reply((r) => { r.engines[1].settings[0].health = "unreadable"; }));
    openStatus();
    expect(screen.getByText("Can't open")).toBeTruthy();
  });

  it("with checks off, says so and draws no latest figure or mark, whatever the backend cached", () => {
    renderStatus("codex", reply((r) => { r.checks_on = false; }));
    expect(statusToggle().textContent).toBe("0.171.0 · Update checks are off");
    expect(screen.queryByText(/0\.172\.0/)).toBeNull();
    expect(screen.queryByLabelText("Update available")).toBeNull();
  });

  it("refreshes, and disables the control while it does", () => {
    const onRefreshStatus = vi.fn();
    const r = reply();
    const { rerender } = renderStatus("codex", r, { onRefreshStatus });
    openStatus();
    fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
    expect(onRefreshStatus).toHaveBeenCalledTimes(1);
    rerender(<OverviewCard {...props({ selectedEngineId: "codex", engineFigures: figures(), statuses: r.engines, onRefreshStatus, statusRefreshing: true })} />);
    const busy = screen.getByRole("button", { name: "Refreshing…" }) as HTMLButtonElement;
    expect(busy.disabled).toBe(true);
  });

  it("draws nothing while the answer is pending", () => {
    render(<OverviewCard {...props({ selectedEngineId: "codex", engineFigures: figures(), statuses: null })} />);
    expect(screen.queryByTestId("engine-status")).toBeNull();
  });

  it("draws no Status in All engines", () => {
    renderStatus(null as unknown as string, reply());
    expect(screen.queryByTestId("engine-status")).toBeNull();
  });
});

/* The applies line (Task 10; item 4 of docs/plans/2026-11-28-card-layout-round.md):
   one quiet line under the kinds rows, above Status. happy-dom lays nothing out,
   so the position is pinned as DOM order and the ink as a class contract only. */
describe("OverviewCard · applies line", () => {
  const withApplies = (applies: string | null): EngineContext => ({ ...CODEX, applies });
  const renderApplies = (applies: string | null) =>
    renderStatus("codex", reply(), { engines: [CLAUDE_AI, withApplies(applies), CLAUDE_CODE] });

  it("reads the next-session line after the kinds and before Status", () => {
    renderApplies("next_session");
    const line = screen.getByTestId("overview-applies");
    expect(line.textContent).toBe("Switches take effect next session.");
    expect(line.getAttribute("title")).toBe(appliesTitle("next_session", "Codex"));
    expect(line.getAttribute("title")).toContain("Codex");
    // Class contract only (happy-dom paints nothing): the line wears the quiet-line role, not a copy of it.
    expect(line.className.split(/\s+/)).toEqual(expect.arrayContaining(quietLineClass.split(/\s+/)));
    expect(quietLineClass).toContain("text-ink-2");
    const kinds = screen.getByTestId("overview-kinds");
    const status = screen.getByTestId("engine-status");
    expect(kinds.compareDocumentPosition(line) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(line.compareDocumentPosition(status) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("reads the next-turn line", () => {
    renderApplies("next_turn");
    const line = screen.getByTestId("overview-applies");
    expect(line.textContent).toBe("Switches take effect next turn.");
    expect(line.getAttribute("title")).toBe("A switch reaches Codex on its next turn.");
  });

  it("draws nothing for no code", () => {
    renderApplies(null);
    expect(screen.queryByTestId("overview-applies")).toBeNull();
  });

  it("draws nothing with no engine picked, even when a context carries a code", () => {
    render(<OverviewCard {...props({ engines: [CLAUDE_AI, withApplies("next_session"), CLAUDE_CODE] })} />);
    expect(screen.queryByTestId("overview-applies")).toBeNull();
  });

  it("draws nothing for a code with no line", () => {
    renderApplies("after_reload");
    expect(screen.queryByTestId("overview-applies")).toBeNull();
  });
});

describe("OverviewCard · kinds row width (T34)", () => {
  // happy-dom lays nothing out, so this is a class-contract guard, not a
  // measurement: it sums the px the row's classes ask for against the 264px
  // the card's section leaves (280px card, SECTION px-2).
  it("a kinds row's fixed columns, gaps and padding fit 264px and share the engine rows' px-2.5", () => {
    render(<OverviewCard {...props({ selectedEngineId: "claude-code", engineFigures: figures() })} />);
    const row = within(screen.getByTestId("overview-kinds")).getAllByRole("button")[0];
    const cls = row.className.split(/\s+/);
    const cols = /grid-cols-\[(.+)\]/.exec(cls.find((c) => c.startsWith("grid-cols-["))!)![1];
    const px = cols.split("_").map((c) => Number(/(\d+)px/.exec(c)![1]));
    expect(px).toHaveLength(3);
    const gap = Number(/^gap-(\d+(?:\.\d+)?)$/.exec(cls.find((c) => /^gap-\d/.test(c))!)![1]) * 4;
    const pad = cls.includes("px-2.5") ? 20 : NaN;
    expect(px.reduce((a, b) => a + b, 0) + gap * (px.length - 1) + pad).toBeLessThanOrEqual(264);
    const engine = document.querySelector("[data-engine-name]") as HTMLElement;
    expect(engine.className.split(/\s+/)).toContain("px-2.5");
  });
});

describe("OverviewCard · the headline with the skills estimate (T35)", () => {
  const withSkills = (atMost: boolean): EngineContext => ({ ...CLAUDE_CODE, with_skills: { tokens: 13983, at_most: atMost } });
  const headlineGroup = (s: ReturnType<typeof within>) => s.getByText("≈ 13,983").parentElement!;

  it("shows the sum in the headline and in the engine's row, and leaves the MCP servers row at MCP alone", () => {
    render(<OverviewCard {...props({ engines: [CLAUDE_AI, CODEX, withSkills(false)], selectedEngineId: "claude-code", engineFigures: figures() })} />);
    const s = within(screen.getByRole("region", { name: "Claude Code" }));
    expect(s.getByText("≈ 13,983")).toBeTruthy();
    // The MCP servers row is the figure the figures() fixture hands it.
    expect(within(screen.getByTestId("overview-kinds")).getByText("≈ 13,598")).toBeTruthy();
    const rows = within(screen.getByRole("group", { name: "Engines" }));
    expect(rows.getByRole("button", { name: /^Claude Code/ }).textContent).toContain("≈ 14.0k");
  });

  it("says in a tooltip that it includes an estimate, and when that part is an upper bound", () => {
    const { rerender } = render(
      <OverviewCard {...props({ engines: [withSkills(false)], selectedEngineId: "claude-code", engineFigures: figures() })} />
    );
    const s = within(screen.getByRole("region", { name: "Claude Code" }));
    expect(headlineGroup(s).getAttribute("title")).toBe("Includes an estimate of what your skills add to each session.");
    rerender(<OverviewCard {...props({ engines: [withSkills(true)], selectedEngineId: "claude-code", engineFigures: figures() })} />);
    expect(headlineGroup(s).getAttribute("title")).toContain("upper bound");
  });

  it("puts no note on an MCP-only headline", () => {
    render(<OverviewCard {...props({ selectedEngineId: "codex", engineFigures: figures() })} />);
    const s = within(screen.getByRole("region", { name: "Codex" }));
    expect(s.getAllByText("≈ 9,951")[0].parentElement!.getAttribute("title")).toBeNull();
  });

  // happy-dom lays nothing out (verification.md), so the wrap itself is a
  // screenshot claim; this is a class contract. The figure is "≈ 214", and a
  // flex item with a space in it breaks there when the row is tight ("≈" over
  // "214" in the frames), so it takes nowrap and refuses to shrink.
  it("keeps the figure on one line and refuses to shrink it, in the headline (T35)", () => {
    render(<OverviewCard {...props({ engines: [CLAUDE_AI, CODEX, withSkills(false)], selectedEngineId: "claude-code", engineFigures: figures() })} />);
    const figure = within(screen.getByRole("region", { name: "Claude Code" })).getByText("≈ 13,983");
    const cls = figure.className.split(/\s+/);
    expect(cls).toContain("whitespace-nowrap");
    expect(cls).toContain("shrink-0");
  });
});

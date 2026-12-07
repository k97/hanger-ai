// @vitest-environment happy-dom
import { useState } from "react";
import { describe, it, expect, vi, afterEach, beforeEach } from "vitest";
import { render, screen, cleanup, within, fireEvent, waitFor, act } from "@testing-library/react";

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));

import ProfilePane from "./ProfilePane";
import type { Inventory } from "../App";
import type { UnusedAssets } from "../types/usage";
import type { StateFilter } from "../utils/linkStateCounts";
import { usageDay, unusedLine, usageUncountedLoaders } from "../utils/usageCopy";
import { keptOffOf } from "../__tests__/keptOffFixtures";

/**
 * Global's strict "Unused in 30 days" filter (Task 5 of docs/plans/2026-12-03-usage-slice2-show.md). The list is what
 * `get_unused_assets` names and nothing else; the head figures are its figures.
 *
 * happy-dom lays nothing out: the chip sitting in the tabs row, the line's wrap and the menu's two-line disabled
 * choice are left to a screenshot.
 */

const home = "/home/user";
const skill = (name: string) => ({
  id: name,
  name,
  description: "",
  version: "",
  path: `${home}/.claude/skills/${name}`,
  scope: { Global: { agent: "claude-code" } },
});
const tool = (name: string, file: string) => ({
  id: `${home}/${file}:${name}`,
  name,
  command: "npx",
  transport: "stdio",
  config_path: `${home}/${file}`,
  scope: { Global: { agent: "claude-code" } },
  owning_agent: "claude-code",
});
const subagent = (name: string) => ({
  id: name,
  name,
  description: "",
  path: `${home}/.claude/agents/${name}.md`,
  declared_tools: [],
  scope: { Global: { agent: "claude-code" } },
});

const makeInventory = (): Inventory => ({
  agents: [],
  skills: [skill("old-linter"), skill("busy-skill")],
  tools: [tool("ticket-board", ".claude.json"), tool("ticket-board", ".codex/config.toml"), tool("docs-search", ".claude.json")],
  rules: [{ id: "r", name: "house-style", path: `${home}/.claude/rules/house-style.md`, content: "", scope: { Global: { agent: "claude-code" } } }],
  subagents: [subagent("spec-reviewer"), subagent("busy-agent")],
  project_scans: [],
});
const inventory = makeInventory();

/** The walk spells a linked skill one way; the store, and so the reply, another. */
const rowKeys = { [`${home}/.claude/skills/old-linter`]: `${home}/.agents/skills/old-linter` };

const server = (name: string, registrations: string[], agreement: "Consistent" | "Conflicting" = "Consistent") => ({
  name,
  transport: "stdio",
  registration_count: registrations.length,
  distinct_spec_count: agreement === "Conflicting" ? 2 : 1,
  file_count: registrations.length,
  agreement,
  aliased_with: [],
  plugin: null,
  registrations,
  tool_count: null,
});
const mcpServers = [
  server("ticket-board", [`${home}/.claude.json:ticket-board`, `${home}/.codex/config.toml:ticket-board`]),
  server("docs-search", [`${home}/.claude.json:docs-search`], "Conflicting"),
];

// Figures no row count here could produce, so a head that counts rows reads differently.
const ready: Extract<UnusedAssets, { state: "ready" }> = {
  state: "ready",
  since_ms: Date.UTC(2026, 10, 4),
  paths: [`${home}/.agents/skills/old-linter`, `${home}/.claude/agents/spec-reviewer.md`],
  server_names: ["ticket-board"],
  registrations: [`${home}/.codex/config.toml:ticket-board`],
  figures: { total: 15, skills: 7, servers: 5, registrations: 9, subagents: 3 },
  // As the backend builds it: `total` is the three kinds' sum, and only `total` and `servers` can name Codex.
  tabs: {
    total: { engines: ["Claude Code", "Codex"], not_shown: { uncounted: 41, waiting: 0, newer: 2 }, also: null },
    skills: { engines: ["Claude Code"], not_shown: { uncounted: 30, waiting: 0, newer: 0 }, also: null },
    servers: { engines: ["Claude Code", "Codex"], not_shown: { uncounted: 11, waiting: 0, newer: 0 }, also: null },
    subagents: { engines: ["Claude Code"], not_shown: { uncounted: 0, waiting: 0, newer: 2 }, also: null },
  },
};

/** The backend's reply with nothing listed and nothing left out: no kind is listed, so All names no engine. */
const nothing = { engines: ["Claude Code"], not_shown: { uncounted: 0, waiting: 0, newer: 0 }, also: null };
const emptyReady: Extract<UnusedAssets, { state: "ready" }> = {
  ...ready,
  paths: [],
  server_names: [],
  registrations: [],
  figures: { total: 0, skills: 0, servers: 0, registrations: 0, subagents: 0 },
  tabs: { total: { ...nothing, engines: [] }, skills: nothing, servers: { ...nothing, engines: ["Claude Code", "Codex"] }, subagents: nothing },
};

const counts = {
  total: 8,
  byCategory: {
    skill: { total: 2, global: 2, project: 0 },
    tool: { total: 3, global: 3, project: 0 },
    rule: { total: 1, global: 1, project: 0 },
    subagent: { total: 2, global: 2, project: 0 },
  },
};

let reply: UnusedAssets | Error;
const asked = () => invoke.mock.calls.filter(([command]) => command === "get_unused_assets").length;

beforeEach(() => {
  reply = ready;
  invoke.mockReset();
  invoke.mockImplementation(async (command: string) => {
    if (command !== "get_unused_assets") return undefined;
    if (reply instanceof Error) throw reply;
    return reply;
  });
});

let capSlot: HTMLElement | null = null;
afterEach(() => {
  cleanup();
  capSlot?.remove();
  capSlot = null;
});

type Props = Partial<Parameters<typeof ProfilePane>[0]>;
const scanned = new Date();
const pane = (over: Props = {}) => (
  <ProfilePane
    inventory={inventory}
    rowKeys={rowKeys}
    assetCounts={counts}
    mcpServers={mcpServers}
    loading={false}
    scannedAt={scanned}
    onSelectAsset={vi.fn()}
    onLinkAsset={vi.fn()}
    {...over}
  />
);

const openView = () => fireEvent.click(screen.getAllByRole("button", { name: "View" })[0]);
const choice = (label: string) => screen.getByText(label).closest("[role='menuitemradio']") as HTMLElement;
const chipClose = () => screen.queryByRole("button", { name: "Remove filter" });
const turnOn = async () => {
  openView();
  await waitFor(() => expect(choice("Unused in 30 days").getAttribute("aria-disabled")).not.toBe("true"));
  fireEvent.click(choice("Unused in 30 days"));
  expect(chipClose()).toBeTruthy();
};
const rows = (group: string) =>
  Array.from(document.getElementById(group)?.parentElement?.querySelectorAll("[data-testid='list-row']") ?? []).map(
    (row) => row.textContent ?? ""
  );
const head = (group: string) => within(document.getElementById(group)!).getByRole("heading").textContent;
// The whole line under the chip: a plain line as it is, a folded one opened first and read as summary then body.
const note = () => {
  const el = screen.queryByTestId("unused-note");
  if (!el) return undefined;
  const toggle = el.querySelector("button");
  if (!toggle) return el.textContent;
  if (toggle.getAttribute("aria-expanded") === "false") fireEvent.click(toggle);
  return `${toggle.textContent} ${toggle.nextElementSibling?.textContent}`;
};

describe("ProfilePane, unused in 30 days", () => {
  it("offers the filter disabled with the date until 30 days are held", async () => {
    const held = Date.UTC(2026, 10, 20, 12);
    const cases: [UnusedAssets, string][] = [
      [{ state: "short_history", held_since_ms: held }, `Needs 30 days of calls. Hanger's count goes back to ${usageDay(held)}.`],
      [{ state: "short_history", held_since_ms: null }, "Needs 30 days of calls."],
      [{ state: "off" }, "Counting is off."],
      [{ state: "pending" }, "Waiting for the session files to be read."],
      [{ state: "blocked" }, "Hanger can't read all the session files."],
    ];
    for (const [answer, reason] of cases) {
      reply = answer;
      render(pane());
      openView();
      await waitFor(() => expect(choice("Unused in 30 days").textContent).toBe(`Unused in 30 days${reason}`));
      expect(choice("Unused in 30 days").getAttribute("aria-disabled")).toBe("true");
      fireEvent.click(choice("Unused in 30 days"));
      expect(chipClose()).toBeNull();
      cleanup();
    }
  });

  it("gives no reason before the first reply or after a failed query", async () => {
    for (const answer of [new Promise<never>(() => {}), Promise.reject(new Error("usage_query_failed"))]) {
      answer.catch(() => {});
      invoke.mockImplementation(() => answer);
      render(pane());
      await Promise.resolve();
      openView();
      expect(choice("Unused in 30 days").textContent).toBe("Unused in 30 days");
      expect(choice("Unused in 30 days").getAttribute("aria-disabled")).toBe("true");
      expect(choice("Everything").getAttribute("aria-checked")).toBe("true");
      cleanup();
    }
  });

  it("lists only what the backend named, with its figures in the heads", async () => {
    render(pane());
    expect(rows("group-skills")).toHaveLength(2);
    await turnOn();
    expect(rows("group-skills")).toEqual([expect.stringContaining("old-linter")]);
    expect(rows("group-subagents")).toEqual([expect.stringContaining("spec-reviewer")]);
    expect(head("group-skills")).toBe("Skills7");
    expect(head("group-tools")).toBe("MCP servers5");
    expect(head("group-subagents")).toBe("Subagents3");
    expect(screen.getByText("Unused in 30 days")).toBeTruthy();
    expect(note()).toBe(
      "Hanger counted no calls to these from Claude Code or Codex in 30 days. Not shown: 41 loaded where Hanger does not count these calls; 2 newer than 30 days."
    );
    fireEvent.click(chipClose()!);
    expect(chipClose()).toBeNull();
    expect(rows("group-skills")).toHaveLength(2);
    expect(head("group-skills")).toBe("Skills2");
  });

  it("draws one server row per name, and one row per registration in that view", async () => {
    const { rerender } = render(pane());
    await turnOn();
    expect(rows("group-tools")).toEqual([expect.stringContaining("ticket-board")]);
    expect(head("group-tools")).toBe("MCP servers5");
    rerender(pane({ serverGrouping: "registration" }));
    // Both registrations carry the name; only the one the reply keys is drawn.
    expect(rows("group-tools")).toEqual([expect.stringContaining("ticket-board")]);
    expect(head("group-tools")).toBe("MCP servers9");
  });

  it("words the line from the shown tab's entry, in both server views, and draws none on a tab with no kind", async () => {
    const claude = "Hanger counted no calls to these from Claude Code in 30 days.";
    const servers =
      "Hanger counted no calls to these from Claude Code or Codex in 30 days. Not shown: 11 loaded where Hanger does not count these calls.";
    const { rerender } = render(pane());
    await turnOn();
    const cases: [Props, string | undefined][] = [
      [{ selectedCategory: "Skills" }, `${claude} Not shown: 30 loaded where Hanger does not count these calls.`],
      [{ selectedCategory: "Subagents" }, `${claude} Not shown: 2 newer than 30 days.`],
      [{ selectedCategory: "Tools" }, servers],
      [{ selectedCategory: "Tools", serverGrouping: "registration" }, servers],
      [{ selectedCategory: "Rules" }, undefined],
      // Drawn only from a saved preference, and no kind the reply speaks of.
      [{ selectedCategory: "Agents" }, undefined],
    ];
    for (const [props, expected] of cases) {
      rerender(pane(props));
      expect(chipClose()).toBeTruthy();
      expect(note(), JSON.stringify(props)).toBe(expected);
    }
  });

  it("hides rules, switched-off groups and config problems, and says why on the Rules tab", async () => {
    const over: Props = {
      keptOff: keptOffOf([
        { key: "stash:x", name: "parked", engine_id: "claude-code", engine_name: "Claude Code", transport: "stdio", at_ms: 0, also_declared: false },
      ]),
      keptSkills: {
        count: 1,
        skills: [{ key: "kept-skill:y", name: "shelved", at_ms: 0, links_count: 0, interrupted: false, back_in_store: false }],
      },
      mcpCoverage: {
        checked_file_count: 1,
        checked_engine_count: 1,
        checked_files: [],
        problems: [{ kind: "FormatUnread", path: `${home}/x`, detail: "", line: null, engine: "Zed" }],
      },
    };
    const hidden = () => [
      document.getElementById("group-rules"),
      document.getElementById("group-kept-skills"),
      document.getElementById("group-kept-tools"),
      screen.queryByTestId("mcp-config-problem-row"),
    ];
    const { rerender } = render(pane(over));
    for (const there of hidden()) expect(there).toBeTruthy();
    await turnOn();
    expect(hidden()).toEqual([null, null, null, null]);
    rerender(pane({ ...over, selectedCategory: "Rules" }));
    expect(screen.getByText("Hanger does not count rules.")).toBeTruthy();
    expect(screen.queryByText(/Hanger counted no calls to these/)).toBeNull();
    expect(screen.queryByTestId("list-row")).toBeNull();
    expect(chipClose()).toBeTruthy();
  });

  it("says there is nothing to review only once no scan is running", async () => {
    // Nothing listed for the tab, as the producer says it: no path and a zero figure.
    reply = { ...ready, paths: [], figures: { ...ready.figures, subagents: 0 } };
    const { rerender } = render(pane({ selectedCategory: "Subagents" }));
    await turnOn();
    expect(screen.getByText("Nothing to review.")).toBeTruthy();
    rerender(pane({ selectedCategory: "Subagents", loading: true }));
    expect(screen.queryByText("Nothing to review.")).toBeNull();
    expect(screen.getByTestId("scan-pending")).toBeTruthy();
    rerender(pane({ selectedCategory: "Subagents", scannedAt: null }));
    expect(screen.queryByText("Nothing to review.")).toBeNull();
    expect(screen.getByTestId("scan-pending")).toBeTruthy();
    // The All tab, with nothing at all listed.
    reply = { ...ready, paths: [], server_names: [], registrations: [], figures: { total: 0, skills: 0, servers: 0, registrations: 0, subagents: 0 } };
    rerender(pane({ inventory: makeInventory() }));
    await waitFor(() => expect(screen.getByText("Nothing to review.")).toBeTruthy());
  });

  it("claims no absence while the reply names something the pane has no row for", async () => {
    const unmatched = { ...ready, paths: [`${home}/gone`], server_names: ["gone"], registrations: [`${home}/gone:gone`] };
    // Every empty state, whatever its words, is this plane; the zero-figure cases below prove the selector finds it.
    const plane = () => document.querySelector(".border-dashed.rounded-plane");
    const none = { total: 0, byCategory: {} };
    const sentence = () => screen.queryByText(/Hanger counted no calls/);
    // No row is drawn under the line, so only what was left out of the shown tab is said.
    const loaded = (n: number) => `Not shown: ${n} loaded where Hanger does not count these calls.`;
    const cases: [Props, string, string][] = [
      [{}, "total", "Not shown: 41 loaded where Hanger does not count these calls; 2 newer than 30 days."],
      [{ selectedCategory: "Skills" }, "skills", loaded(30)],
      [{ selectedCategory: "Tools" }, "servers", loaded(11)],
      [{ selectedCategory: "Subagents" }, "subagents", "Not shown: 2 newer than 30 days."],
    ];
    for (const [props, figure, leftOut] of cases) {
      reply = unmatched;
      render(pane(props));
      await turnOn();
      expect(screen.queryByText("Nothing to review.")).toBeNull();
      expect(plane()).toBeNull();
      expect(screen.getByText(leftOut)).toBeTruthy();
      expect(sentence()).toBeNull();
      cleanup();
      // Only the shown tab's figure at zero: the others still name something.
      reply = { ...unmatched, figures: { ...ready.figures, [figure]: 0 } };
      render(pane(props));
      await turnOn();
      expect(screen.getByText("Nothing to review.")).toBeTruthy();
      expect(plane()).toBeTruthy();
      expect(screen.getByText(leftOut)).toBeTruthy();
      expect(sentence()).toBeNull();
      cleanup();
    }
    // Counts that read the store as empty must not speak over the reply either.
    reply = unmatched;
    const { rerender } = render(pane());
    await turnOn();
    rerender(pane({ assetCounts: none }));
    expect(plane()).toBeNull();
  });

  it("adds the uncounted engines after the line, by kind, when the reply names them", async () => {
    const gemini = { engines: ["Gemini CLI"], names: ["brand-voice"] };
    reply = { ...ready, tabs: { ...ready.tabs, skills: { ...ready.tabs.skills, also: gemini } } };
    render(pane());
    await turnOn();
    const { engines, not_shown } = ready.tabs.total;
    const { counted, leftOut } = unusedLine(engines, not_shown, true);
    expect(note()).toBe(`${counted} ${leftOut} ${usageUncountedLoaders(["Gemini CLI"], "Skills")}`);
  });

  it("names the kind on All, so an engine counted for one kind is not called unseen", async () => {
    // Codex is counted for MCP servers and loads skills Hanger does not count there.
    const codex = { engines: ["Codex"], names: ["brand-voice"] };
    reply = { ...ready, tabs: { ...ready.tabs, skills: { ...ready.tabs.skills, also: codex } } };
    render(pane());
    await turnOn();
    expect(note()).toContain("Codex also loads some of these skills. Hanger doesn't count skill calls there.");
    expect(note()).not.toContain("can't see calls there");
  });

  it("draws a kind's note on All and on that kind's tab only", async () => {
    // OpenCode counts skills and subagents, not MCP servers.
    const opencode = { engines: ["OpenCode"], names: ["github"] };
    reply = { ...ready, tabs: { ...ready.tabs, servers: { ...ready.tabs.servers, also: opencode } } };
    const kindNote = usageUncountedLoaders(["OpenCode"], "Tools");
    for (const [over, drawn] of [
      [{}, true],
      [{ selectedCategory: "Tools" as const }, true],
      [{ selectedCategory: "Skills" as const }, false],
    ] as const) {
      render(pane(over));
      await turnOn();
      expect(note()?.includes(kindNote)).toBe(drawn);
      cleanup();
    }
  });

  it("folds what was left out under the counted sentence, closed at first", async () => {
    render(pane());
    await turnOn();
    const toggle = within(screen.getByTestId("unused-note")).getByRole("button");
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    expect(toggle.textContent).toBe("Hanger counted no calls to these from Claude Code or Codex in 30 days.");
    expect(screen.queryByText(/Not shown/)).toBeNull();
    fireEvent.click(toggle);
    expect(screen.getByText(/^Not shown: 41 loaded where Hanger does not count these calls; 2 newer than 30 days\.$/)).toBeTruthy();
  });

  it("draws the counted sentence as a plain line with nothing to fold under it", async () => {
    reply = { ...ready, tabs: { ...ready.tabs, total: { ...ready.tabs.total, not_shown: { uncounted: 0, waiting: 0, newer: 0 } } } };
    render(pane());
    await turnOn();
    const line = screen.getByTestId("unused-note");
    expect(line.querySelector("button")).toBeNull();
    expect(line.textContent).toBe("Hanger counted no calls to these from Claude Code or Codex in 30 days.");
  });

  it("leaves the uncounted engines out with no row under the line", async () => {
    // "These" would have nothing to point at, as the line's own first sentence is dropped then.
    const gemini = { engines: ["Gemini CLI"], names: ["brand-voice"] };
    reply = { ...emptyReady, tabs: { ...emptyReady.tabs, skills: { ...emptyReady.tabs.skills, also: gemini } } };
    render(pane());
    await turnOn();
    expect(screen.getByText("Nothing to review.")).toBeTruthy();
    expect(screen.queryByText(/also loads? some of these/)).toBeNull();
  });

  it("words the uncounted engines' note for one, two and more", () => {
    expect(usageUncountedLoaders(["Gemini CLI"], "Skills")).toBe(
      "Gemini CLI also loads some of these skills. Hanger doesn't count skill calls there."
    );
    expect(usageUncountedLoaders(["Gemini CLI", "Zed"], "Tools")).toBe(
      "Gemini CLI and Zed also load some of these MCP servers. Hanger doesn't count MCP server calls there."
    );
    expect(usageUncountedLoaders(["Gemini CLI", "Zed", "Amp"], "Subagents")).toBe(
      "Gemini CLI and other engines also load some of these subagents. Hanger doesn't count subagent calls there."
    );
  });

  it("draws no line at all with no row under it and nothing left out", async () => {
    reply = emptyReady;
    render(pane());
    await turnOn();
    expect(screen.getByText("Nothing to review.")).toBeTruthy();
    expect(screen.queryByText(/Hanger counted no calls|Not shown/)).toBeNull();
    expect(Array.from(document.querySelectorAll("p"), (p) => p.textContent)).not.toContain("");
  });

  it("is exclusive with a link-state filter, an engine and the review pill", async () => {
    const onFilter = vi.fn();
    const onEngine = vi.fn();
    function Owner() {
      const [filter, setFilter] = useState<StateFilter>("drifted");
      const [engine, setEngine] = useState<string | null>(null);
      return (
        <>
          <button onClick={() => setFilter("drifted")}>pick a filter</button>
          <button onClick={() => setFilter(null)}>clear the filter</button>
          <button onClick={() => setEngine("codex")}>pick an engine</button>
          <button onClick={() => setEngine(null)}>clear the engine</button>
          {pane({
            // A row the filter in force leaves on screen, so its head carries View.
            inventory: drifted,
            stateFilter: filter,
            onStateFilterChange: (next) => {
              onFilter(next);
              setFilter(next);
            },
            selectedEngine: engine,
            onSelectEngine: (next) => {
              onEngine(next);
              setEngine(next);
            },
          })}
        </>
      );
    }
    const drifted = { ...inventory, skills: [{ ...skill("old-linter"), drifted: true }] } as Inventory;
    render(<Owner />);
    await turnOn();
    expect(onFilter).toHaveBeenCalledWith(null);
    expect(onEngine).toHaveBeenCalledWith(null);

    fireEvent.click(screen.getByText("pick a filter"));
    expect(chipClose()).toBeNull();
    // Off, not merely hidden: clearing the filter does not bring it back.
    fireEvent.click(screen.getByText("clear the filter"));
    expect(chipClose()).toBeNull();

    await turnOn();
    fireEvent.click(screen.getByText("pick an engine"));
    expect(chipClose()).toBeNull();
    fireEvent.click(screen.getByText("clear the engine"));
    expect(chipClose()).toBeNull();
  });

  it("is exclusive with the review pill's disagreeing-servers filter", async () => {
    capSlot = document.body.appendChild(document.createElement("div"));
    render(pane({ selectedCategory: "Tools", engines: [], overviewSlots: { cap: capSlot } }));
    const review = () => {
      if (!screen.queryByRole("dialog", { name: "Overview" })) fireEvent.click(screen.getByLabelText("Show overview ⌘E"));
      const card = screen.getByRole("dialog", { name: "Overview" });
      if (!screen.queryByText("Show disagreeing servers")) fireEvent.click(within(card).getByRole("button", { name: /^Needs review/ }));
      return screen.getByText("Show disagreeing servers");
    };
    fireEvent.click(review());
    expect(rows("group-tools")).toEqual([expect.stringContaining("docs-search")]);
    await turnOn();
    // Turning the filter on clears the review filter: the unused server, which agrees, is listed.
    expect(rows("group-tools")).toEqual([expect.stringContaining("ticket-board")]);
    expect(review().getAttribute("aria-pressed")).toBe("false");
    fireEvent.click(review());
    expect(chipClose()).toBeNull();
    expect(rows("group-tools")).toEqual([expect.stringContaining("docs-search")]);
  });

  it("turns itself off when the reply stops being ready", async () => {
    const { rerender } = render(pane());
    await turnOn();
    const before = asked();
    rerender(pane({ loading: false }));
    expect(asked()).toBe(before);
    for (const answer of [{ state: "pending" } as const, new Error("usage_query_failed")]) {
      reply = answer;
      rerender(pane({ inventory: makeInventory() }));
      await waitFor(() => expect(chipClose()).toBeNull());
      expect(rows("group-skills")).toHaveLength(2);
      reply = ready;
      rerender(pane({ inventory: makeInventory() }));
      // A ready reply landing again does not bring the filter back.
      await act(async () => {});
      expect(chipClose()).toBeNull();
      openView();
      await waitFor(() => expect(choice("Unused in 30 days").getAttribute("aria-disabled")).not.toBe("true"));
      expect(chipClose()).toBeNull();
      fireEvent.click(choice("Unused in 30 days"));
      expect(chipClose()).toBeTruthy();
    }
  });

  it("puts View on the first head of every tab, with Rows and Sort only beside MCP rows", () => {
    for (const [category, group] of [["Skills", "group-skills"], ["Rules", "group-rules"], ["Subagents", "group-subagents"]] as const) {
      render(pane({ selectedCategory: category }));
      expect(within(document.getElementById(group)!).getByRole("button", { name: "View" })).toBeTruthy();
      openView();
      expect(screen.getByText("Show")).toBeTruthy();
      expect(screen.queryByText("Rows")).toBeNull();
      expect(screen.queryByText("Sort")).toBeNull();
      cleanup();
    }
    render(pane({ selectedCategory: "Tools" }));
    openView();
    for (const label of ["Rows", "Sort", "Show"]) expect(screen.getByText(label)).toBeTruthy();
    cleanup();
    render(pane());
    expect(screen.getAllByRole("button", { name: "View" })).toHaveLength(1);
    expect(within(document.getElementById("group-skills")!).getByRole("button", { name: "View" })).toBeTruthy();
  });

  const overviewRow = () => screen.queryByRole("button", { name: /^Review unused assets/ });
  const withCapSlot = (): Props => {
    capSlot = document.body.appendChild(document.createElement("div"));
    return { overviewSlots: { cap: capSlot } };
  };

  it("draws the Engines panel row only for a ready reply with a total above 0", async () => {
    const none = { ...ready, paths: [], server_names: [], registrations: [], figures: { total: 0, skills: 0, servers: 0, registrations: 0, subagents: 0 } };
    const silent: (UnusedAssets | Error)[] = [
      { state: "off" },
      { state: "pending" },
      { state: "blocked" },
      { state: "short_history", held_since_ms: null },
      new Error("usage_query_failed"),
      none,
    ];
    const slot = withCapSlot();
    for (const answer of silent) {
      reply = answer;
      render(pane({ ...slot, forceDock: true }));
      expect(screen.getByRole("button", { name: /^Rescan/ })).toBeTruthy();
      await act(async () => {});
      expect(overviewRow()).toBeNull();
      cleanup();
    }
    reply = ready;
    render(pane({ ...slot, forceDock: true }));
    await waitFor(() => expect(overviewRow()?.textContent).toBe("Review unused assets · 15"));
  });

  it("lands on All with the filter on after one press, from a tab, an engine and a link-state filter", async () => {
    const slot = withCapSlot();
    function Owner({ docked }: { docked: boolean }) {
      const [filter, setFilter] = useState<StateFilter>(null);
      const [engine, setEngine] = useState<string | null>(null);
      return (
        <>
          <button onClick={() => (setFilter("drifted"), setEngine("codex"))}>narrow</button>
          <output>{`${filter} ${engine}`}</output>
          {pane({ ...slot, forceDock: docked, stateFilter: filter, onStateFilterChange: setFilter, selectedEngine: engine, onSelectEngine: setEngine })}
        </>
      );
    }
    const tab = (name: RegExp) => screen.getByRole("tab", { name });
    for (const docked of [true, false]) {
      render(<Owner docked={docked} />);
      fireEvent.click(tab(/^Skills/));
      fireEvent.click(screen.getByText("narrow"));
      if (!docked) fireEvent.click(screen.getByLabelText("Show overview ⌘E"));
      await waitFor(() => expect(overviewRow()).toBeTruthy());
      fireEvent.click(overviewRow()!);
      expect(chipClose()).toBeTruthy();
      expect(tab(/^All/).getAttribute("aria-selected")).toBe("true");
      expect(screen.getByRole("status").textContent).toBe("null null");
      expect(rows("group-skills")).toEqual([expect.stringContaining("old-linter")]);
      // The popover stays up, as it does for Needs review; and a second press from another tab leaves the filter on.
      if (!docked) expect(screen.getByRole("dialog", { name: "Overview" })).toBeTruthy();
      fireEvent.click(tab(/^Subagents/));
      // A press outside closes the popover.
      if (!overviewRow()) fireEvent.click(screen.getByLabelText("Show overview ⌘E"));
      fireEvent.click(overviewRow()!);
      expect(chipClose()).toBeTruthy();
      expect(tab(/^All/).getAttribute("aria-selected")).toBe("true");
      cleanup();
    }
  });

  it("hands the tab back to a route that named one, and clears the review pill's filter", async () => {
    const slot = withCapSlot();
    function Route() {
      const [category, setCategory] = useState<Props["selectedCategory"]>("Tools");
      return pane({ ...slot, forceDock: true, engines: [], selectedCategory: category, onCategoryChange: setCategory });
    }
    render(<Route />);
    fireEvent.click(within(screen.getByTestId("overview-dock")).getByRole("button", { name: /^Needs review/ }));
    fireEvent.click(screen.getByText("Show disagreeing servers"));
    await waitFor(() => expect(overviewRow()).toBeTruthy());
    fireEvent.click(overviewRow()!);
    expect(chipClose()).toBeTruthy();
    expect(screen.getByRole("tab", { name: /^All/ }).getAttribute("aria-selected")).toBe("true");
    expect(rows("group-tools")).toEqual([expect.stringContaining("ticket-board")]);
  });

  it("words the line for any mix of the three left-out parts, and for none", () => {
    const lead = "Hanger counted no calls to these from Claude Code in 30 days.";
    const a = "4 loaded where Hanger does not count these calls";
    const c = "5 waiting on 30 days of calls or on session files Hanger can't read";
    const b = "6 newer than 30 days";
    const mixes: [number, number, number, string][] = [
      [0, 0, 0, ""],
      [4, 0, 0, ` Not shown: ${a}.`],
      [0, 5, 0, ` Not shown: ${c}.`],
      [0, 0, 6, ` Not shown: ${b}.`],
      [4, 5, 0, ` Not shown: ${a}; ${c}.`],
      [4, 0, 6, ` Not shown: ${a}; ${b}.`],
      [0, 5, 6, ` Not shown: ${c}; ${b}.`],
      [4, 5, 6, ` Not shown: ${a}; ${c}; ${b}.`],
    ];
    for (const [uncounted, waiting, newer, rest] of mixes) {
      expect(unusedLine(["Claude Code"], { uncounted, waiting, newer }, true)).toEqual({ counted: lead, leftOut: rest.trim() });
      expect(unusedLine(["Claude Code"], { uncounted, waiting, newer }, false)).toEqual({ counted: "", leftOut: rest.trim() });
    }
  });
});

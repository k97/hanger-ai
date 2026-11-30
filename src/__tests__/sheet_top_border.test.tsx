// @vitest-environment happy-dom
/** The sheet's top hairline reads on every panel.
 *
 *  Every sheet panel already carries `border-t border-line` (the existing
 *  window_chrome_sheet tests pin it), so the line was never missing from the
 *  class list. It was invisible on <main>: a border paints over its own
 *  element's background by default, and --line is a translucent stroke, so on
 *  <main>'s --page ground it composited to rgb 49 against the 44 of the band
 *  above it, and the inspector's (transparent ground, so over --sidebar)
 *  to 70 (measured on Karthik's 2026-11-30 screenshot). `bg-clip-padding`
 *  keeps the ground out from under the stroke, which then composites over
 *  the column's --sidebar on every edge and through both 16px corners.
 *
 *  happy-dom lays nothing out and computes no colour, so this pins the class
 *  contract only. The line actually reading, dark and light, is a screenshot
 *  claim (verifying-ui.md). */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup } from "@testing-library/react";
import App from "../App";

let mockPreferences: Record<string, string> = {};

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "get_preference") return mockPreferences[args?.key] ?? null;
    if (cmd === "set_preference") {
      if (args?.key) mockPreferences[args.key] = String(args.value);
      return null;
    }
    if (cmd === "get_linked_directories") return ["/home/user/project"];
    if (cmd === "get_asset_counts") return { total: 0, byCategory: {}, engines: {} };
    if (cmd === "get_inventory")
      return { agents: [], skills: [], tools: [], rules: [], subagents: [], project_scans: [] };
    if (cmd === "get_detected_engines" || cmd === "get_known_engines") return [];
    if (cmd === "get_asset_annotations") return [];
    if (cmd === "get_mcp_processes") return [];
    return null;
  }),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async () => () => {}),
}));

const classes = (el: Element | null) => (el?.className ?? "").toString().split(/\s+/).filter(Boolean);
const main = () => document.querySelector("main")!;
const aside = () => document.querySelector("aside")!;
const sheetOf = (column: Element) => column.querySelector(":scope > [data-testid$='-sheet']");

beforeEach(() => {
  cleanup();
  mockPreferences = {
    onboarding_complete: "true",
    consent_crash: "true",
    consent_usage: "true",
    sidebar_collapsed: "false",
    selected_sidebar_item: "profile",
    inspector_open: "true",
  };
});
afterEach(cleanup);

describe("The sheet's top hairline", () => {
  it("every sheet panel draws border-t in the token its sides use, and a panel with a ground keeps it off the stroke", async () => {
    render(<App />);
    await screen.findByRole("button", { name: /toggle sidebar/i });
    const panels = [
      ["the source list", screen.getByTestId("sidebar")],
      ["<main>'s sheet", sheetOf(main())!],
    ] as const;
    for (const [name, el] of panels) {
      expect(classes(el), `${name} has no top edge`).toContain("border-t");
      expect(classes(el), `${name} draws its edges in another token`).toContain("border-line");
    }
    // <main>'s sheet paints --page; without this the ground sits under the
    // stroke and the translucent --line vanishes against the band.
    expect(classes(sheetOf(main())), "the ground paints under <main>'s border").toContain("bg-clip-padding");
    expect(classes(sheetOf(main()))).not.toContain("border-transparent");
  });

  it("beside <main>, the inspector's sheet draws the same top edge in the same token", async () => {
    // The inspector renders on the review screen without waiting for a scan.
    mockPreferences.selected_sidebar_item = "review";
    render(<App />);
    await screen.findByRole("button", { name: /toggle sidebar/i });
    expect(classes(sheetOf(aside()))).toContain("border-t");
    expect(classes(sheetOf(aside()))).toContain("border-line");
    expect(classes(sheetOf(main()))).toContain("bg-clip-padding");
  });

  it("with the source list closed, <main> still has its top edge and keeps its ground off the stroke", async () => {
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: /toggle sidebar/i }));
    expect(screen.queryByTestId("sidebar")).toBeNull();
    expect(classes(sheetOf(main()))).toContain("border-t");
    expect(classes(sheetOf(main()))).toContain("bg-clip-padding");
  });

  it("expanded, the inspector's sheet leads with its top edge through the rounded corner", async () => {
    // The column renders on the review screen without waiting for a scan.
    mockPreferences.selected_sidebar_item = "review";
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Expand inspector" }));
    expect(classes(main())).toContain("hidden");
    expect(classes(sheetOf(aside()))).toContain("border-t");
    expect(classes(sheetOf(aside()))).toContain("rounded-tl-plane");
    expect(classes(sheetOf(aside()))).toContain("border-line");
  });

  it("no pane paints a full-bleed ground over the curve beside the closed-inspector sheet", async () => {
    mockPreferences.inspector_open = "false";
    mockPreferences.sidebar_collapsed = "true";
    render(<App />);
    await screen.findByRole("button", { name: /toggle sidebar/i });
    const paneRoot = main().querySelector(":scope > div.overflow-x-auto > div > *");
    if (paneRoot) expect(classes(paneRoot)).not.toContain("bg-page");
    expect(classes(sheetOf(main()))).toContain("rounded-tl-plane");
    expect(classes(sheetOf(main()))).toContain("rounded-tr-plane");
    expect(classes(sheetOf(main()))).toContain("bg-clip-padding");
  });
});

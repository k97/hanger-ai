// @vitest-environment happy-dom
/** The content sheet's corners with the source list open and the inspector
 *  open — the state of Karthik's annotated frame of 2026-11-30 (Global, light).
 *
 *  The sheet is the white (--page) surface. The source list is a card on the
 *  shell's material with no ground of its own, so with it open the first
 *  *white* column after it is <main> — and <main> must carry the 16px
 *  top-left corner and the left edge there. It used to leave both to the
 *  source list's own outline, so the white began square.
 *
 *  happy-dom lays nothing out: this pins the class contract only. The curve
 *  itself, in light and dark, is a real-app capture (verifying-ui.md). */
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
const sheets = () => [...document.querySelectorAll("[data-testid='content-sheet'], [data-testid='inspector-sheet']")];
const carrying = (cls: string) => sheets().filter((s) => classes(s).includes(cls));

beforeEach(() => {
  cleanup();
  mockPreferences = {
    onboarding_complete: "true",
    consent_crash: "true",
    consent_usage: "true",
    sidebar_collapsed: "false",
    selected_sidebar_item: "review",
    inspector_open: "true",
  };
});
afterEach(cleanup);

describe("Source list open, inspector open", () => {
  // Karthik, 2026-12-02 ("fix A for the lines"): beside <main> the inspector's sheet leads too, so the two read as matching
  // cards on the seam. Before this, the inspector's top and bottom hairlines began flat just past <main>'s curved corner.
  it("<main>'s sheet and the inspector's sheet both carry the leading corner and the left edge, source list open", async () => {
    render(<App />);
    await screen.findByRole("button", { name: /toggle sidebar/i });
    expect(document.querySelector("[data-testid='sidebar'], [data-testid='review-sidebar']")).not.toBeNull();
    const both = [main().querySelector(":scope > [data-testid='content-sheet']"), aside().querySelector(":scope > [data-testid='inspector-sheet']")];
    for (const c of ["rounded-tl-plane", "rounded-bl-plane", "border-l"]) expect(carrying(c), c).toEqual(both);
  });

  it("the inspector's sheet carries the trailing corner and the right edge at the window", async () => {
    render(<App />);
    await screen.findByRole("button", { name: /toggle sidebar/i });
    for (const c of ["rounded-tr-plane", "border-r"]) {
      expect(classes(aside().querySelector(":scope > [data-testid='inspector-sheet']"))).toContain(c);
    }
  });

  it("expanded, the inspector alone leads and trails, and <main>'s sheet is gone from the count", async () => {
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Expand inspector" }));
    expect(classes(main())).toContain("hidden");
    const own = aside().querySelector(":scope > [data-testid='inspector-sheet']");
    for (const c of ["rounded-tl-plane", "border-l", "rounded-tr-plane", "border-r"]) {
      expect(classes(own), `the inspector's sheet is missing ${c}`).toContain(c);
    }
  });

  it("no pane root or host layer paints a ground over the corners", async () => {
    render(<App />);
    await screen.findByRole("button", { name: /toggle sidebar/i });
    const ground = ["bg-page", "bg-sidebar", "bg-plane"];
    const paneRoot = main().querySelector(":scope > div.overflow-x-auto > div > *");
    const layer = screen.queryByTestId("ask-bar");
    // The layer only: the idle pill inside it is a card of its own, over the list by design.
    for (const el of [paneRoot, layer]) {
      if (!el) continue;
      for (const g of ground) expect(classes(el), `${el.tagName} paints ${g} over the sheet`).not.toContain(g);
    }
  });
});

// The gutter: the sheet floats 8px in from the window's right and bottom
// edges so the shell's ground shows around it, and the two bottom corners
// take the same 16px radius as the top ones. One mechanism — `sheetClass`
// for the corners, the column's transparent border for the inset (an
// absolutely positioned sheet sits inside its column's padding box, so the
// border insets it, the Ask layer and the inspector's resize handle with it).
describe("The gutter", () => {
  const own = (col: Element) => col.querySelector(":scope > [data-testid$='-sheet']");

  it("every sheet closes its bottom edge, and the leading and trailing ones round their bottom corners", async () => {
    render(<App />);
    await screen.findByRole("button", { name: /toggle sidebar/i });
    for (const s of sheets()) {
      for (const c of ["border-b", "border-line"]) expect(classes(s), `a sheet is missing ${c}`).toContain(c);
    }
    // Fix A (Karthik, 2026-12-02): the inspector beside <main> rounds its leading corners too.
    expect(carrying("rounded-bl-plane")).toEqual([own(main()), own(aside())]);
    expect(carrying("rounded-br-plane")).toContain(own(aside()));
  });

  it("with the inspector rendered it ends the window: its column carries the right and bottom gutter and <main>'s only the bottom", async () => {
    render(<App />);
    await screen.findByRole("button", { name: /toggle sidebar/i });
    for (const c of ["border-r-8", "border-b-8", "border-transparent"]) expect(classes(aside())).toContain(c);
    expect(classes(main())).toContain("border-b-8");
    expect(classes(main())).not.toContain("border-r-8");
  });

  it("with the inspector closed, <main> ends the window and carries both", async () => {
    mockPreferences.inspector_open = "false";
    render(<App />);
    await screen.findByRole("button", { name: /toggle sidebar/i });
    expect(document.querySelector("aside")).toBeNull();
    for (const c of ["border-r-8", "border-b-8", "border-transparent"]) expect(classes(main())).toContain(c);
    for (const c of ["rounded-tl-plane", "rounded-bl-plane", "rounded-tr-plane", "rounded-br-plane"]) {
      expect(classes(own(main())), `the sheet is missing ${c}`).toContain(c);
    }
  });

  it("the caps keep the window's edge: the trailing column's cap bleeds back over its gutter", async () => {
    render(<App />);
    await screen.findByRole("button", { name: /toggle sidebar/i });
    expect(classes(aside().querySelector(":scope > div.h-9"))).toContain("-mr-2");
    expect(classes(main().querySelector(":scope > header"))).not.toContain("-mr-2");
    cleanup();
    mockPreferences.inspector_open = "false";
    render(<App />);
    await screen.findByRole("button", { name: /toggle sidebar/i });
    expect(classes(main().querySelector(":scope > header"))).toContain("-mr-2");
  });

  it("expanded over the source list, the inspector's column ends the window with the sheet's four corners", async () => {
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Expand inspector" }));
    for (const c of ["border-r-8", "border-b-8"]) expect(classes(aside())).toContain(c);
    for (const c of ["rounded-tl-plane", "rounded-bl-plane", "rounded-tr-plane", "rounded-br-plane"]) {
      expect(classes(own(aside())), `the sheet is missing ${c}`).toContain(c);
    }
  });
});

// The try (Karthik, 2026-11-30: "lets try the right inspector panel to be
// similar to the leftsidebar panel background"). The inspector paints the
// shell's own ground, the one the rail and the source list paint, instead of
// the sheet's --page; the white sheet is then <main> alone, so it closes its
// right edge with the corners the way it opens its left. One switch:
// INSPECTOR_ON_SHELL in App.tsx.
describe("The inspector on the shell's ground", () => {
  const own = (col: Element) => col.querySelector(":scope > [data-testid$='-sheet']");

  it("the inspector's root paints the same --sidebar the rail column does, and its sheet paints no --page over it", async () => {
    render(<App />);
    await screen.findByRole("button", { name: /toggle sidebar/i });
    expect(classes(document.querySelector("[data-rail-column]"))).toContain("bg-sidebar");
    expect(classes(aside())).toContain("bg-sidebar");
    expect(classes(own(aside()))).not.toContain("bg-page");
    expect(classes(own(main()))).toContain("bg-page");
  });

  it("<main>'s sheet, now the white column's end, takes the trailing corners and edge; the inspector's keeps its outline and the gutter", async () => {
    render(<App />);
    await screen.findByRole("button", { name: /toggle sidebar/i });
    for (const c of ["border-r", "rounded-tr-plane", "rounded-br-plane"]) {
      expect(classes(own(main())), `<main>'s sheet is missing ${c}`).toContain(c);
      expect(classes(own(aside())), `the inspector's sheet is missing ${c}`).toContain(c);
    }
    // The gutter belongs to the column that ends the window, not to <main>.
    expect(classes(main())).not.toContain("border-r-8");
    expect(classes(aside())).toContain("border-r-8");
    expect(classes(main().querySelector(":scope > header"))).not.toContain("-mr-2");
  });

  it("no inspector body paints --page over its ground", async () => {
    render(<App />);
    await screen.findByRole("button", { name: /toggle sidebar/i });
    const body = aside().querySelector(":scope > div.flex-1");
    expect(body, "the inspector rendered no body").not.toBeNull();
    for (const el of [body, body!.firstElementChild]) expect(classes(el)).not.toContain("bg-page");
  });
});

// @vitest-environment happy-dom
/** The inspector's cards on the shell's ground (Karthik, 2026-11-30: "lets make
 *  these bg rows and row groups slightly transparent, similar to the sidebar,
 *  or even more ligher").
 *
 *  Since INSPECTOR_ON_SHELL the inspector paints --sidebar, a translucent tint
 *  over the window's vibrancy, and its cards still painted an opaque --page or
 *  --plane. One scope now lights them: the inspector's <aside> carries
 *  `inspector-on-shell`, which points shadcn's `--card` (= --page everywhere
 *  else) at the translucent `--card-shell`, and every card root takes `bg-card`.
 *
 *  happy-dom lays nothing out and blends nothing: this is a class-and-token
 *  contract, plus the contrast arithmetic the tokens must keep. How the card
 *  reads over the shell, in light and dark, over several backdrops, is a
 *  capture of the real app (verifying-ui.md). */
import { describe, it, expect, afterEach, vi } from "vitest";
import { render, screen, cleanup, fireEvent } from "@testing-library/react";
import fs from "fs";
import path from "path";
import AssetDetail from "../components/AssetDetail";
import McpServerDetail, { type McpServerView } from "../components/McpServerDetail";
import ReviewInspector from "../components/ReviewInspector";
import type { ReviewIssue } from "../utils/reviewIssues";

vi.mock("@tauri-apps/plugin-opener", () => ({
  openUrl: vi.fn(async () => {}),
  openPath: vi.fn(async () => {}),
  revealItemInDir: vi.fn(async () => {}),
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn().mockResolvedValue(null) }));

afterEach(cleanup);

const src = (rel: string) => fs.readFileSync(path.resolve(__dirname, "..", rel), "utf-8");
const tokens = src("styles/tokens.css");
const tokenBlocks = { light: tokens.split(/^\.dark\b/m)[0], dark: tokens.split(/^\.dark\b/m)[1] };

/** A class token that paints a fill on its own, not behind a `hover:`/`focus:` variant. */
const BARE_FILL = /(?<![:\w-])bg-(page|plane|plane-2)(?![\w/-])/;
const tokensOf = (el: Element) => el.className.toString().split(/\s+/).filter(Boolean);

describe("the scope: --card follows the shell only inside the inspector", () => {
  it("the inspector's aside carries the scope, gated on INSPECTOR_ON_SHELL", () => {
    const app = src("App.tsx");
    const aside = app.slice(app.indexOf("<aside\n          ref={asideRef}"));
    const className = aside.slice(0, aside.indexOf("</aside>")).match(/className=\{`([^`]*)`\}/)?.[1] ?? "";
    expect(className).toContain('${INSPECTOR_ON_SHELL ? "inspector-on-shell" : ""}');
  });

  it("index.css points --card at the translucent token under that scope and nowhere else", () => {
    const css = src("styles/index.css");
    expect(css).toMatch(/\.inspector-on-shell\s*\{[^}]*--card:\s*var\(--card-shell\)/);
    // The default stays the page, so every card outside the inspector is unchanged.
    expect(tokenBlocks.light).toMatch(/--card:\s*var\(--page\)/);
    expect(css).not.toMatch(/--card:\s*var\(--page\)/);
  });

  it("--card-shell is translucent in both themes", () => {
    for (const [theme, block] of Object.entries(tokenBlocks)) {
      const m = block.match(/--card-shell:\s*rgba\((\d+),\s*(\d+),\s*(\d+),\s*([\d.]+)\)/);
      expect(m, `${theme} defines no --card-shell rgba`).not.toBeNull();
      const alpha = Number(m![4]);
      expect(alpha, `${theme} --card-shell is opaque or invisible`).toBeGreaterThan(0);
      expect(alpha, `${theme} --card-shell is opaque`).toBeLessThan(1);
    }
  });
});

describe("contrast: ink on the translucent card, over any backdrop", () => {
  const lin = (c: number) => ((c /= 255) <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
  const lum = (r: number, g: number, b: number) => 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
  const ratio = (a: number[], b: number[]) => {
    const [hi, lo] = [lum(a[0], a[1], a[2]), lum(b[0], b[1], b[2])].sort((x, y) => y - x);
    return (hi + 0.05) / (lo + 0.05);
  };
  const hex = (block: string, name: string) => {
    const h = block.match(new RegExp(`--${name}:\\s*#([0-9a-f]{6})`, "i"))![1];
    return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16));
  };
  const rgba = (block: string, name: string) => {
    const m = block.match(new RegExp(`--${name}:\\s*rgba\\((\\d+),\\s*(\\d+),\\s*(\\d+),\\s*([\\d.]+)\\)`))!;
    return { rgb: [+m[1], +m[2], +m[3]], a: +m[4] };
  };
  const over = (fg: { rgb: number[]; a: number }, bg: number[]) => fg.rgb.map((c, i) => fg.a * c + (1 - fg.a) * bg[i]);

  // 4.5:1 is the floor the palette already holds for --ink-3 (tokens.css: "darkened
  // to clear 4.5:1"). Opaque, --ink-3 on --page is 6.0 light / 5.5 dark; any
  // translucency costs some of that in dark, where the card lifts toward the shell.
  for (const theme of ["light", "dark"] as const) {
    for (const ink of ["ink-1", "ink-2", "ink-3"]) {
      it(`${theme}: --${ink} holds 4.5:1 on the card over a black, grey or white backdrop`, () => {
        const block = tokenBlocks[theme];
        const shell = rgba(block, "sidebar");
        const card = rgba(block, "card-shell");
        for (const backdrop of [0, 64, 128, 192, 255]) {
          const ground = over(shell, [backdrop, backdrop, backdrop]);
          const fill = over(card, ground);
          expect(ratio(hex(block, ink), fill), `${theme} ${ink} over backdrop ${backdrop}`).toBeGreaterThanOrEqual(4.5);
        }
      });
    }
  }
});

describe("rendered inspector panels: every card root takes the shared fill", () => {
  const fills = (root: HTMLElement) =>
    [...root.querySelectorAll("*")].filter((el) => tokensOf(el).includes("bg-card") || BARE_FILL.test(el.className.toString()));

  it("AssetDetail's Details tab: the Identity card, and the origin sub-rows inside it", () => {
    const { container } = render(
      <AssetDetail
        asset={{
          category: "Skills",
          name: "delivered-skill",
          path: "/home/.claude/plugins/cache/mkt-a/tool-x/1.0.0/skills/delivered-skill",
          origin: {
            label: "owner/market-repo",
            url: "https://github.com/owner/market-repo",
            kind: "delivered" as const,
            commit: "b0b9f02b0581696da41e20d6c536ec639b44080f",
            delivered_by: "tool-x",
            installed_at_ms: 1784500208089,
          },
        }}
        inventory={null}
        tab="details"
        onTabChange={() => {}}
      />
    );
    fireEvent.click(screen.getByTestId("origin-disclosure"));
    const found = fills(container);
    expect(found.some((el) => el.getAttribute("data-testid") === "origin-sub-row")).toBe(true);
    expect(found.filter((el) => el.className.toString().includes("border-line")).length).toBeGreaterThanOrEqual(1);
    for (const el of found) {
      expect(tokensOf(el), `${el.outerHTML.slice(0, 80)} paints an opaque plane fill`).toContain("bg-card");
      expect(tokensOf(el)).not.toEqual(expect.arrayContaining(["bg-page"]));
      expect(tokensOf(el)).not.toEqual(expect.arrayContaining(["bg-plane"]));
    }
  });

  it("McpServerDetail's Details tab: its ListCards", () => {
    const server: McpServerView = {
      name: "spades-audio",
      command: "node",
      transport: "stdio",
      registrations: [
        { key: "cc-user", host: "Claude Code", tier: "user", configPath: "~/.claude.json", command: "node", launchDisplay: "node" },
      ],
      envKeys: [],
    };
    const { container } = render(<McpServerDetail server={server} onOpenConfig={() => {}} tab="details" onTabChange={() => {}} />);
    const found = fills(container);
    expect(found.length).toBeGreaterThanOrEqual(1);
    for (const el of found) {
      expect(tokensOf(el), `${el.outerHTML.slice(0, 80)} paints an opaque plane fill`).toContain("bg-card");
    }
  });

  it("ReviewInspector: the path chip, the evidence grid, the siblings box and the facts list", () => {
    const issue: ReviewIssue = {
      id: "Skills:broken:/p/x",
      name: "x",
      category: "Skills",
      kind: "broken",
      problem: "Points at nothing",
      path: "/p/x",
      sourcePath: "/s/x",
      whereLabel: "Global",
      whereKeys: ["global"],
      crossRepo: false,
      siblings: ["/p/y"],
    };
    const { container } = render(<ReviewInspector issue={issue} position={1} outOf={1} onSkip={() => {}} />);
    const found = fills(container);
    // The path chip, the evidence grid, the siblings box and the facts list.
    expect(found.length).toBe(4);
    for (const el of found) {
      expect(tokensOf(el), `${el.outerHTML.slice(0, 80)} paints an opaque plane fill`).toContain("bg-card");
    }
    // The grid used to paint its dividers with a --line ground showing through
    // 1px gaps; a translucent child would let that tint the whole card.
    const grid = found.find((el) => el.className.toString().includes("overflow-hidden"))!;
    expect(tokensOf(grid)).not.toContain("gap-px");
    expect(tokensOf(grid)).not.toContain("bg-line");
    expect(tokensOf(grid)).toEqual(expect.arrayContaining(["border", "border-line", "[&>*+*]:border-t"]));
  });
});

describe("source: no inspector component paints a bare opaque plane fill, except the listed ones", () => {
  // Every file the inspector's body is built from. DiffChooser is left out on
  // purpose: it is a full-panel overlay, which has to stay opaque.
  const FILES = [
    "AssetDetail", "McpServerDetail", "ReviewInspector", "LinkPanel", "Flyout", "GhSkillPreview",
    "KeptSkillDetail", "ListCard", "ReachCard", "ProposalBand", "EngineReachTiles", "OriginValue",
  ];
  // Fills that are not cards: a control, a chip, a state-bearing tile, a code well.
  const ALLOWED: { file: string; text: string; reason: string }[] = [
    { file: "LinkPanel", text: "rounded-inner border border-line-2 bg-page text-ink-1 text-small font-mono", reason: "a select control, not a card" },
    { file: "LinkPanel", text: 'return "bg-plane-2 text-ink-3"', reason: "a status chip" },
    { file: "Flyout", text: "rounded-pill bg-plane-2", reason: "a mono badge" },
    { file: "Flyout", text: "text-ink-3 bg-plane-2 px-2 py-0.5 rounded-pill", reason: "a scope pill" },
    { file: "ReachCard", text: "${plateBase} bg-plane hover:bg-plane-2", reason: "a reach plate: its fill is what tells reached from unreached" },
    { file: "ProposalBand", text: "break-all bg-plane rounded-inner px-2 py-1.5", reason: "a code well inside a card; the Ask bar shows the same band on an opaque ground" },
  ];

  for (const file of FILES) {
    it(`${file}.tsx`, () => {
      const lines = src(`components/${file}.tsx`).split("\n");
      const hits = lines
        .map((text, i) => ({ text, n: i + 1 }))
        .filter(({ text }) => !/^\s*(\/\/|\*|\/\*|\{\/\*)/.test(text) && BARE_FILL.test(text));
      for (const { text, n } of hits) {
        const ok = ALLOWED.some((a) => a.file === file && text.includes(a.text));
        expect(ok, `${file}.tsx:${n} paints an opaque plane fill: ${text.trim().slice(0, 100)}`).toBe(true);
      }
    });
  }

  it("every allowlist entry still matches a line", () => {
    for (const a of ALLOWED) {
      expect(src(`components/${a.file}.tsx`), `${a.file}: ${a.text} (${a.reason})`).toContain(a.text);
    }
  });
});

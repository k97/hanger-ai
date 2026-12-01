// @vitest-environment happy-dom
import { createRef } from "react";
import * as fs from "fs";
import * as path from "path";
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { AskBarView, type AskBarViewProps } from "./AskBarView";
import type { Turn } from "../hooks/useAgentRun";
import type { AgentSetup } from "../types/agent";

// The Ask bar as a material (Apple's Materials and depth guidance, the apple-design skill, section 12 and 14). Class and token contracts only: happy-dom renders no blur, no blend and no curve, so
// that the bar reads as glass over busy content, that the card materialises rather than fades and that the thick surfaces
// read thicker than the pill need a light and a dark capture of the real bar over the list behind it.

afterEach(cleanup);

const ONE: AgentSetup = {
  providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, { provider: "openai", state: "none", model: null }, { provider: "gemini", state: "none", model: null }],
  selected: "anthropic",
  auto: false,
  busy: false,
};
const answered: Turn = {
  key: "turn-1",
  question: "q",
  provider: "anthropic",
  run: { phase: "finished", outcome: { kind: "answered" }, turns: 1, tokens: 10, toolCalls: [], filedProposalIds: [], answer: { blocks: [{ kind: "text", text: "a" }], shortened: false } },
};
const SUGGESTIONS = [{ id: "broken", text: "What's broken?" }];

function draw(over: Partial<AskBarViewProps> = {}) {
  const p: AskBarViewProps = {
    open: true, expanded: false, subjectName: "my machine", setup: ONE, setupFailed: false, turns: [], startError: null, question: "",
    suggestions: SUGGESTIONS, allSuggestions: SUGGESTIONS, threads: [{ threadId: "t1", title: "Earlier", startedMs: 0 }], now: 0, fieldRef: createRef<HTMLTextAreaElement>(),
    resolveAsset: () => null, resolveEngine: () => null, pending: null, onDecide: vi.fn(), isBusy: () => false, onOpenSettings: vi.fn(),
    onOpen: vi.fn(), onQuestion: vi.fn(), onSend: vi.fn(), onStop: vi.fn(), onNewChat: vi.fn(), onToggleExpand: vi.fn(), onOpenThread: vi.fn(),
    onPick: vi.fn(), onRetry: vi.fn(), onCheckAgain: vi.fn(), ...over,
  };
  return render(<AskBarView {...p} />);
}
const tokens = (el: Element) => el.className.toString().split(/\s+/).filter(Boolean);
const surface = () => screen.getByTestId("ask-surface");
const field = () => screen.getByRole("textbox", { name: "Ask about your setup" });
const group = () => field().closest('[role="group"]') as HTMLElement;
const header = () => screen.getByRole("button", { name: "New chat" }).closest("div.h-10") as HTMLElement;

describe("the bar's surfaces: thin glass for the pill, thick glass for what is larger", () => {
  it("makes the idle pill thin glass", () => {
    draw({ open: false });
    expect(tokens(surface())).toContain("ask-glass");
    expect(tokens(surface())).not.toContain("ask-glass-thick");
  });

  it("makes the focused bar and the open card thick glass", () => {
    for (const over of [{}, { turns: [answered] }]) {
      draw(over);
      expect(tokens(surface())).toContain("ask-glass");
      expect(tokens(surface())).toContain("ask-glass-thick");
      cleanup();
    }
  });

  it("makes full screen's composer group and header thick glass", () => {
    draw({ turns: [answered], expanded: true });
    for (const el of [group(), header()]) {
      expect(tokens(el)).toContain("ask-glass");
      expect(tokens(el)).toContain("ask-glass-thick");
    }
  });

  // The depth is a 32px bottom shade, and the full-screen header is 40px tall:
  // it read as a gradient that stepped to the page colour in one row (n02,
  // n12, 2026-12-01). The header keeps the thick blur and drops the shade; its
  // bottom edge is the scrolled hairline. Inline, so no utility order can lose.
  it("gives full screen's header no bottom shade, while the composer group keeps it", () => {
    draw({ turns: [answered], expanded: true });
    expect(header().style.getPropertyValue("--glass-depth")).toBe("transparent");
    expect(group().style.getPropertyValue("--glass-depth")).toBe("");
  });

  // The dark header was a flat bar at 13-14 against a page at 20 with no bottom line (d01, 2026-12-01): the dark
  // --glass-fill is darker than --page, and the hairline was transparent until the list scrolled. In full screen the
  // header takes the page-toned fill (token maths below) and a permanent hairline. Class contract only: happy-dom
  // paints nothing, so the look needs a real frame.
  it("gives full screen's header the page-toned fill and a permanent hairline, and leaves the card's header as it was", () => {
    draw({ turns: [answered], expanded: true });
    expect(header().style.getPropertyValue("--glass-fill")).toBe("var(--glass-fill-bar)");
    expect(tokens(header())).toContain("border-line");
    expect(tokens(header())).not.toContain("border-transparent");
    cleanup();
    draw({ turns: [answered] });
    expect(header().style.getPropertyValue("--glass-fill")).toBe("");
    expect(tokens(header())).toContain("border-transparent");
  });

  it("does not stack glass on glass: the composer group inside the card is a plain plane step", () => {
    draw({ turns: [answered] });
    expect(tokens(group())).toContain("bg-plane");
    expect(tokens(group())).not.toContain("ask-glass");
    expect(tokens(group())).not.toContain("ask-glass-thick");
  });

  it("puts the field under glass in every state, so the vibrancy rule reaches the placeholder", () => {
    for (const over of [{ open: false }, {}, { turns: [answered] }, { turns: [answered], expanded: true }]) {
      draw(over);
      expect(field().closest(".ask-glass"), JSON.stringify(over)).not.toBeNull();
      expect(tokens(field())).toContain("placeholder:text-ink-3");
      cleanup();
    }
  });
});

describe("the card materialises", () => {
  it("runs the materialize animation on the surface when the card opens, and not on the idle pill or in full screen", () => {
    draw({ open: false });
    expect(tokens(surface())).not.toContain("animate-materialize");
    cleanup();
    draw();
    expect(tokens(surface())).toContain("animate-materialize");
    cleanup();
    draw({ turns: [answered], expanded: true });
    expect(tokens(surface())).not.toContain("animate-materialize");
  });

  it("does not also run the rise on the card's content, so one motion plays", () => {
    draw();
    expect(tokens(screen.getByTestId("ask-card"))).not.toContain("animate-rise");
  });
});

describe("the material's stylesheet contract", () => {
  const read = (rel: string) => fs.readFileSync(path.resolve(__dirname, rel), "utf8");
  const index = read("../styles/index.css");
  const tokensCss = read("../styles/tokens.css");
  const [light, dark] = tokensCss.split(/^\.dark \{/m);
  const utility = (name: string) => {
    const start = index.indexOf(`@utility ${name} {`);
    return start < 0 ? "" : index.slice(start, index.indexOf("\n}\n", start) + 3);
  };
  const glass = utility("ask-glass");
  const thick = utility("ask-glass-thick");

  const rgba = (src: string, name: string) => {
    const m = new RegExp(`--${name}:\\s*rgba\\((\\d+),\\s*(\\d+),\\s*(\\d+),\\s*([\\d.]+)\\)`).exec(src);
    expect(m, `--${name}`).not.toBeNull();
    return { rgb: [Number(m![1]), Number(m![2]), Number(m![3])], alpha: Number(m![4]) };
  };
  const hex = (src: string, name: string) => {
    const m = new RegExp(`--${name}:\\s*#([0-9a-f]{6})`, "i").exec(src);
    expect(m, `--${name}`).not.toBeNull();
    return [0, 2, 4].map((i) => parseInt(m![1].slice(i, i + 2), 16));
  };
  const lin = (c: number) => (c / 255 <= 0.04045 ? c / 255 / 12.92 : ((c / 255 + 0.055) / 1.055) ** 2.4);
  const lum = ([r, g, b]: number[]) => 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
  const ratio = (a: number[], b: number[]) => (Math.max(lum(a), lum(b)) + 0.05) / (Math.min(lum(a), lum(b)) + 0.05);
  const BACKDROPS: Array<[string, number[]]> = [["white", [255, 255, 255]], ["mid-grey", [128, 128, 128]], ["black", [0, 0, 0]]];
  const over = (fill: { rgb: number[]; alpha: number }, back: number[]) => fill.rgb.map((p, i) => fill.alpha * p + (1 - fill.alpha) * back[i]);

  it("defines both utilities, and the fill and the edge in both themes with no raw colour in the stylesheet block", () => {
    expect(glass).not.toBe("");
    expect(thick).not.toBe("");
    expect(glass).toMatch(/background-color:\s*var\(--glass-fill\)/);
    expect(glass).toMatch(/linear-gradient\(to bottom,\s*var\(--glass-edge\)\s*1px,\s*transparent\s*3px\)/);
    for (const block of [glass, thick]) expect(block).not.toMatch(/#[0-9a-f]{3,8}\b|rgba?\(/i);
    for (const src of [light, dark]) {
      expect(src).toMatch(/--glass-fill:/);
      expect(src).toMatch(/--glass-edge:/);
    }
  });

  it("blurs and saturates the backdrop from tokens: the pill thin, the thick surfaces stronger, and no longer the overview card's frost", () => {
    expect(glass).toMatch(/backdrop-filter:\s*blur\(var\(--glass-blur,\s*var\(--glass-blur-thin\)\)\)\s*saturate\(var\(--glass-saturate\)\)/);
    expect(glass).not.toContain("--frost-blur");
    expect(thick).toMatch(/--glass-blur:\s*var\(--glass-blur-thick\)/);
    const px = (name: string) => Number(new RegExp(`--${name}:\\s*(\\d+)px`).exec(light)?.[1]);
    expect(px("glass-blur-thin")).toBeGreaterThanOrEqual(20);
    expect(px("glass-blur-thin")).not.toBe(px("frost-blur"));
    expect(px("glass-blur-thick")).toBeGreaterThan(px("glass-blur-thin"));
    expect(Number(/--glass-saturate:\s*([\d.]+)/.exec(light)?.[1])).toBeGreaterThanOrEqual(1.8);
  });

  // The header sits over the sheet's page ground; its fill, composited over --page, must give --page back (within one
  // level of rounding) so the bar has no luminance step against the page under it, in either theme.
  it("makes the header fill read as the page: composited over --page it lands within one level of --page, in both themes", () => {
    for (const src of [light, dark]) {
      const page = hex(src, "page");
      const out = over(rgba(src, "glass-fill-bar"), page);
      out.forEach((c, i) => expect(Math.abs(c - page[i])).toBeLessThanOrEqual(1));
    }
  });

  it("lays the fill clearly below the earlier pass's 88%, in both themes", () => {
    for (const src of [light, dark]) expect(rgba(src, "glass-fill").alpha).toBeLessThanOrEqual(0.8);
  });

  it("thickens with a deeper separation drawn as a background layer, not a shadow", () => {
    expect(glass).toMatch(/linear-gradient\(to top,\s*var\(--glass-depth,\s*transparent\)/);
    expect(thick).toMatch(/--glass-depth:\s*var\(--glass-depth-thick\)/);
    for (const src of [light, dark]) expect(src).toMatch(/--glass-depth-thick:/);
    expect(`${glass}${thick}`).not.toMatch(/box-shadow|drop-shadow/);
  });

  it("goes near-opaque with no blur under prefers-reduced-transparency, and solid with a defined outline under prefers-contrast", () => {
    const reduced = /@media \(prefers-reduced-transparency: reduce\)\s*\{([^}]*)\}/.exec(glass)?.[1] ?? "";
    expect(reduced).toMatch(/background-color:\s*var\(--page\)/);
    expect(reduced).toMatch(/backdrop-filter:\s*none/);
    const more = /@media \(prefers-contrast: more\)\s*\{([^}]*)\}/.exec(glass)?.[1] ?? "";
    expect(more).toMatch(/background-color:\s*var\(--page\)/);
    expect(more).toMatch(/backdrop-filter:\s*none/);
    expect(more).toMatch(/outline:\s*1px solid var\(--ink-2\)/);
  });

  it("materialises from a real scale and a fill that arrives, with the full backdrop blur held from the first frame, on the press beat and the shared spring", () => {
    const util = utility("animate-materialize");
    expect(util).toMatch(/animation:\s*hanger-materialize var\(--dur-press\) var\(--spring\)/);
    const frames = /@keyframes hanger-materialize\s*\{([\s\S]*?)\n\}\n/.exec(index)?.[1] ?? "";
    expect(frames).toMatch(/transform:\s*scale\((0?\.\d+)\)/);
    expect(Number(/transform:\s*scale\((0?\.\d+)\)/.exec(frames)?.[1])).toBeGreaterThan(0.9);
    // The first frame is the fourth capture pass's defect: a card at 60% element opacity with no blur let the list's sharp text
    // through the chat. Element opacity would do it even with the blur held (the group is mixed with the unblurred backdrop),
    // so the fill's own alpha arrives instead, over a backdrop blurred from the first frame.
    expect(frames).not.toMatch(/(^|[\s;{])opacity:/);
    expect(frames).not.toMatch(/blur\(0/);
    expect(frames).not.toMatch(/backdrop-filter/);
    expect(frames).toMatch(/background-color:\s*transparent/);
    const props = Array.from(frames.matchAll(/^\s*([a-z-]+):/gm)).map((m) => m[1]);
    expect(props.length).toBeGreaterThan(0);
    // transform is the compositor's; background-color is the one paint property: the fill arriving is the animation.
    for (const p of props) expect(["transform", "background-color"], p).toContain(p);
  });

  it("is killed by the repo's global reduced-motion rule, which removes every animation and transition", () => {
    const rule = /@media \(prefers-reduced-motion: reduce\)\s*\{([^}]*\{[^}]*\})\s*\}/.exec(index)?.[1] ?? "";
    expect(rule).toMatch(/transition:\s*none !important/);
    expect(rule).toMatch(/animation:\s*none !important/);
  });

  it("holds 4.5:1 for ink-1, ink-2 and the placeholder over the glass on white, mid-grey and black backdrops, in both themes", () => {
    // The placeholder is `placeholder:text-ink-3`, and the glass re-points that token one step up (vibrancy: flat grey is
    // not enough over a material), so what the field's placeholder paints is whatever --color-ink-3 resolves to under it.
    expect(glass).toMatch(/--color-ink-3:\s*var\(--ink-2\)/);
    for (const [theme, src] of [["light", light], ["dark", dark]] as const) {
      const fill = rgba(src, "glass-fill");
      const inks: Record<string, number[]> = { "ink-1": hex(src, "ink-1"), "ink-2": hex(src, "ink-2"), placeholder: hex(src, "ink-2") };
      for (const [name, back] of BACKDROPS) {
        for (const [ink, rgb] of Object.entries(inks)) expect(ratio(rgb, over(fill, back)), `${theme} ${ink} over ${name}`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it("would fail that check for the unmoved ink-3 placeholder, so the re-point is what holds it", () => {
    for (const src of [light, dark]) {
      const fill = rgba(src, "glass-fill");
      const worst = Math.min(...BACKDROPS.map(([, back]) => ratio(hex(src, "ink-3"), over(fill, back))));
      expect(worst).toBeLessThan(4.5);
    }
  });
  // Edge lighting (fourth capture pass: over this app's flat backgrounds the blur has nothing to show, so the bar read as a
  // frosted panel). Real glass reads through its edges: a specular rim brighter at the top and fading down the sides, a faint
  // glow just inside the edge and a diagonal sheen, all drawn as background layers under the text.
  describe("edge lighting", () => {
    const layers = ["glass-edge", "glass-edge-side", "glass-glow", "glass-sheen"];

    it("draws the rim, the inner glow and the sheen as background layers from tokens, the specular top edge still first", () => {
      expect(glass).toMatch(/background-image:\s*linear-gradient\(to bottom,\s*var\(--glass-edge\)\s*1px,\s*transparent\s*3px\)/);
      for (const name of layers) expect(glass, name).toContain(`var(--${name})`);
      expect(glass).toMatch(/linear-gradient\(135deg,\s*var\(--glass-sheen\)/);
      expect(glass).toMatch(/linear-gradient\(to bottom,\s*var\(--glass-edge-side\),\s*transparent\s*\d+%\)/);
      for (const block of [glass, thick]) expect(block).not.toMatch(/#[0-9a-f]{3,8}\b|rgba?\(|box-shadow|drop-shadow/i);
    });

    it("defines all four lighting tokens in both themes, the top edge brightest, then the side rim, then the glow and the sheen", () => {
      for (const src of [light, dark]) {
        const a = Object.fromEntries(layers.map((n) => [n, rgba(src, n).alpha]));
        expect(a["glass-edge"]).toBeGreaterThan(a["glass-edge-side"]);
        expect(a["glass-edge-side"]).toBeGreaterThan(a["glass-glow"]);
        expect(a["glass-glow"]).toBeGreaterThan(a["glass-sheen"]);
      }
    });

    it("keeps the inner glow a few pixels deep, so it stays out of the text's inset (the pill's is 16px, the card's 12px)", () => {
      const depths = Array.from(glass.matchAll(/var\(--glass-glow\),\s*transparent\s*(\d+)px\)/g)).map((m) => Number(m[1]));
      expect(depths.length).toBeGreaterThanOrEqual(3);
      for (const d of depths) expect(d).toBeLessThanOrEqual(6);
    });

    it("drops every lighting layer under reduced transparency and more contrast, where the surface is the plain page", () => {
      for (const q of ["prefers-reduced-transparency: reduce", "prefers-contrast: more"]) {
        const body = new RegExp(`@media \\(${q}\\)\\s*\\{([^}]*)\\}`).exec(glass)?.[1] ?? "";
        expect(body, q).toMatch(/background-image:\s*none/);
      }
    });

    // The sheen is the only lighting layer that sits under text, so its alpha is in the contrast budget. Light's is white on a
    // light fill (it can only raise the contrast of dark ink); dark's is white on a near-black fill over a white backdrop, where
    // the previous pass left 4.67:1, so what it may add is small.
    const withSheen = (src: string, back: number[], sheenAlpha?: number) => {
      const fill = over(rgba(src, "glass-fill"), back);
      const sheen = rgba(src, "glass-sheen");
      return over({ rgb: sheen.rgb, alpha: sheenAlpha ?? sheen.alpha }, fill);
    };

    it("holds 4.5:1 for ink-1, ink-2 and the placeholder with the sheen composited over the fill, on white, mid-grey and black backdrops", () => {
      for (const [theme, src] of [["light", light], ["dark", dark]] as const) {
        const inks: Record<string, number[]> = { "ink-1": hex(src, "ink-1"), "ink-2": hex(src, "ink-2"), placeholder: hex(src, "ink-2") };
        for (const [name, back] of BACKDROPS) {
          for (const [ink, rgb] of Object.entries(inks)) expect(ratio(rgb, withSheen(src, back)), `${theme} ${ink} under the sheen over ${name}`).toBeGreaterThanOrEqual(4.5);
        }
      }
    });

    it("would fail that check for a dark sheen four times as strong, so the budget is what holds it", () => {
      const white = BACKDROPS[0][1];
      const strong = rgba(dark, "glass-sheen").alpha * 4;
      expect(ratio(hex(dark, "ink-2"), withSheen(dark, white, strong))).toBeLessThan(4.5);
    });
  });
});

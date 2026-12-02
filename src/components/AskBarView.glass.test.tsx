// @vitest-environment happy-dom
import { createRef } from "react";
import * as fs from "fs";
import * as path from "path";
import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { AskBarView, type AskBarViewProps } from "./AskBarView";
import type { Turn } from "../hooks/useAgentRun";
import type { AgentSetup } from "../types/agent";

// The Ask bar's glass and its radii, as class contracts. happy-dom lays out nothing and renders no blur, blend or
// curve: that the bar reads as glass over busy content, that the top edge is brighter, and that the corners nest are
// NOT proven here. They need a light and a dark capture of the real bar over the list behind it.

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
const group = () => (screen.getByRole("textbox", { name: "Ask about your setup, or ask Hanger to change it" }).closest('[role="group"]') as HTMLElement);
const header = () => screen.getByRole("button", { name: "New chat" }).closest("div.h-10") as HTMLElement;

const STATES: Array<[string, Partial<AskBarViewProps>]> = [
  ["idle pill", { open: false }],
  ["focused, no thread", {}],
  ["card with a thread", { turns: [answered] }],
  ["full screen", { turns: [answered], expanded: true }],
];

describe("AskBarView, the shared glass", () => {
  it("floats the idle pill, the focused bar and the card on ask-glass, and not on a solid page fill", () => {
    for (const over of [{ open: false }, {}, { turns: [answered] }]) {
      draw(over);
      expect(tokens(surface())).toContain("ask-glass");
      expect(tokens(surface())).not.toContain("bg-page");
      cleanup();
    }
  });

  // Karthik's page feedback, 2026-12-02: "remove the glass effect on expanded view". Full screen is a plain surface on the
  // sheet's page ground; the floating card and the pill keep the material. Class contract only: happy-dom renders no blur.
  it("draws no glass anywhere in full screen: the header and the composer group are plain page-ground surfaces", () => {
    draw({ turns: [answered], expanded: true });
    expect(surface().querySelectorAll(".ask-glass, .ask-glass-thick, .animate-materialize")).toHaveLength(0);
    for (const el of [header(), group()]) {
      expect(tokens(el)).toContain("bg-page");
      expect(tokens(el)).toContain("border-line");
    }
    expect(tokens(group())).not.toContain("bg-plane");
  });

  it("does not stack glass on glass: the composer group inside the floating card is a plain plane step", () => {
    draw({ turns: [answered] });
    expect(tokens(group())).not.toContain("ask-glass");
    expect(tokens(group())).toContain("bg-plane");
    expect(tokens(header())).not.toContain("ask-glass");
  });

  it("keeps message text off the glass: inside the card nothing carries it, floating or full screen", () => {
    for (const over of [{ turns: [answered] }, { turns: [answered], expanded: true }]) {
      draw(over);
      expect(Array.from(screen.getByTestId("ask-card").querySelectorAll(".ask-glass"))).toEqual([]);
      cleanup();
    }
  });
});

describe("AskBarView, one radius family", () => {
  // The family: the plane for the outermost surface, the pill for what is small enough to be one, and each nested
  // surface takes its container's radius minus the padding between them.
  const BANNED = ["rounded-inner", "rounded-control"];
  // A bare element (no border, no fill) has no visible corner, only its focus outline's: the suggestion chips and the
  // provider control are ruled bare and pinned to rounded-control by AskBarView.composer.test.tsx. The mini button tier
  // is ruled to rounded-control (miniButton.ts, Karthik 2026-08-23).
  const paints = (cls: string[]) => cls.some((c) => c === "border" || (c.startsWith("border-") && c !== "border-transparent") || (c.startsWith("bg-") && c !== "bg-transparent"));

  it.each(STATES)("uses no inner or control radius where something is painted, in the %s", (_n, over) => {
    draw(over);
    for (const el of Array.from(screen.getByTestId("ask-bar").querySelectorAll("*"))) {
      const cls = tokens(el);
      if (cls.includes("h-[26px]") || !paints(cls)) continue;
      expect(cls.filter((c) => BANNED.includes(c)), el.outerHTML.slice(0, 90)).toEqual([]);
    }
  });

  it("is a pill at rest, a plane open, and a plane group alone in full screen", () => {
    draw({ open: false });
    expect(tokens(surface())).toContain("rounded-pill");
    cleanup();
    draw();
    expect(tokens(surface())).toContain("rounded-plane");
    cleanup();
    draw({ turns: [answered], expanded: true });
    expect(tokens(group())).toContain("rounded-plane");
  });

  it("nests the composer group one concentric step inside the card: plane minus border minus the form's padding is the soft radius", () => {
    draw();
    const css = fs.readFileSync(path.resolve(__dirname, "../styles/tokens.css"), "utf8");
    const px = (name: string) => Number(new RegExp(`--radius-${name}:\\s*(\\d+)px`).exec(css)?.[1]);
    const form = tokens(group().closest("form") as HTMLElement);
    // Spacing utilities are N x 4px (index.css, "Space").
    const pad = (prefix: string) => {
      const c = form.find((t) => new RegExp(`^${prefix}-[\\d.]+$`).test(t));
      return Number(c?.slice(prefix.length + 1)) * 4;
    };
    expect(pad("px")).toBe(pad("pb"));
    expect(px("plane") - 1 - pad("px")).toBe(px("soft"));
    expect(tokens(group())).toContain("rounded-soft");
  });

  it("gives the icon buttons and the shortcut key the pill", () => {
    draw({ turns: [answered] });
    for (const name of ["Recent chats", "New chat", "Expand"]) {
      const el = screen.getByRole("button", { name });
      expect(tokens(el), name).toContain("rounded-pill");
    }
    cleanup();
    draw({ open: false });
    expect(tokens(screen.getByText("⌘J"))).toContain("rounded-pill");
  });

  it("draws the Ask bar's menus in the plane family, not the shared menu's inner radius", () => {
    draw({ turns: [answered] });
    fireEvent.click(screen.getByRole("button", { name: "Recent chats" }));
    const menu = screen.getByRole("menu", { name: "Recent chats" });
    expect(tokens(menu)).toContain("rounded-plane");
    expect(tokens(menu)).not.toContain("rounded-inner");
  });
});

describe("the ask-glass utility", () => {
  const index = fs.readFileSync(path.resolve(__dirname, "../styles/index.css"), "utf8");
  const tokensCss = fs.readFileSync(path.resolve(__dirname, "../styles/tokens.css"), "utf8");
  const start = index.indexOf("@utility ask-glass");
  // The utility's block: up to the first top-level closing brace after any nested media rule.
  const block = start < 0 ? "" : index.slice(start, index.indexOf("\n}\n", start) + 3);

  it("exists in the stylesheet, so the class in the bar is not a dead name", () => {
    expect(start).toBeGreaterThan(-1);
  });

  it("is a glass-fill token with alpha over a blur and a saturate, with no raw colour", () => {
    expect(block).toMatch(/background-color:\s*var\(--glass-fill\)/);
    expect(block).toMatch(/backdrop-filter:\s*blur\(var\(--glass-blur,\s*var\(--glass-blur-thin\)\)\)\s*saturate\(var\(--glass-saturate\)\)/);
    expect(block).not.toMatch(/#[0-9a-f]{3,8}\b|rgba?\(/i);
  });

  it("draws the brighter top edge as a background layer from the glass-edge token, defined in both themes", () => {
    expect(block).toMatch(/background-image:\s*linear-gradient\(to bottom,\s*var\(--glass-edge\)/);
    const [light, dark] = tokensCss.split(/^\.dark \{/m);
    expect(light).toMatch(/--glass-edge:/);
    expect(dark).toMatch(/--glass-edge:/);
  });

  it("goes opaque for people who ask the system for reduced transparency", () => {
    const media = /@media \(prefers-reduced-transparency: reduce\)\s*\{([^}]*)\}/.exec(block)?.[1] ?? "";
    expect(media).toMatch(/background-color:\s*var\(--page\)/);
    expect(media).toMatch(/backdrop-filter:\s*none/);
  });

  it("holds 4.5:1 for body ink (ink-1, ink-2) over the glass on white, mid-grey and black backdrops, in both themes", () => {
    const [light, dark] = tokensCss.split(/^\.dark \{/m);
    const fillOf = (src: string) => {
      const m = /--glass-fill:\s*rgba\((\d+),\s*(\d+),\s*(\d+),\s*([\d.]+)\)/.exec(src);
      return { rgb: [Number(m![1]), Number(m![2]), Number(m![3])], alpha: Number(m![4]) };
    };
    const hex = (src: string, name: string) => {
      const m = new RegExp(`--${name}:\\s*#([0-9a-f]{6})`, "i").exec(src);
      return [0, 2, 4].map((i) => parseInt(m![1].slice(i, i + 2), 16));
    };
    const lin = (c: number) => ((c / 255) <= 0.04045 ? c / 255 / 12.92 : (((c / 255) + 0.055) / 1.055) ** 2.4);
    const lum = ([r, g, b]: number[]) => 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
    const ratio = (a: number[], b: number[]) => (Math.max(lum(a), lum(b)) + 0.05) / (Math.min(lum(a), lum(b)) + 0.05);
    for (const src of [light, dark]) {
      const { rgb, alpha } = fillOf(src);
      expect(alpha).toBeGreaterThan(0);
      for (const back of [[255, 255, 255], [128, 128, 128], [0, 0, 0]]) {
        const bg = rgb.map((p, i) => alpha * p + (1 - alpha) * back[i]);
        for (const ink of ["ink-1", "ink-2"]) expect(ratio(hex(src, ink), bg), `${ink} over ${back}`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });
});

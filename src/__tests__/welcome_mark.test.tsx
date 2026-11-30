// @vitest-environment happy-dom
/**
 * The Welcome card leads with the app mark, not a shield, and its pieces carry
 * the entrance classes. happy-dom lays out nothing and runs no animation, so
 * this pins structure only: that the glow fades in one pass, that the stagger
 * reads well and that the mark looks right are screenshot claims.
 */
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, waitFor, cleanup } from "@testing-library/react";
import App from "../App";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(() => Promise.resolve(() => {})),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(), error: vi.fn(), info: vi.fn(), debug: vi.fn(), trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));

import { invoke } from "@tauri-apps/api/core";

async function welcomeCard() {
  (invoke as any).mockImplementation((cmd: string, args?: any) => {
    if (cmd === "get_preference") {
      return Promise.resolve(args?.key === "onboarding_complete" ? "false" : null);
    }
    if (cmd === "get_linked_directories") return Promise.resolve([]);
    return Promise.resolve();
  });
  render(<App />);
  await waitFor(() => expect(screen.getByText("Welcome to Hanger")).toBeDefined());
  return screen.getByTestId("welcome-card");
}

describe("Welcome card mark and entrance", () => {
  afterEach(() => cleanup());

  it("leads with the app mark and draws no other icon", async () => {
    const card = await welcomeCard();
    const svgs = card.querySelectorAll("svg");
    expect(svgs.length).toBe(1);
    expect(svgs[0].getAttribute("data-testid")).toBe("hanger-mark");
    expect(svgs[0].getAttribute("width")).toBe("56");
  });

  it("settles the mark, then rises the heading, paragraph and button on a stagger", async () => {
    const card = await welcomeCard();
    expect(card.className).toContain("animate-welcome-card");
    expect(screen.getByTestId("hanger-mark").parentElement!.className).toContain("animate-settle");

    const staggered = [
      screen.getByText("Welcome to Hanger"),
      screen.getByText(/Local-first developer asset manager/).parentElement!,
      screen.getByText("Get started"),
    ];
    const delays = staggered.map((el) => {
      expect(el.className).toContain("animate-rise-after");
      return parseInt(el.style.animationDelay, 10);
    });
    expect(delays.every((d) => Number.isFinite(d))).toBe(true);
    expect([...delays].sort((a, b) => a - b)).toEqual(delays);
    expect(new Set(delays).size).toBe(3);
  });
});

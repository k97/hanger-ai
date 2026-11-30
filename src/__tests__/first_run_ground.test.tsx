// @vitest-environment happy-dom
/**
 * The first-run screens (loading splash, Welcome, consent) sit on the shell's
 * ground (--sidebar), the one the rail and the inspector use, so the splash
 * hands over to Welcome without a colour jump. happy-dom paints nothing: this
 * pins the class on each early return, not the colour. How it looks in light
 * and dark is a screenshot claim (a fresh-HOME first launch, both themes).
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

function expectShellGround(el: Element | null) {
  const classes = (el?.className ?? "").split(/\s+/);
  expect(classes).toContain("bg-sidebar");
  expect(classes).not.toContain("bg-page");
}

describe("first-run ground", () => {
  afterEach(() => cleanup());

  it("the loading splash is on the shell ground", () => {
    (invoke as any).mockImplementation(() => new Promise(() => {}));
    const { container } = render(<App />);
    expectShellGround(container.firstElementChild);
  });

  it("Welcome is on the same ground", async () => {
    (invoke as any).mockImplementation((cmd: string, args?: any) =>
      Promise.resolve(cmd === "get_preference" && args?.key === "onboarding_complete" ? "false" : null),
    );
    const { container } = render(<App />);
    await waitFor(() => expect(screen.getByText("Welcome to Hanger")).toBeDefined());
    expectShellGround(container.firstElementChild);
  });
});

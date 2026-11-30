// @vitest-environment happy-dom
/** Frames r11, r11b, r11c (2026-12-01): with a light preference on a dark system the splash and the first
 *  ~120 ms of Welcome drew on a dark ground, then ramped to light. The window's ground is the native
 *  vibrancy material, which follows the NSWindow appearance, and `setTheme` ran only after App had read
 *  `theme` from the store through a chain of IPC calls. `bootTheme` applies the last-known choice from
 *  localStorage before React renders. What the window then looks like needs a real light-preference run
 *  on a dark system (and one on a light system); this pins the order of events, not the pixels. */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";

const setTheme = vi.fn(async () => {});
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: () => ({ setTheme }) }));

import { bootTheme, rememberTheme, THEME_CACHE_KEY } from "./themeBoot";

const systemDark = (dark: boolean) =>
  vi.stubGlobal("matchMedia", (q: string) => ({ matches: dark && q.includes("dark"), media: q }));

// This test environment has no usable localStorage (Node's own experimental one shadows happy-dom's), so the
// store is a Map behind the same four calls.
const memoryStorage = () => {
  const m = new Map<string, string>();
  return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v), removeItem: (k: string) => void m.delete(k), clear: () => m.clear() };
};

beforeEach(() => {
  vi.stubGlobal("localStorage", memoryStorage());
  document.documentElement.className = "";
  delete document.documentElement.dataset.appearance;
  setTheme.mockClear();
  (window as any).__TAURI_INTERNALS__ = {};
});
afterEach(() => {
  delete (window as any).__TAURI_INTERNALS__;
  vi.unstubAllGlobals();
});

describe("bootTheme", () => {
  it("light cached on a dark system: light class state, appearance and window theme, before anything renders", () => {
    systemDark(true);
    rememberTheme("light");
    bootTheme();
    expect(document.documentElement.classList.contains("dark")).toBe(false);
    expect(document.documentElement.dataset.appearance).toBe("light");
    expect(setTheme).toHaveBeenCalledWith("light");
  });

  it("dark cached on a light system", () => {
    systemDark(false);
    rememberTheme("dark");
    bootTheme();
    expect(document.documentElement.classList.contains("dark")).toBe(true);
    expect(document.documentElement.dataset.appearance).toBe("dark");
    expect(setTheme).toHaveBeenCalledWith("dark");
  });

  it("auto cached follows the system either way", () => {
    rememberTheme("auto");
    systemDark(true);
    bootTheme();
    expect(setTheme).toHaveBeenLastCalledWith("dark");
    systemDark(false);
    bootTheme();
    expect(setTheme).toHaveBeenLastCalledWith("light");
  });

  it("nothing cached (first launch, or a store with no choice): leaves everything as it was", () => {
    systemDark(true);
    bootTheme();
    expect(document.documentElement.dataset.appearance).toBeUndefined();
    expect(setTheme).not.toHaveBeenCalled();
  });

  it("an unreadable cache value is ignored, and a throwing storage never throws", () => {
    localStorage.setItem(THEME_CACHE_KEY, "sepia");
    bootTheme();
    expect(setTheme).not.toHaveBeenCalled();
    vi.stubGlobal("localStorage", { getItem: () => { throw new Error("blocked"); }, setItem: () => { throw new Error("blocked"); }, removeItem: () => { throw new Error("blocked"); } });
    expect(() => bootTheme()).not.toThrow();
    expect(() => rememberTheme("dark")).not.toThrow();
    expect(() => rememberTheme(null)).not.toThrow();
  });

  it("outside Tauri there is no window to theme, but the class still follows", () => {
    delete (window as any).__TAURI_INTERNALS__;
    rememberTheme("dark");
    bootTheme();
    expect(document.documentElement.classList.contains("dark")).toBe(true);
    expect(setTheme).not.toHaveBeenCalled();
  });
});

describe("rememberTheme", () => {
  it("stores a choice and clears it when the store has none", () => {
    rememberTheme("light");
    expect(localStorage.getItem(THEME_CACHE_KEY)).toBe("light");
    rememberTheme(null);
    expect(localStorage.getItem(THEME_CACHE_KEY)).toBeNull();
  });
});

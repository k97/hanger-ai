// @vitest-environment happy-dom
/** The cache `bootTheme` reads (utils/themeBoot.ts) is only as good as the writes that keep it current:
 *  App rewrites it when it reads `theme` from the store and when the person picks one. Without these
 *  the boot step would apply a stale choice forever, or never find one. */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup } from "@testing-library/react";
import App from "../App";
import { THEME_CACHE_KEY } from "../utils/themeBoot";

vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(), error: vi.fn(), info: vi.fn(), debug: vi.fn(), trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));

const prefs: Record<string, string> = {};
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "get_preference") return prefs[args?.key] ?? null;
    if (cmd === "set_preference") { prefs[args.key] = String(args.value); return null; }
    if (cmd === "get_linked_directories") return [];
    if (cmd === "get_asset_counts") return { total: 0, byCategory: {}, engines: {} };
    if (cmd === "get_inventory") return { agents: [], skills: [], tools: [], rules: [], subagents: [], project_scans: [] };
    if (cmd === "start_scan") return "scan-1";
    return null;
  }),
}));

// This environment has no usable localStorage; a Map behind the same calls.
const store = new Map<string, string>();
beforeEach(() => {
  store.clear();
  for (const k of Object.keys(prefs)) delete prefs[k];
  Object.assign(prefs, { onboarding_complete: "true", consent_crash: "true", consent_usage: "true", selected_sidebar_item: "profile" });
  vi.stubGlobal("localStorage", {
    getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v),
    removeItem: (k: string) => void store.delete(k), clear: () => store.clear(),
  });
});
afterEach(() => { cleanup(); vi.unstubAllGlobals(); });

describe("App keeps the boot cache current", () => {
  it("caches the stored theme once it has read it", async () => {
    prefs.theme = "light";
    render(<App />);
    await waitFor(() => expect(store.get(THEME_CACHE_KEY)).toBe("light"));
  });

  it("an old boolean dark_mode with no theme is cached as the choice it records", async () => {
    prefs.dark_mode = "true";
    render(<App />);
    await waitFor(() => expect(store.get(THEME_CACHE_KEY)).toBe("dark"));
  });

  it("clears it when the store holds no choice at all", async () => {
    store.set(THEME_CACHE_KEY, "dark");
    render(<App />);
    await waitFor(() => expect(store.has(THEME_CACHE_KEY)).toBe(false));
  });

  it("picking a theme in Settings rewrites it", async () => {
    prefs.theme = "light";
    render(<App />);
    await screen.findByLabelText("Settings");
    fireEvent.click(screen.getByLabelText("Settings"));
    fireEvent.click(await screen.findByText("Dark"));
    await waitFor(() => expect(store.get(THEME_CACHE_KEY)).toBe("dark"));
  });
});

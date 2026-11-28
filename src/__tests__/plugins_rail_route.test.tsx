// @vitest-environment happy-dom
/** The rail's Plugins entry routes to the Plugins screen, and the pane reads
 *  `get_claude_plugins` only once it is shown: `claude plugin list` rewrites
 *  ~/.claude.json, so mount and scan never call it. */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup } from "@testing-library/react";
import App from "../App";
import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { pluginsFromCaptures } from "./pluginFixtures";

vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(), error: vi.fn(), info: vi.fn(), debug: vi.fn(), trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));

const mockPreferences: Record<string, string> = {};
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "get_preference") return mockPreferences[args?.key] ?? null;
    if (cmd === "set_preference") {
      if (args?.key) mockPreferences[args.key] = String(args.value);
      return null;
    }
    if (cmd === "get_linked_directories") return [];
    if (cmd === "start_scan") return "mock-scan-id";
    if (cmd === "get_claude_plugins") return pluginsFromCaptures();
    return null;
  }),
}));

const called = (cmd: string) => vi.mocked(tauriInvoke).mock.calls.filter((c) => c[0] === cmd).length;

describe("Plugins rail entry", () => {
  beforeEach(() => {
    cleanup();
    vi.mocked(tauriInvoke).mockClear();
    Object.assign(mockPreferences, {
      onboarding_complete: "true",
      consent_crash: "true",
      consent_usage: "true",
      sidebar_collapsed: "false",
      sidebar_width: "240",
      selected_sidebar_item: "profile",
      inspector_open: "false",
    });
    vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
  });
  afterEach(() => cleanup());

  it("reads no plugins until the pane is shown, then shows them and marks the rail entry current", async () => {
    render(<App />);
    const entry = await screen.findByLabelText("Plugins");
    expect(entry.getAttribute("aria-current")).toBeNull();
    await new Promise((r) => setTimeout(r, 50));
    expect(called("get_claude_plugins")).toBe(0);

    fireEvent.click(entry);
    await waitFor(() => expect(screen.getByLabelText("Plugins").getAttribute("aria-current")).toBe("true"));
    expect(await screen.findByText("explanatory-output-style")).toBeTruthy();
    expect(called("get_claude_plugins")).toBe(1);
    expect(mockPreferences.selected_sidebar_item).toBe("plugins");
    expect(screen.getByLabelText("My machine").getAttribute("aria-current")).toBeNull();
  });
});

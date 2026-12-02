// @vitest-environment happy-dom
/** The Ask bar with no key sends a person to Settings, on the AI keys section, the way the rail
 *  does: one string state (`selected_sidebar_item`), persisted, with the section saved beside it.
 *  A unit-level mock of the Tauri API: logic, not UI evidence. */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup } from "@testing-library/react";
import App from "../App";

vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(), error: vi.fn(), info: vi.fn(), debug: vi.fn(), trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));

const prefs: Record<string, string> = {};
const NO_KEY = {
  providers: [
    { provider: "anthropic", state: "none", model: null },
    { provider: "openai", state: "none", model: null },
    { provider: "gemini", state: "none", model: null },
  ],
  selected: null,
  auto: true,
  busy: false,
};
vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage: (raw: unknown) => void = () => {};
  },
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "get_preference") return prefs[args?.key] ?? null;
    if (cmd === "set_preference") {
      if (args?.key) prefs[args.key] = String(args.value);
      return null;
    }
    if (cmd === "get_linked_directories") return [];
    if (cmd === "start_scan") return "mock-scan-id";
    if (cmd === "get_agent_setup") return NO_KEY;
    return null;
  }),
}));

describe("Ask bar, no key: Open Settings", () => {
  beforeEach(() => {
    cleanup();
    for (const k of Object.keys(prefs)) delete prefs[k];
    Object.assign(prefs, {
      onboarding_complete: "true",
      consent_crash: "true",
      consent_usage: "true",
      sidebar_collapsed: "false",
      sidebar_width: "240",
      selected_sidebar_item: "profile",
      inspector_open: "false",
      // A person who last looked at General: the button must move them, not leave them where they were.
      settings_section: "general",
    });
    vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
  });
  afterEach(() => cleanup());

  it("opens Settings on the AI keys section, and saves both choices", async () => {
    render(<App />);
    fireEvent.click(await screen.findByRole("textbox", { name: "Ask about your setup, or ask Hanger to change it" }));
    fireEvent.click(await screen.findByRole("button", { name: "Open Settings" }));
    await waitFor(() => expect(screen.getByLabelText("Settings").getAttribute("aria-current")).toBe("true"));
    expect(screen.getByText("AI keys", { selector: "b" }).parentElement?.textContent).toBe("My machine›Settings›AI keys");
    expect(screen.queryByTestId("ask-bar")).toBeNull();
    expect(prefs.selected_sidebar_item).toBe("settings");
    expect(prefs.settings_section).toBe("ai-keys");
  });
});

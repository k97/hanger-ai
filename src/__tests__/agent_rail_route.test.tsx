// @vitest-environment happy-dom
/** The rail's Agent entry routes to the Agent screen about the machine. A unit-level
 *  mock of the Tauri API: logic, not UI evidence. The setup spawns a login shell, so
 *  it is asked once when the screen opens and never on mount, scan or a timer. */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup } from "@testing-library/react";
import App from "../App";
import { invoke as tauriInvoke } from "@tauri-apps/api/core";

vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(), error: vi.fn(), info: vi.fn(), debug: vi.fn(), trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));

const mockPreferences: Record<string, string> = {};
vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage: (raw: unknown) => void = () => {};
  },
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "get_preference") return mockPreferences[args?.key] ?? null;
    if (cmd === "set_preference") {
      if (args?.key) mockPreferences[args.key] = String(args.value);
      return null;
    }
    if (cmd === "get_linked_directories") return [];
    if (cmd === "start_scan") return "mock-scan-id";
    if (cmd === "get_agent_setup") return { providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, { provider: "openai", state: "none", model: null }, { provider: "gemini", state: "none", model: null }], selected: "anthropic", busy: false };
    return null;
  }),
}));

const called = (cmd: string) => vi.mocked(tauriInvoke).mock.calls.filter((c) => c[0] === cmd).length;

describe("Agent rail entry", () => {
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

  it("asks the setup only once the screen is shown, once, and marks the rail entry current", async () => {
    render(<App />);
    const entry = await screen.findByLabelText("Agent");
    expect(entry.getAttribute("aria-current")).toBeNull();
    await new Promise((r) => setTimeout(r, 50));
    expect(called("get_agent_setup")).toBe(0);

    fireEvent.click(entry);
    await waitFor(() => expect(screen.getByLabelText("Agent").getAttribute("aria-current")).toBe("true"));
    expect(await screen.findByTestId("agent-panel")).toBeTruthy();
    expect(screen.getByText("My machine", { selector: "span" })).toBeTruthy();
    await waitFor(() => expect(called("get_agent_setup")).toBe(1));
    await new Promise((r) => setTimeout(r, 50));
    expect(called("get_agent_setup")).toBe(1);
    expect(mockPreferences.selected_sidebar_item).toBe("agent");
    expect(screen.getByLabelText("My machine").getAttribute("aria-current")).toBeNull();
  });

  it("restores on launch like the other screens, and asks the setup once", async () => {
    mockPreferences.selected_sidebar_item = "agent";
    render(<App />);
    expect(await screen.findByTestId("agent-panel")).toBeTruthy();
    await waitFor(() => expect(called("get_agent_setup")).toBe(1));
    expect(screen.getByLabelText("Agent").getAttribute("aria-current")).toBe("true");
  });
});

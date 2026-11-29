// @vitest-environment happy-dom
/** Settings is a screen on the rail, not an overlay. A unit-level mock of the Tauri API:
 *  logic, not UI evidence. Corner geometry is not reachable here (happy-dom lays nothing
 *  out); the sheet's class contract is. */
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
    if (cmd === "detect_editors") return [{ name: "Cursor", bundleId: "a", path: "/Applications/Cursor.app" }];
    return null;
  }),
}));

const called = (cmd: string) => vi.mocked(tauriInvoke).mock.calls.filter((c) => c[0] === cmd).length;
const findHeading = () => screen.findByRole("heading", { name: "General" });

describe("Settings rail entry", () => {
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
    // The module-level object leaks between tests; a section saved by one would restore in the next.
    delete mockPreferences.settings_section;
    vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
  });
  afterEach(() => cleanup());

  it("selects the screen, persists it, marks the rail entry, draws the crumb and both sheet corners", async () => {
    render(<App />);
    const entry = await screen.findByLabelText("Settings");
    expect(entry.getAttribute("aria-current")).toBeNull();
    expect(called("detect_editors")).toBe(0);

    fireEvent.click(entry);
    await waitFor(() => expect(screen.getByLabelText("Settings").getAttribute("aria-current")).toBe("true"));
    expect(await findHeading()).toBeTruthy();
    expect(mockPreferences.selected_sidebar_item).toBe("settings");
    expect(screen.getByLabelText("My machine").getAttribute("aria-current")).toBeNull();
    // The last crumb segment is the bold one: the section.
    expect(screen.getByText("General", { selector: "b" }).parentElement?.textContent).toBe("My machine›Settings›General");
    const sheet = screen.getByTestId("content-sheet");
    expect(sheet.className).toContain("rounded-tl-plane");
    expect(sheet.className).toContain("rounded-tr-plane");
    // The detected-editors refresh runs while the screen is shown.
    await waitFor(() => expect(called("detect_editors")).toBe(1));
    expect(await screen.findByRole("button", { name: "Cursor" })).toBeTruthy();
  });

  it("is a screen, not an overlay: no scrim holds the heading, and nothing closes it", async () => {
    render(<App />);
    fireEvent.click(await screen.findByLabelText("Settings"));
    const heading = await findHeading();
    expect(heading.closest(".fixed")).toBeNull();
    expect(screen.queryByRole("button", { name: /close/i })).toBeNull();
  });

  it("⌘K 'Settings' goes there", async () => {
    render(<App />);
    await screen.findByTestId("icon-rail");
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    fireEvent.change(await screen.findByLabelText("Search assets"), { target: { value: "sett" } });
    fireEvent.click(await screen.findByRole("option", { name: "Settings" }));
    expect(await findHeading()).toBeTruthy();
    expect(mockPreferences.selected_sidebar_item).toBe("settings");
  });

  it("restores a saved selection on a cold start", async () => {
    mockPreferences.selected_sidebar_item = "settings";
    render(<App />);
    expect(await findHeading()).toBeTruthy();
    expect(screen.getByLabelText("Settings").getAttribute("aria-current")).toBe("true");
    await waitFor(() => expect(called("detect_editors")).toBe(1));
  });
});

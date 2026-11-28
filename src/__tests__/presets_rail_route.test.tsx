// @vitest-environment happy-dom
/** The rail's Presets entry opens the list, not the save field that
 *  "Save preset…" asked for earlier. happy-dom cannot assert focus, so the
 *  ProfileControl sheet and ProfilePane are stubbed to show the `focusSave` prop the sheet
 *  receives. */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup } from "@testing-library/react";
import App from "../App";

vi.mock("../components/ProfileControl", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../components/ProfileControl")>()),
  default: ({ focusSave }: { focusSave?: boolean }) => <div data-testid="presets-sheet" data-focus-save={String(!!focusSave)} />,
}));

vi.mock("../components/ProfilePane", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../components/ProfilePane")>()),
  default: ({ onOpenPresets }: { onOpenPresets?: (to: "save") => void }) => (
    <button onClick={() => onOpenPresets?.("save")}>stub-save-preset</button>
  ),
}));

vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(), error: vi.fn(), info: vi.fn(), debug: vi.fn(), trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));

const mockPreferences: Record<string, string> = {};
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(() => Promise.resolve(() => {})),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "get_preference") return mockPreferences[args?.key] ?? null;
    if (cmd === "set_preference") {
      if (args?.key) mockPreferences[args.key] = String(args.value);
      return null;
    }
    if (cmd === "get_linked_directories") return [];
    if (cmd === "start_scan") return "mock-scan-id";
    return null;
  }),
}));

describe("Presets rail entry", () => {
  beforeEach(() => {
    cleanup();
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

  it("opens the list after Save preset… was used earlier", async () => {
    render(<App />);
    fireEvent.click(await screen.findByText("stub-save-preset"));
    await waitFor(() => expect(screen.getByTestId("presets-sheet").getAttribute("data-focus-save")).toBe("true"));

    fireEvent.click(screen.getByLabelText("My machine"));
    await waitFor(() => expect(screen.queryByTestId("presets-sheet")).toBeNull());
    fireEvent.click(screen.getByLabelText("Presets"));
    await waitFor(() => expect(screen.getByTestId("presets-sheet").getAttribute("data-focus-save")).toBe("false"));
  });
});

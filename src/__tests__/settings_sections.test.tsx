// @vitest-environment happy-dom
/** The Settings screen's sections: the route (crumb, persistence, restore) and the
 *  behaviour carried over from the one-page screen (export, import, consent, update
 *  checks). A unit-level mock of the Tauri API: logic, not UI evidence. Layout is not
 *  reachable here (happy-dom lays nothing out). */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { useState } from "react";
import { render, screen, fireEvent, waitFor, cleanup, within, act } from "@testing-library/react";
import App from "../App";
import SettingsPane from "../components/SettingsPane";
import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { open as pickOpen, save as pickSave } from "@tauri-apps/plugin-dialog";

vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(), error: vi.fn(), info: vi.fn(), debug: vi.fn(), trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: vi.fn(async () => "0.9.2") }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));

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

const callsOf = (cmd: string) => vi.mocked(tauriInvoke).mock.calls.filter((c) => c[0] === cmd).map((c) => c[1]);
const crumb = () => screen.getAllByText((_, el) => el?.tagName === "B")[0].parentElement?.textContent;
const tab = (name: string) => screen.getByRole("tab", { name });

beforeEach(() => {
  cleanup();
  vi.mocked(tauriInvoke).mockClear();
  vi.mocked(pickOpen).mockReset();
  vi.mocked(pickSave).mockReset();
  // The module-level object leaks between tests: start from nothing, every time.
  for (const k of Object.keys(mockPreferences)) delete mockPreferences[k];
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

describe("Settings sections: the route", () => {
  it("opens on General and the crumb ends with the section", async () => {
    render(<App />);
    fireEvent.click(await screen.findByLabelText("Settings"));
    expect(await screen.findByRole("tablist", { name: "Settings sections" })).toBeTruthy();
    expect(tab("General").getAttribute("aria-selected")).toBe("true");
    expect(screen.getByRole("heading", { name: "General" })).toBeTruthy();
    expect(crumb()).toBe("My machine›Settings›General");
    expect(screen.queryByText("Hanger Settings & Maintenance")).toBeNull();
  });

  it("General carries a Privacy group of two switches, and there is no Privacy section", async () => {
    render(<App />);
    fireEvent.click(await screen.findByLabelText("Settings"));
    const privacy = await screen.findByRole("group", { name: "Privacy" });
    expect(within(privacy).getByRole("switch", { name: "Crash reports" })).toBeTruthy();
    expect(within(privacy).getByRole("switch", { name: "Usage analytics" })).toBeTruthy();
    expect(screen.queryByRole("tab", { name: "Privacy" })).toBeNull();
  });

  it("an arrow key selects the next section and writes it", async () => {
    render(<App />);
    fireEvent.click(await screen.findByLabelText("Settings"));
    const general = await screen.findByRole("tab", { name: "General" });
    general.focus();
    await act(async () => {
      fireEvent.keyDown(general, { key: "ArrowDown" });
    });
    await waitFor(() => expect(tab("AI keys").getAttribute("aria-selected")).toBe("true"));
    expect(mockPreferences.settings_section).toBe("ai-keys");
  });

  it("restores a saved section on a cold start", async () => {
    mockPreferences.selected_sidebar_item = "settings";
    mockPreferences.settings_section = "data";
    render(<App />);
    await waitFor(() => expect(tab("Data").getAttribute("aria-selected")).toBe("true"));
    expect(crumb()).toBe("My machine›Settings›Data");
    expect(await screen.findByRole("button", { name: "Export…" })).toBeTruthy();
  });

  it("a saved privacy section lands on General, with the Privacy group in view", async () => {
    mockPreferences.selected_sidebar_item = "settings";
    mockPreferences.settings_section = "privacy";
    render(<App />);
    await waitFor(() => expect(tab("General").getAttribute("aria-selected")).toBe("true"));
    expect(crumb()).toBe("My machine›Settings›General");
    expect(await screen.findByRole("switch", { name: "Usage analytics" })).toBeTruthy();
  });

  it("an unknown saved section lands on General", async () => {
    mockPreferences.selected_sidebar_item = "settings";
    mockPreferences.settings_section = "gone-away";
    render(<App />);
    expect(await screen.findByRole("tablist", { name: "Settings sections" })).toBeTruthy();
    await waitFor(() => expect(tab("General").getAttribute("aria-selected")).toBe("true"));
    expect(crumb()).toBe("My machine›Settings›General");
  });
});

/** The screen's own state, without App: the section is controlled from here. */
function Pane(over: Partial<React.ComponentProps<typeof SettingsPane>> = {}) {
  const [section, setSection] = useState("data");
  return (
    <SettingsPane
      themePref="auto"
      onTheme={vi.fn()}
      detectedEditors={[]}
      chosenEditor={null}
      onChooseEditor={vi.fn()}
      onChooseOtherApp={vi.fn()}
      updateChecksOn
      onUpdateChecks={vi.fn()}
      consentCrash
      onConsentCrash={vi.fn()}
      consentUsage={false}
      onConsentUsage={vi.fn()}
      onImported={vi.fn()}
      usageCounting
      onUsageCounting={vi.fn()}
      section={section}
      onSection={setSection}
      {...over}
    />
  );
}

describe("Settings sections: behaviour carried over", () => {
  it("Export saves to the picked path and says so", async () => {
    vi.mocked(pickSave).mockResolvedValue("/tmp/backup.json");
    render(<Pane />);
    fireEvent.click(screen.getByRole("button", { name: "Export…" }));
    await waitFor(() => expect(callsOf("export_preferences")).toEqual([{ targetPath: "/tmp/backup.json" }]));
    expect(pickSave).toHaveBeenCalledWith({
      title: "Export Hanger Settings",
      filters: [{ name: "JSON Backup", extensions: ["json"] }],
    });
    expect(await screen.findByText("Settings exported to /tmp/backup.json")).toBeTruthy();
  });

  it("Export shows its failure", async () => {
    vi.mocked(pickSave).mockResolvedValue("/tmp/backup.json");
    vi.mocked(tauriInvoke).mockRejectedValueOnce("disk full");
    render(<Pane />);
    fireEvent.click(screen.getByRole("button", { name: "Export…" }));
    expect(await screen.findByText("Export failed: disk full")).toBeTruthy();
  });

  it("Import asks first, and only Confirm Import imports", async () => {
    vi.mocked(pickOpen).mockResolvedValue("/tmp/backup.json");
    const onImported = vi.fn();
    render(<Pane onImported={onImported} />);
    fireEvent.click(screen.getByRole("button", { name: "Import…" }));
    const confirm = await screen.findByTestId("import-confirm");
    expect(pickOpen).toHaveBeenCalledWith({
      title: "Import Hanger Settings",
      multiple: false,
      filters: [{ name: "JSON Backup", extensions: ["json"] }],
    });
    expect(within(confirm).getByText(/Importing backup\.json overwrites/)).toBeTruthy();
    expect(callsOf("import_preferences")).toEqual([]);
    fireEvent.click(within(confirm).getByRole("button", { name: "Confirm Import" }));
    await waitFor(() => expect(callsOf("import_preferences")).toEqual([{ sourcePath: "/tmp/backup.json" }]));
    expect(await screen.findByText("Settings imported — rescanning.")).toBeTruthy();
    expect(onImported).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId("import-confirm")).toBeNull();
  });

  it("Cancel drops the pending import", async () => {
    vi.mocked(pickOpen).mockResolvedValue("/tmp/backup.json");
    render(<Pane />);
    fireEvent.click(screen.getByRole("button", { name: "Import…" }));
    fireEvent.click(within(await screen.findByTestId("import-confirm")).getByRole("button", { name: "Cancel" }));
    expect(screen.queryByTestId("import-confirm")).toBeNull();
    expect(callsOf("import_preferences")).toEqual([]);
  });

  it("switching section drops a pending import", async () => {
    vi.mocked(pickOpen).mockResolvedValue("/tmp/backup.json");
    render(<Pane />);
    fireEvent.click(screen.getByRole("button", { name: "Import…" }));
    await screen.findByTestId("import-confirm");
    fireEvent.click(tab("General"));
    await waitFor(() => expect(tab("General").getAttribute("aria-selected")).toBe("true"));
    await waitFor(() => expect(screen.queryByTestId("import-confirm")).toBeNull());
    fireEvent.click(tab("Data"));
    await screen.findByRole("button", { name: "Import…" });
    expect(screen.queryByTestId("import-confirm")).toBeNull();
    expect(callsOf("import_preferences")).toEqual([]);
  });

  it("the consent switches show the preference and pass their new value on", () => {
    const onConsentCrash = vi.fn();
    const onConsentUsage = vi.fn();
    render(<Pane section="general" onConsentCrash={onConsentCrash} onConsentUsage={onConsentUsage} />);
    const crash = screen.getByRole("switch", { name: "Crash reports" });
    const usage = screen.getByRole("switch", { name: "Usage analytics" });
    expect(crash.getAttribute("aria-checked")).toBe("true");
    expect(usage.getAttribute("aria-checked")).toBe("false");
    fireEvent.click(crash);
    fireEvent.click(usage);
    expect(onConsentCrash).toHaveBeenCalledWith(false);
    expect(onConsentUsage).toHaveBeenCalledWith(true);
  });

  it("through App, the switches write consent_crash and consent_usage", async () => {
    mockPreferences.consent_usage = "false"; // distinct starting values, so a swapped wiring writes the wrong value
    render(<App />);
    fireEvent.click(await screen.findByLabelText("Settings"));
    fireEvent.click(await screen.findByRole("switch", { name: "Crash reports" }));
    fireEvent.click(screen.getByRole("switch", { name: "Usage analytics" }));
    await waitFor(() => {
      expect(callsOf("set_preference")).toContainEqual({ key: "consent_crash", value: "false" });
      expect(callsOf("set_preference")).toContainEqual({ key: "consent_usage", value: "true" });
    });
  });

  it("the Update checks switch shows the preference and calls onUpdateChecks", () => {
    const onUpdateChecks = vi.fn();
    render(<Pane section="general" onUpdateChecks={onUpdateChecks} />);
    const sw = screen.getByRole("switch", { name: "Update checks" });
    expect(sw.getAttribute("aria-checked")).toBe("true");
    fireEvent.click(sw);
    expect(onUpdateChecks).toHaveBeenCalledWith(false);
    expect(screen.queryByRole("button", { name: "On" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Off" })).toBeNull();
  });

  it("the Theme pills reflect the preference and call onTheme", () => {
    const onTheme = vi.fn();
    render(<Pane section="general" themePref="dark" onTheme={onTheme} />);
    const group = screen.getByRole("group", { name: "Theme colour" });
    expect(within(group).getByRole("button", { name: "Dark" }).getAttribute("aria-pressed")).toBe("true");
    expect(within(group).getByRole("button", { name: "Light" }).getAttribute("aria-pressed")).toBe("false");
    fireEvent.click(within(group).getByRole("button", { name: "Light" }));
    expect(onTheme).toHaveBeenCalledWith("light");
  });

  it("a detected editor's chip reports the choice, not the Choose an app path", () => {
    const onChooseEditor = vi.fn();
    const onChooseOtherApp = vi.fn();
    render(
      <Pane
        section="general"
        detectedEditors={[{ name: "Cursor", bundleId: "a", path: "/Applications/Cursor.app" }]}
        onChooseEditor={onChooseEditor}
        onChooseOtherApp={onChooseOtherApp}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "Cursor" }));
    expect(onChooseEditor).toHaveBeenCalledWith("Cursor");
    expect(onChooseOtherApp).not.toHaveBeenCalled();
  });

  it("the section's panel is a tabpanel named by its tab", () => {
    render(<Pane section="data" />);
    expect(screen.getByRole("tabpanel", { name: "Data" })).toBeTruthy();
  });

  it("General's second group is titled Engines", () => {
    render(<Pane section="general" />);
    expect(screen.getByRole("group", { name: "Engines" })).toBeTruthy();
  });

  it("About shows the version through the pane", async () => {
    render(<Pane section="about" />);
    expect(await screen.findByText("0.9.2")).toBeTruthy();
  });
});

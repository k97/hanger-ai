// @vitest-environment happy-dom
/** Settings › Data's usage rows over a mocked Tauri API: logic, not UI evidence. */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup, act, waitFor } from "@testing-library/react";
import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { open as pickOpen } from "@tauri-apps/plugin-dialog";
import App from "../../App";
import DataSection from "./DataSection";

vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(), error: vi.fn(), info: vi.fn(), debug: vi.fn(), trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));
/** The section's own `usage-progress` handler, so a test can move the read on. */
let tellProgress: (e: { payload: unknown }) => void;
let progressReply: unknown;
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (name: string, handler: (e: { payload: unknown }) => void) => {
    if (name === "usage-progress") tellProgress = handler;
    return () => {};
  }),
}));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: vi.fn(async () => "0.10.0") }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({
  openPath: vi.fn(async () => {}),
  openUrl: vi.fn(async () => {}),
  revealItemInDir: vi.fn(async () => {}),
}));

let clearFails: boolean;
let onboarded: string;
/** What get_usage_state answers; undefined throws. */
let usageReply: { counting: boolean } | null | undefined;
let rejectImport: (reason: string) => void;
vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage: (raw: unknown) => void = () => {};
  },
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "clear_usage_history" && clearFails) throw "store_busy";
    if (cmd === "import_preferences") return new Promise((_, reject) => (rejectImport = reject));
    if (cmd === "get_preference") {
      return { onboarding_complete: onboarded, selected_sidebar_item: "settings", settings_section: "data" }[args?.key as string] ?? null;
    }
    if (cmd === "get_usage_state") {
      if (usageReply === undefined) throw "store_busy";
      return usageReply;
    }
    if (cmd === "get_usage_progress") return progressReply;
    if (cmd === "get_linked_directories") return [];
    if (cmd === "start_scan") return "mock-scan-id";
    return null;
  }),
}));

const calls = (cmd: string) => vi.mocked(tauriInvoke).mock.calls.filter((c) => c[0] === cmd);
const press = async (name: string) => {
  await act(async () => {
    fireEvent.click(screen.getByRole("button", { name }));
  });
};
const countSwitch = () => screen.getByRole("switch", { name: "Count calls from session files" });

const onUsageCounting = vi.fn();
const section = (usageCounting: boolean | null = true) => (
  <DataSection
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
    usageCounting={usageCounting}
    onUsageCounting={onUsageCounting}
    onSection={vi.fn()}
  />
);

const CONFIRM = "Calls made before now will not be counted again.";

beforeEach(() => {
  vi.mocked(tauriInvoke).mockClear();
  onUsageCounting.mockClear();
  clearFails = false;
  onboarded = "true";
  usageReply = undefined;
  progressReply = null;
});
afterEach(cleanup);

describe("Settings › Data: the count switch", () => {
  it("the switch reflects usageCounting and calls onUsageCounting", () => {
    const view = render(section(true));
    expect(countSwitch().getAttribute("aria-checked")).toBe("true");
    expect(
      screen.getByText(
        "Claude Code: skills, MCP servers and subagents. Codex: MCP servers. OpenCode: skills and subagents. Other engines are not counted. If you turn this back on, calls made while it was off are counted too, as long as the engine still keeps them.",
      ),
    ).toBeTruthy();
    fireEvent.click(countSwitch());
    view.rerender(section(false));
    expect(countSwitch().getAttribute("aria-checked")).toBe("false");
    fireEvent.click(countSwitch());
    expect(onUsageCounting.mock.calls).toEqual([[false], [true]]);
  });

  it("an unknown setting is disabled and claims neither on nor off", () => {
    render(section(null));
    expect(countSwitch().hasAttribute("data-disabled")).toBe(true);
    expect(countSwitch().hasAttribute("aria-checked")).toBe(false);
    // The bead rests mid-track, the glass switch's "neither" position.
    expect(countSwitch().className).toContain("[--sw-p:0.5]");
    fireEvent.click(countSwitch());
    expect(onUsageCounting).not.toHaveBeenCalled();
  });

  it("a known setting is enabled and rests at an end", () => {
    render(section(false));
    expect(countSwitch().hasAttribute("data-disabled")).toBe(false);
    expect(countSwitch().className).not.toContain("[--sw-p:0.5]");
  });

  it("says under the switch what counting keeps", () => {
    render(section());
    // The switch's own row: its control slot, the flex line, the row.
    const row = countSwitch().closest('[data-slot="settings-row-control"]')!.parentElement!.parentElement!;
    expect(row.querySelector('[data-slot="settings-row-below"]')?.textContent).toBe(
      "Hanger keeps the name and time of each call and the session's folder, not what was said. None of it is sent anywhere.",
    );
  });

  it("in the shell, a failed get_usage_state leaves the switch unknown, not off", async () => {
    vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
    render(<App />);
    await screen.findByRole("switch", { name: "Count calls from session files" });
    await act(async () => {});
    expect(calls("get_usage_state").length).toBeGreaterThan(0);
    expect(countSwitch().hasAttribute("data-disabled")).toBe(true);
    expect(countSwitch().hasAttribute("aria-checked")).toBe(false);
  });

  // Carried over from the retired usage notice's wiring test.
  it("in the shell, a null get_usage_state leaves the switch unknown, not off", async () => {
    usageReply = null;
    vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
    render(<App />);
    await screen.findByRole("switch", { name: "Count calls from session files" });
    await act(async () => {});
    expect(calls("get_usage_state").length).toBeGreaterThan(0);
    expect(countSwitch().hasAttribute("data-disabled")).toBe(true);
    expect(countSwitch().hasAttribute("aria-checked")).toBe(false);
  });

  it("in the shell, get_usage_state is not asked during onboarding, and is asked once it ends", async () => {
    onboarded = "false";
    usageReply = { counting: true };
    vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
    render(<App />);
    fireEvent.click(await screen.findByText("Get started"));
    expect(calls("get_usage_state")).toHaveLength(0);
    await press("Continue");
    await waitFor(() => expect(calls("get_usage_state")).toHaveLength(1));
  });
});

describe("Settings › Data: a long read", () => {
  const KEEPS =
    "Hanger keeps the name and time of each call and the session's folder, not what was said. None of it is sent anywhere.";
  const below = () =>
    countSwitch().closest('[data-slot="settings-row-control"]')!.parentElement!.parentElement!.querySelector(
      '[data-slot="settings-row-below"]',
    )!;
  const tell = (first_read_done: boolean, percent: number | null) =>
    act(async () => tellProgress({ payload: { first_read_done, percent } }));
  const bar = () => screen.queryByRole("progressbar", { name: "Reading session files" });

  it("Data draws the bar under the keeps line only while a percent is given", async () => {
    progressReply = { first_read_done: false, percent: null };
    render(section(true));
    await act(async () => {});
    expect(below().textContent).toBe(KEEPS);
    expect(bar()).toBeNull();
    await tell(false, 38);
    expect(below().textContent).toBe(`${KEEPS}Reading session files38%`);
    expect(bar()!.getAttribute("aria-valuenow")).toBe("38");
    // A later read carries the same label here.
    await tell(true, 0);
    expect(below().textContent).toBe(`${KEEPS}Reading session files0%`);
    await tell(true, null);
    expect(below().textContent).toBe(KEEPS);
    expect(bar()).toBeNull();
  });

  it("draws no bar while counting is off, whatever the last percent said", async () => {
    progressReply = { first_read_done: false, percent: 38 };
    const view = render(section(true));
    await act(async () => {});
    expect(bar()).toBeTruthy();
    view.rerender(section(false));
    expect(bar()).toBeNull();
    expect(below().textContent).toBe(KEEPS);
  });
});

describe("Settings › Data: clearing call history", () => {
  it("draws the row", () => {
    render(section());
    expect(screen.getByText("Clear call history")).toBeTruthy();
    expect(screen.getByText("Removes what Hanger has counted. Your session files are not changed.")).toBeTruthy();
    expect(screen.queryByText(CONFIRM)).toBeNull();
  });

  it("Clear… alone calls nothing", async () => {
    render(section());
    await press("Clear…");
    expect(screen.getByText(CONFIRM)).toBeTruthy();
    expect(calls("clear_usage_history")).toEqual([]);
  });

  it("Clear history calls clear_usage_history once and says Call history cleared.", async () => {
    render(section());
    await press("Clear…");
    await press("Clear history");
    expect(calls("clear_usage_history")).toEqual([["clear_usage_history"]]);
    expect(screen.getByText("Call history cleared.")).toBeTruthy();
    expect(screen.queryByText(CONFIRM)).toBeNull();
  });

  it("Cancel calls nothing", async () => {
    render(section());
    await press("Clear…");
    await press("Cancel");
    expect(screen.queryByText(CONFIRM)).toBeNull();
    expect(calls("clear_usage_history")).toEqual([]);
  });

  it("a rejected call shows Call history could not be cleared. and not the raw code", async () => {
    clearFails = true;
    render(section());
    await press("Clear…");
    await press("Clear history");
    expect(screen.getByText("Call history could not be cleared.")).toBeTruthy();
    expect(screen.queryByText("Call history cleared.")).toBeNull();
    expect(document.body.textContent).not.toContain("store_busy");
  });

  it("a second attempt drops the last result", async () => {
    render(section());
    await press("Clear…");
    await press("Clear history");
    await press("Clear…");
    expect(screen.queryByText("Call history cleared.")).toBeNull();
  });
});

describe("Settings › Data: an import in flight", () => {
  it("cannot be sent twice, and its actions come back if it fails", async () => {
    vi.mocked(pickOpen).mockResolvedValue("/tmp/backup.json");
    const button = (name: string) => screen.getByRole("button", { name }) as HTMLButtonElement;
    render(section());
    await press("Import…");
    await press("Confirm Import");
    expect(button("Confirm Import").disabled).toBe(true);
    expect(button("Cancel").disabled).toBe(true);
    await press("Confirm Import");
    expect(calls("import_preferences")).toHaveLength(1);

    await act(async () => rejectImport("disk full"));
    expect(screen.getByText("Import failed: disk full")).toBeTruthy();
    expect(button("Confirm Import").disabled).toBe(false);
    expect(button("Cancel").disabled).toBe(false);
    await press("Confirm Import");
    expect(calls("import_preferences")).toHaveLength(2);
  });
});

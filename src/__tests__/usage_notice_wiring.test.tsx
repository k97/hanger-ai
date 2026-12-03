// @vitest-environment happy-dom
/** The one-time usage notice in the shell: when App asks for the usage state and what
 *  each answer writes. A unit-level mock of the Tauri API: logic, not UI evidence. */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, waitFor, cleanup, act } from "@testing-library/react";
import App from "../App";
import { invoke as tauriInvoke } from "@tauri-apps/api/core";

vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(), error: vi.fn(), info: vi.fn(), debug: vi.fn(), trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: vi.fn(async () => "0.10.0") }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));

const mockPreferences: Record<string, string> = {};
let usageReply: { counting: boolean; notice_due: boolean } | null;
/** What a `set_preference` of this key waits for; unset keys answer at once. */
const writeGate: Record<string, Promise<void>> = {};
vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage: (raw: unknown) => void = () => {};
  },
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "get_preference") return mockPreferences[args?.key] ?? null;
    if (cmd === "set_preference") {
      await writeGate[args.key];
      mockPreferences[args.key] = String(args.value);
      return null;
    }
    if (cmd === "get_usage_state") return usageReply;
    if (cmd === "get_linked_directories") return [];
    if (cmd === "start_scan") return "mock-scan-id";
    return null;
  }),
}));

const SUMMARY = "Hanger now counts calls to your skills, MCP servers and subagents.";
const calls = (cmd: string) => vi.mocked(tauriInvoke).mock.calls.filter((c) => c[0] === cmd);
const usageWrites = () =>
  calls("set_preference")
    .map((c) => c[1] as { key: string; value: string })
    .filter((a) => a.key.startsWith("usage_"));
const press = async (name: string) => {
  const button = await screen.findByRole("button", { name });
  await act(async () => {
    fireEvent.click(button);
  });
};

beforeEach(() => {
  cleanup();
  vi.mocked(tauriInvoke).mockClear();
  for (const k of Object.keys(mockPreferences)) delete mockPreferences[k];
  for (const k of Object.keys(writeGate)) delete writeGate[k];
  Object.assign(mockPreferences, { onboarding_complete: "true", selected_sidebar_item: "profile" });
  usageReply = { counting: true, notice_due: true };
  vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
});
afterEach(() => cleanup());

describe("the usage notice in the shell", () => {
  it("appears for an onboarded user while the notice is due", async () => {
    render(<App />);
    expect(await screen.findByText(SUMMARY)).toBeTruthy();
    // Not Global's alone: it stays when the screen changes.
    fireEvent.click(screen.getByLabelText("Settings"));
    expect(await screen.findByRole("tablist", { name: "Settings sections" })).toBeTruthy();
    expect(screen.getByText(SUMMARY)).toBeTruthy();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  // A class contract only: happy-dom lays nothing out, so whether the 18 px reads right is a screenshot's to show.
  it("opens at the sheet's 18 px inset from its top rule", async () => {
    render(<App />);
    const wrapper = (await screen.findByText(SUMMARY)).closest('[class*="px-[18px]"]')!;
    expect(wrapper.className.split(/\s+/)).toContain("pt-[18px]");
  });

  it("does not call get_usage_state during onboarding", async () => {
    mockPreferences.onboarding_complete = "false";
    render(<App />);
    fireEvent.click(await screen.findByText("Get started"));
    expect(calls("get_usage_state")).toHaveLength(0);
    // And a new install is asked as soon as onboarding ends.
    await press("Continue");
    expect(await screen.findByText(SUMMARY)).toBeTruthy();
    expect(calls("get_usage_state")).toHaveLength(1);
  });

  it("OK writes only usage_notice_answered=true and the notice goes", async () => {
    render(<App />);
    await press("OK");
    await waitFor(() => expect(screen.queryByText(SUMMARY)).toBeNull());
    expect(usageWrites()).toEqual([{ key: "usage_notice_answered", value: "true" }]);
  });

  it("Turn off writes usage_counting=false before usage_notice_answered=true", async () => {
    let release!: () => void;
    writeGate.usage_counting = new Promise<void>((r) => (release = r));
    render(<App />);
    await press("Turn off");
    // The answer opens the reading gate, so it waits for the off switch to land.
    expect(usageWrites()).toEqual([{ key: "usage_counting", value: "false" }]);
    await act(async () => release());
    await waitFor(() => expect(screen.queryByText(SUMMARY)).toBeNull());
    expect(usageWrites()).toEqual([
      { key: "usage_counting", value: "false" },
      { key: "usage_notice_answered", value: "true" },
    ]);
  });

  it("a failed off switch leaves the notice unanswered and on screen", async () => {
    writeGate.usage_counting = Promise.reject(new Error("store busy"));
    writeGate.usage_counting.catch(() => {});
    render(<App />);
    await press("Turn off");
    expect(usageWrites()).toEqual([{ key: "usage_counting", value: "false" }]);
    expect(screen.getByText(SUMMARY)).toBeTruthy();
  });

  it("a Turn off that fails halfway shows what landed, and OK keeps it", async () => {
    Object.assign(mockPreferences, { selected_sidebar_item: "settings", settings_section: "data" });
    writeGate.usage_notice_answered = Promise.reject(new Error("store busy"));
    writeGate.usage_notice_answered.catch(() => {});
    render(<App />);
    const checked = () =>
      screen.getByRole("switch", { name: "Count calls from session files" }).getAttribute("aria-checked");
    await screen.findByText(SUMMARY);
    await waitFor(() => expect(checked()).toBe("true"));
    await press("Turn off");
    expect(mockPreferences.usage_counting).toBe("false");
    expect(checked()).toBe("false");
    expect(screen.getByText(SUMMARY)).toBeTruthy();
    delete writeGate.usage_notice_answered;
    await press("OK");
    await waitFor(() => expect(screen.queryByText(SUMMARY)).toBeNull());
    expect(checked()).toBe("false");
  });

  const buttonDisabled = (name: string) => (screen.getByRole("button", { name }) as HTMLButtonElement).disabled;

  it.each([
    ["Turn off", "usage_counting"],
    ["OK", "usage_notice_answered"],
  ])("while %s is being written neither answer can be pressed", async (name, key) => {
    let release!: () => void;
    writeGate[key] = new Promise<void>((r) => (release = r));
    render(<App />);
    await press(name);
    expect([buttonDisabled("OK"), buttonDisabled("Turn off")]).toEqual([true, true]);
    const written = usageWrites();
    await press("OK");
    await press("Turn off");
    expect(usageWrites()).toEqual(written);
    await act(async () => release());
    await waitFor(() => expect(screen.queryByText(SUMMARY)).toBeNull());
  });

  it("a failed write hands both answers back", async () => {
    let fail!: (e: Error) => void;
    writeGate.usage_notice_answered = new Promise<void>((_, reject) => (fail = reject));
    render(<App />);
    await press("OK");
    await act(async () => fail(new Error("store busy")));
    expect([buttonDisabled("OK"), buttonDisabled("Turn off")]).toEqual([false, false]);
  });

  it("answering with Permissions open asks for the report again", async () => {
    Object.assign(mockPreferences, { selected_sidebar_item: "settings", settings_section: "permissions" });
    render(<App />);
    await screen.findByText(SUMMARY);
    await act(async () => {});
    const asked = calls("get_permission_report").length;
    expect(asked).toBeGreaterThan(0);
    await press("OK");
    await waitFor(() => expect(calls("get_permission_report")).toHaveLength(asked + 1));
  });

  it("shows nothing when the state call answers null", async () => {
    usageReply = null;
    render(<App />);
    await waitFor(() => expect(calls("get_usage_state")).toHaveLength(1));
    await screen.findByLabelText("Settings");
    expect(screen.queryByText(SUMMARY)).toBeNull();
  });
});

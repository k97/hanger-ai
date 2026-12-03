// @vitest-environment happy-dom
/** Settings › Permissions over a mocked Tauri API: logic, not UI evidence. The two backend
 *  commands are built on another branch, so every reply here is the interface's, not a producer's. */
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup, act, within } from "@testing-library/react";
import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import { listen } from "@tauri-apps/api/event";
import { cloneElement } from "react";
import App from "../../App";
import PermissionsSection from "./PermissionsSection";
import type { PermissionRow, PermissionState } from "../../types/usage";

vi.mock("@tauri-apps/plugin-log", () => ({
  warn: vi.fn(), error: vi.fn(), info: vi.fn(), debug: vi.fn(), trace: vi.fn(),
  attachConsole: vi.fn(() => Promise.resolve(() => {})),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: vi.fn(async () => "0.10.0") }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/plugin-opener", () => ({
  openPath: vi.fn(async () => {}),
  openUrl: vi.fn(async () => {}),
  revealItemInDir: vi.fn(async () => {}),
}));

let report: PermissionRow[] | null;
let keys: { provider: string; state: string }[] | null;
const mockPreferences: Record<string, string> = {};
/** What `set_preference` waits for before it lands. */
let writeGate: Promise<void> | null;
vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage: (raw: unknown) => void = () => {};
  },
  invoke: vi.fn(async (cmd: string, args?: any) => {
    if (cmd === "get_permission_report") return report;
    if (cmd === "get_ai_key_status") return keys;
    if (cmd === "get_preference") return mockPreferences[args?.key] ?? null;
    if (cmd === "set_preference") {
      await writeGate;
      mockPreferences[args.key] = String(args.value);
      return null;
    }
    if (cmd === "get_usage_state") return { counting: mockPreferences.usage_counting !== "false", notice_due: false };
    if (cmd === "get_linked_directories") return [];
    if (cmd === "start_scan") return "mock-scan-id";
    return null;
  }),
}));

const calls = (cmd: string) => vi.mocked(tauriInvoke).mock.calls.filter((c) => c[0] === cmd);
const row = (id: PermissionRow["id"], state: PermissionState | null, over: Partial<PermissionRow> = {}): PermissionRow => ({
  id,
  state,
  paths: [],
  reveal: null,
  ...over,
});
const healthy = () => [row("sessions", "reading"), row("engines", "reading"), row("repositories", "allowed")];
const noKeys = () => ["anthropic", "openai", "gemini"].map((provider) => ({ provider, state: "none" }));

const LABELS = {
  sessions: "Session files",
  engines: "Engine folders",
  repositories: "Repositories in protected folders",
} as const;
/** A settings row: its label's column, then the line holding that and the control. */
const rowOf = (label: string) => screen.getByText(label).parentElement!.parentElement!;
const buttonsIn = (el: HTMLElement) => within(el).queryAllByRole("button").map((b) => b.textContent);
const press = async (el: HTMLElement) => {
  await act(async () => {
    fireEvent.click(el);
  });
};

const onUsageCounting = vi.fn();
const onSection = vi.fn();
const section = (usageCounting = true) => (
  <PermissionsSection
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
    onSection={onSection}
  />
);
const draw = async (usageCounting = true) => {
  const view = render(section(usageCounting));
  await act(async () => {});
  return view;
};

beforeEach(() => {
  vi.mocked(tauriInvoke).mockClear();
  vi.mocked(revealItemInDir).mockClear();
  onUsageCounting.mockClear();
  onSection.mockClear();
  report = healthy();
  keys = noKeys();
  writeGate = null;
  for (const k of Object.keys(mockPreferences)) delete mockPreferences[k];
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("Settings › Permissions: what each row says", () => {
  it("draws the two groups, the four rows and the footer", async () => {
    await draw();
    const mine = screen.getByRole("group", { name: "From your engines" });
    expect(within(mine).getByText("Session files")).toBeTruthy();
    expect(within(mine).getByText("Counts which skills, MCP servers and subagents are called.")).toBeTruthy();
    expect(within(mine).getByText("Engine folders")).toBeTruthy();
    expect(within(mine).getByText("Skills, rules, subagents and MCP server configs.")).toBeTruthy();
    const optional = screen.getByRole("group", { name: "Only if you use them" });
    expect(within(optional).getByText("Repositories in protected folders")).toBeTruthy();
    expect(within(optional).getByText("Documents, Desktop and Downloads.")).toBeTruthy();
    expect(within(optional).getByText("Keychain")).toBeTruthy();
    expect(within(optional).getByText("Keys for Ask.")).toBeTruthy();
    expect(screen.getByText("Hanger does not ask for Full Disk Access.")).toBeTruthy();
  });

  const STATES: [PermissionState, string, string | null][] = [
    ["reading", "Reading", null],
    ["turned_off", "Turned off", "Turn on"],
    ["blocked_by_macos", "Blocked by macOS", "System Settings"],
    ["blocked", "Blocked", "System Settings"],
    ["not_readable", "Not readable", "Reveal"],
    ["allowed", "Allowed", null],
    ["not_checked_yet", "Not checked yet", null],
    ["nothing_to_read", "Nothing to read", null],
  ];
  const TABLE = (Object.keys(LABELS) as PermissionRow["id"][]).flatMap((id) =>
    STATES.map(([state, text, button]) => ({ id, state, text, button })),
  );

  it.each(TABLE)("$id $state reads $text, with its one action or none", async ({ id, state, text, button }) => {
    report = [row(id, state, { paths: ["/p"], reveal: "/p" })];
    await draw();
    const el = rowOf(LABELS[id]);
    expect(within(el).getByText(text)).toBeTruthy();
    expect(buttonsIn(el)).toEqual(button ? [button] : []);
  });

  it.each(Object.keys(LABELS) as PermissionRow["id"][])("%s with a null state claims nothing", async (id) => {
    report = [row(id, null)];
    await draw();
    const el = rowOf(LABELS[id]);
    // The label and the description, and nothing in the control.
    expect(el.lastElementChild!.textContent).toBe("");
    expect(el.textContent).not.toMatch(/Reading|Allowed/);
    expect(buttonsIn(el)).toEqual([]);
  });

  it("a path outside home, with nothing to reveal, offers no Reveal", async () => {
    report = [row("engines", "not_readable", { paths: ["<sanitised>/x"], reveal: null })];
    await draw();
    expect(buttonsIn(rowOf(LABELS.engines))).toEqual([]);
  });
});

describe("Settings › Permissions: the banner and the actions", () => {
  const BANNER = "Hanger could not read some of these.";

  it("a banner row that names no folder draws no empty list", async () => {
    report = [row("sessions", "blocked")];
    await draw();
    await press(screen.getByRole("button", { name: BANNER }));
    expect(screen.getByRole("button", { name: BANNER }).getAttribute("aria-expanded")).toBe("true");
    expect(screen.queryByRole("list")).toBeNull();
  });

  it("a blocked row draws one banner, a healthy report none", async () => {
    await draw();
    expect(screen.queryByRole("button", { name: BANNER })).toBeNull();
    cleanup();
    report = [
      row("sessions", "blocked_by_macos", { paths: ["/home/a"] }),
      row("engines", "not_readable", { paths: ["/home/b"] }),
      row("repositories", "blocked", { paths: ["/home/c"] }),
    ];
    await draw();
    const banners = screen.getAllByRole("button", { name: BANNER });
    expect(banners).toHaveLength(1);
    await press(banners[0]);
    for (const p of ["/home/a", "/home/b", "/home/c"]) expect(screen.getByText(p)).toBeTruthy();
  });

  it.each(["blocked_by_macos", "blocked", "not_readable"] as const)("%s alone draws the banner", async (state) => {
    report = [row("sessions", state, { paths: ["/home/a"] })];
    await draw();
    expect(screen.getByRole("button", { name: BANNER })).toBeTruthy();
  });

  it("Turn on asks for counting", async () => {
    report = [row("sessions", "turned_off")];
    await draw(false);
    await press(screen.getByRole("button", { name: "Turn on" }));
    expect(onUsageCounting.mock.calls).toEqual([[true]]);
  });

  it("System Settings calls open_privacy_settings with no arguments", async () => {
    report = [row("engines", "blocked", { paths: ["/home/b"] })];
    await draw();
    await press(screen.getByRole("button", { name: "System Settings" }));
    expect(calls("open_privacy_settings")).toEqual([["open_privacy_settings"]]);
  });

  it("Reveal reveals row.reveal", async () => {
    report = [row("sessions", "not_readable", { paths: ["/home/a", "/home/b"], reveal: "/home/a" })];
    await draw();
    await press(screen.getByRole("button", { name: "Reveal" }));
    expect(vi.mocked(revealItemInDir).mock.calls).toEqual([["/home/a"]]);
  });
});

describe("Settings › Permissions: the Keychain row", () => {
  it("a saved Keychain key reads Key saved", async () => {
    keys = [...noKeys().slice(0, 2), { provider: "gemini", state: "keychain" }];
    await draw();
    const el = rowOf("Keychain");
    expect(within(el).getByText("Key saved")).toBeTruthy();
    expect(buttonsIn(el)).toEqual([]);
  });

  it("no saved key reads No saved key found and offers Open AI keys", async () => {
    // A shell key is not a saved one.
    keys = [{ provider: "anthropic", state: "shell" }, ...noKeys().slice(1)];
    await draw();
    const el = rowOf("Keychain");
    expect(within(el).getByText("No saved key found")).toBeTruthy();
    await press(within(el).getByRole("button", { name: "Open AI keys" }));
    expect(onSection.mock.calls).toEqual([["ai-keys"]]);
  });

  it("says nothing until the call answers with every provider", async () => {
    keys = null;
    await draw();
    expect(rowOf("Keychain").lastElementChild!.textContent).toBe("");
  });

  it("the key status is asked once across a focus refetch", async () => {
    const view = await draw();
    await act(async () => {
      window.dispatchEvent(new Event("focus"));
    });
    view.rerender(section(false));
    await act(async () => {});
    expect(calls("get_permission_report")).toHaveLength(3);
    expect(calls("get_ai_key_status")).toHaveLength(1);
  });
});

describe("Settings › Permissions: when the report is asked again", () => {
  const wait = (ms: number) =>
    act(async () => {
      await vi.advanceTimersByTimeAsync(ms);
    });

  it("polling stops after 30 s and never runs while counting is off", async () => {
    vi.useFakeTimers();
    report = [row("engines", null)];
    await draw();
    await wait(30_000);
    expect(calls("get_permission_report")).toHaveLength(16);
    await wait(60_000);
    expect(calls("get_permission_report")).toHaveLength(16);
    cleanup();
    vi.mocked(tauriInvoke).mockClear();
    await draw(false);
    await wait(60_000);
    expect(calls("get_permission_report")).toHaveLength(1);
  });

  it("polling stops once every row has a state", async () => {
    vi.useFakeTimers();
    report = [row("sessions", null)];
    await draw();
    report = healthy();
    await wait(30_000);
    expect(calls("get_permission_report")).toHaveLength(2);
    expect(within(rowOf(LABELS.sessions)).getByText("Reading")).toBeTruthy();
  });

  it.each([
    ["the notice is answered", { usageNoticeDue: true }, { usageNoticeDue: false }],
    ["a scan finishes", { scannedAt: null }, { scannedAt: new Date(0) }],
  ])("when %s after the window closed, the report is asked and polled again", async (_, before, after) => {
    vi.useFakeTimers();
    report = [row("sessions", null)];
    const view = render(cloneElement(section(), before));
    await wait(40_000);
    const asked = calls("get_permission_report").length;
    view.rerender(cloneElement(section(), after));
    await wait(0);
    expect(calls("get_permission_report")).toHaveLength(asked + 1);
    report = healthy();
    await wait(2_000);
    expect(calls("get_permission_report")).toHaveLength(asked + 2);
    expect(within(rowOf(LABELS.sessions)).getByText("Reading")).toBeTruthy();
  });

  it("in the shell, a finished scan asks for the report again", async () => {
    vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
    Object.assign(mockPreferences, {
      onboarding_complete: "true",
      selected_sidebar_item: "settings",
      settings_section: "permissions",
    });
    vi.mocked(listen).mockClear();
    render(<App />);
    await screen.findAllByText("Reading");
    await act(async () => {});
    const asked = calls("get_permission_report").length;
    const scanDone = vi.mocked(listen).mock.calls.find((c) => c[0] === "scan://complete")![1];
    const inventory = { agents: [], skills: [], tools: [], rules: [], subagents: [], project_scans: [] };
    await act(async () => {
      void scanDone({ payload: { inventory } } as never);
    });
    expect(calls("get_permission_report")).toHaveLength(asked + 1);
  });

  it("in the shell, Turn on writes the preference and asks again only once it has landed", async () => {
    vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
    Object.assign(mockPreferences, {
      onboarding_complete: "true",
      selected_sidebar_item: "settings",
      settings_section: "permissions",
      usage_counting: "false",
    });
    report = [row("sessions", "turned_off")];
    let release!: () => void;
    writeGate = new Promise<void>((r) => (release = r));
    render(<App />);
    const turnOn = await screen.findByRole("button", { name: "Turn on" });
    await act(async () => {});
    const asked = calls("get_permission_report").length;
    await press(turnOn);
    expect(calls("set_preference").map((c) => c[1])).toContainEqual({ key: "usage_counting", value: "true" });
    expect(calls("get_permission_report")).toHaveLength(asked);
    report = healthy();
    await act(async () => release());
    expect(calls("get_permission_report")).toHaveLength(asked + 1);
    expect(within(rowOf(LABELS.sessions)).getByText("Reading")).toBeTruthy();
  });
});

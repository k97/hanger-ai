// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent, waitFor, act } from "@testing-library/react";
import Flyout from "./Flyout";
import { Inventory } from "../App";

/**
 * The Agent tab beside Content and Details (option C of
 * docs/plans/2026-11-28-phaseB-surface-layout.md). A unit-level mock of the
 * Tauri API: these are logic checks, not UI evidence. Layout stays with the
 * screenshots stage.
 */

const invoke = vi.fn();
let channel: { onmessage: (raw: unknown) => void } | null = null;
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: unknown) => invoke(cmd, args),
  Channel: class {
    onmessage: (raw: unknown) => void = () => {};
    constructor() {
      // eslint-disable-next-line @typescript-eslint/no-this-alias
      channel = this;
    }
  },
}));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn(), openPath: vi.fn(), revealItemInDir: vi.fn() }));

const SKILL = "/Users/x/.claude/skills/agent-browser";
const KEY = "/Users/x/.claude.json:spades-audio";

const inventory: Inventory = {
  agents: [],
  skills: [{ id: "1", name: "agent-browser", description: "", version: "1", path: SKILL, scope: { Global: { agent: "claude" } } }] as never,
  tools: [
    {
      id: KEY, name: "spades-audio", command: "node", launch_display: "node index.js", transport: "stdio",
      config_path: "/Users/x/.claude.json", scope: { Global: { agent: "claude-code" } }, owning_agent: "claude-code", drifted: false,
    },
  ] as never,
  rules: [],
  subagents: [],
  project_scans: [],
};

const skill = { name: "agent-browser", category: "Skills", path: SKILL };
const server = { name: "spades-audio", category: "Tools", path: "/Users/x/.claude.json", id: KEY };

const host = { resolveAsset: () => null, resolveEngine: () => null, pending: null, onDecide: () => {}, isBusy: () => false, onOpenSettings: () => {} };

const panel = (asset: unknown, ask = false, handled: () => void = () => {}, annotated?: (id: string) => boolean) => (
  <Flyout
    onOpenConfig={() => {}}
    inventory={inventory}
    selectedAsset={asset as never}
    screen="profile"
    mcpProcesses={[]}
    linkedProjects={[]}
    onRefresh={() => {}}
    agentHost={host}
    agentAnnotated={annotated}
    agentAsk={ask}
    onAgentAskHandled={handled}
  />
);

const calls = (cmd: string) => invoke.mock.calls.filter((c) => c[0] === cmd);
const agentTab = () => screen.getByRole("tab", { name: "Agent" });
const selected = (name: string) => screen.getByRole("tab", { name }).getAttribute("aria-selected") === "true";

beforeEach(() => {
  invoke.mockReset();
  invoke.mockImplementation((cmd: string) => {
    if (cmd === "mcp_cached_probe") return Promise.resolve({ result: null, verifiedAt: null, fromCache: false, declined: false });
    if (cmd === "read_asset_body")
      return Promise.resolve({ path: `${SKILL}/SKILL.md`, text: "# a", bytes: 3, lines: 1, estimated_tokens: 1, always_on_bytes: null, always_on_estimated_tokens: null, modified_ms: null });
    if (cmd === "list_asset_dir") return Promise.resolve([]);
    if (cmd === "get_agent_setup") {
      return Promise.resolve({ providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, { provider: "openai", state: "none", model: null }, { provider: "gemini", state: "none", model: null }], selected: "anthropic", busy: false });
    }
    return Promise.resolve(null);
  });
});
afterEach(cleanup);

describe("Flyout — the Agent tab is drawn only where an ask can start", () => {
  it("an asset with no annotation has no Agent tab, and one with an annotation has", async () => {
    render(panel(skill, false, () => {}, () => false));
    await screen.findByRole("tab", { name: "Details" });
    expect(screen.queryByRole("tab", { name: "Agent" })).toBeNull();
    cleanup();
    render(panel(skill, false, () => {}, (id) => id === SKILL));
    expect(await screen.findByRole("tab", { name: "Agent" })).toBeTruthy();
  });

  it("an MCP server is asked about by its first annotated registration", async () => {
    render(panel(server, false, () => {}, () => false));
    await screen.findByRole("tab", { name: "Details" });
    expect(screen.queryByRole("tab", { name: "Agent" })).toBeNull();
    cleanup();
    render(panel(server, false, () => {}, (id) => id === KEY));
    expect(await screen.findByRole("tab", { name: "Agent" })).toBeTruthy();
  });
});

describe("Flyout — the Agent tab", () => {
  it("asks the setup only when the tab is opened, once, and not again as tabs are switched", async () => {
    render(panel(skill));
    await screen.findByRole("tab", { name: "Details" });
    await new Promise((r) => setTimeout(r, 20));
    expect(calls("get_agent_setup")).toHaveLength(0);

    fireEvent.click(agentTab());
    await waitFor(() => expect(calls("get_agent_setup")).toHaveLength(1));
    expect(screen.getByText("agent-browser", { selector: "span" })).toBeTruthy();

    fireEvent.click(screen.getByRole("tab", { name: "Details" }));
    fireEvent.click(screen.getByRole("tab", { name: "Content" }));
    fireEvent.click(agentTab());
    await new Promise((r) => setTimeout(r, 20));
    expect(calls("get_agent_setup")).toHaveLength(1);
  });

  it("asks again for another asset, whose subject differs", async () => {
    const { rerender } = render(panel(skill));
    fireEvent.click(await screen.findByRole("tab", { name: "Agent" }));
    await waitFor(() => expect(calls("get_agent_setup")).toHaveLength(1));
    rerender(panel({ ...skill, name: "other", path: "/Users/x/.claude/skills/other" }));
    await waitFor(() => expect(calls("get_agent_setup")).toHaveLength(2));
  });

  it("is on an MCP server's panel too, and the tab survives the swap to a skill", async () => {
    const { rerender } = render(panel(server));
    fireEvent.click(await screen.findByRole("tab", { name: "Agent" }));
    expect(selected("Agent")).toBe(true);
    rerender(panel(skill));
    await waitFor(() => expect(selected("Agent")).toBe(true));
  });

  it("opens on the Agent tab when an Ask about is pending, even on the first mount, and reports it handled", async () => {
    const handled = vi.fn();
    render(panel(skill, true, handled));
    await waitFor(() => expect(selected("Agent")).toBe(true));
    await waitFor(() => expect(handled).toHaveBeenCalled());
  });

  it("draws no Agent tab without an agent host", async () => {
    render(
      <Flyout onOpenConfig={() => {}} inventory={inventory} selectedAsset={skill as never} screen="profile" mcpProcesses={[]} linkedProjects={[]} onRefresh={() => {}} />,
    );
    await screen.findByRole("tab", { name: "Details" });
    expect(screen.queryByRole("tab", { name: "Agent" })).toBeNull();
  });

  it("a remount after the ask was handled stays on Content with no setup call; a second ask opens Agent again", async () => {
    const first = render(panel(skill, true));
    await waitFor(() => expect(selected("Agent")).toBe(true));
    first.unmount();
    invoke.mockClear();
    const second = render(panel(skill, false));
    await screen.findByRole("tab", { name: "Details" });
    expect(selected("Content")).toBe(true);
    await new Promise((r) => setTimeout(r, 20));
    expect(calls("get_agent_setup")).toHaveLength(0);
    second.rerender(panel(skill, true));
    await waitFor(() => expect(selected("Agent")).toBe(true));
  });

  it("a hidden Agent tab neither asks the setup nor cancels when the selection changes; the next visit asks once", async () => {
    const { rerender } = render(panel(skill));
    fireEvent.click(await screen.findByRole("tab", { name: "Agent" }));
    await waitFor(() => expect(calls("get_agent_setup")).toHaveLength(1));
    fireEvent.click(screen.getByRole("tab", { name: "Content" }));
    rerender(panel({ ...skill, name: "other", path: "/Users/x/.claude/skills/other" }));
    await new Promise((r) => setTimeout(r, 20));
    expect(calls("get_agent_setup")).toHaveLength(1);
    expect(calls("cancel_agent_run")).toHaveLength(0);
    fireEvent.click(agentTab());
    await waitFor(() => expect(calls("get_agent_setup")).toHaveLength(2));
    await new Promise((r) => setTimeout(r, 20));
    expect(calls("get_agent_setup")).toHaveLength(2);
  });

  it("a live run survives flipping Details, Agent and Content", async () => {
    invoke.mockImplementation((cmd: string) => {
      if (cmd === "get_agent_setup")
        return Promise.resolve({ providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, { provider: "openai", state: "none", model: null }, { provider: "gemini", state: "none", model: null }], selected: "anthropic", busy: false });
      if (cmd === "start_agent_run") return new Promise(() => {});
      if (cmd === "read_asset_body") return Promise.resolve(null);
      if (cmd === "list_asset_dir") return Promise.resolve([]);
      return Promise.resolve(null);
    });
    render(panel(skill));
    fireEvent.click(await screen.findByRole("tab", { name: "Agent" }));
    const field = await screen.findByRole("textbox");
    await waitFor(() => expect((screen.getByRole("button", { name: "Ask" }) as HTMLButtonElement).disabled).toBe(false));
    fireEvent.change(field, { target: { value: "what is this" } });
    fireEvent.click(screen.getByRole("button", { name: "Ask" }));
    await waitFor(() => expect(calls("start_agent_run")).toHaveLength(1));
    act(() => channel!.onmessage({ kind: "started", run_id: "run-1" }));
    await screen.findByRole("button", { name: "Cancel" });

    fireEvent.click(screen.getByRole("tab", { name: "Details" }));
    fireEvent.click(agentTab());
    fireEvent.click(screen.getByRole("tab", { name: "Content" }));
    fireEvent.click(agentTab());
    expect(calls("cancel_agent_run")).toHaveLength(0);
    expect(screen.getByRole("button", { name: "Cancel" })).toBeTruthy();
    expect(calls("get_agent_setup")).toHaveLength(1);
  });
});

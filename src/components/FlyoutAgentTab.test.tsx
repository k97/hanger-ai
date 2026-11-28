// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent, waitFor } from "@testing-library/react";
import Flyout from "./Flyout";
import { Inventory } from "../App";

/**
 * The Agent tab beside Content and Details (option C of
 * docs/plans/2026-11-28-phaseB-surface-layout.md). A unit-level mock of the
 * Tauri API: these are logic checks, not UI evidence. Layout stays with the
 * screenshots stage.
 */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: unknown) => invoke(cmd, args),
  Channel: class {
    onmessage: (raw: unknown) => void = () => {};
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

const host = { resolveAsset: () => null, resolveEngine: () => null, pending: null, onDecide: () => {}, isBusy: () => false };

const panel = (asset: unknown, nonce = 0) => (
  <Flyout
    onOpenConfig={() => {}}
    inventory={inventory}
    selectedAsset={asset as never}
    screen="profile"
    mcpProcesses={[]}
    linkedProjects={[]}
    onRefresh={() => {}}
    agentHost={host}
    agentNonce={nonce}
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
    if (cmd === "get_agent_readiness") {
      return Promise.resolve({ engine_id: "claude-code", installed: true, version: "2.1.340", version_ok: true, key: "shell", signed_in_with_subscription: false, busy: false });
    }
    return Promise.resolve(null);
  });
});
afterEach(cleanup);

describe("Flyout — the Agent tab", () => {
  it("asks readiness only when the tab is opened, once, and not again as tabs are switched", async () => {
    render(panel(skill));
    await screen.findByRole("tab", { name: "Details" });
    await new Promise((r) => setTimeout(r, 20));
    expect(calls("get_agent_readiness")).toHaveLength(0);

    fireEvent.click(agentTab());
    await waitFor(() => expect(calls("get_agent_readiness")).toHaveLength(1));
    expect(screen.getByText("agent-browser", { selector: "span" })).toBeTruthy();

    fireEvent.click(screen.getByRole("tab", { name: "Details" }));
    fireEvent.click(screen.getByRole("tab", { name: "Content" }));
    fireEvent.click(agentTab());
    await new Promise((r) => setTimeout(r, 20));
    expect(calls("get_agent_readiness")).toHaveLength(1);
  });

  it("asks again for another asset, whose subject differs", async () => {
    const { rerender } = render(panel(skill));
    fireEvent.click(await screen.findByRole("tab", { name: "Agent" }));
    await waitFor(() => expect(calls("get_agent_readiness")).toHaveLength(1));
    rerender(panel({ ...skill, name: "other", path: "/Users/x/.claude/skills/other" }));
    await waitFor(() => expect(calls("get_agent_readiness")).toHaveLength(2));
  });

  it("is on an MCP server's panel too, and the tab survives the swap to a skill", async () => {
    const { rerender } = render(panel(server));
    fireEvent.click(await screen.findByRole("tab", { name: "Agent" }));
    expect(selected("Agent")).toBe(true);
    rerender(panel(skill));
    await waitFor(() => expect(selected("Agent")).toBe(true));
  });

  it("opens on the Agent tab when the palette's Ask about nonce ticks", async () => {
    const { rerender } = render(panel(skill, 0));
    await screen.findByRole("tab", { name: "Agent" });
    expect(selected("Content")).toBe(true);
    rerender(panel(skill, 1));
    await waitFor(() => expect(selected("Agent")).toBe(true));
  });

  it("draws no Agent tab without an agent host", async () => {
    render(
      <Flyout onOpenConfig={() => {}} inventory={inventory} selectedAsset={skill as never} screen="profile" mcpProcesses={[]} linkedProjects={[]} onRefresh={() => {}} />,
    );
    await screen.findByRole("tab", { name: "Details" });
    expect(screen.queryByRole("tab", { name: "Agent" })).toBeNull();
  });
});

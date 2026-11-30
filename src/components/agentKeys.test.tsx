// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent, waitFor } from "@testing-library/react";
import Flyout from "./Flyout";
import { Inventory } from "../App";
import { annotatedKey } from "../utils/agentKeys";

/**
 * Which key an Agent tab asks about, per kind. The shapes are what annotations.rs
 * emits as `asset_path` (`abs_path` of the stored asset): a skill's directory, a
 * rule's or subagent's file, an MCP registration's `config_path:name`. Logic only;
 * the tab's layout is for the screenshots.
 */
const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: unknown) => invoke(cmd, args),
  Channel: class {
    onmessage: (raw: unknown) => void = () => {};
  },
}));
vi.mock("@tauri-apps/plugin-opener", () => ({ openUrl: vi.fn(), openPath: vi.fn(), revealItemInDir: vi.fn() }));

const SKILL_DIR = "/Users/x/.claude/skills/agent-browser";
const RULE = "/Users/x/.claude/rules/style.md";
const AGENT = "/Users/x/.claude/agents/reviewer.md";
const CONFIG = "/Users/x/.claude.json";
const KEY = `${CONFIG}:spades-audio`;

const inventory = {
  agents: [], skills: [], rules: [], subagents: [], project_scans: [],
  tools: [{ id: KEY, name: "spades-audio", command: "node", launch_display: "node i.js", transport: "stdio", config_path: CONFIG, scope: { Global: { agent: "claude-code" } }, owning_agent: "claude-code", drifted: false }],
} as unknown as Inventory;

const host = { resolveAsset: () => null, resolveEngine: () => null, pending: null, onDecide: () => {}, isBusy: () => false, onOpenSettings: () => {} };
const panel = (asset: unknown, keys: string[]) => (
  <Flyout
    onOpenConfig={() => {}} inventory={inventory} selectedAsset={asset as never} screen="profile"
    mcpProcesses={[]} linkedProjects={[]} onRefresh={() => {}} agentHost={host}
    agentAnnotated={(id) => keys.includes(id)}
  />
);

const kinds = [
  { kind: "skill", asset: { name: "agent-browser", category: "Skills", path: SKILL_DIR }, key: SKILL_DIR },
  { kind: "skill selected by its SKILL.md", asset: { name: "agent-browser", category: "Skills", path: `${SKILL_DIR}/SKILL.md` }, key: SKILL_DIR },
  { kind: "rule", asset: { name: "style", category: "Rules", path: RULE }, key: RULE },
  { kind: "subagent", asset: { name: "reviewer", category: "Subagents", path: AGENT }, key: AGENT },
  { kind: "MCP server", asset: { name: "spades-audio", category: "Tools", path: CONFIG, id: KEY }, key: KEY },
];

beforeEach(() => {
  invoke.mockReset();
  invoke.mockImplementation((cmd: string) => {
    if (cmd === "get_agent_setup")
      return Promise.resolve({ providers: [{ provider: "anthropic", state: "keychain", model: "model-a" }, { provider: "openai", state: "none", model: null }, { provider: "gemini", state: "none", model: null }], selected: "anthropic", busy: false });
    if (cmd === "mcp_cached_probe") return Promise.resolve({ result: null, verifiedAt: null, fromCache: false, declined: false });
    if (cmd === "list_asset_dir") return Promise.resolve([]);
    return Promise.resolve(null);
  });
});
afterEach(cleanup);

describe("the Agent tab, per kind, for an annotation keyed the way the backend keys it", () => {
  for (const { kind, asset, key } of kinds) {
    it(`${kind}: the tab appears, and the run's subject is the annotation key`, async () => {
      render(panel(asset, [key]));
      fireEvent.click(await screen.findByRole("tab", { name: "Agent" }));
      await waitFor(() => expect((screen.getByRole("button", { name: "Ask" }) as HTMLButtonElement).disabled).toBe(false));
      fireEvent.change(await screen.findByRole("textbox"), { target: { value: "what is this" } });
      fireEvent.click(screen.getByRole("button", { name: "Ask" }));
      await waitFor(() => expect(invoke.mock.calls.some((c) => c[0] === "start_agent_run")).toBe(true));
      const args = invoke.mock.calls.find((c) => c[0] === "start_agent_run")![1] as { subject: unknown };
      expect(args.subject).toEqual({ kind: "asset", asset_id: key });
    });

    it(`${kind}: no tab when the backend has no annotation`, async () => {
      render(panel(asset, []));
      await screen.findByRole("tab", { name: "Details" });
      expect(screen.queryByRole("tab", { name: "Agent" })).toBeNull();
    });
  }
});

describe("annotatedKey", () => {
  it("falls back from a SKILL.md path to its directory, and answers nothing for a miss", () => {
    const has = (k: string) => k === SKILL_DIR;
    expect(annotatedKey(has, `${SKILL_DIR}/SKILL.md`)).toBe(SKILL_DIR);
    expect(annotatedKey(has, SKILL_DIR)).toBe(SKILL_DIR);
    expect(annotatedKey(has, "/elsewhere")).toBeUndefined();
  });
});

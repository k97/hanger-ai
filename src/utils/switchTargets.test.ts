import { describe, it, expect } from "vitest";
import type { ContextItem, EngineContext } from "../types/engineContext";
import { declaredNamed, proposalPlace, switchRequestFor, switchableNamed, tileTarget } from "./switchTargets";
import type { Change, Preview } from "../types/mcpProposals";

/** docs/ipc.md entry 15's item shape. */
const item = (over: Partial<ContextItem> & Pick<ContextItem, "key" | "name">): ContextItem =>
  ({
    tier: "global",
    config_path: "~/.codex/config.toml",
    state: "on",
    read_only: null,
    estimated_tokens: null,
    tool_count: null,
    ...over,
  }) as ContextItem;

/** `engine_key` as the backend sends it: `McpHost::engine_key`, hyphens to
 *  underscores. */
const context = (
  engine_id: string,
  items: ContextItem[],
  switches_by_name = false,
  engine_key: string | null = engine_id.replace(/-/g, "_")
): EngineContext => ({
  engine_id,
  engine_key,
  engine_name: `Engine ${engine_id}`,
  applies: null,
  switches_by_name,
  can_add_servers: false, can_add_servers_in_project: false,
  items,
  on_count: 0,
  off_count: 0,
  measured_on_count: 0,
  on_tokens_measured: 0,
});

const CODEX = context("codex", [
  item({ key: "/u/.codex/config.toml:alpha", name: "alpha" }),
  item({ key: "/u/.codex/config.toml:beta", name: "beta", state: "off" }),
  item({ key: "/u/.codex/config.toml:alpine", name: "alpine", read_only: "managed_by_plugin" }),
]);
const GEMINI = context(
  "gemini",
  [
    item({ key: "/u/.gemini/settings.json:alpha", name: "alpha", config_path: "~/.gemini/settings.json" }),
    item({ key: "/w/.gemini/settings.json:alpha", name: "alpha", tier: "project", read_only: "switches_by_name_everywhere" }),
  ],
  true
);
const CLAUDE = context("claude-code", [
  item({ key: "/u/.claude.json:alpha", name: "alpha", tier: "user", config_path: "~/.claude.json" }),
  item({ key: "/u/.mcp.json:alpha", name: "alpha", config_path: "~/.mcp.json" }),
]);

describe("switchRequestFor", () => {
  it("asks for the other state, naming the engine, the key, the server and its file", () => {
    expect(switchRequestFor({ ctx: CODEX, item: CODEX.items[0] })).toEqual({
      engineId: "codex",
      engineName: "Engine codex",
      key: "/u/.codex/config.toml:alpha",
      serverName: "alpha",
      file: "~/.codex/config.toml",
      enabled: false,
    });
    expect(switchRequestFor({ ctx: CODEX, item: CODEX.items[1] }).enabled).toBe(true);
  });
});

describe("switchableNamed (⌘K)", () => {
  it("finds every switchable item whose name holds the query, in any case, in context order", () => {
    const found = switchableNamed([CODEX, GEMINI], "AL");
    expect(found.map((t) => `${t.ctx.engine_id}:${t.item.key}`)).toEqual([
      "codex:/u/.codex/config.toml:alpha",
      "gemini:/u/.gemini/settings.json:alpha",
    ]);
  });

  it("finds nothing for an empty query", () => {
    expect(switchableNamed([CODEX], "")).toEqual([]);
  });
});

describe("tileTarget (a reach tile on an MCP servers row)", () => {
  const all = [CODEX, GEMINI, CLAUDE];

  it("is the tile engine's item whose key is the row's registration", () => {
    const t = tileTarget(all, "codex", ["/u/.codex/config.toml:beta"]);
    expect(t?.ctx.engine_id).toBe("codex");
    expect(t?.item.key).toBe("/u/.codex/config.toml:beta");
  });

  it("finds the engine through the scanner's key, not the host id", () => {
    expect(tileTarget(all, "claude_code", ["/u/.claude.json:alpha"])?.item.key).toBe("/u/.claude.json:alpha");
  });

  it("matches the context's engine_key exactly, and never the host id with its punctuation stripped", () => {
    // The two ids differ only by "-" and "_": the backend's engine_key is what joins them.
    const keyed = context("claude-code", CLAUDE.items, false, "claude_code");
    expect(tileTarget([keyed], "claude_code", ["/u/.claude.json:alpha"])?.ctx).toBe(keyed);
    // A context with no engine_key matches no annotation, whatever its host id.
    const unkeyed = context("claude-code", CLAUDE.items, false, null);
    expect(tileTarget([unkeyed], "claude_code", ["/u/.claude.json:alpha"])).toBeNull();
    expect(tileTarget([unkeyed], "claude-code", ["/u/.claude.json:alpha"])).toBeNull();
    // Nothing is folded: another case is another key.
    expect(tileTarget([keyed], "Claude_Code", ["/u/.claude.json:alpha"])).toBeNull();
  });

  it("is nothing when the engine has no context yet, or no item for the row", () => {
    expect(tileTarget([], "codex", ["/u/.codex/config.toml:alpha"])).toBeNull();
    expect(tileTarget(all, "cursor", ["/u/.codex/config.toml:alpha"])).toBeNull();
    expect(tileTarget(all, "codex", ["/u/.gemini/settings.json:alpha"])).toBeNull();
  });

  it("never matches on name alone: a kept server's stash key is no registration", () => {
    const kept = context("claude-code", [item({ key: "stash:1", name: "alpha", config_path: "", state: "off" })]);
    expect(tileTarget([kept], "claude_code", ["/u/.codex/config.toml:alpha"])).toBeNull();
  });

  it("keeps a read-only item, so the tile can say why", () => {
    expect(tileTarget(all, "codex", ["/u/.codex/config.toml:alpine"])?.item.read_only).toBe("managed_by_plugin");
  });

  it("for an engine that switches by name, takes a switchable item when the row holds several", () => {
    const t = tileTarget(all, "gemini", ["/w/.gemini/settings.json:alpha", "/u/.gemini/settings.json:alpha"]);
    expect(t?.item.key).toBe("/u/.gemini/settings.json:alpha");
  });

  it("for any other engine, is nothing when the row holds two of its items: one tile cannot switch both", () => {
    expect(tileTarget(all, "claude_code", ["/u/.claude.json:alpha", "/u/.mcp.json:alpha"])).toBeNull();
  });
});

describe("declaredNamed", () => {
  const tools = [
    { name: "alpha", config_path: "/a.json" },
    { name: "beta-two", config_path: "/b.json" },
    { name: "beta", config_path: "/c.json" },
    { name: "beta", config_path: "/d.json" },
  ];

  it("finds the first inventory server with exactly that name", () => {
    expect(declaredNamed(tools, "beta")).toBe(tools[2]);
  });

  it("matches the whole name, in its case, and nothing for no match", () => {
    expect(declaredNamed(tools, "bet")).toBeNull();
    expect(declaredNamed(tools, "Beta")).toBeNull();
    expect(declaredNamed([], "beta")).toBeNull();
  });
});

describe("proposalPlace", () => {
  const ctx = context("codex", [
    item({ key: "/u/.codex/config.toml:alpha", name: "alpha" }),
    item({ key: "/w/.codex/config.toml:alpha", name: "alpha", config_path: "/w/.codex/config.toml" }),
  ]);
  const kept = context("claude-code", [
    item({ key: "stash:00000000-0000-4000-8000-000000000009", name: "kappa", config_path: "", state: "off" }),
  ]);
  const tools = [
    { id: "/u/.codex/config.toml:alpha", name: "alpha", config_path: "/u/.codex/config.toml" },
    { id: "/w/.codex/config.toml:alpha", name: "alpha", config_path: "/w/.codex/config.toml" },
  ];
  const skills = [
    { name: "figma", path: "/w/.agents/skills/figma", scope: { Project: { agent: "agents", root: "/w" } } },
    { name: "figma", path: "/u/.agents/skills/figma", scope: { Global: { agent: "agents" } } },
  ];
  const keptSkills = [{ key: "kept-skill:00000000-0000-4000-8000-000000000007" as const, name: "linear" }];
  const p = (over: Partial<Preview>, change: Change = { type: "nothing" }): Preview => ({
    id: "00000000-0000-4000-8000-000000000001",
    at_ms: 0,
    expires_at_ms: 0,
    asked_by: null,
    undo: false,
    name: "alpha",
    to: "off",
    target: { kind: "server", engine_id: "codex", engine_name: "Codex", config_path: "/w/.codex/config.toml" },
    change,
    ...over,
  });
  const where = { contexts: [ctx, kept], tools, skills, keptSkills };

  it("finds a server's registration by engine, name and file", () => {
    expect(proposalPlace(p({}), where)).toEqual({
      kind: "tool",
      key: "/w/.codex/config.toml:alpha",
      name: "alpha",
      path: "/w/.codex/config.toml",
      place: "global",
    });
  });

  it("finds a kept server coming back on by its stash key", () => {
    const on = p({
      name: "kappa",
      to: "on",
      target: { kind: "server", engine_id: "claude-code", engine_name: "Claude Code", config_path: "~/.claude.json" },
    });
    expect(proposalPlace(on, where)).toEqual({ kind: "kept", key: "stash:00000000-0000-4000-8000-000000000009" });
  });

  it("finds a store skill going off, and a kept skill coming back on", () => {
    expect(proposalPlace(p({ name: "figma", target: { kind: "skill" } }), where)).toEqual({
      kind: "skill",
      name: "figma",
      path: "/u/.agents/skills/figma",
      place: "global",
    });
    expect(proposalPlace(p({ name: "linear", to: "on", target: { kind: "skill" } }), where)).toEqual({
      kind: "kept",
      key: "kept-skill:00000000-0000-4000-8000-000000000007",
    });
  });

  it("finds a Gemini server, whose preview names the enablement file, by name in an engine that switches by name", () => {
    const gemini = context(
      "gemini",
      [item({ key: "/u/.gemini/settings.json:gamma", name: "gamma", config_path: "~/.gemini/settings.json" })],
      true
    );
    const geminiTools = [{ id: "/u/.gemini/settings.json:gamma", name: "gamma", config_path: "/u/.gemini/settings.json" }];
    const off = p({
      name: "gamma",
      target: {
        kind: "server",
        engine_id: "gemini",
        engine_name: "Gemini CLI",
        config_path: "~/.gemini/mcp-server-enablement.json",
      },
    });
    expect(proposalPlace(off, { ...where, contexts: [gemini], tools: geminiTools })).toEqual({
      kind: "tool",
      key: "/u/.gemini/settings.json:gamma",
      name: "gamma",
      path: "/u/.gemini/settings.json",
      place: "global",
    });
  });

  it("never lands a declared server going off on a kept one of the same name", () => {
    const claude = context("claude-code", [
      item({ key: "stash:00000000-0000-4000-8000-000000000009", name: "kappa", config_path: "", state: "off" }),
    ]);
    const off = p({
      name: "kappa",
      to: "off",
      target: { kind: "server", engine_id: "claude-code", engine_name: "Claude Code", config_path: "~/.claude.json" },
    });
    expect(proposalPlace(off, { ...where, contexts: [claude] })).toBeNull();
  });

  it("is null for what the inventory does not hold", () => {
    expect(proposalPlace(p({ name: "gone" }), where)).toBeNull();
    expect(proposalPlace(p({ target: { kind: "server", engine_id: "nope", engine_name: "N", config_path: "" } }), where)).toBeNull();
    expect(proposalPlace(p({ name: "nope", target: { kind: "skill" } }), where)).toBeNull();
  });
});

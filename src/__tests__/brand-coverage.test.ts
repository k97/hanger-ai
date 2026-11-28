import { describe, it, expect } from "vitest";
import { resolveBrand } from "../data/brands";
import { read, block } from "./rustTables";

/**
 * The shipped binary must draw a mark for every engine or host the Rust side
 * can name — not just the ones on this machine. This guard reads the Rust
 * registries as text (the same idiom as no-frontend-counting reading TSX) and
 * fails the moment an id is added there without a mark in src/data/brands.ts.
 * Spec (local-only design record, not tracked in this repo):
 * docs/superpowers/specs/2026-08-15-brand-icons-design.md §4, §11.
 */
/** Every identifier the backend can hand the webview for an engine or host. */
export function backendEngineIds(): { id: string; from: string }[] {
  const out: { id: string; from: string }[] = [];

  const registry = read("src-tauri/src/mcp/registry.rs");
  const hosts = block(registry, "pub const HOSTS", "];", "registry.rs HOSTS");
  for (const m of hosts.matchAll(/McpHost \{ id: "([^"]+)"/g)) out.push({ id: m[1], from: "registry.rs HOSTS" });

  const scanner = read("src-tauri/src/scanner.rs");
  const agentsSource = read("src-tauri/src/agents.rs");
  const agents = block(agentsSource, "pub const AGENT_CONFIGS", "];", "agents.rs AGENT_CONFIGS");
  for (const m of agents.matchAll(/\bid: "([^"]+)"/g)) out.push({ id: m[1], from: "agents.rs AGENT_CONFIGS" });

  const keyFn = block(scanner, "pub fn get_engine_key", "_ => None", "scanner.rs get_engine_key");
  for (const m of keyFn.matchAll(/=> Some\("([^"]+)"\)/g)) out.push({ id: m[1], from: "scanner.rs get_engine_key" });

  const ruleOwners = block(agentsSource, "pub const RULE_FILE_OWNERS", "];", "agents.rs RULE_FILE_OWNERS");
  for (const m of ruleOwners.matchAll(/\("[^"]+", "([^"]+)", "[^"]+"\)/g)) out.push({ id: m[1], from: "agents.rs RULE_FILE_OWNERS" });

  const clis = block(read("src-tauri/src/engine_status/clis.rs"), "pub const ENGINE_CLIS", "];", "engine_status/clis.rs ENGINE_CLIS");
  for (const m of clis.matchAll(/engine_id: "([^"]+)"/g)) out.push({ id: m[1], from: "engine_status/clis.rs ENGINE_CLIS" });

  const run = block(read("src-tauri/src/agent/run.rs"), "pub const AGENT_ENGINES", "];", "agent/run.rs AGENT_ENGINES");
  for (const m of run.matchAll(/"([^"]+)"/g)) out.push({ id: m[1], from: "agent/run.rs AGENT_ENGINES" });

  return out;
}

describe("brand coverage", () => {
  it("finds the registries it reads", () => {
    const ids = backendEngineIds();
    const distinct = new Set(ids.map((x) => x.id));
    // 17 hosts + 12 agents + 14 canonical keys + 2 rule-file owners + 5 CLIs,
    // overlapping to 19 distinct.
    expect(distinct.size).toBeGreaterThanOrEqual(19);
    expect(distinct.has("windsurf")).toBe(true);
    expect(distinct.has("copilot")).toBe(true);

    // Per-source floor, so a source that silently under-collects (e.g. a Rust
    // struct array reformatted enough to break one of the regexes above)
    // fails loudly here instead of hiding behind ids the other sources also
    // yield. Counted directly from the Rust files, not guessed: registry.rs
    // HOSTS has 17 McpHost entries, agents.rs AGENT_CONFIGS has 12,
    // get_engine_key's match arms yield 14 Some(...) results, and agents.rs
    // RULE_FILE_OWNERS has 2 tuples (the filename-attributed rules engines,
    // cursor and copilot — moved here from scanner.rs's old string-literal
    // upsert_engine calls), engine_status/clis.rs ENGINE_CLIS has 5 rows, and agent/run.rs
    // AGENT_ENGINES has 1.
    //
    // These must be raised whenever a table grows. A floor left at a third of
    // the real count is not a floor: it is four spare rows a reformat can
    // silently drop.
    const floors: Record<string, number> = {
      "registry.rs HOSTS": 17,
      "agents.rs AGENT_CONFIGS": 12,
      "scanner.rs get_engine_key": 14,
      "agents.rs RULE_FILE_OWNERS": 2,
      "engine_status/clis.rs ENGINE_CLIS": 5,
      "agent/run.rs AGENT_ENGINES": 1,
    };
    for (const [source, floor] of Object.entries(floors)) {
      const count = ids.filter((x) => x.from === source).length;
      expect(count, `${source} yielded only ${count} ids, expected at least ${floor}`).toBeGreaterThanOrEqual(floor);
    }
  });

  it("every ENTRY_WRITES host is a HOSTS id", () => {
    const registry = read("src-tauri/src/mcp/registry.rs");
    const hosts = new Set(
      [...block(registry, "pub const HOSTS", "];", "registry.rs HOSTS").matchAll(/McpHost \{ id: "([^"]+)"/g)].map((m) => m[1]),
    );
    const writes = block(registry, "pub const ENTRY_WRITES", "];", "registry.rs ENTRY_WRITES");
    const ids = [...writes.matchAll(/EntryRow \{\s*host_id: "([^"]+)"/g)].map((m) => m[1]);
    // Raise this floor with every Task 16 live check that lands a row: a
    // threshold guards only at the value it is set to.
    expect(ids.length).toBeGreaterThanOrEqual(6);
    const unknown = ids.filter((id) => !hosts.has(id));
    expect(unknown, `ENTRY_WRITES names hosts that are not in HOSTS: ${unknown.join(", ")}`).toEqual([]);
  });

  it("every ENGINE_CLIS engine_id is an AGENT_CONFIGS id", () => {
    const ids = backendEngineIds();
    const configs = new Set(ids.filter((x) => x.from === "agents.rs AGENT_CONFIGS").map((x) => x.id));
    const stray = ids.filter((x) => x.from === "engine_status/clis.rs ENGINE_CLIS" && !configs.has(x.id)).map((x) => x.id);
    expect(stray, `ENGINE_CLIS names engines that are not in AGENT_CONFIGS: ${stray.join(", ")}`).toEqual([]);
  });

  it("every engine or host id the backend can emit resolves to a brand mark", () => {
    const missing = backendEngineIds().filter(({ id }) => resolveBrand(id) === undefined);
    expect(
      missing,
      `add a mark to src/data/brands.ts (and its aliases) for: ${missing.map((m) => `${m.id} (${m.from})`).join(", ")}`,
    ).toEqual([]);
  });
});

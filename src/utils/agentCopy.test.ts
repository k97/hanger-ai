import { describe, it, expect } from "vitest";
import * as fs from "fs";
import * as path from "path";
import { QUESTION_CAP, MIN_CLAUDE, MAX_BUDGET, MAX_TURNS, RUN_TIMEOUT_MINUTES, TOOL_TITLES, toolTitle } from "./agentCopy";

const rust = (f: string) => fs.readFileSync(path.resolve(__dirname, "../../src-tauri/src", f), "utf8");

describe("agentCopy mirrors the Rust limits", () => {
  it("quotes the backend's constants", () => {
    const run = rust("agent/run.rs");
    expect(run).toContain(`pub const QUESTION_CAP: usize = ${QUESTION_CAP};`);
    expect(run).toContain(`pub const MIN_CLAUDE: &str = "${MIN_CLAUDE}";`);
    expect(run).toContain(`Duration::from_secs(${RUN_TIMEOUT_MINUTES * 60})`);
    const claude = rust("agent/claude.rs");
    expect(claude).toContain(`"--max-turns", "${MAX_TURNS}"`);
    expect(claude).toContain(`"--max-budget-usd", "${MAX_BUDGET.slice(1)}"`);
  });

  it("titles every tool the server lists, with the server's own words", () => {
    const strings = rust("mcp_server/strings.rs");
    for (const [name, title] of Object.entries(TOOL_TITLES)) {
      expect(strings, name).toContain(`"${name}",\n    "${title}"`);
    }
    expect([...strings.matchAll(/^pub const [A-Z_]+: ToolText = \(\n    "([a-z_]+)"/gm)].map((m) => m[1]).sort()).toEqual(
      Object.keys(TOOL_TITLES).sort(),
    );
  });

  it("never shows a raw tool id", () => {
    expect(toolTitle("mystery_tool")).not.toContain("mystery_tool");
  });
});

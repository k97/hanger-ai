import { describe, it, expect } from "vitest";
import * as fs from "fs";
import * as path from "path";
import { QUESTION_CAP, MAX_TOKENS, MAX_TURNS, RUN_TIMEOUT_MINUTES, TOOL_TITLES, providerBusyLine, toolTitle, workedLine } from "./agentCopy";

const rust = (f: string) => fs.readFileSync(path.resolve(__dirname, "../../src-tauri/src", f), "utf8");

describe("agentCopy mirrors the Rust limits", () => {
  it("quotes the backend's constants", () => {
    const run = rust("agent/run.rs");
    expect(run).toContain(`pub const QUESTION_CAP: usize = ${QUESTION_CAP};`);
    expect(run).toContain(`Duration::from_secs(${RUN_TIMEOUT_MINUTES * 60})`);
    const runner = rust("agent/runner.rs");
    expect(runner).toContain(`pub const TURN_CAP: u32 = ${MAX_TURNS};`);
    expect(runner).toContain(`pub const TOKEN_CAP: u64 = ${String(MAX_TOKENS).replace(/\B(?=(\d{3})+(?!\d))/g, "_")};`);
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

describe("providerBusyLine", () => {
  it("promises nothing for a 429, which can be a daily quota, and does for a 503", () => {
    expect(providerBusyLine(429, "Anthropic")).toBe("Anthropic is limiting requests right now.");
    expect(providerBusyLine(429, "Anthropic")).not.toMatch(/again/i);
    expect(providerBusyLine(503, "Anthropic")).toBe("Anthropic is busy right now. Trying again may work.");
  });
});

// A run that finishes inside a second used to read "Worked for 0s" (frame f01, 2026-12-01). Under a second it says so;
// from one second up the line is the rounded time, unchanged.
describe("workedLine", () => {
  it.each([
    [0, "Worked for under 1s"],
    [400, "Worked for under 1s"],
    [999, "Worked for under 1s"],
    [1000, "Worked for 1s"],
    [59_000, "Worked for 59s"],
    [65_000, "Worked for 1m 5s"],
  ])("words %i ms as %s", (ms, line) => {
    expect(workedLine(ms)).toBe(line);
  });
});

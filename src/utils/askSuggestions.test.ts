import { describe, expect, it } from "vitest";
import { askAllSuggestions, askSuggestions, type AskContext } from "./askSuggestions";

const asset = (kind: "skill" | "rule" | "subagent" | "server", annotated = true, name = "x"): AskContext => ({
  screen: "global",
  selection: { kind: "asset", asset: kind, name, annotated },
});
const pairs = (ctx: AskContext) => askSuggestions(ctx).map((s) => [s.id, s.text]);

const GLOBAL = [
  ["broken", "What's broken?"],
  ["costliest-servers", "Which MCP servers cost the most tokens?"],
  ["servers-off", "Which MCP servers are switched off?"],
  ["servers-shared", "Which MCP servers are set up in more than one engine?"],
];
const REVIEW = [
  ["broken", "What's broken?"],
  ["fix-first", "What should I fix first?"],
  ["unparsed", "Which files couldn't Hanger parse?"],
];
const assetChips = (noun: string) => [
  ["asset-read-by", `Which engines read this ${noun}?`],
  ["asset-intact", "Is this still intact, or has it drifted?"],
  ["asset-remove", "Which engines would lose this if I remove it?"],
];

describe("askSuggestions", () => {
  it("offers the whole setup on Global with no selection", () => {
    expect(pairs({ screen: "global", selection: { kind: "none" } })).toEqual(GLOBAL);
  });

  it("offers the review questions on Needs review", () => {
    expect(pairs({ screen: "review", selection: { kind: "none" } })).toEqual(REVIEW);
  });

  it.each(["skill", "rule", "subagent"] as const)("names the %s in its asset questions", (kind) => {
    expect(pairs(asset(kind))).toEqual(assetChips(kind));
  });

  it("offers the server questions for a server", () => {
    expect(pairs(asset("server"))).toEqual([
      ["server-engines", "Which engines have this server switched on?"],
      ["server-tools", "What tools does it expose?"],
      ["server-cost", "What does this server cost in tokens?"],
    ]);
  });

  it("offers no asset chip for an asset the run would refuse", () => {
    expect(pairs(asset("skill", false))).toEqual(GLOBAL);
    expect(pairs({ ...asset("server", false), screen: "review" })).toEqual(REVIEW);
  });

  it("puts the engine name in the engine questions on Global", () => {
    expect(pairs({ screen: "global", selection: { kind: "engine", name: "Codex" } })).toEqual([
      ["engine-servers", "Which MCP servers does Codex have, and are they on?"],
      ["engine-broken", "What's broken for Codex?"],
    ]);
  });

  it("ignores an engine selected off Global", () => {
    expect(pairs({ screen: "review", selection: { kind: "engine", name: "Codex" } })).toEqual(REVIEW);
  });

  it("names the repository in the repository questions", () => {
    expect(pairs({ screen: "repo", repoName: "hanger-ai", selection: { kind: "none" } })).toEqual([
      ["repo-unparsed", "Which files in hanger-ai couldn't Hanger parse?"],
      ["repo-broken", "What's broken on this Mac?"],
    ]);
  });

  it("falls back to the generic chips when a name is empty", () => {
    expect(pairs({ screen: "global", selection: { kind: "engine", name: "" } })).toEqual(GLOBAL);
    expect(pairs({ screen: "repo", selection: { kind: "none" } })).toEqual(GLOBAL);
    expect(pairs({ screen: "repo", repoName: "  ", selection: { kind: "none" } })).toEqual(GLOBAL);
  });

  it("passes a name with quotes or newlines through as a plain string", () => {
    const name = `a"b'<i>\nc`;
    const [first] = askSuggestions({ screen: "repo", repoName: name, selection: { kind: "none" } });
    expect(first.text).toBe(`Which files in ${name} couldn't Hanger parse?`);
  });

  it("returns at most five unique ids in every context", () => {
    const contexts: AskContext[] = [
      { screen: "global", selection: { kind: "none" } },
      { screen: "review", selection: { kind: "none" } },
      { screen: "repo", repoName: "r", selection: { kind: "none" } },
      { screen: "global", selection: { kind: "engine", name: "e" } },
      asset("skill"),
      asset("server"),
    ];
    for (const ctx of contexts) {
      const out = askSuggestions(ctx);
      expect(out.length).toBeGreaterThan(0);
      expect(out.length).toBeLessThanOrEqual(5);
      expect(new Set(out.map((s) => s.id)).size).toBe(out.length);
      expect(new Set(out.map((s) => s.text)).size).toBe(out.length);
    }
  });
});

describe("askAllSuggestions", () => {
  const ids = (ctx: AskContext) => askAllSuggestions(ctx).map((s) => s.id);

  it("is the context's questions first, then the rest of the screen's whole-setup questions", () => {
    expect(ids(asset("skill"))).toEqual([
      "asset-read-by",
      "asset-intact",
      "asset-remove",
      "broken",
      "costliest-servers",
      "servers-off",
      "servers-shared",
    ]);
    expect(ids({ screen: "review", selection: { kind: "none" } })).toEqual(["broken", "fix-first", "unparsed"]);
  });

  it("repeats no question, and is not cut to the chips' five", () => {
    for (const ctx of [asset("server"), asset("rule"), { screen: "repo", repoName: "r", selection: { kind: "none" } } satisfies AskContext]) {
      const all = ids(ctx);
      expect(new Set(all).size).toBe(all.length);
      expect(all.slice(0, askSuggestions(ctx).length)).toEqual(askSuggestions(ctx).map((s) => s.id));
    }
    expect(askAllSuggestions(asset("skill")).length).toBeGreaterThan(askSuggestions(asset("skill")).length);
  });

  it("names the engine in the text it sends", () => {
    const texts = askAllSuggestions({ screen: "global", selection: { kind: "engine", name: "Codex" } }).map((s) => s.text);
    expect(texts).toContain("What's broken for Codex?");
    expect(texts).toContain("Which MCP servers cost the most tokens?");
  });
});

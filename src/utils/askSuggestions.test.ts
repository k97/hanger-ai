import { describe, expect, it } from "vitest";
import { askAllSuggestions, askSuggestions, capSuggestions, type AskContext } from "./askSuggestions";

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
  ["find-skill", "Which skills could I add?"],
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
      ["server-tools", "How many tools does it expose?"],
      ["server-cost", "What does this server cost in tokens?"],
    ]);
  });

  it("offers an annotated asset's questions on a repository screen too, and the repository's own for one the run would refuse", () => {
    const repo = { screen: "repo", repoName: "hanger-ai" } as const;
    expect(pairs({ ...repo, selection: { kind: "asset", asset: "rule", name: "x", annotated: true } })).toEqual(assetChips("rule"));
    expect(pairs({ ...repo, selection: { kind: "asset", asset: "rule", name: "x", annotated: false } })).toEqual([
      ["repo-unparsed", "Which files in hanger-ai couldn't Hanger parse?"],
      ["repo-broken", "What's broken on this Mac?"],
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

  it("returns unique ids in every context, never more than five", () => {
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

  it("cuts a list of more than five to its first five, and leaves a shorter one whole", () => {
    // No real list is longer than five today, so the cap is exercised on a synthetic one.
    const seven = Array.from({ length: 7 }, (_, i) => ({ id: `q${i}`, text: `Question ${i}?` }));
    expect(capSuggestions(seven).map((s) => s.id)).toEqual(["q0", "q1", "q2", "q3", "q4"]);
    expect(capSuggestions(seven.slice(0, 5))).toHaveLength(5);
    expect(capSuggestions(seven.slice(0, 3))).toHaveLength(3);
  });

  it("hands out fresh objects, so changing one never changes what the next call returns", () => {
    for (const ctx of [{ screen: "global", selection: { kind: "none" } }, { screen: "review", selection: { kind: "none" } }] satisfies AskContext[]) {
      const before = askSuggestions(ctx).map((s) => ({ ...s }));
      for (const s of [...askSuggestions(ctx), ...askAllSuggestions(ctx)]) {
        s.id = "changed";
        s.text = "changed";
      }
      expect(askSuggestions(ctx)).toEqual(before);
      expect(askAllSuggestions(ctx).slice(0, before.length)).toEqual(before);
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
      "find-skill",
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

  it("keeps the find-a-skill question in every non-review menu, so clicking it is a suggestion for telemetry", () => {
    // AskBar tells `source: "suggestion"` by matching the sent text against this list.
    const FIND = "Which skills could I add?";
    for (const ctx of [asset("skill"), asset("server"), { screen: "global", selection: { kind: "none" } } satisfies AskContext, { screen: "repo", repoName: "r", selection: { kind: "none" } } satisfies AskContext]) {
      expect(askAllSuggestions(ctx).some((s) => s.text === FIND), JSON.stringify(ctx)).toBe(true);
    }
    expect(askAllSuggestions({ screen: "review", selection: { kind: "none" } }).some((s) => s.text === FIND)).toBe(false);
  });

  it("names the engine in the text it sends", () => {
    const texts = askAllSuggestions({ screen: "global", selection: { kind: "engine", name: "Codex" } }).map((s) => s.text);
    expect(texts).toContain("What's broken for Codex?");
    expect(texts).toContain("Which MCP servers cost the most tokens?");
  });
});

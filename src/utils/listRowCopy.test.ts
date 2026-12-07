import { describe, it, expect } from "vitest";
import {
  getRowState,
  listRowDetail,
  listRowFigure,
  repoRowDetail,
  repoRowFigure,
  namedBySourceFile,
  sameNameFolders,
  type AssetAnnotationView,
  type AssetItem,
} from "./listRowCopy";

/**
 * Line 2 of a Global row (Task 1 of docs/plans/2026-11-26-global-list.md):
 * the description or status sentence on the left, one figure on the right.
 * Wording from docs/plans/2026-11-26-decisions-round-18.md: q1 (a server's
 * tool count with All engines, its tokens once an engine is picked) and q2
 * ("Global only" for an asset used in no project). A row with nothing to say
 * says nothing: no "—".
 */

const skill = (over: Partial<AssetItem> = {}): AssetItem => ({
  name: "xlsx",
  category: "Skills",
  path: "/home/user/.agents/skills/xlsx",
  ...over,
});

const server = (over: Partial<AssetItem> = {}): AssetItem => ({
  name: "cua",
  category: "Tools",
  id: "/home/user/.claude.json:cua",
  path: "/home/user/.claude.json:cua",
  transport: "stdio",
  ...over,
});

const note = (beyond: AssetAnnotationView["beyond"], reach: AssetAnnotationView["reach"] = []): AssetAnnotationView => ({
  asset_path: "/home/user/.agents/skills/xlsx",
  mechanism: "none",
  reach,
  beyond,
});

describe("listRowDetail", () => {
  it("is a skill's or subagent's own description", () => {
    expect(listRowDetail(skill({ description: "Read and write spreadsheets" }))).toBe("Read and write spreadsheets");
    expect(listRowDetail(skill({ category: "Subagents", description: "Reviews diffs" }))).toBe("Reviews diffs");
  });

  it("is nothing for an asset with no description, never a placeholder", () => {
    expect(listRowDetail(skill())).toBeUndefined();
    expect(listRowDetail(skill({ description: "   " }))).toBeUndefined();
    expect(listRowDetail(skill({ category: "Rules" }))).toBeUndefined();
  });

  it("is a server's status sentence", () => {
    expect(listRowDetail(server({ agreementLine: "Registered in 2 engines" }))).toBe("Registered in 2 engines");
    expect(listRowDetail(server())).toBeUndefined();
  });
});

describe("listRowFigure", () => {
  it("says Global only for an asset no project uses", () => {
    expect(listRowFigure(skill(), note(null))).toEqual({ text: "Global only" });
  });

  it("keeps the beyond-the-store words the table printed", () => {
    expect(listRowFigure(skill(), note({ kind: "projects", count: 3, places: [] }))).toEqual({ text: "In 3 projects" });
    expect(listRowFigure(skill(), note({ kind: "projects", count: 1, places: [] }))).toEqual({ text: "In 1 project" });
    expect(listRowFigure(skill(), note({ kind: "copies", count: 2, places: [] }))).toEqual({ text: "Tracked copy in 2 projects" });
    expect(listRowFigure(skill(), note({ kind: "broken", count: 0, places: [] }))).toEqual({ text: "Target missing", tone: "danger" });
    expect(listRowFigure(skill(), note({ kind: "drifted", count: 1, places: ["hanger"] }))).toEqual({
      text: "Drifted in hanger",
      tone: "warning",
    });
  });

  // Moved from AssetRow.test.tsx with Task 4 (beyondCell's ancestor_reach
  // branch, which listRowFigure carries). Backend-owned numbers, whole
  // strings: a fragment match would pass whether or not the shadowed count
  // rendered. Approved copy, Karthik 2026-08-29.
  it("carries an ancestor-reach note, with its shadowed count or without", () => {
    const item = skill({ category: "Rules" });
    expect(listRowFigure(item, note({ kind: "ancestor_reach", count: 3, places: [], using_count: 2 }))).toEqual({
      text: "Reaches 2 of 3 projects",
    });
    expect(listRowFigure(item, note({ kind: "ancestor_reach", count: 2, places: [], using_count: 2 }))).toEqual({
      text: "Reaches 2 projects",
    });
  });

  it("names the only readers of a format-limited asset", () => {
    const reach = [
      { engine_id: 1, engine_key: "claude_code", engine_name: "Claude Code", reached: true },
      { engine_id: 2, engine_key: "codex", engine_name: "Codex", reached: false, reason: "format" },
    ];
    expect(listRowFigure(skill(), note(null, reach))).toEqual({ text: "Claude Code only" });
  });

  it("says nothing when the backend gave no verdict", () => {
    expect(listRowFigure(skill(), null)).toBeUndefined();
  });

  it("is a server's tool count with All engines (round 18 q1)", () => {
    expect(listRowFigure(server({ toolCount: 12 }), null)).toEqual({ text: "12 tools" });
    expect(listRowFigure(server({ toolCount: 1 }), null)).toEqual({ text: "1 tool" });
    expect(listRowFigure(server({ toolCount: null }), null)).toBeUndefined();
  });

  it("is the picked engine's token figure once an engine is picked", () => {
    expect(listRowFigure(server({ toolCount: 12, engineFigure: "≈ 7,294 tokens" }), null)).toEqual({
      text: "≈ 7,294 tokens",
    });
  });
});

/**
 * A repository's row (Task 4): the Engine and State columns' words, moved
 * to line 2 as they were. `getRowState` is AssetRow's, moved here unchanged
 * in its words and its precedence.
 */
describe("getRowState", () => {
  it("keeps the State column's words and precedence", () => {
    expect(getRowState(skill({ parseStatus: "failed", drifted: true, isSymlink: true })).word).toBe("Won't parse");
    expect(getRowState(skill({ linkState: "broken" })).word).toBe("Target missing");
    expect(getRowState(skill({ drifted: true, isSymlink: true })).word).toBe("Drifted · review");
    expect(getRowState(skill({ link_state: "foreign" })).word).toBe("Foreign");
    expect(getRowState(skill({ isSymlink: true, sourcePath: "/x" })).word).toBe("Symlinked");
    expect(getRowState(skill({ sourcePath: "/x" })).word).toBe("Tracked copy");
    expect(getRowState(skill({ linkState: "linked" })).word).toBe("Linked");
    expect(getRowState(skill()).word).toBe("Local only");
  });

  it("carries the colour its word had: danger, warning, or none", () => {
    expect(getRowState(skill({ parseStatus: "failed" })).tone).toBe("danger");
    expect(getRowState(skill({ drifted: true })).tone).toBe("warning");
    expect(getRowState(skill({ link_state: "foreign" })).tone).toBe("warning");
    expect(getRowState(skill({ isSymlink: true })).tone).toBeUndefined();
    expect(getRowState(skill()).tone).toBeUndefined();
  });
});

describe("a repository row's line 2", () => {
  it("is the Engine column's word on the left", () => {
    expect(repoRowDetail(skill({ engine: "Claude Code" }))).toBe("Claude Code");
    expect(repoRowDetail(skill({ engine: null }))).toBe("Any agent");
    expect(repoRowDetail(skill({ engine: "unknown" }))).toBe("Any agent");
  });

  it("is the State column's word on the right, in its colour", () => {
    expect(repoRowFigure(skill({ isSymlink: true }))).toEqual({ text: "Symlinked" });
    expect(repoRowFigure(skill({ parseStatus: "failed" }))).toEqual({ text: "Won't parse", tone: "danger" });
    expect(repoRowFigure(skill({ drifted: true }))).toEqual({ text: "Drifted · review", tone: "warning" });
  });
});

/**
 * T29: two rows of one name and one engine, one from `~/.claude.json` and one
 * from `~/.claude/mcp.json`, looked identical. Only a collision says where a
 * row comes from; an unambiguous row is left exactly as it was.
 */
describe("namedBySourceFile", () => {
  const reg = (path: string, over: Partial<AssetItem> = {}): AssetItem =>
    server({ name: "spades-audio", engine: "claude", path, id: `${path}:spades-audio`, ...over });

  it("names the file on each of two rows that share a name and an engine", () => {
    const rows = namedBySourceFile([reg("/Users/k/.claude.json"), reg("/Users/k/.claude/mcp.json")]);
    expect(rows.map(listRowDetail)).toEqual([
      "Declared in ~/.claude.json",
      "Declared in ~/.claude/mcp.json",
    ]);
  });

  it("puts the file first and keeps the row's own line after it", () => {
    const rows = namedBySourceFile([
      reg("/Users/k/.claude.json"),
      reg("/Users/k/.claude/mcp.json", { agreementLine: "Hanger can't switch this server." }),
    ]);
    expect(listRowDetail(rows[1])).toBe("Declared in ~/.claude/mcp.json · Hanger can't switch this server.");
  });

  it("leaves rows alone when no other row shares their name and engine", () => {
    const only = reg("/Users/k/.claude.json");
    const otherEngine = reg("/Users/k/.codex/config.toml", { engine: "codex" });
    const otherName = reg("/Users/k/.claude/mcp.json", { name: "cua" });
    const rows = namedBySourceFile([only, otherEngine, otherName]);
    expect(rows).toEqual([only, otherEngine, otherName]);
    expect(rows.map(listRowDetail)).toEqual([undefined, undefined, undefined]);
  });

  it("only the colliding pair is named when other rows sit between them", () => {
    const rows = namedBySourceFile([
      reg("/Users/k/.claude.json"),
      reg("/Users/k/x.json", { name: "cua" }),
      reg("/Users/k/.claude/mcp.json"),
    ]);
    expect(rows.map(listRowDetail)).toEqual([
      "Declared in ~/.claude.json",
      undefined,
      "Declared in ~/.claude/mcp.json",
    ]);
  });

  it("leaves a path outside the home folder as it is", () => {
    const rows = namedBySourceFile([reg("/etc/a.json"), reg("/etc/b.json")]);
    expect(rows.map(listRowDetail)).toEqual(["Declared in /etc/a.json", "Declared in /etc/b.json"]);
  });
});

describe("sameNameFolders", () => {
  // Task 3 of docs/plans/2026-12-07-skills-hidden-folders.md: Karthik picked option B on 2026-12-07,
  // the folder below the one the copies share, a folder name over 12 characters cut in the middle to its first and last four.
  const synced = "/Users/k/.agents/skills/synced/73ef0845-7f14-4b2a-9ea2-67baacb53cf1_5ea1b978";
  const twins = [
    { name: "writing-great-skills", path: "/Users/k/.agents/skills/writing-great-skills" },
    { name: "writing-great-skills", path: `${synced}/writing-great-skills` },
    { name: "xlsx", path: "/Users/k/.agents/skills/xlsx" },
  ];

  it("labels each copy of a shared name by the folders below the ones they share", () => {
    const labels = sameNameFolders(twins);
    expect(labels.get("/Users/k/.agents/skills/writing-great-skills")).toBe("skills");
    expect(labels.get(`${synced}/writing-great-skills`)).toBe("skills/synced/73ef…b978");
  });

  it("gives a name nobody else carries no label", () => {
    expect(sameNameFolders(twins).has("/Users/k/.agents/skills/xlsx")).toBe(false);
  });

  it("labels the same whichever copy comes first", () => {
    expect([...sameNameFolders([...twins].reverse())].sort()).toEqual([...sameNameFolders(twins)].sort());
  });

  it("labels copies that share a parent by their own folder names (--dev review 6, finding 1)", () => {
    const labels = sameNameFolders([
      { name: "x", path: "/S/skills/x" },
      { name: "x", path: "/S/skills/x copy" },
      { name: "x", path: "/S/skills/synced/0123456789abcdef/x" },
    ]);
    expect([labels.get("/S/skills/x"), labels.get("/S/skills/x copy"), labels.get("/S/skills/synced/0123456789abcdef/x")]).toEqual([
      "x",
      "x copy",
      "synced/0123…cdef/x",
    ]);
  });

  it("keeps the end of a long name, so a copy beside it still reads apart (--dev re-check, finding A)", () => {
    const labels = sameNameFolders([
      { name: "writing-great-skills", path: "/S/skills/writing-great-skills" },
      { name: "writing-great-skills", path: "/S/skills/writing-great-skills copy" },
      { name: "writing-great-skills", path: "/S/skills/synced/73ef0845-aaaa/writing-great-skills" },
      { name: "writing-great-skills", path: "/S/skills/synced/73ef0845-bbbb/writing-great-skills" },
    ]);
    expect([...labels.values()]).toEqual(["writ…ills", "writ…copy", "synced/73ef…aaaa/writ…ills", "synced/73ef…bbbb/writ…ills"]);
  });

  it("labels sibling folders by their own names", () => {
    const labels = sameNameFolders([
      { name: "x", path: "/Users/k/.claude/skills/x" },
      { name: "x", path: "/Users/k/.codex/skills/x" },
    ]);
    expect(labels.get("/Users/k/.claude/skills/x")).toBe(".claude/skills");
    expect(labels.get("/Users/k/.codex/skills/x")).toBe(".codex/skills");
  });
});

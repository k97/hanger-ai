import { describe, expect, it } from "vitest";
import { askSubject } from "./askSubject";

const SKILL = "/Users/demo/.claude/skills/pdf-forms";
const inventory = {
  tools: [
    { id: "/Users/demo/.claude.json:srv", name: "srv" },
    { id: "/Users/demo/.codex/config.toml:srv", name: "srv" },
    { id: "/Users/demo/.claude.json:other", name: "other" },
  ],
};
const none = () => false;
const base = { selectedAsset: null, annotated: none, selectedEngine: null, selectedEngineName: null, onGlobal: true, inventory, sidebarItem: "profile" };
const skill = { name: "pdf-forms", category: "Skills", path: `${SKILL}/SKILL.md` };

describe("askSubject", () => {
  it("is the machine with nothing selected", () => {
    expect(askSubject(base)).toEqual({
      subject: { kind: "machine" },
      subjectName: "my machine",
      context: { screen: "global", selection: { kind: "none" } },
    });
  });

  it("is the picked engine on Global, named by the engine", () => {
    expect(askSubject({ ...base, selectedEngine: "codex", selectedEngineName: "Codex" })).toEqual({
      subject: { kind: "engine", engine_id: "codex" },
      subjectName: "Codex",
      context: { screen: "global", selection: { kind: "engine", name: "Codex" } },
    });
  });

  it("ignores a picked engine away from Global", () => {
    const r = askSubject({ ...base, onGlobal: false, sidebarItem: "review", selectedEngine: "codex", selectedEngineName: "Codex" });
    expect(r.subject).toEqual({ kind: "machine" });
    expect(r.context).toEqual({ screen: "review", selection: { kind: "none" } });
  });

  it("is an annotated skill by the annotated key: its directory when the document is selected", () => {
    const r = askSubject({ ...base, selectedAsset: skill, annotated: (k) => k === SKILL });
    expect(r.subject).toEqual({ kind: "asset", asset_id: SKILL });
    expect(r.subjectName).toBe("pdf-forms");
    expect(r.context.selection).toEqual({ kind: "asset", asset: "skill", name: "pdf-forms", annotated: true });
  });

  it("takes the asset over a picked engine", () => {
    const r = askSubject({ ...base, selectedAsset: skill, annotated: (k) => k === SKILL, selectedEngine: "codex", selectedEngineName: "Codex" });
    expect(r.subject).toEqual({ kind: "asset", asset_id: SKILL });
  });

  it("names the kind for a rule and a subagent", () => {
    const rule = askSubject({ ...base, selectedAsset: { name: "r", category: "Rules", path: "/r.md" }, annotated: (k) => k === "/r.md" });
    expect(rule.subject).toEqual({ kind: "asset", asset_id: "/r.md" });
    expect(rule.context.selection).toMatchObject({ asset: "rule", annotated: true });
    const sub = askSubject({ ...base, selectedAsset: { name: "s", category: "Subagents", path: "/s.md" }, annotated: (k) => k === "/s.md" });
    expect(sub.subject).toEqual({ kind: "asset", asset_id: "/s.md" });
    expect(sub.context.selection).toMatchObject({ asset: "subagent", annotated: true });
  });

  it("falls back to the machine for an unannotated asset, and says so in the context", () => {
    const r = askSubject({ ...base, selectedAsset: skill });
    expect(r.subject).toEqual({ kind: "machine" });
    expect(r.subjectName).toBe("my machine");
    expect(r.context.selection).toEqual({ kind: "asset", asset: "skill", name: "pdf-forms", annotated: false });
  });

  it("falls back to the picked engine for an unannotated asset on Global", () => {
    const r = askSubject({ ...base, selectedAsset: skill, selectedEngine: "codex", selectedEngineName: "Codex" });
    expect(r.subject).toEqual({ kind: "engine", engine_id: "codex" });
    expect(r.context.selection).toEqual({ kind: "engine", name: "Codex" });
  });

  it("is a server by its first annotated registration, not by the one selected", () => {
    const server = { id: "/Users/demo/.claude.json:srv", name: "srv", category: "Tools", path: "/Users/demo/.claude.json" };
    const second = "/Users/demo/.codex/config.toml:srv";
    const r = askSubject({ ...base, selectedAsset: server, annotated: (k) => k === second });
    expect(r.subject).toEqual({ kind: "asset", asset_id: second });
    expect(r.subjectName).toBe("srv");
    expect(r.context.selection).toEqual({ kind: "asset", asset: "server", name: "srv", annotated: true });
  });

  it("takes a server's first registration when none is annotated, and then does not ask about it", () => {
    const server = { id: "/Users/demo/.codex/config.toml:srv", name: "srv", category: "Tools", path: "/x" };
    const r = askSubject({ ...base, selectedAsset: server });
    expect(r.subject).toEqual({ kind: "machine" });
    expect(r.context.selection).toEqual({ kind: "asset", asset: "server", name: "srv", annotated: false });
  });

  it("never asks about an Agent", () => {
    const r = askSubject({ ...base, selectedAsset: { name: "claude-code", category: "Agents", path: "/a" }, annotated: () => true });
    expect(r.subject).toEqual({ kind: "machine" });
    expect(r.context.selection).toEqual({ kind: "none" });
  });

  it("is a repository screen named by the folder, with the machine as subject", () => {
    const r = askSubject({ ...base, onGlobal: false, sidebarItem: "/Users/demo/Work/hanger-ai" });
    expect(r.subject).toEqual({ kind: "machine" });
    expect(r.context).toEqual({ screen: "repo", repoName: "hanger-ai", selection: { kind: "none" } });
  });

  it("reads a repository tab's folder, and a home-relative path", () => {
    expect(askSubject({ ...base, onGlobal: false, sidebarItem: "~/Work/app:Skills" }).context).toMatchObject({ screen: "repo", repoName: "app" });
  });

  it("is the review screen on Needs review", () => {
    expect(askSubject({ ...base, onGlobal: false, sidebarItem: "review" }).context).toEqual({ screen: "review", selection: { kind: "none" } });
  });

  it("treats every other screen as the whole setup", () => {
    expect(askSubject({ ...base, onGlobal: false, sidebarItem: "linkmap" }).context.screen).toBe("global");
  });
});

// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, cleanup, within } from "@testing-library/react";
import SkillInstallCard from "./SkillInstallCard";
import type { Change, InstallFile, InstallFileText, Preview } from "../types/mcpProposals";

afterEach(cleanup);

/** The card of an Update (plan 2026-12-01, S2b.5): the new folder's files, each marked against the install record, the old
 *  folder's removed files as rows of their own, and the warning for a folder the person changed. Every figure is the backend's. */

const file = (path: string, over: Partial<InstallFile> = {}): InstallFile => ({ path, size: 100, executable: false, kind: "text", runs_code: false, ...over });
type Flag = Extract<Extract<Change, { type: "install_skill" }>["flags"][number], { type: "update" }>;

const card = (files: InstallFile[], flag: Flag): Preview => ({
  id: "00000000-0000-4000-8000-0000000000a1",
  at_ms: 1,
  expires_at_ms: 2,
  asked_by: "You",
  undo: false,
  name: "pdf-tools",
  to: null,
  target: { kind: "skill_install", name: "pdf-tools", repo: "owner1/skills", commit_short: "222222222222", engines: [] },
  change: { type: "install_skill", files, file_count: files.length, total_bytes: 300, runs_code_count: 0, binary_count: 0, flags: [flag], query: null },
});

const read = vi.fn(async (): Promise<InstallFileText> => ({ lines: ["x"], shown_lines: 1, total_lines: 1, truncated: false }));

describe("SkillInstallCard for an Update", () => {
  it("each_file_is_marked_new_changed_removed_or_unchanged_against_the_record", () => {
    const flag: Flag = {
      type: "update",
      local_changes: false,
      changes: [
        { path: "SKILL.md", status: "changed" },
        { path: "notes.md", status: "new" },
        { path: "same.md", status: "unchanged" },
        { path: "old.md", status: "removed" },
      ],
    };
    render(<SkillInstallCard preview={card([file("SKILL.md"), file("notes.md"), file("same.md")], flag)} readFile={read} />);
    const mark = (path: string) => within(document.querySelector(`[data-file="${path}"]`) as HTMLElement).getByText(/^(New|Changed|Removed|Unchanged)$/).textContent;
    expect(mark("SKILL.md")).toBe("Changed");
    expect(mark("notes.md")).toBe("New");
    expect(mark("same.md")).toBe("Unchanged");
    // A removed file is not in the new folder: it is a row of its own, with no body to open.
    expect(mark("old.md")).toBe("Removed");
    expect(within(document.querySelector('[data-file="old.md"]') as HTMLElement).queryByRole("button")).toBeNull();
  });

  it("local_changes_are_flagged", () => {
    const changes: Flag["changes"] = [{ path: "SKILL.md", status: "changed" }];
    render(<SkillInstallCard preview={card([file("SKILL.md")], { type: "update", changes, local_changes: true })} readFile={read} />);
    expect(screen.getByText("You've changed pdf-tools since it was installed. This update replaces your changes, and Hanger keeps them in the old folder.")).toBeTruthy();
    cleanup();
    render(<SkillInstallCard preview={card([file("SKILL.md")], { type: "update", changes, local_changes: false })} readFile={read} />);
    expect(screen.queryByText(/You've changed/)).toBeNull();
  });

  it("draws a removed file's hostile name as text, never as markup", () => {
    const hostile = "<img src=x onerror=alert(1)>.md";
    render(<SkillInstallCard preview={card([file("SKILL.md")], { type: "update", local_changes: false, changes: [{ path: "SKILL.md", status: "changed" }, { path: hostile, status: "removed" }] })} readFile={read} />);
    expect(screen.getByText(hostile)).toBeTruthy();
    expect(document.querySelector("img")).toBeNull();
  });

  it("an install's card has no marks", () => {
    const preview = card([file("SKILL.md")], { type: "update", local_changes: false, changes: [] });
    (preview.change as Extract<Change, { type: "install_skill" }>).flags = [];
    render(<SkillInstallCard preview={preview} readFile={read} />);
    expect(screen.queryByText(/^(New|Changed|Removed|Unchanged)$/)).toBeNull();
  });
});

// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, cleanup, fireEvent, waitFor, within } from "@testing-library/react";
import SkillInstallCard from "./SkillInstallCard";
import type { Change, InstallFile, InstallFileText, Preview } from "../types/mcpProposals";

afterEach(cleanup);

type Install = Extract<Change, { type: "install_skill" }>;

const file = (path: string, over: Partial<InstallFile> = {}): InstallFile => ({ path, size: 1234, executable: false, kind: "text", runs_code: false, ...over });

/** An install as `list_mcp_proposals` sends it. Every count is the backend's, so the fixture states them. */
const install = (files: InstallFile[], over: Partial<Install> = {}): Preview => ({
  id: "00000000-0000-4000-8000-0000000000a1",
  at_ms: 1795566217263,
  expires_at_ms: 1795566817263,
  asked_by: "Hanger's Agent",
  undo: false,
  name: "pdf-tools",
  to: null,
  target: { kind: "skill_install", name: "pdf-tools", repo: "owner1/skills", commit_short: "c6c7ee0fccac", engines: ["Codex", "Cursor"] },
  change: { type: "install_skill", files, file_count: files.length, total_bytes: 9000, runs_code_count: 0, binary_count: 0, flags: [], query: "pdf", ...over },
});

const text = (lines: string[], over: Partial<InstallFileText> = {}): InstallFileText => ({ lines, shown_lines: lines.length, total_lines: lines.length, truncated: false, ...over });

/** A reader that answers from a table and records every call. */
const reader = (table: Record<string, InstallFileText>) =>
  vi.fn(async (_id: string, path: string, _full: boolean): Promise<InstallFileText> => {
    const found = table[path];
    if (!found) throw "not_found";
    return found;
  });

const card = (preview: Preview, readFile: ReturnType<typeof reader>) => render(<SkillInstallCard preview={preview} readFile={readFile} />);

describe("SkillInstallCard", () => {
  it("lists every file with its size and type, and says where it comes from and goes", () => {
    const files = [file("SKILL.md"), file("docs/notes.md", { size: 2048 }), file("scripts/run.sh", { kind: "script", runs_code: true, executable: true }), file("logo.png", { kind: "binary" })];
    card(install(files, { runs_code_count: 1, binary_count: 1 }), reader({ "SKILL.md": text(["a"]), "scripts/run.sh": text(["b"]) }));
    for (const f of files) expect(screen.getByText(f.path)).toBeTruthy();
    expect(screen.getByText("owner1/skills")).toBeTruthy();
    expect(screen.getByText("c6c7ee0fccac")).toBeTruthy();
    expect(screen.getByText("pdf")).toBeTruthy();
    expect(screen.getByText("~/.agents/skills/pdf-tools")).toBeTruthy();
    expect(screen.getByText("Codex and Cursor")).toBeTruthy();
    expect(screen.getByText("2.0 KB")).toBeTruthy();
    expect(screen.getByText("1 file can run code.")).toBeTruthy();
  });

  it("shows the warning that a skill from GitHub is not checked", () => {
    // The caution the Find on GitHub preview carried; its test went with the preview (0b757573).
    card(install([file("SKILL.md")]), reader({ "SKILL.md": text(["a"]) }));
    expect(screen.getByText("Skills from GitHub aren't checked by GitHub or by Hanger. Read it before you install it.")).toBeTruthy();
  });

  it("opens SKILL.md whole at once", async () => {
    const read = reader({ "SKILL.md": text(["---", "name: pdf-tools", "---", "Use it."]) });
    card(install([file("SKILL.md")]), read);
    await waitFor(() => expect(screen.getByText("Use it.")).toBeTruthy());
    expect(read).toHaveBeenCalledWith("00000000-0000-4000-8000-0000000000a1", "SKILL.md", true);
  });

  it("a_script_row_opens_expanded_and_carries_runs_code", async () => {
    const read = reader({ "SKILL.md": text(["x"]), "scripts/run.sh": text(["#!/bin/sh", "echo hi"]) });
    card(install([file("SKILL.md"), file("scripts/run.sh", { kind: "script", runs_code: true, executable: true })], { runs_code_count: 1 }), read);
    await waitFor(() => expect(screen.getByText("echo hi")).toBeTruthy());
    expect(read).toHaveBeenCalledWith("00000000-0000-4000-8000-0000000000a1", "scripts/run.sh", false);
    const row = screen.getByText("scripts/run.sh").closest("[data-file]") as HTMLElement;
    expect(within(row).getByText("Runs code")).toBeTruthy();
    expect(row.querySelector("button[aria-expanded='true']")).toBeTruthy();
  });

  it("keeps another text file closed until it is opened, then shows its first lines", async () => {
    const read = reader({ "SKILL.md": text(["x"]), "docs/notes.md": text(["note one", "note two"]) });
    card(install([file("SKILL.md"), file("docs/notes.md")]), read);
    await waitFor(() => expect(read).toHaveBeenCalledTimes(1));
    expect(screen.queryByText("note one")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: /docs\/notes\.md/ }));
    await waitFor(() => expect(screen.getByText("note one")).toBeTruthy());
    expect(read).toHaveBeenLastCalledWith("00000000-0000-4000-8000-0000000000a1", "docs/notes.md", false);
  });

  it("says how much of a long file it shows, and Show all reads the whole file", async () => {
    const first = text(["l1", "l2"], { shown_lines: 200, total_lines: 450, truncated: true });
    const read = vi.fn(async (_i: string, path: string, full: boolean) => (path === "SKILL.md" ? text(["x"]) : full ? text(["l1", "l2", "l3"], { shown_lines: 450, total_lines: 450 }) : first));
    card(install([file("SKILL.md"), file("big.md")]), read);
    fireEvent.click(await screen.findByRole("button", { name: /big\.md/ }));
    await screen.findByText("Showing 200 of 450 lines");
    fireEvent.click(screen.getByRole("button", { name: "Show all" }));
    await screen.findByText("l3");
    expect(read).toHaveBeenLastCalledWith("00000000-0000-4000-8000-0000000000a1", "big.md", true);
    expect(screen.queryByText("Showing 200 of 450 lines")).toBeNull();
    expect(screen.queryByRole("button", { name: "Show all" })).toBeNull();
  });

  it("a_binary_row_has_no_body_and_is_flagged", async () => {
    const read = reader({ "SKILL.md": text(["x"]) });
    card(install([file("SKILL.md"), file("assets/logo.png", { kind: "binary" })], { binary_count: 1 }), read);
    const row = screen.getByText("assets/logo.png").closest("[data-file]") as HTMLElement;
    expect(within(row).getByText("Binary")).toBeTruthy();
    expect(within(row).getByText("Hanger doesn't show its contents.")).toBeTruthy();
    expect(row.querySelector("button")).toBeNull();
    await waitFor(() => expect(read).toHaveBeenCalledTimes(1));
    expect(read).not.toHaveBeenCalledWith(expect.anything(), "assets/logo.png", expect.anything());
  });

  it("draws hostile file names and file text as text nodes, never as markup", async () => {
    const name = `<img src=x onerror=steal(1)>.md`;
    const nasty = ['<img src=x onerror=steal(1)>', '"><script>steal(2)</script>', "<b>bold</b> &amp; &lt;i&gt;"];
    const read = reader({ "SKILL.md": text(nasty), [name]: text(nasty), "x/<svg onload=steal(3)>": text(nasty) });
    const { container } = card(install([file("SKILL.md"), file(name), file("x/<svg onload=steal(3)>", { kind: "script", runs_code: true })], { runs_code_count: 1 }), read);
    await waitFor(() => expect(screen.getAllByText('<img src=x onerror=steal(1)>').length).toBeGreaterThan(0));
    // The names and the text are on screen as the characters they are.
    expect(screen.getByText(name)).toBeTruthy();
    expect(screen.getByText("x/<svg onload=steal(3)>")).toBeTruthy();
    expect(screen.getAllByText("<b>bold</b> &amp; &lt;i&gt;").length).toBeGreaterThan(0);
    // And none of it became an element.
    for (const tag of ["img", "script", "b", "i"]) expect(container.querySelector(tag), tag).toBeNull();
    // The only svg is the row's own chevron, hidden from the reader, never one a file wrote.
    for (const svg of Array.from(container.querySelectorAll("svg"))) expect(svg.getAttribute("aria-hidden")).toBe("true");
    expect(container.querySelectorAll("[onerror],[onload]").length).toBe(0);
  });

  it("flags preset keys, a name that differs or is taken, and nested skills, in the plan's words", () => {
    card(
      install([file("SKILL.md")], {
        flags: [
          { type: "preset_keys", keys: ["github-repo", "github-path"] },
          { type: "name_differs", name: "other-name" },
          { type: "name_taken", name: "demo" },
          { type: "nested_skills", count: 2 },
        ],
      }),
      reader({ "SKILL.md": text(["x"]) })
    );
    expect(screen.getByText("A line match found github-* settings in this skill. Hanger ignores them.")).toBeTruthy();
    expect(screen.getByText(`Its SKILL.md names it "other-name", not "pdf-tools".`)).toBeTruthy();
    expect(screen.getByText(`"demo" is also the name of a skill you already have.`)).toBeTruthy();
    expect(screen.getByText("This folder holds 2 other skills.")).toBeTruthy();
  });

  it("says so when a file cannot be read, with the code's own line", async () => {
    const read = vi.fn(async (_i: string, path: string): Promise<InstallFileText> => {
      if (path === "SKILL.md") throw "staging_changed";
      return text(["x"]);
    });
    card(install([file("SKILL.md")]), read);
    await screen.findByText("This file changed on this Mac after Hanger fetched it, so Hanger won't show it.");
  });
});

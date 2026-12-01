// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup, waitFor, within } from "@testing-library/react";
import RecentChangesSheet from "./RecentChanges";
import type { RecentChange, RecentChanges } from "../types/recentChanges";

/**
 * The Recent changes sheet (Task 5 of
 * docs/plans/2026-11-28-slice4-recent-profiles-plan.md). Each source's Undo
 * goes to the command that holds its receipt, Restore writes only from the
 * warning's own button, and the figures and states are the backend's.
 *
 * The rows are the shapes `recent::list` sends, field for field, as
 * src-tauri/tests/recent_changes_tests.rs pins them: a Codex file write, a
 * Claude Code key write under a project (never restorable), a kept server
 * and a kept skill (`via: switch`, `direction: off`, `path: ""`).
 */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

const FILE_ROW: RecentChange = {
  id: "file:00000000-0000-4000-8000-000000000002",
  source: "file",
  at_ms: 1795566217263,
  engine_id: "codex",
  engine_name: "Codex",
  name: "beta",
  direction: "off",
  via: "switch",
  path: "~/.codex/config.toml",
  project: null,
  verb: null,
  undoable: true,
  restorable: true,
};
const KEY_ROW: RecentChange = {
  id: "file:00000000-0000-4000-8000-000000000003",
  source: "key",
  at_ms: 1795566210000,
  engine_id: "claude-code",
  engine_name: "Claude Code",
  name: "github",
  direction: "off",
  via: "switch",
  path: "~/.claude.json",
  project: "~/Projects/storefront",
  verb: null,
  undoable: true,
  restorable: false,
};
const KEPT_SERVER_ROW: RecentChange = {
  id: "kept:00000000-0000-4000-8000-000000000004",
  source: "kept_server",
  at_ms: 1795566200000,
  engine_id: "claude-code",
  engine_name: "Claude Code",
  name: "alpha",
  direction: "off",
  via: "switch",
  path: "",
  project: null,
  verb: null,
  undoable: true,
  restorable: false,
};
const KEPT_SKILL_ROW: RecentChange = {
  id: "kept:00000000-0000-4000-8000-000000000005",
  source: "kept_skill",
  at_ms: 1795566190000,
  engine_id: null,
  engine_name: null,
  name: "demo",
  direction: "off",
  via: "switch",
  path: "",
  project: null,
  verb: null,
  undoable: true,
  restorable: false,
};
const ALL: RecentChanges = { changes: [FILE_ROW, KEY_ROW, KEPT_SERVER_ROW, KEPT_SKILL_ROW], count: 4 };

const VENDOR_ROW: RecentChange = {
  id: "cmd:00000000-0000-4000-8000-0000000000c1",
  source: "vendor_cli",
  at_ms: 1795566180000,
  engine_id: "claude-code",
  engine_name: "Claude Code",
  name: "github",
  direction: "unknown",
  via: "switch",
  path: "",
  project: null,
  verb: null,
  undoable: false,
  restorable: false,
};

let list: RecentChanges = ALL;
const calls = (cmd: string) => invoke.mock.calls.filter(([c]) => c === cmd).map(([, args]) => args);
const rowOf = (line: string) => screen.getByText(line).closest("li") as HTMLElement;

beforeEach(() => {
  list = ALL;
  invoke.mockReset();
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "get_recent_changes") return list;
    if (cmd === "undo_recent_change" || cmd === "restore_backup")
      return { receipt_id: "file:00000000-0000-4000-8000-000000000009", changes: list };
    return null;
  });
});
afterEach(cleanup);

describe("Recent changes", () => {
  it("each_source_undoes_through_its_own_command", async () => {
    const onChanged = vi.fn();
    render(<RecentChangesSheet onChanged={onChanged} />);
    await screen.findByText("beta is off for Codex");

    fireEvent.click(within(rowOf("beta is off for Codex")).getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(calls("undo_recent_change")).toEqual([{ receiptId: FILE_ROW.id }]));

    fireEvent.click(within(rowOf("github is off for Claude Code")).getByRole("button", { name: "Undo" }));
    await waitFor(() =>
      expect(calls("undo_recent_change")).toEqual([{ receiptId: FILE_ROW.id }, { receiptId: KEY_ROW.id }])
    );

    fireEvent.click(
      within(rowOf("alpha is off for Claude Code. Hanger keeps its configuration.")).getByRole("button", { name: "Undo" })
    );
    await waitFor(() =>
      expect(calls("undo_mcp_switch")).toEqual([{ engineId: "claude-code", receiptId: KEPT_SERVER_ROW.id }])
    );

    fireEvent.click(
      within(rowOf("demo is off for every engine. Hanger keeps the skill.")).getByRole("button", { name: "Undo" })
    );
    await waitFor(() => expect(calls("undo_skill_switch")).toEqual([{ receiptId: KEPT_SKILL_ROW.id }]));

    // Nothing crossed to the wrong command, nothing was restored, and every
    // write asked for the rescan.
    expect(calls("undo_recent_change")).toHaveLength(2);
    expect(calls("restore_backup")).toEqual([]);
    await waitFor(() => expect(onChanged).toHaveBeenCalledTimes(4));
    // The key row names its project, and kept rows offer no Restore.
    expect(within(rowOf("github is off for Claude Code")).getByText("in ~/Projects/storefront")).toBeTruthy();
    expect(
      within(rowOf("alpha is off for Claude Code. Hanger keeps its configuration.")).queryByRole("button", { name: "Restore" })
    ).toBeNull();
  });

  it("restore_waits_for_the_warning_to_be_confirmed", async () => {
    render(<RecentChangesSheet />);
    await screen.findByText("beta is off for Codex");
    const row = rowOf("beta is off for Codex");

    fireEvent.click(within(row).getByRole("button", { name: "Restore" }));
    expect(
      within(row).getByText(
        "Restoring puts back the copy Hanger kept before this change. Later edits to ~/.codex/config.toml are overwritten. You can undo the restore until the file changes again."
      )
    ).toBeTruthy();
    expect(calls("restore_backup")).toEqual([]);

    // Cancel closes it and writes nothing.
    fireEvent.click(within(row).getByRole("button", { name: "Cancel" }));
    expect(within(row).queryByRole("button", { name: "Restore this copy" })).toBeNull();
    expect(calls("restore_backup")).toEqual([]);

    fireEvent.click(within(row).getByRole("button", { name: "Restore" }));
    fireEvent.click(within(row).getByRole("button", { name: "Restore this copy" }));
    await waitFor(() => expect(calls("restore_backup")).toEqual([{ receiptId: FILE_ROW.id }]));
    expect(calls("undo_recent_change")).toEqual([]);
  });

  it("a_row_that_cannot_be_undone_offers_no_undo", async () => {
    list = { changes: [{ ...FILE_ROW, undoable: false, restorable: false }], count: 1 };
    render(<RecentChangesSheet />);
    await screen.findByText("beta is off for Codex");
    const row = rowOf("beta is off for Codex");

    const undo = within(row).getByRole("button", { name: "Undo" });
    const restore = within(row).getByRole("button", { name: "Restore" });
    expect(undo.getAttribute("aria-disabled")).toBe("true");
    expect(restore.getAttribute("aria-disabled")).toBe("true");
    // The reasons, as descriptions.
    expect(undo.getAttribute("aria-describedby")).toBeTruthy();
    expect(document.getElementById(undo.getAttribute("aria-describedby")!)?.textContent).toBe(
      "This can't be undone now."
    );
    expect(document.getElementById(restore.getAttribute("aria-describedby")!)?.textContent).toBe(
      "Hanger has no unchanged copy to put back, or the file already holds it."
    );

    fireEvent.click(undo);
    fireEvent.click(restore);
    expect(within(row).queryByRole("button", { name: "Restore this copy" })).toBeNull();
    expect(calls("undo_recent_change")).toEqual([]);
    expect(calls("restore_backup")).toEqual([]);
  });

  it("a_vendor_row_that_cannot_be_undone_offers_no_undo", async () => {
    list = { changes: [VENDOR_ROW], count: 1 };
    render(<RecentChangesSheet />);
    const line = await screen.findByText("Changed github with Claude Code's own command");
    const row = line.closest("li") as HTMLElement;
    const undo = within(row).getByRole("button", { name: "Undo" });
    expect(undo.getAttribute("aria-disabled")).toBe("true");
    expect(within(row).queryByRole("button", { name: "Restore" })).toBeNull();
    fireEvent.click(undo);
    expect(invoke.mock.calls.filter(([c]) => c !== "get_recent_changes")).toEqual([]);
  });

  it("an_install_row_undo_names_the_backup_when_the_skill_had_been_changed", async () => {
    // Review of S2c, finding 2: the person replaced the installed skill with their own and pressed Undo. Undo never refuses, so
    // their folder was moved aside; the row says so and says where.
    const backup = "~/Library/Application Support/com.rkarthik.hanger/backups/skills/00000000-0000-4000-8000-0000000000b1/pdf-tools";
    const install: RecentChange = { ...VENDOR_ROW, id: "cmd:00000000-0000-4000-8000-0000000000c2", engine_id: null, engine_name: null, name: "pdf-tools", verb: "install", undoable: true };
    list = { changes: [install], count: 1 };
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_recent_changes") return list;
      if (cmd === "undo_vendor_change") {
        list = { changes: [{ ...install, undoable: false }], count: 1 };
        return { receipt_id: null, install: { already_gone: false, changed_since_install: true, links_removed: 0, backup } };
      }
      return undefined;
    });
    render(<RecentChangesSheet />);
    await screen.findByText(/pdf-tools/);
    const row = screen.getAllByRole("listitem")[0];
    fireEvent.click(within(row).getByRole("button", { name: "Undo" }));
    const notice = await within(row).findByRole("status");
    expect(notice.textContent).toBe(`You'd changed pdf-tools. Hanger moved your version out of the global store, to ${backup}.`);
  });

  it("a_vendor_row_undoes_through_undo_vendor_change", async () => {
    list = { changes: [{ ...VENDOR_ROW, undoable: true }], count: 1 };
    const onChanged = vi.fn();
    render(<RecentChangesSheet onChanged={onChanged} />);
    const line = await screen.findByText("Changed github with Claude Code's own command");
    const row = line.closest("li") as HTMLElement;
    expect(within(row).queryByRole("button", { name: "Restore" })).toBeNull();
    fireEvent.click(within(row).getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(onChanged).toHaveBeenCalledTimes(1));
    expect(calls("undo_vendor_change")).toEqual([{ receiptId: VENDOR_ROW.id }]);
    expect(calls("undo_recent_change")).toEqual([]);
  });

  const VENDOR_LINES: [string, string][] = [
    ["already_there", "A skill with that name is back in the global store, so Hanger left it alone."],
    ["not_undoable", "Hanger can't take this one back now. Nothing was changed."],
    ["refused_value", "Hanger couldn't read what this change would take back. Nothing was changed."],
    ["unparseable", "Hanger couldn't read the tool's reply, so it can't tell whether anything changed."],
  ];
  it.each(VENDOR_LINES)("a_vendor_row_failed_undo_%s_says_its_signed_line", async (code, line) => {
    list = { changes: [{ ...VENDOR_ROW, undoable: true }], count: 1 };
    const base = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (cmd: string, args: unknown) => {
      if (cmd === "undo_vendor_change") throw code;
      return base(cmd, args);
    });
    render(<RecentChangesSheet />);
    const row = (await screen.findByText("Changed github with Claude Code's own command")).closest("li") as HTMLElement;
    fireEvent.click(within(row).getByRole("button", { name: "Undo" }));
    expect(await within(row).findByText(line)).toBeTruthy();
  });

  it("a_claude_row_failed_undo_outside_the_four_says_the_plugin_panes_line", async () => {
    list = { changes: [{ ...VENDOR_ROW, undoable: true }], count: 1 };
    const base = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (cmd: string, args: unknown) => {
      if (cmd === "undo_vendor_change") throw "not_run";
      return base(cmd, args);
    });
    render(<RecentChangesSheet />);
    const row = (await screen.findByText("Changed github with Claude Code's own command")).closest("li") as HTMLElement;
    fireEvent.click(within(row).getByRole("button", { name: "Undo" }));
    expect(await within(row).findByText("Claude Code didn't finish in time. Check the plugin list before you try again.")).toBeTruthy();
    expect(within(row).queryByText(/Nothing was changed/)).toBeNull();
  });

  it("a_claude_row_failed_undo_cli_refused_says_the_plugin_panes_line", async () => {
    list = { changes: [{ ...VENDOR_ROW, undoable: true }], count: 1 };
    const base = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (cmd: string, args: unknown) => {
      if (cmd === "undo_vendor_change") throw "cli_refused";
      return base(cmd, args);
    });
    render(<RecentChangesSheet />);
    const row = (await screen.findByText("Changed github with Claude Code's own command")).closest("li") as HTMLElement;
    fireEvent.click(within(row).getByRole("button", { name: "Undo" }));
    expect(await within(row).findByText("Claude Code didn't make the change.")).toBeTruthy();
    expect(within(row).queryByText(/Nothing was changed/)).toBeNull();
  });

  it("a_row_with_no_claude_engine_keeps_the_generic_line_for_cli_refused", async () => {
    list = { changes: [{ ...VENDOR_ROW, engine_id: "gh", engine_name: "gh", undoable: true }], count: 1 };
    const base = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (cmd: string, args: unknown) => {
      if (cmd === "undo_vendor_change") throw "cli_refused";
      return base(cmd, args);
    });
    render(<RecentChangesSheet />);
    const row = (await screen.findByText("Changed github with gh's own command")).closest("li") as HTMLElement;
    fireEvent.click(within(row).getByRole("button", { name: "Undo" }));
    expect(await within(row).findByText("Hanger couldn't make that change. Nothing was changed.")).toBeTruthy();
  });

  it("a_non_vendor_row_with_already_there_keeps_the_switch_line", async () => {
    list = { changes: [KEY_ROW], count: 1 };
    const base = invoke.getMockImplementation()!;
    invoke.mockImplementation(async (cmd: string, args: unknown) => {
      if (cmd === "undo_recent_change") throw "already_there";
      return base(cmd, args);
    });
    render(<RecentChangesSheet />);
    const row = (await screen.findAllByRole("listitem"))[0];
    fireEvent.click(within(row).getByRole("button", { name: "Undo" }));
    expect(await within(row).findByText(/is already declared for/)).toBeTruthy();
  });

  it("a_vendor_row_without_an_engine_names_a_vendor", async () => {
    list = { changes: [{ ...VENDOR_ROW, engine_id: null, engine_name: null, name: "pdf" }], count: 1 };
    render(<RecentChangesSheet />);
    expect(await screen.findByText("Changed pdf with a vendor's own command")).toBeTruthy();
  });

  it("the_heading_figure_is_the_backends_count", async () => {
    list = { changes: [FILE_ROW, KEY_ROW], count: 7 };
    render(<RecentChangesSheet />);
    const heading = await screen.findByRole("heading", { name: /Recent changes/ });
    await waitFor(() => expect(heading.textContent).toBe("Recent changes7"));
  });

  it("nothing_is_said_before_the_list_arrives", async () => {
    invoke.mockImplementation(() => new Promise(() => {}));
    render(<RecentChangesSheet />);
    const heading = await screen.findByRole("heading", { name: /Recent changes/ });
    expect(heading.textContent).toBe("Recent changes");
    expect(screen.queryByText("No changes on record.")).toBeNull();
    expect(screen.queryByText(/Deploys aren't listed here/)).toBeNull();
    expect(screen.queryByRole("list")).toBeNull();
  });

  it("an empty list is a finding, with the line on what it doesn't cover", async () => {
    list = { changes: [], count: 0 };
    render(<RecentChangesSheet />);
    expect(await screen.findByText("No changes on record.")).toBeTruthy();
    expect(
      screen.getByText(
        "Deploys aren't listed here. They keep their own backups. Switching a Claude Code server back on leaves no entry either."
      )
    ).toBeTruthy();
    expect(screen.getByRole("heading", { name: /Recent changes/ }).textContent).toBe("Recent changes0");
  });

  it("a refused restore says so on its row", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_recent_changes") return list;
      if (cmd === "restore_backup") throw "not_undoable";
      return null;
    });
    render(<RecentChangesSheet />);
    await screen.findByText("beta is off for Codex");
    const row = rowOf("beta is off for Codex");
    fireEvent.click(within(row).getByRole("button", { name: "Restore" }));
    fireEvent.click(within(row).getByRole("button", { name: "Restore this copy" }));
    expect(await within(row).findByText("Hanger can't restore that copy now.")).toBeTruthy();
  });

  it("a key write's Restore is unavailable and says Claude Code rewrites the file itself", async () => {
    render(<RecentChangesSheet />);
    await screen.findByText("github is off for Claude Code");
    const restore = within(rowOf("github is off for Claude Code")).getByRole("button", { name: "Restore" });
    expect(restore.getAttribute("aria-disabled")).toBe("true");
    expect(document.getElementById(restore.getAttribute("aria-describedby")!)?.textContent).toBe(
      "Claude Code rewrites this file itself, so Hanger undoes this change by key and doesn't restore old copies."
    );
    fireEvent.click(restore);
    expect(screen.queryByRole("button", { name: "Restore this copy" })).toBeNull();
  });

  it("an Undo reads back on or off again, a restore names its file, and an Undo of a restore says it took it back", async () => {
    // Shapes from nested_undo_and_restore_receipts_read_by_their_outermost_step_and_parity.
    list = {
      changes: [
        { ...FILE_ROW, id: "file:a", via: "undo", direction: "on" },
        { ...FILE_ROW, id: "file:b", via: "undo", direction: "off" },
        { ...FILE_ROW, id: "file:c", via: "restore", direction: "unknown" },
        { ...FILE_ROW, id: "file:d", via: "undo", direction: "unknown" },
        // Unparsed: no engine, no name (an_engine_hanger_does_not_know_lists_with_no_engine_or_name).
        { ...FILE_ROW, id: "file:e", engine_id: null, engine_name: null, name: null, direction: "unknown", path: "~/.other/config.json" },
      ],
      count: 5,
    };
    render(<RecentChangesSheet />);
    await screen.findByText("Changed ~/.other/config.json");
    // Row by row, in the backend's order: each line belongs to its own row.
    const lines = Array.from(document.querySelectorAll("li")).map((li) => li.firstElementChild?.firstElementChild?.textContent);
    expect(lines).toEqual([
      "beta is back on for Codex",
      "beta is off for Codex again",
      "Restored an earlier copy of ~/.codex/config.toml",
      "Took back the restore of ~/.codex/config.toml",
      "Changed ~/.other/config.json",
    ]);
  });

  it("a refused Undo says why on its row and asks for no rescan", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_recent_changes") return list;
      if (cmd === "undo_recent_change") throw "changed_since_read";
      return null;
    });
    const onChanged = vi.fn();
    render(<RecentChangesSheet onChanged={onChanged} />);
    await screen.findByText("beta is off for Codex");
    const row = rowOf("beta is off for Codex");
    fireEvent.click(within(row).getByRole("button", { name: "Undo" }));
    expect(
      await within(row).findByText("~/.codex/config.toml changed while Hanger was working. Nothing was written. Try again.")
    ).toBeTruthy();
    expect(onChanged).not.toHaveBeenCalled();
  });

  it("reads the list again when the host's changed tick moves, so a switch made elsewhere shows up", async () => {
    list = { changes: [KEY_ROW], count: 1 };
    const { rerender } = render(<RecentChangesSheet refreshKey={0} />);
    await screen.findByText("github is off for Claude Code");
    expect(screen.queryByText("beta is off for Codex")).toBeNull();

    list = { changes: [FILE_ROW, KEY_ROW], count: 2 };
    rerender(<RecentChangesSheet refreshKey={1} />);
    expect(await screen.findByText("beta is off for Codex")).toBeTruthy();
    expect(calls("get_recent_changes")).toHaveLength(2);
  });
});

describe("Redo on an install row (S2d)", () => {
  const BACKUP = "~/Library/Application Support/com.rkarthik.hanger/backups/skills/00000000-0000-4000-8000-0000000000b1/pdf-tools";
  const INSTALL: RecentChange = { ...VENDOR_ROW, id: "cmd:00000000-0000-4000-8000-0000000000c2", engine_id: null, engine_name: null, name: "pdf-tools", verb: "install", undoable: false, redoable: true };
  const redoButton = (row: HTMLElement) => within(row).queryByRole("button", { name: "Redo" });

  it("a_row_offers_redo_only_when_the_backend_says_it_is_redoable", async () => {
    list = { changes: [INSTALL, { ...VENDOR_ROW, undoable: true }], count: 2 };
    render(<RecentChangesSheet />);
    await screen.findByText("Changed github with Claude Code's own command");
    const [install, other] = screen.getAllByRole("listitem");
    expect(redoButton(install)).not.toBeNull();
    expect(redoButton(other)).toBeNull();
    expect(within(install).getByRole("button", { name: "Undo" }).getAttribute("aria-disabled")).toBe("true");
  });

  it("redo_goes_to_redo_vendor_change_says_the_skill_is_back_and_reads_the_list_again", async () => {
    list = { changes: [INSTALL], count: 1 };
    const onChanged = vi.fn();
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_recent_changes") return list;
      if (cmd === "redo_vendor_change") {
        list = { changes: [{ ...INSTALL, undoable: true, redoable: undefined }], count: 1 };
        return { links_restored: 1, links_not_restored: 0 };
      }
      return undefined;
    });
    render(<RecentChangesSheet onChanged={onChanged} />);
    await screen.findByText(/pdf-tools/);
    fireEvent.click(redoButton(screen.getAllByRole("listitem")[0])!);
    const notice = await within(screen.getAllByRole("listitem")[0]).findByRole("status");
    expect(notice.textContent).toBe("pdf-tools is back in the global store.");
    expect(calls("redo_vendor_change")).toEqual([{ receiptId: INSTALL.id }]);
    expect(calls("undo_vendor_change")).toEqual([]);
    expect(onChanged).toHaveBeenCalledTimes(1);
    await waitFor(() => expect(redoButton(screen.getAllByRole("listitem")[0])).toBeNull());
    expect(within(screen.getAllByRole("listitem")[0]).getByRole("button", { name: "Undo" }).getAttribute("aria-disabled")).toBeNull();
  });

  it("a_refused_redo_says_its_line_and_keeps_the_button", async () => {
    list = { changes: [INSTALL], count: 1 };
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_recent_changes") return list;
      if (cmd === "redo_vendor_change") throw "already_there";
      return undefined;
    });
    render(<RecentChangesSheet />);
    await screen.findByText(/pdf-tools/);
    fireEvent.click(redoButton(screen.getAllByRole("listitem")[0])!);
    const alert = await within(screen.getAllByRole("listitem")[0]).findByRole("alert");
    expect(alert.textContent).toBe("There's a skill named pdf-tools in the global store again. Hanger changed nothing and kept its copy.");
    expect(redoButton(screen.getAllByRole("listitem")[0])).not.toBeNull();
  });

  it("an_undo_that_set_the_folder_aside_is_followed_by_a_redo_button_on_the_same_row", async () => {
    const live: RecentChange = { ...INSTALL, undoable: true, redoable: undefined };
    list = { changes: [live], count: 1 };
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_recent_changes") return list;
      if (cmd === "undo_vendor_change") {
        list = { changes: [INSTALL], count: 1 };
        return { receipt_id: null, install: { already_gone: false, changed_since_install: false, links_removed: 0, backup: BACKUP } };
      }
      return undefined;
    });
    render(<RecentChangesSheet />);
    await screen.findByText(/pdf-tools/);
    expect(redoButton(screen.getAllByRole("listitem")[0])).toBeNull();
    fireEvent.click(within(screen.getAllByRole("listitem")[0]).getByRole("button", { name: "Undo" }));
    await waitFor(() => expect(redoButton(screen.getAllByRole("listitem")[0])).not.toBeNull());
    expect(within(screen.getAllByRole("listitem")[0]).getByRole("status").textContent).toBe(`Took pdf-tools out of the global store. Hanger kept the folder at ${BACKUP}.`);
  });
});

describe("an install row's Undo that moved the folder and could not save the record (S2d review F1)", () => {
  it("says the skill is out of the global store, not that nothing was changed", async () => {
    const install: RecentChange = { ...VENDOR_ROW, id: "cmd:00000000-0000-4000-8000-0000000000c3", engine_id: null, engine_name: null, name: "pdf-tools", verb: "install", undoable: true };
    list = { changes: [install], count: 1 };
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_recent_changes") return list;
      if (cmd === "undo_vendor_change") throw "not_recorded";
      return undefined;
    });
    render(<RecentChangesSheet />);
    await screen.findByText(/pdf-tools/);
    fireEvent.click(within(screen.getAllByRole("listitem")[0]).getByRole("button", { name: "Undo" }));
    const alert = await within(screen.getAllByRole("listitem")[0]).findByRole("alert");
    expect(alert.textContent).toBe("pdf-tools is out of the global store, but Hanger couldn't save its record.");
  });
});

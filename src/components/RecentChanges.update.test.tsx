// @vitest-environment happy-dom
import { describe, it, expect, vi, afterEach } from "vitest";
import { render, screen, fireEvent, cleanup, within } from "@testing-library/react";
import RecentChangesSheet from "./RecentChanges";
import type { RecentChange } from "../types/recentChanges";

afterEach(cleanup);

/** An Update's row in Recent changes (plan 2026-12-01, S2b.3): Undo that cannot find the folder Hanger set aside says so, and the
 *  row keeps its button, since the refusal clears if the person puts the folder back. */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

const UPDATE_ROW: RecentChange = {
  id: "cmd:00000000-0000-4000-8000-0000000000d1",
  source: "vendor_cli",
  at_ms: 1795566217263,
  engine_id: null,
  engine_name: null,
  name: "pdf-tools",
  direction: "unknown",
  via: "switch",
  path: "",
  project: null,
  verb: "update",
  undoable: true,
  restorable: false,
};

describe("an Update row's Undo whose backup is gone", () => {
  it("says Hanger left the skill as it is, and keeps the Undo button", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_recent_changes") return { changes: [UPDATE_ROW], count: 1 };
      if (cmd === "undo_vendor_change") throw "backup_gone";
      return undefined;
    });
    render(<RecentChangesSheet />);
    await screen.findByText(/pdf-tools/);
    fireEvent.click(within(screen.getAllByRole("listitem")[0]).getByRole("button", { name: "Undo" }));
    const alert = await within(screen.getAllByRole("listitem")[0]).findByRole("alert");
    expect(alert.textContent).toBe("Hanger can't find the folder it set aside, so it left pdf-tools as it is.");
    expect(within(screen.getAllByRole("listitem")[0]).getByRole("button", { name: "Undo" })).toBeTruthy();
  });

  it("an Update's Undo that put the old version back says so", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_recent_changes") return { changes: [UPDATE_ROW], count: 1 };
      if (cmd === "undo_vendor_change") return { receipt_id: null, install: { already_gone: false, changed_since_install: false, links_removed: 0, backup: "~/Library/x/backups/skills/abc/pdf-tools", update: true } };
      return undefined;
    });
    render(<RecentChangesSheet />);
    await screen.findByText(/pdf-tools/);
    fireEvent.click(within(screen.getAllByRole("listitem")[0]).getByRole("button", { name: "Undo" }));
    const status = await within(screen.getAllByRole("listitem")[0]).findByRole("status");
    expect(status.textContent).toBe("Took the update to pdf-tools back. Hanger kept the new folder at ~/Library/x/backups/skills/abc/pdf-tools.");
  });
});

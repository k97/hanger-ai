// @vitest-environment happy-dom
import { render, screen, cleanup, waitFor } from "@testing-library/react";
import { describe, it, expect, afterEach, beforeEach, vi } from "vitest";
import type { NewServer } from "../types/newServer";

const invokeMock = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => invokeMock(cmd, args),
}));

import AddServerPane from "./AddServerPane";
import type { AddEngine } from "./AddServerForm";

const ENGINES: AddEngine[] = [
  { id: "claude-code", name: "Claude Code", engineKey: "claude_code", refused: "no_entry_write" },
  { id: "codex", name: "Codex", engineKey: "codex", refused: "no_entry_write" },
];

const COPIED: NewServer = {
  name: "spades-audio",
  launch: { kind: "command", command: "node", args: ["/opt/spades/index.js"] },
  env: [],
  headers: [],
};

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockImplementation(async (cmd: string) => {
    if (cmd === "get_mcp_server_entry") return COPIED;
    if (cmd === "check_mcp_server_entry") return [];
    throw new Error(`unexpected ${cmd}`);
  });
});
afterEach(cleanup);

const noop = () => {};

describe("AddServerPane", () => {
  it("puts the MCP Registry search above the form", () => {
    render(<AddServerPane engines={ENGINES} onAdded={noop} onCancel={noop} />);
    const search = screen.getByLabelText("Search the MCP Registry");
    const name = screen.getByLabelText("Name");
    expect(search.compareDocumentPosition(name) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("an engine Hanger can't write to is disabled, with the no_entry_write line", () => {
    render(<AddServerPane engines={ENGINES} onAdded={noop} onCancel={noop} />);
    const radio = screen.getByRole("radio", { name: "Codex" }) as HTMLInputElement;
    expect(radio.disabled).toBe(true);
    expect(
      screen.getAllByText("Hanger can't add or remove Codex servers yet. It hasn't confirmed how Codex stores them.")
    ).toHaveLength(1);
  });

  it("Copy to… reads the entry by its key and fills the form, with the preview line and a Copy button", async () => {
    render(<AddServerPane engines={ENGINES} copyFrom={{ key: "k1", name: "spades-audio" }} onAdded={noop} onCancel={noop} />);
    await waitFor(() => expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe("spades-audio"));
    expect(invokeMock).toHaveBeenCalledWith("get_mcp_server_entry", { fromKey: "k1" });
    expect((screen.getByLabelText("Command") as HTMLInputElement).value).toBe("node");
    expect(screen.getByRole("button", { name: "Copy" })).toBeTruthy();
    // No Registry search while copying.
    expect(screen.queryByLabelText("Search the MCP Registry")).toBeNull();
  });

  it("the preview names the engine once one is chosen", async () => {
    const open: AddEngine[] = [{ id: "codex", name: "Codex", engineKey: "codex" }];
    render(<AddServerPane engines={open} copyFrom={{ key: "k1", name: "spades-audio" }} onAdded={noop} onCancel={noop} />);
    expect(await screen.findByText("Copies spades-audio's command, arguments and URL to Codex.")).toBeTruthy();
  });

  it("a copy that can't be read says so through the failure line", async () => {
    invokeMock.mockImplementation(async () => {
      throw "not_found";
    });
    render(<AddServerPane engines={ENGINES} copyFrom={{ key: "k1", name: "spades-audio" }} onAdded={noop} onCancel={noop} />);
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.getByRole("alert").textContent).toBe("Hanger can't find that server any more.");
  });
});

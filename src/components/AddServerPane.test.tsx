// @vitest-environment happy-dom
import { render, screen, cleanup, waitFor, fireEvent } from "@testing-library/react";
import { describe, it, expect, afterEach, beforeEach, vi } from "vitest";
import type { AddEngine, NewServer, NewServerCheck } from "../types/newServer";
import type { SwitchReply } from "../types/engineContext";

/**
 * The inspector column's body for "Add server" and "Copy to…" (docs/plans/2026-12-01-add-server-redesign.md, A3). The
 * screen's own states are in AddServerScreen.test.tsx; this file holds what the pane adds: the source of a copy, read
 * by its key, and the room under the last line. It replaces the old form's pane tests: what they pinned about a copy
 * (the entry read by key, the values line, the key passed on the write, no values held, an unreadable source) is here.
 */

const invokeMock = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => invokeMock(cmd, args),
}));

import AddServerPane from "./AddServerPane";
import { copyPreviewLine, copyValuesLine } from "../utils/switchCopy";
import { copySourceLine } from "../utils/addScreenCopy";

const ENGINES: AddEngine[] = [
  { id: "claude-code", name: "Claude Code", engineKey: "claude_code" },
  { id: "codex", name: "Codex", engineKey: "codex" },
];
const COPIED: NewServer = {
  name: "spades-audio",
  launch: { kind: "command", command: "node", args: ["/opt/spades/index.js"] },
  env: [],
  headers: [],
};
const OK: NewServerCheck = { fields: [], findings: [], engines: ENGINES.map((e) => ({ engine_id: e.id, take: { kind: "ok" }, note: null })) };
const REPLY = { context: {}, receipt_id: "r", undoable: true } as unknown as SwitchReply;

let literalKeys: string[];
beforeEach(() => {
  literalKeys = [];
  invokeMock.mockReset();
  invokeMock.mockImplementation(async (cmd: string) => {
    if (cmd === "get_mcp_server_entry") return { server: COPIED, literal_keys: literalKeys };
    if (cmd === "check_new_server") return OK;
    if (cmd === "add_mcp_server") return REPLY;
    throw new Error(`unexpected ${cmd}`);
  });
});
afterEach(cleanup);

const noop = () => {};

describe("AddServerPane", () => {
  // happy-dom lays nothing out and measures nothing, so this is a class-contract guard standing in for a screenshot:
  // the dev toolbar floats over the pane's bottom right, and the last line must be able to scroll clear of it.
  it.each([
    ["add", undefined],
    ["copy", { key: "k1", name: "spades-audio" }],
  ])("the %s pane reserves bottom padding for the dev toolbar", async (_label, copyFrom) => {
    const { container } = render(<AddServerPane engines={ENGINES} copyFrom={copyFrom} onAdded={noop} onCancel={noop} />);
    const root = container.firstElementChild as HTMLElement;
    const pb = Array.from(root.classList).map((c) => /^pb-(\d+)$/.exec(c)).find(Boolean);
    expect(pb && Number(pb[1])).toBeGreaterThanOrEqual(16);
  });

  it("puts the paste box above the Registry search", () => {
    render(<AddServerPane engines={ENGINES} onAdded={noop} onCancel={noop} />);
    const box = screen.getByLabelText("Paste a command, URL or JSON");
    const search = screen.getByRole("button", { name: "Search the MCP Registry" });
    expect(box.compareDocumentPosition(search) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("Copy to… reads the entry by its key and fills the card, with the preview line and a Copy button", async () => {
    render(<AddServerPane engines={ENGINES} copyFrom={{ key: "k1", name: "spades-audio" }} onAdded={noop} onCancel={noop} />);
    await waitFor(() => expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe("spades-audio"));
    expect(invokeMock).toHaveBeenCalledWith("get_mcp_server_entry", { fromKey: "k1" });
    expect(screen.getByText("node /opt/spades/index.js")).toBeTruthy();
    expect(await screen.findByText(copyPreviewLine({ server: "spades-audio", engine: "Claude Code and Codex" }))).toBeTruthy();
    expect(screen.getByRole("button", { name: "Copy" })).toBeTruthy();
    // No paste box and no Registry search while copying.
    expect(screen.queryByLabelText("Paste a command, URL or JSON")).toBeNull();
    expect(screen.queryByRole("button", { name: "Search the MCP Registry" })).toBeNull();
  });

  it("a copy that carries literals names them, passes copyFrom on the write, and never holds a value", async () => {
    literalKeys = ["LOG_LEVEL", "REGION"];
    render(<AddServerPane engines={ENGINES} copyFrom={{ key: "k1", name: "spades-audio" }} onAdded={noop} onCancel={noop} />);
    expect(await screen.findByText(copyValuesLine(["LOG_LEVEL", "REGION"]))).toBeTruthy();
    expect(screen.queryByRole("textbox", { name: /value/i })).toBeNull();
    await screen.findByText(copyPreviewLine({ server: "spades-audio", engine: "Claude Code and Codex" }));
    fireEvent.click(screen.getByRole("button", { name: "Copy" }));
    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith("add_mcp_server", expect.objectContaining({ copyFrom: "k1" })));
    await waitFor(() => expect(invokeMock).toHaveBeenCalledWith("check_new_server", expect.objectContaining({ copyFrom: "k1" })));
  });

  it("a copy with no literals shows no values line", async () => {
    render(<AddServerPane engines={ENGINES} copyFrom={{ key: "k1", name: "spades-audio" }} onAdded={noop} onCancel={noop} />);
    await screen.findByText(copyPreviewLine({ server: "spades-audio", engine: "Claude Code and Codex" }));
    expect(screen.queryByText(/Also carries the values/)).toBeNull();
  });

  it("a copy that can't be read says so, in the source's words", async () => {
    invokeMock.mockImplementation(async () => {
      throw "not_found";
    });
    render(<AddServerPane engines={ENGINES} copyFrom={{ key: "k1", name: "spades-audio" }} onAdded={noop} onCancel={noop} />);
    expect((await screen.findByRole("alert")).textContent).toBe("Hanger can't find that server any more.");
    expect(copySourceLine("not_found")).toBe("Hanger can't find that server any more.");
  });

  it("an unreadable source file names the server being copied, not an engine", async () => {
    invokeMock.mockImplementation(async () => {
      throw "unparseable";
    });
    render(<AddServerPane engines={ENGINES} copyFrom={{ key: "k1", name: "spades-audio" }} onAdded={noop} onCancel={noop} />);
    expect((await screen.findByRole("alert")).textContent).toBe(copySourceLine("unparseable"));
    expect(screen.queryByLabelText("Name")).toBeNull();
  });
});

// @vitest-environment happy-dom
import { render, screen, fireEvent, cleanup, within } from "@testing-library/react";
import { describe, it, expect, afterEach, beforeEach, vi } from "vitest";
import AddServerScreen, { type AddScreenApi } from "./AddServerScreen";
import { addLine } from "../utils/switchCopy";
import { PASTE_EXAMPLES } from "../utils/addScreenCopy";
import type { SwitchReply } from "../types/engineContext";
import type { AddEngine, NewServerCheck } from "../types/newServer";

/**
 * What happens after Add (docs/plans/2026-12-01-add-server-redesign.md, 7.3 states 7 and 8): every engine written
 * closes the pane with the group for the notice; any engine refused keeps it open on the result rows, where Try again
 * re-sends only that engine, Undo takes one back, and Done closes with what is still added.
 */

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

const ENGINES: AddEngine[] = [
  { id: "claude-code", name: "Claude Code", engineKey: "claude_code" },
  { id: "codex", name: "Codex", engineKey: "codex" },
];
const reply = (id: string): SwitchReply => ({ context: {} as SwitchReply["context"], receipt_id: `r-${id}`, undoable: true });
const ALL_OK: NewServerCheck = { fields: [], findings: [], engines: ENGINES.map((e) => ({ engine_id: e.id, take: { kind: "ok" }, note: null })) };

let refuse: Record<string, string[]>;
function setup(over: { repository?: { path: string } } = {}) {
  const api = {
    check: vi.fn(async () => ALL_OK),
    add: vi.fn(async (id: string) => {
      const next = refuse[id]?.shift();
      if (next) throw next;
      return reply(id);
    }),
    undo: vi.fn(async (id: string) => reply(`undo-${id}`)),
  } satisfies AddScreenApi;
  const onAdded = vi.fn();
  const onCancel = vi.fn();
  const onChanged = vi.fn();
  const view = render(<AddServerScreen engines={ENGINES} api={api} onAdded={onAdded} onCancel={onCancel} onChanged={onChanged} {...over} />);
  return { api, onAdded, onCancel, onChanged, unmount: view.unmount };
}
beforeEach(() => {
  invoke.mockReset();
  refuse = {};
});
afterEach(cleanup);

async function pasteAndAdd(text: string) {
  const box = screen.getByLabelText("Paste a command, URL or JSON");
  fireEvent.paste(box, { clipboardData: { getData: () => text } });
  fireEvent.change(box, { target: { value: text } });
  await screen.findByText("Adds to Claude Code and Codex.");
  fireEvent.click(screen.getByRole("button", { name: "Add" }));
}
const row = (name: string) => screen.getByText(name).closest("[data-row]") as HTMLElement;

describe("state 8, every engine written", () => {
  it("closes the pane with the group, once, and shows no result rows", async () => {
    const { onAdded, onChanged } = setup();
    await pasteAndAdd("npx -y @upstash/context7-mcp");
    await vi.waitFor(() => expect(onAdded).toHaveBeenCalledTimes(1));
    const group = onAdded.mock.calls[0][0];
    expect(group).toMatchObject({ kind: "added", source: "command", serverName: "context7" });
    expect(group.project).toBeUndefined();
    expect(group.outcomes.map((o: { engineId: string; status: string }) => [o.engineId, o.status])).toEqual([
      ["claude-code", "added"],
      ["codex", "added"],
    ]);
    // The notice rescans once for the group; the screen adds none of its own.
    expect(onChanged).not.toHaveBeenCalled();
  });

  it("names the source of the paste for the event: a URL, JSON", async () => {
    const url = setup();
    await pasteAndAdd(PASTE_EXAMPLES.url);
    await vi.waitFor(() => expect(url.onAdded.mock.calls[0][0].source).toBe("url"));
    cleanup();
    const json = setup();
    await pasteAndAdd(PASTE_EXAMPLES.json);
    await vi.waitFor(() => expect(json.onAdded.mock.calls[0][0].source).toBe("json"));
  });

  it("carries the repository the server went into", async () => {
    const { onAdded } = setup({ repository: { path: "/repo" } });
    await pasteAndAdd("npx -y @upstash/context7-mcp");
    await vi.waitFor(() => expect(onAdded.mock.calls[0][0].project).toBe("/repo"));
  });
});

describe("state 7, one refused", () => {
  it("stays open on the result rows, rescans once for what was written, and does not announce yet", async () => {
    refuse = { codex: ["write_failed"] };
    const { onAdded, onChanged } = setup();
    await pasteAndAdd("npx -y @upstash/context7-mcp");
    expect(await screen.findByRole("region", { name: "Result" })).toBeTruthy();
    expect(within(row("Claude Code")).getByText("Added")).toBeTruthy();
    expect(within(row("Codex")).getByText("Not added")).toBeTruthy();
    expect(screen.getByText(addLine("write_failed", { engine: "Codex", server: "context7" }))).toBeTruthy();
    expect(onAdded).not.toHaveBeenCalled();
    expect(onChanged).toHaveBeenCalledTimes(1);
    expect(document.activeElement).toBe(screen.getByRole("region", { name: "Result" }));
  });

  it("Try again re-sends only the refused engine, and closes the pane once all are written", async () => {
    refuse = { codex: ["write_failed"] };
    const { api, onAdded } = setup();
    await pasteAndAdd("npx -y @upstash/context7-mcp");
    fireEvent.click(await within(await screen.findByRole("region", { name: "Result" })).findByRole("button", { name: "Try again" }));
    await vi.waitFor(() => expect(onAdded).toHaveBeenCalledTimes(1));
    expect(api.add.mock.calls.map((c) => c[0])).toEqual(["claude-code", "codex", "codex"]);
    expect(onAdded.mock.calls[0][0].outcomes.map((o: { status: string }) => o.status)).toEqual(["added", "added"]);
  });

  it("Done closes with what is still added; with nothing added it just closes", async () => {
    refuse = { codex: ["write_failed"] };
    const first = setup();
    await pasteAndAdd("npx -y @upstash/context7-mcp");
    fireEvent.click(await screen.findByRole("button", { name: "Done" }));
    expect(first.onAdded).toHaveBeenCalledTimes(1);
    expect(first.onAdded.mock.calls[0][0].outcomes.map((o: { engineId: string }) => o.engineId)).toEqual(["claude-code", "codex"]);
    cleanup();
    refuse = { "claude-code": ["write_failed"], codex: ["write_failed"] };
    const none = setup();
    await pasteAndAdd("npx -y @upstash/context7-mcp");
    fireEvent.click(await screen.findByRole("button", { name: "Done" }));
    expect(none.onAdded).not.toHaveBeenCalled();
    expect(none.onCancel).toHaveBeenCalledTimes(1);
  });

  it("Undo takes one engine back with its receipt and the repository, rescans, and drops it from what Done announces", async () => {
    refuse = { codex: ["write_failed"] };
    const { api, onAdded, onChanged } = setup({ repository: { path: "/repo" } });
    await pasteAndAdd("npx -y @upstash/context7-mcp");
    fireEvent.click(await within(await screen.findByRole("region", { name: "Result" })).findByRole("button", { name: "Undo" }));
    await within(row("Claude Code")).findByText("Removed");
    expect(api.undo).toHaveBeenCalledWith("claude-code", "r-claude-code", "/repo");
    expect(onChanged).toHaveBeenCalledTimes(2);
    fireEvent.click(screen.getByRole("button", { name: "Done" }));
    // Nothing is left added, so there is nothing to announce.
    expect(onAdded).not.toHaveBeenCalled();
  });

  it("a refused Undo says why under the row, and the row stays added", async () => {
    refuse = { codex: ["write_failed"] };
    const { api } = setup();
    api.undo.mockRejectedValueOnce("not_undoable");
    await pasteAndAdd("npx -y @upstash/context7-mcp");
    fireEvent.click(await within(await screen.findByRole("region", { name: "Result" })).findByRole("button", { name: "Undo" }));
    expect(await screen.findByText(addLine("not_undoable", { engine: "Claude Code", server: "context7" }))).toBeTruthy();
    expect(within(row("Claude Code")).getByText("Added")).toBeTruthy();
  });

  it("an engine taken back is no part of what the pane announces when a retry then writes the rest", async () => {
    refuse = { codex: ["write_failed"] };
    const { onAdded } = setup();
    await pasteAndAdd("npx -y @upstash/context7-mcp");
    fireEvent.click(await within(await screen.findByRole("region", { name: "Result" })).findByRole("button", { name: "Undo" }));
    await within(row("Claude Code")).findByText("Removed");
    fireEvent.click(within(row("Codex")).getByRole("button", { name: "Try again" }));
    await vi.waitFor(() => expect(onAdded).toHaveBeenCalledTimes(1));
    expect(onAdded.mock.calls[0][0].outcomes.map((o: { engineId: string }) => o.engineId)).toEqual(["codex"]);
  });
});

describe("the pane is closed while the add is still going", () => {
  /** An add the test settles by hand, one engine at a time. */
  function gated() {
    const gates = new Map<string, { resolve: () => void; reject: (code: string) => void }>();
    const s = setup();
    s.api.add.mockImplementation(
      (id: string) => new Promise<SwitchReply>((resolve, reject) => gates.set(id, { resolve: () => resolve(reply(id)), reject })),
    );
    return { ...s, gates };
  }

  it("both written: the add still finishes, and the group is announced once", async () => {
    const { api, onAdded, gates, unmount } = gated();
    await pasteAndAdd("npx -y @upstash/context7-mcp");
    await vi.waitFor(() => expect(gates.has("claude-code")).toBe(true));
    unmount();
    gates.get("claude-code")!.resolve();
    await vi.waitFor(() => expect(gates.has("codex")).toBe(true));
    gates.get("codex")!.resolve();
    await vi.waitFor(() => expect(onAdded).toHaveBeenCalledTimes(1));
    expect(api.add).toHaveBeenCalledTimes(2);
    expect(onAdded.mock.calls[0][0].outcomes.map((o: { status: string }) => o.status)).toEqual(["added", "added"]);
  });

  it("the second refused: what was written is announced, so its Undo exists, and nothing is lost", async () => {
    const { onAdded, onChanged, gates, unmount } = gated();
    await pasteAndAdd("npx -y @upstash/context7-mcp");
    await vi.waitFor(() => expect(gates.has("claude-code")).toBe(true));
    unmount();
    gates.get("claude-code")!.resolve();
    await vi.waitFor(() => expect(gates.has("codex")).toBe(true));
    gates.get("codex")!.reject("write_failed");
    await vi.waitFor(() => expect(onAdded).toHaveBeenCalledTimes(1));
    const group = onAdded.mock.calls[0][0];
    expect(group).toMatchObject({ kind: "added", serverName: "context7" });
    expect(group.outcomes.map((o: { engineId: string; status: string }) => [o.engineId, o.status])).toEqual([
      ["claude-code", "added"],
      ["codex", "refused"],
    ]);
    // The announcement rescans once for the group; the screen adds no rescan of its own.
    expect(onChanged).not.toHaveBeenCalled();
  });

  it("nothing written: nothing is announced", async () => {
    const { onAdded, onChanged, gates, unmount } = gated();
    await pasteAndAdd("npx -y @upstash/context7-mcp");
    await vi.waitFor(() => expect(gates.has("claude-code")).toBe(true));
    unmount();
    gates.get("claude-code")!.reject("write_failed");
    await vi.waitFor(() => expect(gates.has("codex")).toBe(true));
    gates.get("codex")!.reject("write_failed");
    await new Promise((r) => setTimeout(r, 30));
    expect(onAdded).not.toHaveBeenCalled();
    expect(onChanged).not.toHaveBeenCalled();
  });
});

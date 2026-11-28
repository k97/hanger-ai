// @vitest-environment happy-dom
import { describe, it, expect, vi, beforeEach } from "vitest";
import { renderHook, act, waitFor } from "@testing-library/react";
import { useClaudePlugins } from "./useClaudePlugins";
import { changeOf, pluginsFromCaptures, upToDateOf } from "../__tests__/pluginFixtures";

/** What the pane's one hook does: reads on mount, writes one at a time, asks
 *  for one rescan after each write that lands, keeps the notice and its receipt. */

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

type Reply = { ok: unknown } | { err: unknown };
function backend(replies: Record<string, Reply>) {
  invoke.mockImplementation(async (cmd: string) => {
    const r = replies[cmd];
    if (!r) return undefined;
    if ("err" in r) throw r.err;
    return r.ok;
  });
}
const mount = () => {
  const onChanged = vi.fn(() => void invoke("start_scan"));
  return { onChanged, ...renderHook(() => useClaudePlugins({ onChanged })) };
};
const cmds = () => invoke.mock.calls.map((c) => c[0]);
const PLUGINS = pluginsFromCaptures();
const ID = PLUGINS.plugins[0].id;

beforeEach(() => invoke.mockReset());

describe("useClaudePlugins", () => {
  it("reads get_claude_plugins once on mount and hands on the reply", async () => {
    backend({ get_claude_plugins: { ok: PLUGINS } });
    const { result } = mount();
    await waitFor(() => expect(result.current.plugins).toEqual(PLUGINS));
    expect(cmds()).toEqual(["get_claude_plugins"]);
  });

  it("a get_claude_plugins that errs gives the ruled line for its code", async () => {
    backend({ get_claude_plugins: { err: "not_run" } });
    const { result } = mount();
    await waitFor(() => expect(result.current.failure).toBe("Claude Code didn't finish in time. Check the plugin list before you try again."));
    expect(result.current.plugins).toBeNull();
  });

  it.each([
    ["enable", "Turned on"],
    ["disable", "Turned off"],
    ["install", "Installed"],
    ["uninstall", "Uninstalled"],
  ] as const)("%s calls change_claude_plugin, then start_scan once, and keeps the receipt", async (verb, said) => {
    backend({ get_claude_plugins: { ok: PLUGINS }, change_claude_plugin: { ok: changeOf(PLUGINS) } });
    const { result, onChanged } = mount();
    await waitFor(() => expect(result.current.plugins).not.toBeNull());
    await act(() => result.current.change(ID, verb));
    expect(invoke).toHaveBeenCalledWith("change_claude_plugin", { id: ID, verb });
    expect(cmds().slice(-2)).toEqual(["change_claude_plugin", "start_scan"]);
    expect(onChanged).toHaveBeenCalledTimes(1);
    expect(result.current.notice).toMatchObject({ kind: "done", receiptId: "cmd:r1", undoable: true });
    expect(result.current.notice?.line).toBe(`${said} explanatory-output-style.${verb === "uninstall" ? " Its data is kept." : ""}`);
  });

  it("update says it can't be undone and offers no Undo when the reply says so", async () => {
    backend({ get_claude_plugins: { ok: PLUGINS }, change_claude_plugin: { ok: changeOf(PLUGINS, { receipt_id: "cmd:r2", undoable: false }) } });
    const { result } = mount();
    await waitFor(() => expect(result.current.plugins).not.toBeNull());
    await act(() => result.current.change(ID, "update"));
    expect(cmds().slice(-2)).toEqual(["change_claude_plugin", "start_scan"]);
    expect(result.current.notice).toMatchObject({ kind: "done", undoable: false });
    expect(result.current.notice?.line).toBe("Updated explanatory-output-style. This update can't be undone.");
  });

  it("the reply's plugins replace the list, so the figures are the backend's", async () => {
    const after = { ...PLUGINS, count: 9 };
    backend({ get_claude_plugins: { ok: PLUGINS }, change_claude_plugin: { ok: changeOf(after) } });
    const { result } = mount();
    await waitFor(() => expect(result.current.plugins).not.toBeNull());
    await act(() => result.current.change(ID, "disable"));
    expect(result.current.plugins?.count).toBe(9);
  });

  it("marketplace add and remove call their commands, then start_scan", async () => {
    backend({ get_claude_plugins: { ok: PLUGINS }, add_plugin_marketplace: { ok: changeOf(PLUGINS) }, remove_plugin_marketplace: { ok: changeOf(PLUGINS) } });
    const { result } = mount();
    await waitFor(() => expect(result.current.plugins).not.toBeNull());
    await act(() => result.current.addMarketplace("owner/repo"));
    expect(invoke).toHaveBeenCalledWith("add_plugin_marketplace", { source: "owner/repo" });
    await act(() => result.current.removeMarketplace("claude-plugins-official"));
    expect(invoke).toHaveBeenCalledWith("remove_plugin_marketplace", { name: "claude-plugins-official" });
    expect(cmds().filter((c) => c === "start_scan")).toHaveLength(2);
  });

  it("a refused write says its ruled line, scans nothing and leaves the list alone", async () => {
    backend({ get_claude_plugins: { ok: PLUGINS }, remove_plugin_marketplace: { err: "marketplace_in_use" } });
    const { result, onChanged } = mount();
    await waitFor(() => expect(result.current.plugins).not.toBeNull());
    await act(() => result.current.removeMarketplace("claude-plugins-official"));
    expect(result.current.notice).toEqual({ kind: "failed", line: "Plugins from this marketplace are still installed. Uninstall them first." });
    expect(onChanged).not.toHaveBeenCalled();
    expect(result.current.plugins).toEqual(PLUGINS);
  });

  it("Undo calls undo_vendor_change with the receipt, reads the list again and scans once", async () => {
    backend({ get_claude_plugins: { ok: PLUGINS }, change_claude_plugin: { ok: changeOf(PLUGINS) }, undo_vendor_change: { ok: { receipt_id: "cmd:r1" } } });
    const { result, onChanged } = mount();
    await waitFor(() => expect(result.current.plugins).not.toBeNull());
    await act(() => result.current.change(ID, "disable"));
    await act(() => result.current.undo("cmd:r1"));
    expect(invoke).toHaveBeenCalledWith("undo_vendor_change", { receiptId: "cmd:r1" });
    expect(cmds().filter((c) => c === "get_claude_plugins")).toHaveLength(2);
    expect(onChanged).toHaveBeenCalledTimes(2);
    expect(result.current.notice).toMatchObject({ kind: "done", undoable: false, receiptId: null, line: "That change is undone." });
  });

  it("an update that found nothing newer says so and offers no Undo", async () => {
    backend({ get_claude_plugins: { ok: PLUGINS }, change_claude_plugin: { ok: upToDateOf(PLUGINS) } });
    const { result } = mount();
    await waitFor(() => expect(result.current.plugins).not.toBeNull());
    await act(() => result.current.change(ID, "update"));
    expect(result.current.notice).toMatchObject({ kind: "done", line: "explanatory-output-style is already up to date.", undoable: false, receiptId: null });
  });

  it("an install refused as already_there says the plugin is installed, not the marketplace", async () => {
    backend({ get_claude_plugins: { ok: PLUGINS }, change_claude_plugin: { err: "already_there" } });
    const { result } = mount();
    await waitFor(() => expect(result.current.plugins).not.toBeNull());
    await act(() => result.current.change(ID, "install"));
    expect(result.current.notice).toEqual({ kind: "failed", line: "That plugin is already installed." });
  });

  it("an Undo failing outside track R's four gets the pane's line for that code", async () => {
    backend({ get_claude_plugins: { ok: PLUGINS }, undo_vendor_change: { err: "not_run" } });
    const { result } = mount();
    await waitFor(() => expect(result.current.plugins).not.toBeNull());
    await act(() => result.current.undo("cmd:r1"));
    expect(result.current.notice).toEqual({ kind: "failed", line: "Claude Code didn't finish in time. Check the plugin list before you try again." });
  });

  it("a failed Undo uses the four ruled vendor lines", async () => {
    backend({ get_claude_plugins: { ok: PLUGINS }, undo_vendor_change: { err: "not_undoable" } });
    const { result } = mount();
    await waitFor(() => expect(result.current.plugins).not.toBeNull());
    await act(() => result.current.undo("cmd:r1"));
    expect(result.current.notice).toEqual({ kind: "failed", line: "Hanger can't take this one back now. Nothing was changed." });
  });
});

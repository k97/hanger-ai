// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import PluginsSheet, { PluginsList } from "./PluginsPane";
import { NEEDS_SETUP_PLUGIN, NOT_INSTALLED, changeOf, pluginsFromCaptures } from "../__tests__/pluginFixtures";
import type { Plugins } from "../types/plugins";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));
vi.mock("@tauri-apps/plugin-opener", () => ({ openPath: vi.fn() }));

const BASE = pluginsFromCaptures({ hooksFileExists: true });
const TWO: Plugins = { ...BASE, plugins: [...BASE.plugins, NEEDS_SETUP_PLUGIN], count: 7 };
const HOOKS = BASE.plugins[0].hooks_file as string;
const CACHE = BASE.cache_dir as string;

function backend(listing: Plugins, extra: Record<string, unknown> = {}) {
  invoke.mockImplementation(async (cmd: string) => {
    if (cmd === "get_claude_plugins") return listing;
    if (cmd === "get_preference") return "Cursor";
    if (cmd === "path_exists") return true;
    if (cmd in extra) {
      const r = extra[cmd];
      if (r instanceof Error) throw r.message;
      return r;
    }
    return undefined;
  });
}
const mount = (listing: Plugins, extra: Record<string, unknown> = {}) => {
  backend(listing, extra);
  const onChanged = vi.fn();
  render(<PluginsSheet onChanged={onChanged} />);
  return { onChanged };
};
const cmds = () => invoke.mock.calls.map((c) => c[0]);

beforeEach(() => invoke.mockReset());
afterEach(cleanup);

describe("Plugins pane", () => {
  it("not installed draws the ruled line and nothing to manage", async () => {
    mount(NOT_INSTALLED);
    expect(await screen.findByText("Install Claude Code to manage its plugins.")).toBeTruthy();
    expect(screen.queryByText("Marketplaces")).toBeNull();
  });

  it("the figures are the backend's count and marketplace_count, not the lists' lengths", async () => {
    mount({ ...TWO, count: 7, marketplace_count: 4 });
    const plugins = await screen.findByRole("heading", { name: /^Plugins/ });
    expect(plugins.textContent).toBe("Plugins7");
    expect(screen.getByRole("heading", { name: /^Marketplaces/ }).textContent).toBe("Marketplaces4");
  });

  it("a plugin set up for more says so, and each row offers Update and Uninstall", async () => {
    mount(TWO);
    await screen.findByText("code-review");
    const row = screen.getByText("code-review").closest("li") as HTMLElement;
    expect(within(row).getByText(/Needs setup in Claude Code/)).toBeTruthy();
    expect(within(row).getByRole("button", { name: "Update" })).toBeTruthy();
    expect(within(row).getByRole("button", { name: "Uninstall" })).toBeTruthy();
    expect(within(row).getByRole("button", { name: "Turn on" })).toBeTruthy();
    const first = screen.getByText("explanatory-output-style").closest("li") as HTMLElement;
    expect(within(first).queryByText(/Needs setup in Claude Code/)).toBeNull();
    expect(within(first).getByRole("button", { name: "Turn off" })).toBeTruthy();
  });

  it("Turn off calls the command, scans once and shows Undo", async () => {
    const { onChanged } = mount(BASE, { change_claude_plugin: changeOf(BASE) });
    fireEvent.click(await screen.findByRole("button", { name: "Turn off" }));
    expect(await screen.findByText("Turned off explanatory-output-style.")).toBeTruthy();
    expect(invoke).toHaveBeenCalledWith("change_claude_plugin", { id: BASE.plugins[0].id, verb: "disable" });
    expect(onChanged).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { name: "Undo" })).toBeTruthy();
  });

  it("Uninstall confirms inline with the ruled line, writes nothing until confirmed, and Cancel backs out", async () => {
    mount(BASE, { change_claude_plugin: changeOf(BASE) });
    fireEvent.click(await screen.findByRole("button", { name: "Uninstall" }));
    expect(screen.getByText("Uninstall explanatory-output-style? Hanger keeps its data, so installing it again brings that back.")).toBeTruthy();
    expect(cmds()).not.toContain("change_claude_plugin");
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByText(/Hanger keeps its data/)).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Uninstall" }));
    fireEvent.click(within(screen.getByTestId("confirm")).getByRole("button", { name: "Uninstall" }));
    await screen.findByText("Uninstalled explanatory-output-style.");
    expect(invoke).toHaveBeenCalledWith("change_claude_plugin", { id: BASE.plugins[0].id, verb: "uninstall" });
  });

  it("never reaches for a blocking dialog", async () => {
    const confirm = vi.spyOn(window, "confirm");
    mount(BASE, { change_claude_plugin: changeOf(BASE) });
    fireEvent.click(await screen.findByRole("button", { name: "Uninstall" }));
    expect(confirm).not.toHaveBeenCalled();
  });

  it("Update confirms with the ruled line, and its notice carries no Undo", async () => {
    mount(BASE, { change_claude_plugin: changeOf(BASE, { receipt_id: "cmd:r2", undoable: false }) });
    fireEvent.click(await screen.findByRole("button", { name: "Update" }));
    expect(screen.getByText("Updates can't be undone. Update explanatory-output-style?")).toBeTruthy();
    fireEvent.click(within(screen.getByTestId("confirm")).getByRole("button", { name: "Update" }));
    await screen.findByText("Updated explanatory-output-style. This update can't be undone.");
    expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
  });

  it("a refused marketplace removal says marketplace_in_use's line", async () => {
    mount(BASE, { remove_plugin_marketplace: new Error("marketplace_in_use") });
    fireEvent.click(await screen.findByRole("button", { name: "Remove" }));
    expect(await screen.findByText("Plugins from this marketplace are still installed. Uninstall them first.")).toBeTruthy();
  });

  it("Add marketplace opens a field with the ruled placeholder and sends its source", async () => {
    mount(BASE, { add_plugin_marketplace: changeOf(BASE) });
    fireEvent.click(await screen.findByRole("button", { name: "Add marketplace" }));
    const field = screen.getByPlaceholderText("owner/repo or https:// address");
    fireEvent.change(field, { target: { value: "owner/repo" } });
    fireEvent.click(within(screen.getByTestId("add-marketplace")).getByRole("button", { name: "Add marketplace" }));
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("add_plugin_marketplace", { source: "owner/repo" }));
  });

  it("the hooks file and the cache open in the chosen editor, and are rows only when the path is there", async () => {
    mount(BASE);
    const rows = await screen.findAllByRole("button", { name: "Open in editor" });
    expect(rows).toHaveLength(2);
    fireEvent.click(rows[0]);
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("open_in_editor", { path: HOOKS, editor: "Cursor" }));
    fireEvent.click(rows[1]);
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("open_in_editor", { path: CACHE, editor: "Cursor" }));
    cleanup();
    mount({ ...BASE, plugins: BASE.plugins.map((p) => ({ ...p, hooks_file: null })), cache_dir: null });
    await screen.findByText("explanatory-output-style");
    expect(screen.queryByText("Hooks file")).toBeNull();
    expect(screen.queryByText("Plugin cache")).toBeNull();
  });

  it("a refused read draws its line as an alert", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_claude_plugins") throw "unparseable";
    });
    render(<PluginsSheet onChanged={() => {}} />);
    expect((await screen.findByRole("alert")).textContent).toBe("Hanger couldn't read Claude Code's answer.");
  });
});

describe("Plugins pane, before the backend answers", () => {
  it("draws nothing about an empty list until the list arrives", async () => {
    let release: (p: Plugins) => void = () => {};
    invoke.mockImplementation(async (cmd: string) => (cmd === "get_claude_plugins" ? new Promise<Plugins>((r) => (release = r)) : null));
    render(<PluginsSheet onChanged={() => {}} />);
    expect(screen.queryByText("No plugins are installed in Claude Code.")).toBeNull();
    expect(screen.queryByText("Install Claude Code to manage its plugins.")).toBeNull();
    expect(screen.queryByRole("heading")).toBeNull();
    release({ ...BASE, plugins: [], count: 0 });
    expect(await screen.findByText("No plugins are installed in Claude Code.")).toBeTruthy();
  });
});

describe("PluginsList", () => {
  it("is host-agnostic: it takes the listing and its writes", () => {
    render(<PluginsList plugins={BASE} busy={false} onChange={() => {}} onAdd={() => {}} onRemove={() => {}} onOpen={() => {}} />);
    expect(screen.getAllByText("claude-plugins-official").length).toBeGreaterThan(0);
  });
});

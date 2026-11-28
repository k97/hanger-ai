// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import PluginsSheet, { PluginsList } from "./PluginsPane";
import { NEEDS_SETUP_PLUGIN, NOT_INSTALLED, changeOf, pluginsFromCaptures, upToDateOf } from "../__tests__/pluginFixtures";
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
  render(<PluginsSheet onChanged={onChanged} onNotice={() => {}} otherNotice={false} />);
  return { onChanged };
};
const cmds = () => invoke.mock.calls.map((c) => c[0]);

beforeEach(() => invoke.mockReset());
afterEach(cleanup);

describe("Plugins pane", () => {
  it("not installed draws the ruled line and nothing to manage", async () => {
    mount(NOT_INSTALLED);
    expect(await screen.findByText("Hanger couldn't find Claude Code on this machine.")).toBeTruthy();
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
    await screen.findByText("Uninstalled explanatory-output-style. Its data is kept.");
    expect(invoke).toHaveBeenCalledWith("change_claude_plugin", { id: BASE.plugins[0].id, verb: "uninstall" });
  });

  it("an opened confirm asks to be scrolled into view", async () => {
    // happy-dom lays nothing out: this proves the request is made, and only a screenshot proves the result.
    const spy = vi.fn();
    const had = Object.getOwnPropertyDescriptor(Element.prototype, "scrollIntoView");
    Object.defineProperty(Element.prototype, "scrollIntoView", { configurable: true, writable: true, value: spy });
    try {
      mount(BASE, { change_claude_plugin: changeOf(BASE) });
      fireEvent.click(await screen.findByRole("button", { name: "Uninstall" }));
      const box = screen.getByTestId("confirm");
      expect(spy).toHaveBeenCalledWith({ block: "nearest" });
      expect(spy.mock.contexts[0]).toBe(box);
    } finally {
      if (had) Object.defineProperty(Element.prototype, "scrollIntoView", had);
      else delete (Element.prototype as { scrollIntoView?: unknown }).scrollIntoView;
    }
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

  it("an update that found nothing newer says it is up to date, with no Undo", async () => {
    mount(BASE, { change_claude_plugin: upToDateOf(BASE) });
    fireEvent.click(await screen.findByRole("button", { name: "Update" }));
    fireEvent.click(within(screen.getByTestId("confirm")).getByRole("button", { name: "Update" }));
    await screen.findByText("explanatory-output-style is already up to date.");
    expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
  });

  it("an install that is already_there says the plugin is installed", async () => {
    mount(BASE, { change_claude_plugin: new Error("already_there") });
    fireEvent.change(await screen.findByPlaceholderText("plugin@marketplace"), { target: { value: "frontend-design@claude-plugins-official" } });
    fireEvent.click(screen.getByRole("button", { name: "Install" }));
    expect(await screen.findByText("That plugin is already installed.")).toBeTruthy();
    expect(screen.queryByText("That marketplace is already added.")).toBeNull();
  });

  it("an Undo that times out shows the pane's not_run line, not 'Nothing was changed'", async () => {
    mount(BASE, { change_claude_plugin: changeOf(BASE), undo_vendor_change: new Error("not_run") });
    fireEvent.click(await screen.findByRole("button", { name: "Turn off" }));
    fireEvent.click(await screen.findByRole("button", { name: "Undo" }));
    expect(await screen.findByText("Claude Code didn't finish in time. Check the plugin list before you try again.")).toBeTruthy();
    expect(screen.queryByText(/Nothing was changed/)).toBeNull();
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

  it("Install sends the typed id with verb install, scans once, and shows Undo", async () => {
    const { onChanged } = mount(BASE, { change_claude_plugin: changeOf(BASE) });
    const install = await screen.findByRole("button", { name: "Install" });
    expect((install as HTMLButtonElement).disabled).toBe(true);
    fireEvent.change(screen.getByPlaceholderText("plugin@marketplace"), { target: { value: "frontend-design@claude-plugins-official" } });
    expect((install as HTMLButtonElement).disabled).toBe(false);
    fireEvent.click(install);
    expect(await screen.findByText("Installed frontend-design.")).toBeTruthy();
    expect(invoke).toHaveBeenCalledWith("change_claude_plugin", { id: "frontend-design@claude-plugins-official", verb: "install" });
    expect(onChanged).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { name: "Undo" })).toBeTruthy();
  });

  it("a refused install renders the ruled failure line", async () => {
    mount(BASE, { change_claude_plugin: new Error("refused_value") });
    fireEvent.change(await screen.findByPlaceholderText("plugin@marketplace"), { target: { value: "-x" } });
    fireEvent.click(screen.getByRole("button", { name: "Install" }));
    expect(await screen.findByText("Hanger won't pass that to Claude Code. Use plugin@marketplace, owner/repo, or an https:// address with no password in it.")).toBeTruthy();
  });

  it("an Undo that fails renders track R's vendor line, not the plugin failure line", async () => {
    mount(BASE, { change_claude_plugin: changeOf(BASE), undo_vendor_change: new Error("not_undoable") });
    fireEvent.click(await screen.findByRole("button", { name: "Turn off" }));
    fireEvent.click(await screen.findByRole("button", { name: "Undo" }));
    expect(await screen.findByText("Hanger can't take this one back now. Nothing was changed.")).toBeTruthy();
    expect(screen.queryByText("This can't be undone now.")).toBeNull();
  });

  it("one notice at a time: a notice here asks the app to drop the others, and one arriving elsewhere drops this one", async () => {
    backend(BASE, { change_claude_plugin: changeOf(BASE) });
    const onNotice = vi.fn();
    const { rerender } = render(<PluginsSheet onChanged={() => {}} onNotice={onNotice} otherNotice={false} />);
    fireEvent.click(await screen.findByRole("button", { name: "Turn off" }));
    await screen.findByText("Turned off explanatory-output-style.");
    expect(onNotice).toHaveBeenCalled();
    rerender(<PluginsSheet onChanged={() => {}} onNotice={onNotice} otherNotice={true} />);
    await waitFor(() => expect(screen.queryByText("Turned off explanatory-output-style.")).toBeNull());
  });

  it("a refused read draws its line as an alert", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "get_claude_plugins") throw "unparseable";
    });
    render(<PluginsSheet onChanged={() => {}} onNotice={() => {}} otherNotice={false} />);
    expect((await screen.findByRole("alert")).textContent).toBe("Hanger couldn't read Claude Code's answer.");
  });
});

describe("Plugins pane, before the backend answers", () => {
  it("draws nothing about an empty list until the list arrives", async () => {
    let release: (p: Plugins) => void = () => {};
    invoke.mockImplementation(async (cmd: string) => (cmd === "get_claude_plugins" ? new Promise<Plugins>((r) => (release = r)) : null));
    render(<PluginsSheet onChanged={() => {}} onNotice={() => {}} otherNotice={false} />);
    expect(screen.queryByText("No plugins are installed.")).toBeNull();
    expect(screen.queryByText("Hanger couldn't find Claude Code on this machine.")).toBeNull();
    expect(screen.queryByRole("heading")).toBeNull();
    release({ ...BASE, plugins: [], count: 0 });
    expect(await screen.findByText("No plugins are installed.")).toBeTruthy();
  });
});

describe("PluginsList", () => {
  it("is host-agnostic: it takes the listing and its writes", () => {
    render(<PluginsList plugins={BASE} busy={false} onChange={() => {}} onInstall={() => {}} onAdd={() => {}} onRemove={() => {}} onOpen={() => {}} />);
    expect(screen.getAllByText("claude-plugins-official").length).toBeGreaterThan(0);
  });
});

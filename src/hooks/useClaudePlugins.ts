import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { SwitchNoticeState } from "./useMcpSwitch";
import type { PluginChange, PluginVerb, Plugins } from "../types/plugins";
import type { UndoReply } from "../types/vendorCli";
import { vendorFailureLine } from "../utils/switchCopy";
import {
  PLUGIN_ALREADY_INSTALLED_LINE,
  PLUGIN_UNDONE_LINE,
  marketplaceAddedLine,
  marketplaceRemovedLine,
  pluginDoneLine,
  pluginFailureLine,
  pluginUpToDateLine,
  splitPluginId,
} from "../utils/pluginCopy";

/**
 * The one place the engine's plugins are called from the webview (docs/ipc.md,
 * entries 45 to 48). The list is read when the pane mounts and never on a scan:
 * `claude plugin list` rewrites `~/.claude.json`. Each write that lands asks
 * the app for one rescan through `onChanged`, because a plugin brings skills,
 * subagents and MCP servers the scanner reads. The notice is `useMcpSwitch`'s
 * own shape, so the pane draws it with the same pill and Undo.
 */

/** The receipt owner every notice here carries. */
const CLAUDE = "claude";

export interface ClaudePluginsApi {
  /** `null` until `get_claude_plugins` answers, and when it errs. */
  plugins: Plugins | null;
  /** The ruled line for a `get_claude_plugins` that errs; `null` otherwise. */
  failure: string | null;
  notice: SwitchNoticeState | null;
  /** A write is running. */
  busy: boolean;
  change(id: string, verb: PluginVerb): Promise<void>;
  addMarketplace(source: string): Promise<void>;
  removeMarketplace(name: string): Promise<void>;
  undo(receiptId: string): Promise<void>;
  dismiss(): void;
}

export function useClaudePlugins({ onChanged }: { onChanged: () => void }): ClaudePluginsApi {
  const [plugins, setPlugins] = useState<Plugins | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [notice, setNotice] = useState<SwitchNoticeState | null>(null);
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  const onChangedRef = useRef(onChanged);
  onChangedRef.current = onChanged;

  const read = useCallback(async () => {
    try {
      setPlugins(await invoke<Plugins>("get_claude_plugins"));
      setFailure(null);
    } catch (err) {
      setPlugins(null);
      setFailure(pluginFailureLine(err));
    }
  }, []);

  useEffect(() => {
    void read();
  }, [read]);

  /** One write at a time; a rejection is a ruled line, never the CLI's text. */
  const write = useCallback(async (run: () => Promise<void>, failed: (code: unknown) => string) => {
    if (busyRef.current) return;
    busyRef.current = true;
    setBusy(true);
    try {
      await run();
    } catch (err) {
      setNotice({ kind: "failed", line: failed(err) });
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  }, []);

  /** A landed change: the reply's list is the truth now, the notice carries its receipt. */
  const landed = (reply: PluginChange, line: string) => {
    setPlugins(reply.plugins);
    setFailure(null);
    const undoable = reply.undoable && reply.receipt_id !== null;
    setNotice({
      kind: "done",
      line,
      receiptEngineId: CLAUDE,
      receiptId: undoable ? reply.receipt_id : null,
      undoable,
      pending: false,
    });
    onChangedRef.current();
  };

  const change = useCallback(
    (id: string, verb: PluginVerb) =>
      write(
        async () => {
          const reply = await invoke<PluginChange>("change_claude_plugin", { id, verb });
          const name = splitPluginId(id).name;
          landed(reply, verb === "update" && !reply.changed ? pluginUpToDateLine(name) : pluginDoneLine(verb, name));
        },
        // `already_there` on an install is the plugin, not a marketplace.
        (code) => (verb === "install" && code === "already_there" ? PLUGIN_ALREADY_INSTALLED_LINE : pluginFailureLine(code))
      ),
    [write]
  );

  const addMarketplace = useCallback(
    (source: string) =>
      write(async () => {
        const reply = await invoke<PluginChange>("add_plugin_marketplace", { source });
        // The marketplace's name is the one in the new list that the old one lacked.
        const known = new Set((plugins?.marketplaces ?? []).map((m) => m.name));
        const added = reply.plugins.marketplaces.find((m) => !known.has(m.name))?.name ?? source;
        landed(reply, marketplaceAddedLine(added));
      }, pluginFailureLine),
    [write, plugins]
  );

  const removeMarketplace = useCallback(
    (name: string) =>
      write(async () => landed(await invoke<PluginChange>("remove_plugin_marketplace", { name }), marketplaceRemovedLine(name)), pluginFailureLine),
    [write]
  );

  const undo = useCallback(
    (receiptId: string) =>
      write(
        async () => {
          setNotice((n) => (n && n.kind === "done" ? { ...n, pending: true } : n));
          await invoke<UndoReply>("undo_vendor_change", { receiptId });
          await read();
          setNotice({ kind: "done", line: PLUGIN_UNDONE_LINE, receiptEngineId: CLAUDE, receiptId: null, undoable: false, pending: false });
          onChangedRef.current();
        },
        (code) => vendorFailureLine(typeof code === "string" ? code : "", true)
      ),
    [write, read]
  );

  return { plugins, failure, notice, busy, change, addMarketplace, removeMarketplace, undo, dismiss: useCallback(() => setNotice(null), []) };
}

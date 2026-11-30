import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import SwitchNotice from "./SwitchNotice";
import { captionClass, rowValueClass, sectionHeadClass } from "./typeRoles";
import { miniBtnClass, miniBtnFillClass, miniSetClass } from "./miniButton";
import { cn } from "../lib/utils";
import { useClaudePlugins } from "../hooks/useClaudePlugins";
import { openInEditor } from "../openInEditor";
import type { Plugin, PluginVerb, Plugins } from "../types/plugins";
import {
  ADD_MARKETPLACE_PLACEHOLDER,
  CLAUDE_NOT_INSTALLED_LINE,
  FILES_HEADING,
  INSTALL_LABEL,
  INSTALL_PLACEHOLDER,
  HOOKS_FILE_LABEL,
  MARKETPLACES_HEADING,
  NEEDS_SETUP_LINE,
  NO_MARKETPLACES_LINE,
  NO_PLUGINS_LINE,
  PLUGINS_HEADING,
  PLUGIN_CACHE_LABEL,
  splitPluginId,
  uninstallConfirmLine,
  updateConfirmLine,
} from "../utils/pluginCopy";
import { ASK_CLEARANCE_CLASS } from "../utils/askClearance";

const btn = `${miniBtnClass} disabled:opacity-50 disabled:cursor-default`;
const fillBtn = `${miniBtnFillClass} disabled:opacity-50 disabled:cursor-default`;

/** An inline question under a row, with its two answers. Never a dialog. */
function Confirm({ line, verb, busy, onYes, onNo }: { line: string; verb: string; busy: boolean; onYes: () => void; onNo: () => void }) {
  const box = useRef<HTMLDivElement>(null);
  // It opens below the fold on a long list.
  useEffect(() => box.current?.scrollIntoView({ block: "nearest" }), []);
  return (
    <div ref={box} data-testid="confirm" className="col-span-2 mt-2 flex flex-col gap-2 px-3 py-2.5 bg-plane rounded-soft">
      <p className={cn(captionClass, "text-ink-2")}>{line}</p>
      <div className={miniSetClass}>
        <button type="button" disabled={busy} onClick={onYes} className={fillBtn}>
          {verb}
        </button>
        <button type="button" onClick={onNo} className={miniBtnClass}>
          Cancel
        </button>
      </div>
    </div>
  );
}

function PluginRow({
  plugin,
  busy,
  onChange,
}: {
  plugin: Plugin;
  busy: boolean;
  onChange: (id: string, verb: PluginVerb) => void;
}) {
  const [confirming, setConfirming] = useState<"update" | "uninstall" | null>(null);
  const { name, marketplace } = splitPluginId(plugin.id);
  const run = (verb: PluginVerb) => {
    setConfirming(null);
    onChange(plugin.id, verb);
  };
  return (
    <li className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-4 items-start px-2.5 py-2 border-t border-line first:border-t-0">
      <div className="flex flex-col min-w-0">
        <span className={rowValueClass}>
          {name}
          <span className="text-ink-3 tabular"> v{plugin.version}</span>
        </span>
        <span className={captionClass}>
          {[marketplace, !plugin.enabled && "Off", plugin.needs_setup && NEEDS_SETUP_LINE].filter(Boolean).join(" · ")}
        </span>
      </div>
      <div className={miniSetClass}>
        <button type="button" disabled={busy} onClick={() => run(plugin.enabled ? "disable" : "enable")} className={btn}>
          {plugin.enabled ? "Turn off" : "Turn on"}
        </button>
        <button type="button" disabled={busy} onClick={() => setConfirming("update")} className={btn}>
          Update
        </button>
        <button type="button" disabled={busy} onClick={() => setConfirming("uninstall")} className={btn}>
          Uninstall
        </button>
      </div>
      {confirming === "update" && (
        <Confirm line={updateConfirmLine(name)} verb="Update" busy={busy} onYes={() => run("update")} onNo={() => setConfirming(null)} />
      )}
      {confirming === "uninstall" && (
        <Confirm line={uninstallConfirmLine(name)} verb="Uninstall" busy={busy} onYes={() => run("uninstall")} onNo={() => setConfirming(null)} />
      )}
    </li>
  );
}

function FileRow({ label, detail, path, onOpen }: { label: string; detail?: string; path: string; onOpen: (path: string) => void }) {
  return (
    <li className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-4 items-center px-2.5 py-2 border-t border-line first:border-t-0">
      <div className="flex flex-col min-w-0">
        <span className={rowValueClass}>
          {label}
          {detail && <span className="text-ink-3"> · {detail}</span>}
        </span>
        <span className={cn(captionClass, "font-mono truncate")}>{path}</span>
      </div>
      <button type="button" onClick={() => onOpen(path)} className={miniBtnClass}>
        Open in editor
      </button>
    </li>
  );
}

export interface PluginsListProps {
  /** null until the list arrives: then nothing is said about it. */
  plugins: Plugins | null;
  /** The ruled line for a list that would not load. */
  failure?: string | null;
  busy: boolean;
  onChange: (id: string, verb: PluginVerb) => void;
  onInstall: (id: string) => void;
  onAdd: (source: string) => void;
  onRemove: (name: string) => void;
  onOpen: (path: string) => void;
}

/**
 * An engine's plugins, its marketplaces and the two files worth opening
 * (Plugins pane layout ruling A, 2026-11-28). Host-agnostic: it takes the
 * listing and its writes. The figures are the backend's `count` and
 * `marketplace_count`; a write that needs a second look asks inline.
 */
export function PluginsList({ plugins, failure, busy, onChange, onInstall, onAdd, onRemove, onOpen }: PluginsListProps) {
  const [adding, setAdding] = useState(false);
  const [source, setSource] = useState("");
  const [installId, setInstallId] = useState("");
  const install = () => {
    const id = installId.trim();
    if (!id) return;
    onInstall(id);
    setInstallId("");
  };
  const submit = () => {
    const value = source.trim();
    if (!value) return;
    onAdd(value);
    setAdding(false);
    setSource("");
  };
  if (failure) {
    return (
      <div className="px-12 pt-5 pb-4 max-w-[872px]">
        <p role="alert" className={cn(captionClass, "px-2.5 text-state-danger")}>
          {failure}
        </p>
      </div>
    );
  }
  if (!plugins) return null;
  if (!plugins.installed) {
    return (
      <div className="px-12 pt-5 pb-4 max-w-[872px]">
        <p className={`${rowValueClass} px-2.5 py-2`}>{CLAUDE_NOT_INSTALLED_LINE}</p>
      </div>
    );
  }
  const hooks = plugins.plugins.filter((p) => p.hooks_file !== null);
  return (
    <div className="px-12 pt-5 pb-4 max-w-[872px] flex flex-col gap-6">
      <section>
        <h3 className={`${sectionHeadClass} flex items-center gap-2 min-h-7 px-2.5 pb-1.5`}>
          {PLUGINS_HEADING}
          <span className="font-normal text-ink-3 tabular">{plugins.count}</span>
        </h3>
        <form
          data-testid="install-plugin"
          onSubmit={(e) => {
            e.preventDefault();
            install();
          }}
          className="flex items-center gap-2 px-2.5 pb-2"
        >
          <input
            type="text"
            value={installId}
            onChange={(e) => setInstallId(e.target.value)}
            placeholder={INSTALL_PLACEHOLDER}
            aria-label={INSTALL_LABEL}
            className="flex-1 min-w-0 h-8 px-3 rounded-pill border border-transparent bg-plane text-small text-ink-1 placeholder:text-ink-3 focus:border-line-2 focus:bg-page transition-colors duration-hover font-sans"
          />
          <button type="submit" disabled={busy || installId.trim() === ""} className={fillBtn}>
            Install
          </button>
        </form>
        {plugins.count === 0 ? (
          <p className={`${rowValueClass} px-2.5 py-2`}>{NO_PLUGINS_LINE}</p>
        ) : (
          <ul>
            {plugins.plugins.map((p) => (
              <PluginRow key={p.id} plugin={p} busy={busy} onChange={onChange} />
            ))}
          </ul>
        )}
      </section>

      <section>
        <div className="flex items-center justify-between gap-2 min-h-7 px-2.5 pb-1.5">
          <h3 className={`${sectionHeadClass} flex items-center gap-2`}>
            {MARKETPLACES_HEADING}
            <span className="font-normal text-ink-3 tabular">{plugins.marketplace_count}</span>
          </h3>
          {!adding && (
            <button type="button" disabled={busy} onClick={() => setAdding(true)} className={btn}>
              Add marketplace
            </button>
          )}
        </div>
        {adding && (
          <form
            data-testid="add-marketplace"
            onSubmit={(e) => {
              e.preventDefault();
              submit();
            }}
            className="flex items-center gap-2 px-2.5 pb-2"
          >
            <input
              type="text"
              autoFocus
              value={source}
              onChange={(e) => setSource(e.target.value)}
              placeholder={ADD_MARKETPLACE_PLACEHOLDER}
              aria-label="Marketplace source"
              className="flex-1 min-w-0 h-8 px-3 rounded-pill border border-transparent bg-plane text-small text-ink-1 placeholder:text-ink-3 focus:border-line-2 focus:bg-page transition-colors duration-hover font-sans"
            />
            <button type="submit" disabled={busy || source.trim() === ""} className={fillBtn}>
              Add marketplace
            </button>
            <button type="button" onClick={() => setAdding(false)} className={miniBtnClass}>
              Cancel
            </button>
          </form>
        )}
        {plugins.marketplace_count === 0 ? (
          <p className={`${rowValueClass} px-2.5 py-2`}>{NO_MARKETPLACES_LINE}</p>
        ) : (
          <ul>
            {plugins.marketplaces.map((m) => (
              <li key={m.name} className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-4 items-center px-2.5 py-2 border-t border-line first:border-t-0">
                <div className="flex flex-col min-w-0">
                  <span className={rowValueClass}>{m.name}</span>
                  <span className={cn(captionClass, "truncate")}>{m.source}</span>
                </div>
                <button type="button" disabled={busy} onClick={() => onRemove(m.name)} className={btn}>
                  Remove
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>

      {(hooks.length > 0 || plugins.cache_dir) && (
        <section>
          <h3 className={`${sectionHeadClass} min-h-7 px-2.5 pb-1.5`}>{FILES_HEADING}</h3>
          <ul>
            {hooks.map((p) => (
              <FileRow key={p.id} label={HOOKS_FILE_LABEL} detail={splitPluginId(p.id).name} path={p.hooks_file as string} onOpen={onOpen} />
            ))}
            {plugins.cache_dir && <FileRow label={PLUGIN_CACHE_LABEL} path={plugins.cache_dir} onOpen={onOpen} />}
          </ul>
        </section>
      )}
    </div>
  );
}

/** The screen: the list read when it opens, its writes through
 *  `useClaudePlugins`, and the notice with its Undo. `onChanged` is the app's
 *  one rescan. */
export default function PluginsSheet({
  onChanged,
  onNotice,
  otherNotice,
}: {
  onChanged: () => void;
  /** This pane has a notice: the app drops the others (one at a time). */
  onNotice: () => void;
  /** Another notice is up: this pane drops its own. */
  otherNotice: boolean;
}) {
  const api = useClaudePlugins({ onChanged });
  const { notice, dismiss } = api;
  useEffect(() => {
    if (notice) onNotice();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [notice]);
  useEffect(() => {
    if (otherNotice) dismiss();
  }, [otherNotice, dismiss]);
  const [editor, setEditor] = useState<string | null>(null);
  const [openFailure, setOpenFailure] = useState<string | null>(null);
  useEffect(() => {
    invoke<string | null>("get_preference", { key: "editor_app" })
      .then((v) => setEditor(v ?? null))
      .catch(() => {});
  }, []);
  const open = async (path: string) => {
    setOpenFailure(null);
    const result = await openInEditor(path, editor);
    if (!result.ok) {
      setOpenFailure(result.reason === "missing" ? `Hanger couldn't find ${path}.` : `Hanger couldn't open ${path}${editor ? ` in ${editor}` : ""}.`);
    }
  };
  return (
    <div className={`flex-1 min-h-0 overflow-y-auto ${ASK_CLEARANCE_CLASS}`}>
      <PluginsList
        plugins={api.plugins}
        failure={api.failure}
        busy={api.busy}
        onChange={(id, verb) => void api.change(id, verb)}
        onInstall={(id) => void api.change(id, "install")}
        onAdd={(source) => void api.addMarketplace(source)}
        onRemove={(name) => void api.removeMarketplace(name)}
        onOpen={(path) => void open(path)}
      />
      {openFailure && (
        <p role="alert" className={cn(captionClass, "px-14 pb-4 text-state-danger")}>
          {openFailure}
        </p>
      )}
      <SwitchNotice
        notice={api.notice}
        onUndo={() => {
          if (api.notice?.kind === "done" && api.notice.receiptId) void api.undo(api.notice.receiptId);
        }}
        onDismiss={api.dismiss}
      />
    </div>
  );
}

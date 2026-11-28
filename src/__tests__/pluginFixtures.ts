/**
 * Plugins replies built from the producer's own captures
 * (src-tauri/tests/fixtures/vendor_cli/claude/), the way
 * `claude_plugin::plugins_with` maps them: user scope only, `@builtin` ids
 * left out, `hasUserConfig` becoming `needs_setup`, a marketplace's source
 * being its repo, URL or path.
 */
import list from "../../src-tauri/tests/fixtures/vendor_cli/claude/plugin-list.json";
import update from "../../src-tauri/tests/fixtures/vendor_cli/claude/update.json";
import market from "../../src-tauri/tests/fixtures/vendor_cli/claude/marketplace-list.json";
import type { Marketplace, Plugin, PluginChange, Plugins } from "../types/plugins";

interface ListRow { id: string; version: string; scope: string; enabled: boolean; installPath?: string; hasUserConfig?: boolean }
interface MarketRow { name: string; source: string; repo?: string; url?: string; path?: string }

export function pluginsFromCaptures(opts: { hooksFileExists?: boolean; cacheDir?: string | null } = {}): Plugins {
  const plugins: Plugin[] = (list as ListRow[])
    .filter((r) => r.scope === "user" && !r.id.endsWith("@builtin"))
    .map((r) => ({
      id: r.id,
      version: r.version,
      enabled: r.enabled,
      needs_setup: r.hasUserConfig === true,
      hooks_file: opts.hooksFileExists && r.installPath ? `${r.installPath}/hooks/hooks.json` : null,
    }));
  const marketplaces: Marketplace[] = (market as MarketRow[]).map((m) => ({
    name: m.name,
    source: (m.source === "github" ? m.repo : m.source === "git" ? m.url : m.source === "directory" ? m.path : undefined) ?? m.source,
  }));
  return {
    installed: true,
    plugins,
    count: plugins.length,
    marketplaces,
    marketplace_count: marketplaces.length,
    cache_dir: opts.cacheDir === undefined ? "/tmp/hanger-fixture-home/.claude/plugins/cache" : opts.cacheDir,
  };
}

/** A second plugin, to give the list rows to tell apart; not from a capture. */
export const NEEDS_SETUP_PLUGIN: Plugin = {
  id: "code-review@claude-plugins-official",
  version: "1.2.0",
  enabled: false,
  needs_setup: true,
  hooks_file: null,
};

export const NOT_INSTALLED: Plugins = { installed: false, plugins: [], count: 0, marketplaces: [], marketplace_count: 0, cache_dir: null };

export const changeOf = (plugins: Plugins, over: Partial<PluginChange> = {}): PluginChange => ({
  receipt_id: "cmd:r1",
  undoable: true,
  changed: true,
  plugins,
  ...over,
});

/** What `change_claude_plugin` answers when the CLI's own reply says `up_to_date` (update.json): no receipt, nothing changed. */
export const upToDateOf = (plugins: Plugins): PluginChange =>
  changeOf(plugins, { receipt_id: null, undoable: false, changed: update.updateOutcome !== "up_to_date" });

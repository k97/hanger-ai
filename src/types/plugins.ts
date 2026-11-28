/** `claude_plugin::Plugins` and its parts (docs/ipc.md, entries 45 to 48). */

export interface Plugin {
  /** `name@marketplace`. */
  id: string;
  version: string;
  enabled: boolean;
  /** The plugin has settings only Claude Code can ask for. */
  needs_setup: boolean;
  /** `<installPath>/hooks/hooks.json`, present only when that file exists. */
  hooks_file: string | null;
}

export interface Marketplace {
  name: string;
  /** Where it lives: `owner/repo`, a URL, a path, or the CLI's own type word. */
  source: string;
}

export interface Plugins {
  installed: boolean;
  plugins: Plugin[];
  /** The backend's figure; never the length of `plugins`. */
  count: number;
  marketplaces: Marketplace[];
  marketplace_count: number;
  cache_dir: string | null;
}

export interface PluginChange {
  receipt_id: string | null;
  undoable: boolean;
  /** False for an update that found nothing newer, and for a plugin already in the state asked for. */
  changed: boolean;
  plugins: Plugins;
}

export type PluginVerb = "install" | "uninstall" | "update" | "enable" | "disable";

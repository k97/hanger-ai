/**
 * The words of the Plugins pane. The ruled lines are from the naming round
 * (docs/plans/2026-11-28-naming-round.md, P5 "Plugins" and "`VendorFailure`
 * lines"); the ones marked "draft" were not ruled and are listed in the
 * Task 17 report for a ruling. Nothing here counts anything.
 */
import type { VendorFailureCode } from "../types/vendorCli";
import type { PluginVerb } from "../types/plugins";

export const PLUGINS_HEADING = "Plugins";
export const MARKETPLACES_HEADING = "Marketplaces";
export const FILES_HEADING = "Files";
export const HOOKS_FILE_LABEL = "Hooks file";
export const PLUGIN_CACHE_LABEL = "Plugin cache";
export const NEEDS_SETUP_LINE = "Needs setup in Claude Code";
export const ADD_MARKETPLACE_PLACEHOLDER = "owner/repo or https:// address";

/** Not ruled (draft): shown when Claude Code is not on the machine. */
export const CLAUDE_NOT_INSTALLED_LINE = "Install Claude Code to manage its plugins.";
/** Not ruled (draft): "empty is a finding", drawn only after the list answers. */
export const NO_PLUGINS_LINE = "No plugins are installed in Claude Code.";
export const NO_MARKETPLACES_LINE = "No marketplaces are added in Claude Code.";

export const updateConfirmLine = (name: string) => `Updates can't be undone. Update ${name}?`;
export const uninstallConfirmLine = (name: string) =>
  `Uninstall ${name}? Hanger keeps its data, so installing it again brings that back.`;

/** The plugin's name and its marketplace, from `name@marketplace`. */
export function splitPluginId(id: string): { name: string; marketplace: string | null } {
  const at = id.lastIndexOf("@");
  return at > 0 ? { name: id.slice(0, at), marketplace: id.slice(at + 1) } : { name: id, marketplace: null };
}

/** The notice after a write that landed. Only "Turned off" and "Updated" are
 *  from the layout ruling's mock-ups; the rest are drafts. */
export function pluginDoneLine(verb: PluginVerb, name: string): string {
  switch (verb) {
    case "enable":
      return `Turned on ${name}.`;
    case "disable":
      return `Turned off ${name}.`;
    case "install":
      return `Installed ${name}.`;
    case "uninstall":
      return `Uninstalled ${name}.`;
    case "update":
      return `Updated ${name}. This update can't be undone.`;
  }
}
export const marketplaceAddedLine = (name: string) => `Added the ${name} marketplace.`;
export const marketplaceRemovedLine = (name: string) => `Removed the ${name} marketplace.`;
/** Draft: after an Undo, which reverses whichever write was last. */
export const PLUGIN_UNDONE_LINE = "Took back that change.";

/** Drafts for the five codes the ruled list words for gh; the other four are ruled. */
const FAILURE_LINES: Record<VendorFailureCode, string> = {
  not_installed: "Hanger couldn't find Claude Code on this machine.",
  refused_value: "Hanger won't pass that to Claude Code.",
  not_run: "Claude Code didn't finish in time. Check the plugin list before you try again.",
  cli_refused: "Claude Code didn't make the change.",
  unparseable: "Hanger couldn't read Claude Code's answer.",
  already_there: "That marketplace is already added.",
  not_undoable: "This can't be undone now.",
  not_user_scope: "This plugin is set up for one project. Change it in Claude Code.",
  marketplace_in_use: "Plugins from this marketplace are still installed. Uninstall them first.",
};

/** The line for a rejected command; an unknown value gets `cli_refused`'s, never its text. */
export function pluginFailureLine(code: unknown): string {
  const known = typeof code === "string" && Object.prototype.hasOwnProperty.call(FAILURE_LINES, code);
  return FAILURE_LINES[known ? (code as VendorFailureCode) : "cli_refused"];
}

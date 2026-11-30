/**
 * What the Ask bar is about, and which questions it suggests, from what App already holds (plan R7). An annotated
 * asset first, then the engine Global is seen by, else the machine. Pure: no IPC.
 */
import type { Subject } from "../types/agent";
import { annotatedKey } from "./agentKeys";
import { MY_MACHINE } from "./agentCopy";
import type { AskContext } from "./askSuggestions";

type Asset = { name: string; category: string; path?: string };
type AssetKind = Extract<AskContext["selection"], { kind: "asset" }>["asset"];

const KIND: Record<string, AssetKind> = { Skills: "skill", Rules: "rule", Subagents: "subagent", Tools: "server" };

export interface AskSubjectInput {
  selectedAsset: Asset | null;
  /** Whether the backend has an annotation for a store key (App's `hasAnnotation`); a run about anything else is refused. */
  annotated: (key: string) => boolean;
  selectedEngine: string | null;
  selectedEngineName: string | null;
  onGlobal: boolean;
  inventory: { tools: { id: string; name: string }[] } | null;
  /** `selectedSidebarItem`: "review", a repository path (with an optional ":Category"), or another screen. */
  sidebarItem: string;
}

/** The store key a run about this asset is made on, or undefined when the backend has none. An MCP server's is its
 *  first annotated registration's `Tool.id`, else its first (Flyout builds it the same way); any other asset's is its
 *  annotated path, a skill's directory when its document is selected. */
function storeKey(asset: Asset, kind: AssetKind, { annotated, inventory }: AskSubjectInput): string | undefined {
  if (kind === "server") {
    const keys = (inventory?.tools ?? []).filter((t) => t.name === asset.name).map((t) => t.id);
    return keys.find(annotated) ?? keys[0];
  }
  return annotatedKey(annotated, asset.path);
}

export function askSubject(input: AskSubjectInput): { subject: Subject; subjectName: string; context: AskContext } {
  const { selectedAsset, selectedEngine, selectedEngineName, onGlobal, sidebarItem } = input;
  const kind = selectedAsset ? KIND[selectedAsset.category] : undefined;
  const key = selectedAsset && kind ? storeKey(selectedAsset, kind, input) : undefined;
  const isAnnotated = key !== undefined && input.annotated(key);
  const engine = onGlobal && selectedEngine ? { id: selectedEngine, name: selectedEngineName ?? selectedEngine } : null;

  const root = sidebarItem.split(":")[0];
  const onRepo = sidebarItem.startsWith("/") || sidebarItem.startsWith("~");
  const base: Omit<AskContext, "selection"> = sidebarItem === "review"
    ? { screen: "review" }
    : onRepo
      ? { screen: "repo", repoName: root.split("/").pop() || root }
      : { screen: "global" };

  if (selectedAsset && kind && key !== undefined && isAnnotated) {
    return {
      subject: { kind: "asset", asset_id: key },
      subjectName: selectedAsset.name,
      context: { ...base, selection: { kind: "asset", asset: kind, name: selectedAsset.name, annotated: true } },
    };
  }
  if (engine) {
    return { subject: { kind: "engine", engine_id: engine.id }, subjectName: engine.name, context: { ...base, selection: { kind: "engine", name: engine.name } } };
  }
  const selection: AskContext["selection"] =
    selectedAsset && kind ? { kind: "asset", asset: kind, name: selectedAsset.name, annotated: false } : { kind: "none" };
  // Lower case: the header reads "About my machine", and an asset or engine name is shown as it is.
  return { subject: { kind: "machine" }, subjectName: MY_MACHINE.toLowerCase(), context: { ...base, selection } };
}

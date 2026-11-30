import EngineLabel from "./EngineLabel";
import ListRow, { type ListRowKind } from "./ListRow";
import { captionClass, sectionHeadClass } from "./typeRoles";
import type { Block } from "../types/agent";
import type { PendingProposals, Preview } from "../types/mcpProposals";
import * as copy from "../utils/agentCopy";
import { askLine } from "../utils/proposalCopy";

/**
 * What an answer's asset, engine and proposal blocks draw as, and what a host hands the Agent surfaces to name
 * them. Moved out of AgentPanel.tsx so the Ask bar does not depend on the panel (which goes in Task 6). A
 * model's text never comes through here: these blocks carry ids, and the names are the backend's.
 */

export interface AssetRef {
  name: string;
  kind: ListRowKind;
}

export interface AgentPanelHost {
  /** What the question is about, named by the host ("My machine", an engine, an asset). */
  subjectName: string;
  /** Backend names for the ids an answer carries; `null` is "not known". */
  resolveAsset: (id: string) => AssetRef | null;
  resolveEngine: (id: string) => { name: string } | null;
  /** The approval surface's waiting proposals and decision (the App's own). */
  pending: PendingProposals | null;
  onDecide: (p: Preview, approve: boolean) => void;
  isBusy: (id: string) => boolean;
  /** Settings' AI keys section, for the person with no key (the host routes; the panel does not). */
  onOpenSettings: () => void;
}

export function Reference({ block, host }: { block: Exclude<Block, { kind: "text" }>; host: Pick<AgentPanelHost, "resolveAsset" | "resolveEngine" | "pending"> }) {
  if (block.kind === "asset") {
    const a = host.resolveAsset(block.asset_id);
    return a ? (
      <ListRow kind={a.kind} name={a.name} reach={null} testId="agent-ref-asset" />
    ) : (
      <span className={captionClass}>{copy.UNAVAILABLE_LINE}</span>
    );
  }
  if (block.kind === "engine") {
    const e = host.resolveEngine(block.engine_id);
    return e ? (
      <EngineLabel engineKey={block.engine_id} engineName={e.name} size={14} className="text-base-app text-ink-1">
        {e.name}
      </EngineLabel>
    ) : (
      <span className={captionClass}>{copy.UNAVAILABLE_LINE}</span>
    );
  }
  const p = host.pending?.proposals.find((q) => q.id === block.proposal_id);
  return <span className={p ? sectionHeadClass : captionClass}>{p ? askLine(p) : copy.UNAVAILABLE_LINE}</span>;
}

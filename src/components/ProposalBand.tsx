import ListCard from "./ListCard";
import { miniBtnClass, miniSetClass } from "./miniButton";
import { captionClass, sectionHeadClass } from "./typeRoles";
import { MAX_WAITING, type Preview } from "../types/mcpProposals";
import { askLine, changeCopy } from "../utils/proposalCopy";

/**
 * The approval band (Gate G3, option A): each waiting proposal as Hanger
 * states it, oldest first and at most `MAX_WAITING`, each with Approve and
 * Decline. Review puts it at the top of the item's own inspector, or under
 * the pill when the item isn't in the inventory, so a change is never
 * unreviewable. Every word comes from `proposalCopy`; a changed line or a
 * command is shown verbatim, in mono.
 *
 * The labels are props so the Design system page can pass sample ones (the
 * `SwitchNoticePill` split).
 */
export default function ProposalBand({
  proposals,
  onDecide,
  approveLabel,
  declineLabel,
}: {
  proposals: readonly Preview[];
  onDecide: (p: Preview, approve: boolean) => void;
  approveLabel: string;
  declineLabel: string;
}) {
  const shown = proposals.slice(0, MAX_WAITING);
  if (shown.length === 0) return null;
  return (
    <ul data-testid="proposal-band" className="flex flex-col gap-2 font-sans">
      {shown.map((p) => {
        const head = askLine(p);
        const change = changeCopy(p);
        return (
          <li key={p.id}>
            <ListCard>
              <div className="flex flex-col gap-2 px-3 py-[9px]">
                {head && <span className={`${sectionHeadClass} leading-body`}>{head}</span>}
                <span className={captionClass}>{change.line}</span>
                {change.code.length > 0 && (
                  <pre className="font-mono text-small text-ink-1 leading-code whitespace-pre-wrap break-all bg-plane rounded-inner px-2 py-1.5">
                    {change.code.map((line, i) => (
                      <div key={i}>{line}</div>
                    ))}
                  </pre>
                )}
                <div className={miniSetClass}>
                  <button type="button" className={miniBtnClass} onClick={() => onDecide(p, true)}>
                    {approveLabel}
                  </button>
                  <button type="button" className={miniBtnClass} onClick={() => onDecide(p, false)}>
                    {declineLabel}
                  </button>
                </div>
              </div>
            </ListCard>
          </li>
        );
      })}
    </ul>
  );
}

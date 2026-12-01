import ListCard from "./ListCard";
import SkillInstallCard, { type ReadInstallFile } from "./SkillInstallCard";
import { miniBtnClass } from "./miniButton";
import { Confirmation, ConfirmationAction, ConfirmationActions, ConfirmationRequest, ConfirmationTitle } from "./ui/confirmation";
import { captionClass, sectionHeadClass } from "./typeRoles";
import { MAX_WAITING, type Preview } from "../types/mcpProposals";
import { readInstallFile } from "../utils/installFile";
import { askLine, changeCopy } from "../utils/proposalCopy";

/**
 * The approval band (Gate G3, option A): each waiting proposal as Hanger
 * states it, oldest first and at most `MAX_WAITING`, each with Approve and
 * Decline. Review puts it at the top of the item's own inspector, or under
 * the pill when the item isn't in the inventory, so a change is never
 * unreviewable. Every word comes from `proposalCopy`; a changed line or a
 * command is shown verbatim, in mono.
 *
 * An install is drawn by `SkillInstallCard` under its line: the files and their text, which the person reads before
 * they approve.
 *
 * The labels and the install's file reader are props so the Design system page can pass sample ones (the
 * `SwitchNoticePill` split). The reader defaults to the real command.
 */

/** The outlined mini, dimmed while its decision runs (as `SwitchNoticePill`'s Undo). */
const btnClass = `${miniBtnClass} disabled:opacity-50 disabled:cursor-default`;
export default function ProposalBand({
  proposals,
  onDecide,
  isBusy,
  approveLabel,
  declineLabel,
  readFile = readInstallFile,
}: {
  proposals: readonly Preview[];
  onDecide: (p: Preview, approve: boolean) => void;
  /** A decision on that proposal is in flight: both its buttons are disabled. */
  isBusy: (id: string) => boolean;
  approveLabel: string;
  declineLabel: string;
  /** Reads one file of an install for its card. */
  readFile?: ReadInstallFile;
}) {
  const shown = proposals.slice(0, MAX_WAITING);
  if (shown.length === 0) return null;
  return (
    <ul data-testid="proposal-band" className="flex flex-col gap-2 font-sans">
      {shown.map((p) => {
        const change = changeCopy(p);
        const busy = isBusy(p.id);
        return (
          <li key={p.id}>
            <ListCard>
              <Confirmation className="px-3 py-[9px]" approval={{ id: p.id }} state="approval-requested">
                <ConfirmationTitle className={`${sectionHeadClass} leading-body`}>{askLine(p)}</ConfirmationTitle>
                <ConfirmationRequest>
                  <span className={captionClass}>{change.line}</span>
                  {p.target.kind === "skill_install" && <SkillInstallCard preview={p} readFile={readFile} />}
                  {change.code.length > 0 && (
                    <pre className="font-mono text-small text-ink-1 leading-code whitespace-pre-wrap break-all bg-plane rounded-inner px-2 py-1.5">
                      {change.code.map((line, i) => (
                        <div key={i}>{line}</div>
                      ))}
                    </pre>
                  )}
                </ConfirmationRequest>
                <ConfirmationActions className="justify-start self-start">
                  <ConfirmationAction className={btnClass} disabled={busy} onClick={() => onDecide(p, true)}>
                    {approveLabel}
                  </ConfirmationAction>
                  <ConfirmationAction className={btnClass} disabled={busy} onClick={() => onDecide(p, false)}>
                    {declineLabel}
                  </ConfirmationAction>
                </ConfirmationActions>
              </Confirmation>
            </ListCard>
          </li>
        );
      })}
    </ul>
  );
}

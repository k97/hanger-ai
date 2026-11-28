import type { PendingProposals } from "../types/mcpProposals";
import { pillLine } from "../utils/proposalCopy";

/**
 * The switch notice's pill in its waiting variant (Gate G3, option A): what
 * an engine asks Hanger to change, or how many changes wait, and Review. It
 * sits in `SwitchNotice`'s band on every screen while the backend's `count`
 * is above 0, and has no dismiss: it goes when nothing waits. The figure is
 * `count`, never the list's length.
 *
 * The label is a prop so the Design system page can pass a sample one (the
 * `SwitchNoticePill` split).
 */

const pillClass =
  "pointer-events-auto max-w-xl inline-flex items-center gap-3 px-4 py-1 bg-fill text-on-fill font-flex text-small leading-caption rounded-pill animate-rise";

/** `SwitchNoticePill`'s Undo: the fill's own ink, underlined on hover. */
const reviewClass = "shrink-0 py-1 font-medium text-on-fill underline-offset-2 hover:underline cursor-pointer";

export default function ProposalPill({
  pending,
  onReview,
  reviewLabel,
}: {
  pending: PendingProposals | null;
  onReview: () => void;
  reviewLabel: string;
}) {
  if (!pending || pending.count === 0) return null;
  return (
    <div data-testid="proposal-pill" className={pillClass}>
      <span className="min-w-0 py-1">{pillLine(pending)}</span>
      <button type="button" onClick={onReview} className={reviewClass}>
        {reviewLabel}
      </button>
    </div>
  );
}

import type { ReactNode } from "react";
import { rowLabelClass, rowMonoClass, rowValueClass } from "./typeRoles";

/**
 * The section format (Karthik, 2026-08-22): an eyebrow above ONE bordered
 * card whose rows are icon · label · right-aligned value. The divider lives
 * on "row after row" — a one-row card carries none and the last row never
 * draws one beneath itself. The card is flat on the page: the --line border
 * and the inner radius draw its edge, nothing else. Its fill is `bg-card`: the
 * page everywhere, and the translucent --card-shell inside the inspector
 * (`.inspector-on-shell`, index.css), so the shell shows through there.
 *
 * First callers: the link map's placecards. The inspector's sections take
 * the same card in the next phase, which is what earns it a component.
 */

export interface ListCardProps {
  children: ReactNode;
  className?: string;
  "data-testid"?: string;
  /** When the card is itself a composite widget rather than a plain
   *  container — `ReachCard` is a `radiogroup` whose rows hold its radios —
   *  the role has to sit on the bordered element, not on a wrapper, or the
   *  group and its members are separated by a div with no semantics. */
  role?: string;
  "aria-label"?: string;
}

const cardClass =
  "border border-line rounded-inner bg-card overflow-hidden [&>*+*]:border-t [&>*+*]:border-line";

export default function ListCard({ children, className, role, ...rest }: ListCardProps) {
  return (
    <div
      data-testid={rest["data-testid"]}
      role={role}
      aria-label={rest["aria-label"]}
      className={`${cardClass} ${className ?? ""}`}
    >
      {children}
    </div>
  );
}

export interface ListCardRowProps {
  /** A 14px mark in --ink-3; decorative, the label carries the meaning. */
  icon?: ReactNode;
  label: ReactNode;
  /** A figure or a path: mono, --fs-small, --ink-1, pushed to the right edge. */
  value?: ReactNode;
  /** A word or short phrase: sans, body, --ink-1, pushed to the right edge. */
  wide?: ReactNode;
  /** A trailing control after the value — an icon button. */
  trailing?: ReactNode;
  "data-testid"?: string;
}

const rowClass = `flex items-center gap-2.5 px-3 py-[9px] min-h-9 ${rowLabelClass}`;

export function ListCardRow({ icon, label, value, wide, trailing, ...rest }: ListCardRowProps) {
  return (
    <div data-testid={rest["data-testid"]} className={rowClass}>
      {icon !== undefined && (
        <span className="w-3.5 h-3.5 shrink-0 text-ink-3 grid place-items-center" aria-hidden="true">
          {icon}
        </span>
      )}
      {/* The label box grows and may wrap (the inspector's two-line cost
          row needs that); a caller that wants an ellipsis puts `truncate
          min-w-0` on its own label element. */}
      <span className="min-w-0 flex-1 flex items-center gap-2">{label}</span>
      {/* `value`/`wide` used to be `shrink-0` with no truncation: a long
          value's box sized to its own max-content width regardless of the
          row's real width, then `ml-auto` anchored it to the right edge —
          so it extended leftward UNDER the label instead of being clipped,
          which is what a 141-character Compatibility value read as "drawn
          on top of" the label. `min-w-0 truncate` (no `shrink-0`) lets the
          flex algorithm shrink the box to whatever room the label leaves
          and ellipsize there; a short value never hits that limit, so it
          renders exactly as before. */}
      {value !== undefined && (
        <span className={`ml-auto min-w-0 truncate ${rowMonoClass}`}>{value}</span>
      )}
      {wide !== undefined && (
        <span className={`ml-auto min-w-0 truncate ${rowValueClass}`}>{wide}</span>
      )}
      {trailing}
    </div>
  );
}

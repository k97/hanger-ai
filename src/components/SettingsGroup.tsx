import { Children, useId, type ReactNode } from "react";
import { Separator } from "./ui/separator";
import { captionClass, groupLabelClass } from "./typeRoles";

/**
 * A card of rows with an optional title above it and a note under it. The
 * card has no fill: its border and the inner radius draw the edge alone
 * (DESIGN.md, "Flat cards on the page"). Children are laid out with one
 * Separator between each; a null or false child draws nothing and no rule.
 * A titled card is a `group` named by its title; an untitled one carries no
 * role, because an unnamed group is only noise to a screen reader.
 */
export default function SettingsGroup({
  title,
  footer,
  children,
}: {
  title?: string;
  footer?: string;
  children: ReactNode;
}) {
  const titleId = useId();
  const rows = Children.toArray(children);
  return (
    <div>
      {title && (
        <div id={titleId} className={`pb-1.5 ${groupLabelClass}`}>
          {title}
        </div>
      )}
      <div
        data-slot="settings-group-card"
        role={title ? "group" : undefined}
        aria-labelledby={title ? titleId : undefined}
        className="border border-line rounded-inner"
      >
        {rows.map((row, i) => (
          <div key={i}>
            {i > 0 && <Separator />}
            {row}
          </div>
        ))}
      </div>
      {footer && <p className={`mt-2 ${captionClass}`}>{footer}</p>}
    </div>
  );
}

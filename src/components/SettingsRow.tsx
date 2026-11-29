import type { ReactNode } from "react";
import { captionClass } from "./typeRoles";

/**
 * One setting: its label and an optional description on the left, the
 * control on the right. A native field takes the label through `htmlFor`;
 * a group of pills keeps the `aria-label` it carries, so without `htmlFor`
 * the label is plain text. The control wraps under the label when the row
 * is too narrow for both, rather than clipping; `below` draws full width
 * under the row (the import confirm).
 */
export default function SettingsRow({
  label,
  description,
  htmlFor,
  children,
  below,
}: {
  label: string;
  description?: string;
  htmlFor?: string;
  children: ReactNode;
  below?: ReactNode;
}) {
  const labelClass = "text-base-app text-ink-1 leading-body";
  return (
    <div className="px-4 py-3">
      <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
        <div className="min-w-40 flex-1">
          {htmlFor ? (
            <label htmlFor={htmlFor} className={`block ${labelClass}`}>
              {label}
            </label>
          ) : (
            <div className={labelClass}>{label}</div>
          )}
          {description && (
            <p data-slot="settings-row-description" className={captionClass}>
              {description}
            </p>
          )}
        </div>
        <div data-slot="settings-row-control" className="shrink-0">
          {children}
        </div>
      </div>
      {below && (
        <div data-slot="settings-row-below" className="mt-3 w-full">
          {below}
        </div>
      )}
    </div>
  );
}

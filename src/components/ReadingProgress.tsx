import GelMeter from "./GelMeter";
import { captionClass, rowValueClass } from "./typeRoles";
import { USAGE_READING, usagePercent } from "../utils/usageCopy";

/** A long read of the session files: the label and the backend's percent over a line-tone progress meter. Settings →
 *  Data draws it under a setting; `row` is the Usage section's card, where the label reads as a row's value. */
export default function ReadingProgress({ percent, row = false }: { percent: number; row?: boolean }) {
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-baseline justify-between gap-2">
        <span className={row ? rowValueClass : captionClass}>{USAGE_READING}</span>
        <span className={`tabular ${captionClass}`}>{usagePercent(percent)}</span>
      </div>
      <GelMeter tone="line" progress max={100} label={USAGE_READING} segments={[{ key: "read", value: percent }]} />
    </div>
  );
}

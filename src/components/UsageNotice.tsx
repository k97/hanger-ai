import DisclosureBanner from "./DisclosureBanner";
import { miniBtnClass, miniSetClass } from "./miniButton";
import { quietLineClass } from "./typeRoles";
import { USAGE_NOTICE_BODY, USAGE_NOTICE_SUMMARY } from "../utils/usageCopy";

/** The one-time notice that comes before any session file is read: reading waits for OK. */
export default function UsageNotice({ onKeep, onTurnOff }: { onKeep: () => void; onTurnOff: () => void }) {
  return (
    <DisclosureBanner variant="info" defaultOpen wrap summary={USAGE_NOTICE_SUMMARY}>
      <div className="flex flex-col gap-2">
        <p className={quietLineClass}>{USAGE_NOTICE_BODY}</p>
        <div className={miniSetClass}>
          <button type="button" className={miniBtnClass} onClick={onKeep}>
            OK
          </button>
          <button type="button" className={miniBtnClass} onClick={onTurnOff}>
            Turn off
          </button>
        </div>
      </div>
    </DisclosureBanner>
  );
}

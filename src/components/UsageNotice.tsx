import DisclosureBanner from "./DisclosureBanner";
import { miniBtnClass, miniSetClass } from "./miniButton";
import { quietLineClass } from "./typeRoles";
import { USAGE_NOTICE_BODY, USAGE_NOTICE_SUMMARY } from "../utils/usageCopy";

/** The one-time notice that comes before any session file is read: reading waits for OK. */
export default function UsageNotice({
  onKeep,
  onTurnOff,
  busy,
}: {
  onKeep: () => void;
  onTurnOff: () => void;
  /** An answer is being written: neither can be given until it lands or fails. */
  busy?: boolean;
}) {
  return (
    <DisclosureBanner variant="info" defaultOpen wrap summary={USAGE_NOTICE_SUMMARY}>
      <div className="flex flex-col gap-2">
        <p className={quietLineClass}>{USAGE_NOTICE_BODY}</p>
        <div className={miniSetClass}>
          <button type="button" className={miniBtnClass} onClick={onKeep} disabled={busy}>
            OK
          </button>
          <button type="button" className={miniBtnClass} onClick={onTurnOff} disabled={busy}>
            Turn off
          </button>
        </div>
      </div>
    </DisclosureBanner>
  );
}

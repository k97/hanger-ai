import { useEffect, useRef, type ReactNode } from "react";
import type { SwitchNoticeState } from "../hooks/useMcpSwitch";
import { XMarkIcon } from "./icons";

/**
 * The line after a switch: what happened, Undo while there is a receipt to
 * take back, and a way to put it away. A black pill that rises in; it does
 * not time out, because it carries Undo, and a new switch replaces it.
 *
 * The words come from `useMcpSwitch`, which takes them from `switchCopy`.
 */

const pillClass =
  "pointer-events-auto max-w-xl inline-flex items-center gap-3 pl-4 pr-1 py-1 bg-fill text-on-fill font-flex text-small leading-caption rounded-pill animate-rise";

/** A text button on the pill: the fill's own ink, underlined on hover. Not
 *  `miniBtnClass`, which is a white button and would sit in the black pill. */
const undoClass =
  "shrink-0 font-medium text-on-fill underline-offset-2 hover:underline cursor-pointer disabled:opacity-50 disabled:cursor-default disabled:no-underline";

const dismissClass =
  "w-6 h-6 shrink-0 rounded-pill grid place-items-center text-on-fill opacity-70 hover:opacity-100 transition-opacity duration-hover ease-spring cursor-pointer";

/**
 * The pill alone, with its two labels given. `SwitchNotice` passes the real
 * ones; the Design system page passes sample ones, so its specimen never
 * shares a name with the app's own Undo.
 */
export function SwitchNoticePill({
  notice,
  onUndo,
  onDismiss,
  undoLabel,
  dismissLabel,
}: {
  notice: SwitchNoticeState;
  onUndo: () => void;
  onDismiss: () => void;
  undoLabel: string;
  dismissLabel: string;
}) {
  const undoable = notice.kind === "done" && notice.undoable;
  return (
    <div data-testid="switch-notice" className={pillClass}>
      <span className="min-w-0 py-1">{notice.line}</span>
      {undoable && (
        <button
          type="button"
          onClick={onUndo}
          disabled={notice.pending}
          title={notice.kind === "done" ? notice.undoTip : undefined}
          className={undoClass}
        >
          {undoLabel}
        </button>
      )}
      <button type="button" aria-label={dismissLabel} onClick={onDismiss} className={dismissClass}>
        <XMarkIcon size={14} aria-hidden="true" />
      </button>
    </div>
  );
}

/**
 * The status region is always in the document, empty when there is nothing
 * to say, so a screen reader hears each new line. The band lets clicks
 * through to the pane; only the pills take them. `waiting` stacks above
 * the notice: the waiting variant (`ProposalPill`), and under it the approval
 * band when Review found no inspector for it. A proposal arriving (the
 * waiting count rising) puts the notice away, so the two never stack; a
 * notice that lands while a pill is up stays under it.
 */
export default function SwitchNotice({
  notice,
  onUndo,
  onDismiss,
  waiting,
  waitingCount = 0,
  aboveAsk = false,
}: {
  notice: SwitchNoticeState | null;
  onUndo: () => void;
  onDismiss: () => void;
  waiting?: ReactNode;
  waitingCount?: number;
  /** The Ask bar is drawn on this screen: rise above its resting pill instead of sitting across it. */
  aboveAsk?: boolean;
}) {
  const seenCount = useRef(waitingCount);
  const shown = useRef({ notice, onDismiss });
  shown.current = { notice, onDismiss };
  useEffect(() => {
    if (waitingCount > seenCount.current && shown.current.notice) shown.current.onDismiss();
    seenCount.current = waitingCount;
  }, [waitingCount]);
  return (
    <div
      role="status"
      // `--ask-clearance` is measured from <main>'s padding edge, which sits 8px (its transparent bottom border) above the window.
      className={`fixed inset-x-0 ${aboveAsk ? "bottom-[calc(var(--ask-clearance)+0.5rem)]" : "bottom-[22px]"} z-[110] flex flex-col items-center gap-2 px-4 pointer-events-none`}
    >
      {waiting}
      {notice && (
        <SwitchNoticePill
          notice={notice}
          onUndo={onUndo}
          onDismiss={onDismiss}
          undoLabel="Undo"
          dismissLabel="Dismiss"
        />
      )}
    </div>
  );
}

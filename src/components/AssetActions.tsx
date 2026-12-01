import { useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { DropdownMenuItem, DropdownMenuSeparator } from "./ui/dropdown-menu";
import OverflowMenu, { menuActionClass } from "./OverflowMenu";
import BrandIcon from "./BrandIcon";
import type { DetectedEditor } from "./EditorPicker";
import { resolveBrand } from "../data/brands";
import { captionClass } from "./typeRoles";
import { isTextEntryTarget } from "../utils/textEntry";
import type { AssetFindings, ReviewIssue } from "../utils/reviewIssues";
import {
  ArrowDownTrayIcon,
  ChevronDownIcon,
  EllipsisVerticalIcon,
  LinkIcon,
  PencilSquareIcon,
  RevealInFileManagerIcon,
  Square2StackIcon,
} from "./icons";

/**
 * The inspector header's actions (Karthik, round 61; reworked on his page
 * feedback of 2026-12-02): the editor split button, then the ⋮ menu. The
 * pencil popover that held Open in, Link to… and Copy path is gone.
 *
 * The split button is compact, as T3 Code's is: the remembered editor's mark
 * opens in that editor (asking first on first use), and the chevron beside it
 * lists every detected editor, then Finder (which reveals). The ⋮ holds
 * everything else: Update (only when gh lists one for the selected skill),
 * Link to…, Needs review · n, Copy path and Reveal in Finder.
 *
 * Prop-driven like the cap was: every callback is the one the cap received,
 * so a missing callback hides its row exactly where it hid before. With no
 * row to draw, nothing is drawn. The editors come from `detect_editors` when
 * the list opens, so an app installed since launch shows. An editor the brand
 * sprite knows (`resolveBrand`, by its display name) draws its mark; one it
 * does not draws the generic pencil, and Finder has its own mark.
 */

export interface AssetActionsProps {
  /** The remembered editor's name, or null before one is chosen. */
  chosenEditor?: string | null;
  /** Opens in the remembered editor, or asks first on first use. */
  onOpenInEditor?: () => void;
  /** Opens with this editor and remembers it. */
  onOpenWith?: (editor: string) => void;
  /** The one-off picker, reached by an Option-click on the split button. */
  onPickEditor?: () => void;
  onLink?: () => void;
  onCopyPath?: () => void;
  onReveal?: () => void;
  /** Present only when gh lists an update for the selected skill (`ghUpdateOffered`). */
  onUpdate?: () => void;
  /** An update, or another gh write, is running. */
  updatePending?: boolean;
  findings: AssetFindings;
  onReview: (issue: ReviewIssue) => void;
}

// 28px, the cap's toolbar buttons' voice one step up (`InspectorCap.tsx`'s
// `tbBtnClass` is the 27px original and stays the only copy of it).
const headerBtnClass =
  "h-7 w-7 rounded-pill inline-flex items-center justify-center shrink-0 text-ink-2 hover:bg-plane-2 hover:text-ink-1 data-[popup-open]:bg-plane-2 data-[popup-open]:text-ink-1 transition-colors duration-hover ease-spring cursor-pointer";
// The split button's two halves share one outline and each fills it.
const splitHalfClass =
  "h-full inline-flex items-center justify-center text-ink-2 hover:bg-plane-2 hover:text-ink-1 data-[popup-open]:bg-plane-2 data-[popup-open]:text-ink-1 transition-colors duration-hover ease-spring cursor-pointer";

/** The editor's brand mark when the sprite has one, else the generic pencil.
 *  `resolveBrand` first, so an unmapped editor does not file an unmapped-engine report. */
function EditorMark({ name }: { name: string | null | undefined }) {
  return resolveBrand(name) ? (
    <BrandIcon engineKey={name} size={14} className="shrink-0" />
  ) : (
    <PencilSquareIcon size={14} aria-hidden="true" className="text-ink-3 shrink-0" />
  );
}

/** One 14px box for every ⋮ row's mark, so a mark drawn larger (Copy path's is 14 x 1.2) cannot push its label. */
function RowIcon({ children }: { children: ReactNode }) {
  return <span className="w-3.5 h-3.5 grid place-items-center shrink-0">{children}</span>;
}

// Deferred: Base UI's own first-row pick lands in the commit that mounts the list, and the row is
// not in its list yet when this ref runs, so a focus here would be ignored or overridden.
const focusRow = (el: HTMLElement | null) => {
  if (el) queueMicrotask(() => el.focus());
};

function severityDot(severity: "warning" | "danger"): string {
  return severity === "danger" ? "bg-state-danger" : "bg-state-warning";
}

export default function AssetActions({
  chosenEditor,
  onOpenInEditor,
  onOpenWith,
  onPickEditor,
  onLink,
  onCopyPath,
  onReveal,
  onUpdate,
  updatePending = false,
  findings,
  onReview,
}: AssetActionsProps) {
  const [editors, setEditors] = useState<DetectedEditor[]>([]);

  // ⌘O, free in the window and the native menu: open the selected asset in the
  // default editor. Bound only while this is mounted, which is only while an
  // asset with something to open is selected; typing is left alone.
  useEffect(() => {
    if (!onOpenInEditor) return;
    const onKey = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey || e.key.toLowerCase() !== "o") return;
      if (isTextEntryTarget(e.target)) return;
      e.preventDefault();
      onOpenInEditor();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onOpenInEditor]);

  // Asked each time the list opens, so an editor installed since launch shows.
  const loadEditors = (open: boolean) => {
    if (!open) return;
    invoke<DetectedEditor[]>("detect_editors")
      .then((found) => setEditors(found ?? []))
      .catch(() => setEditors([]));
  };

  // Base UI highlights a row when it takes focus. Focusing the row the button opens, as it mounts,
  // puts the highlight there: the list arrives after the menu opens on a first open, and Base UI's own
  // pick would be the first row (Finder, before the editors land). Else the first editor.
  const target = editors.find((e) => e.name === chosenEditor) ?? editors[0];
  const showSplit = Boolean(onOpenInEditor);
  const hasLead = Boolean(onUpdate || onLink || findings.count > 0);
  const hasTail = Boolean(onCopyPath || onReveal);
  // Findings alone do not draw the ⋮: Needs review is a row of it, not a reason for it.
  const hasMenu = Boolean(onUpdate || onLink || hasTail);
  if (!showSplit && !hasMenu) return null;

  const openLabel = chosenEditor ? `Open in ${chosenEditor}` : "Open with…";

  return (
    <div className="flex items-center gap-1">
      {showSplit && (
        <div className="flex h-7 shrink-0 rounded-pill border border-line-2">
          <button
            type="button"
            aria-label={openLabel}
            title={openLabel}
            // Finder swaps Open With for Always Open With on Option. Hanger
            // inverts it: the remembered editor is already the default, so
            // Option reaches the picker for a one-off.
            onClick={(e) => {
              if (e.altKey && onPickEditor) onPickEditor();
              else onOpenInEditor?.();
            }}
            className={`${splitHalfClass} gap-1.5 pl-2 pr-2.5 rounded-l-pill font-sans text-small leading-caption`}
          >
            <EditorMark name={chosenEditor} />
            {/* The visible word is part of the accessible name ("Open in {editor}"); the editor's name is
                the title and the label above, not drawn, so the pill stays narrow at 384. */}
            <span>Open</span>
          </button>
          <OverflowMenu
            trigger={(triggerProps) => (
              <button
                type="button"
                aria-label="Choose an editor"
                title="Choose an editor"
                className={`${splitHalfClass} w-5 rounded-r-pill border-l border-line-2`}
                {...triggerProps}
              >
                <ChevronDownIcon size={12} aria-hidden="true" />
              </button>
            )}
            ariaLabel="Open in"
            align="right"
            className="min-w-[184px] p-1"
            onOpenChange={loadEditors}
          >
            {() => (
              <>
                {onOpenWith &&
                  editors.map((editor) => (
                    <DropdownMenuItem
                      key={editor.bundleId}
                      ref={editor === target ? focusRow : undefined}
                      onClick={() => onOpenWith(editor.name)}
                      className={menuActionClass}
                    >
                      <EditorMark name={editor.name} />
                      <span className="truncate">{editor.name}</span>
                      {editor.name === chosenEditor && (
                        <span className={`${captionClass} ml-auto shrink-0`}>⌘O</span>
                      )}
                    </DropdownMenuItem>
                  ))}
                {onReveal && (
                  <DropdownMenuItem onClick={() => onReveal()} className={menuActionClass}>
                    <RevealInFileManagerIcon size={14} aria-hidden="true" className="text-ink-3 shrink-0" />
                    <span>Finder</span>
                  </DropdownMenuItem>
                )}
              </>
            )}
          </OverflowMenu>
        </div>
      )}

      {hasMenu && (
        <OverflowMenu
          trigger={(triggerProps) => (
            <button type="button" aria-label="More actions" className={headerBtnClass} {...triggerProps}>
              <EllipsisVerticalIcon size={16} aria-hidden="true" />
            </button>
          )}
          ariaLabel="More actions"
          align="right"
          className="min-w-[184px] p-1"
        >
          {() => (
            <>
              {onUpdate && (
                <DropdownMenuItem onClick={() => onUpdate()} disabled={updatePending} className={menuActionClass}>
                  <RowIcon><ArrowDownTrayIcon size={14} aria-hidden="true" className="text-ink-3" /></RowIcon>
                  <span>Update</span>
                </DropdownMenuItem>
              )}
              {onLink && (
                <DropdownMenuItem onClick={() => onLink()} className={menuActionClass}>
                  <RowIcon><LinkIcon size={14} aria-hidden="true" className="text-ink-3" /></RowIcon>
                  <span>Link to…</span>
                </DropdownMenuItem>
              )}
              {findings.count > 0 && (
                <DropdownMenuItem onClick={() => onReview(findings.issues[0])} className={menuActionClass}>
                  <RowIcon>
                    <i
                      aria-hidden="true"
                      className={`w-2 h-2 rounded-pill not-italic ${severityDot(findings.severity)}`}
                    />
                  </RowIcon>
                  <span>Needs review · {findings.count}</span>
                </DropdownMenuItem>
              )}
              {hasLead && hasTail && <DropdownMenuSeparator />}
              {onCopyPath && (
                <DropdownMenuItem onClick={() => onCopyPath()} className={menuActionClass}>
                  <RowIcon><Square2StackIcon size={14} aria-hidden="true" className="text-ink-3" /></RowIcon>
                  <span>Copy path</span>
                </DropdownMenuItem>
              )}
              {onReveal && (
                <DropdownMenuItem onClick={() => onReveal()} className={menuActionClass}>
                  <RowIcon>
                    <RevealInFileManagerIcon size={14} aria-hidden="true" className="text-ink-3" />
                  </RowIcon>
                  <span>Reveal in Finder</span>
                </DropdownMenuItem>
              )}
            </>
          )}
        </OverflowMenu>
      )}
    </div>
  );
}

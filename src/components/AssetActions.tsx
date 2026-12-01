import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Popover, PopoverContent, PopoverTrigger } from "./ui/popover";
import { DropdownMenuItem, DropdownMenuSeparator } from "./ui/dropdown-menu";
import OverflowMenu, { menuActionClass } from "./OverflowMenu";
import BrandIcon from "./BrandIcon";
import type { DetectedEditor } from "./EditorPicker";
import { resolveBrand } from "../data/brands";
import { captionClass, rowValueClass } from "./typeRoles";
import { isTextEntryTarget } from "../utils/textEntry";
import type { AssetFindings, ReviewIssue } from "../utils/reviewIssues";
import {
  ChevronDownIcon,
  EllipsisVerticalIcon,
  LinkIcon,
  PencilSquareIcon,
  RevealInFileManagerIcon,
  Square2StackIcon,
} from "./icons";

/**
 * The inspector header's actions (Karthik, round 61): an icon button that
 * opens one panel — the split button `Open in {editor}`, `Link to…`,
 * `Copy path` — and, beside it, the ⋮ menu the inspector cap used to carry,
 * with its items as they were. Both left the cap together; the ⋮ duplicates
 * the panel for now, on purpose.
 *
 * Prop-driven like the cap was: every callback is the one the cap received,
 * so a missing callback hides its row exactly where it hid before. With no
 * row to draw, the trigger is not drawn.
 *
 * The split button's chevron lists every detected editor, then Finder (which
 * reveals). The editors come from `detect_editors` when the panel opens, so
 * an app installed since launch shows. An editor the brand sprite knows
 * (`resolveBrand`, by its display name) draws its mark; one it does not draws
 * the generic pencil, and Finder has its own mark.
 */

export interface AssetActionsProps {
  /** The remembered editor's name, or null before one is chosen. */
  chosenEditor?: string | null;
  /** Opens in the remembered editor, or asks first on first use. */
  onOpenInEditor?: () => void;
  /** Opens with this editor and remembers it. */
  onOpenWith?: (editor: string) => void;
  /** The one-off picker, reached from the ⋮ menu while Option is held. */
  onPickEditor?: () => void;
  onLink?: () => void;
  onCopyPath?: () => void;
  onReveal?: () => void;
  findings: AssetFindings;
  onReview: (issue: ReviewIssue) => void;
}

// 28px, the cap's toolbar buttons' voice one step up (`InspectorCap.tsx`'s
// `tbBtnClass` is the 27px original and stays the only copy of it).
const headerBtnClass =
  "h-7 w-7 rounded-pill inline-flex items-center justify-center shrink-0 text-ink-2 hover:bg-plane-2 hover:text-ink-1 data-[popup-open]:bg-plane-2 data-[popup-open]:text-ink-1 transition-colors duration-hover ease-spring cursor-pointer";
const rowClass =
  "w-full h-8 px-2.5 rounded-soft inline-flex items-center gap-2.5 text-left hover:bg-plane-2 transition-colors duration-hover ease-spring cursor-pointer";

/** The editor's brand mark when the sprite has one, else the generic pencil.
 *  `resolveBrand` first, so an unmapped editor does not file an unmapped-engine report. */
function EditorMark({ name }: { name: string | null | undefined }) {
  return resolveBrand(name) ? (
    <BrandIcon engineKey={name} size={14} className="shrink-0" />
  ) : (
    <PencilSquareIcon size={14} aria-hidden="true" className="text-ink-3 shrink-0" />
  );
}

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
  findings,
  onReview,
}: AssetActionsProps) {
  const [open, setOpen] = useState(false);
  const [listOpen, setListOpen] = useState(false);
  const [editors, setEditors] = useState<DetectedEditor[]>([]);
  // Finder swaps `Open With` for `Always Open With` on Option. Hanger inverts
  // it: the remembered editor is already the default, so Option reaches the
  // picker for a one-off. `blur` clears it too, for a window that loses focus
  // mid-hold (a Cmd+Tab away and back).
  const [optionHeld, setOptionHeld] = useState(false);
  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      if (e.altKey) setOptionHeld(true);
    };
    const up = (e: KeyboardEvent) => {
      if (!e.altKey) setOptionHeld(false);
    };
    const clear = () => setOptionHeld(false);
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    window.addEventListener("blur", clear);
    return () => {
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
      window.removeEventListener("blur", clear);
    };
  }, []);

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

  useEffect(() => {
    if (!open) {
      setListOpen(false);
      return;
    }
    let live = true;
    invoke<DetectedEditor[]>("detect_editors")
      .then((found) => live && setEditors(found ?? []))
      .catch(() => live && setEditors([]));
    return () => {
      live = false;
    };
  }, [open]);

  const hasPanel = Boolean(onOpenInEditor || onLink || onCopyPath);
  const showLinkInMenu = Boolean(onLink);
  const showReviewInMenu = findings.count > 0;
  const hasMenu = Boolean(onCopyPath || onReveal || onOpenInEditor || onLink);
  if (!hasPanel && !hasMenu) return null;

  const then = (fn: () => void) => () => {
    setOpen(false);
    fn();
  };

  return (
    <div className="flex items-center gap-1">
      {hasPanel && (
        <Popover open={open} onOpenChange={setOpen}>
          <PopoverTrigger
            render={(props) => (
              <button type="button" aria-label="Actions" className={headerBtnClass} {...props}>
                <PencilSquareIcon size={16} aria-hidden="true" />
              </button>
            )}
          />
          {/* Rendered only while open, as the other popovers here are: Base UI
              otherwise holds a closed popup in the page through its exit. */}
          {open && (
          <PopoverContent align="end" sideOffset={6} className="w-[248px] p-1 border border-line">
            {onOpenInEditor && (
              <>
                <div className="flex h-8 rounded-soft border border-line-2">
                  <button
                    type="button"
                    onClick={then(onOpenInEditor)}
                    className="flex-1 min-w-0 h-full px-2.5 rounded-l-soft inline-flex items-center gap-2.5 text-left hover:bg-plane-2 transition-colors duration-hover ease-spring cursor-pointer"
                  >
                    <EditorMark name={chosenEditor} />
                    <span className={`${rowValueClass} truncate`}>
                      {chosenEditor ? `Open in ${chosenEditor}` : "Open with…"}
                    </span>
                  </button>
                  <button
                    type="button"
                    aria-label="Choose an editor"
                    aria-expanded={listOpen}
                    onClick={() => setListOpen((v) => !v)}
                    className="h-full w-8 shrink-0 grid place-items-center border-l border-line-2 rounded-r-soft text-ink-3 hover:bg-plane-2 hover:text-ink-1 transition-colors duration-hover ease-spring cursor-pointer"
                  >
                    <ChevronDownIcon size={12} aria-hidden="true" />
                  </button>
                </div>
                {listOpen && (
                  <div role="menu" aria-label="Open in" className="mt-1 flex flex-col">
                    {onOpenWith &&
                      editors.map((editor) => (
                        <button
                          key={editor.bundleId}
                          type="button"
                          role="menuitem"
                          onClick={then(() => onOpenWith(editor.name))}
                          className={rowClass}
                        >
                          <EditorMark name={editor.name} />
                          <span className={`${rowValueClass} truncate`}>{editor.name}</span>
                          {editor.name === chosenEditor && (
                            <span className={`${captionClass} ml-auto shrink-0`}>⌘O</span>
                          )}
                        </button>
                      ))}
                    {onReveal && (
                      <button type="button" role="menuitem" onClick={then(onReveal)} className={rowClass}>
                        <RevealInFileManagerIcon size={14} aria-hidden="true" className="text-ink-3 shrink-0" />
                        <span className={rowValueClass}>Finder</span>
                      </button>
                    )}
                  </div>
                )}
              </>
            )}
            {onLink && (
              <button type="button" onClick={then(onLink)} className={`${rowClass} mt-1`}>
                <LinkIcon size={14} aria-hidden="true" className="text-ink-3 shrink-0" />
                <span className={rowValueClass}>Link to…</span>
              </button>
            )}
            {onCopyPath && (
              <button type="button" onClick={then(onCopyPath)} className={onLink ? rowClass : `${rowClass} mt-1`}>
                <Square2StackIcon size={14} aria-hidden="true" className="text-ink-3 shrink-0" />
                <span className={rowValueClass}>Copy path</span>
              </button>
            )}
          </PopoverContent>
          )}
        </Popover>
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
              {showLinkInMenu && onLink && (
                <DropdownMenuItem onClick={() => onLink()} className={menuActionClass}>
                  <LinkIcon size={14} aria-hidden="true" className="text-ink-3" />
                  <span>Link to…</span>
                </DropdownMenuItem>
              )}
              {showReviewInMenu && (
                <DropdownMenuItem onClick={() => onReview(findings.issues[0])} className={menuActionClass}>
                  <span className="w-3.5 grid place-items-center">
                    <i
                      aria-hidden="true"
                      className={`w-2 h-2 rounded-pill not-italic ${severityDot(findings.severity)}`}
                    />
                  </span>
                  <span>Needs review · {findings.count}</span>
                </DropdownMenuItem>
              )}
              {(showLinkInMenu || showReviewInMenu) && <DropdownMenuSeparator />}
              {onCopyPath && (
                <DropdownMenuItem onClick={() => onCopyPath()} className={menuActionClass}>
                  <Square2StackIcon size={14} aria-hidden="true" className="text-ink-3" />
                  <span>Copy path</span>
                </DropdownMenuItem>
              )}
              {onReveal && (
                <DropdownMenuItem onClick={() => onReveal()} className={menuActionClass}>
                  <RevealInFileManagerIcon size={14} aria-hidden="true" className="text-ink-3" />
                  <span>Reveal in Finder</span>
                </DropdownMenuItem>
              )}
              {onOpenInEditor && (
                <DropdownMenuItem
                  onClick={() => {
                    if (optionHeld && onPickEditor) onPickEditor();
                    else onOpenInEditor();
                  }}
                  className={menuActionClass}
                >
                  <PencilSquareIcon size={14} aria-hidden="true" className="text-ink-3" />
                  {/* An ellipsis where a pick still has to be made, per the menu convention. */}
                  <span>
                    {(optionHeld && onPickEditor) || !chosenEditor ? "Open with…" : `Open with ${chosenEditor}`}
                  </span>
                </DropdownMenuItem>
              )}
            </>
          )}
        </OverflowMenu>
      )}
    </div>
  );
}

/** Bottom padding that lets a scroller's last row clear the floating Ask bar, which takes no layout space.
 *  `--ask-clearance` (index.css) is the idle pill's extent plus a gap; a pane under the bar ends its scroll content with this. */
export const ASK_CLEARANCE_CLASS = "pb-[var(--ask-clearance)]";

/** `--ask-clearance` in rem, mirrored for geometry that cannot read CSS (the link map's fit); ask_clearance.test.tsx pins it to index.css. */
export const ASK_CLEARANCE_REM = 6;
/** The same extent in px at the root's 16px. */
export const ASK_CLEARANCE_PX = ASK_CLEARANCE_REM * 16;

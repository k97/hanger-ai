/**
 * The inspector's type roles (audit 2026-08-27, docs/v7-todo-content-typography).
 * Body is 13; secondary is 12 and always --ink-3; mono is 12 for values
 * and 11 only for badges. Labels recede, values are what the user came
 * for. Hoisted strings, selected by ternary at call sites — never clsx.
 */
export const sectionHeadClass = "text-base-app font-medium text-ink-1";
/** Sidebar group labels: body size, sentence case, receding — Codex's "Projects". */
export const groupLabelClass = "text-base-app text-ink-3";
export const rowLabelClass = "text-base-app text-ink-3 leading-body";
/** font-sans is load-bearing: ListCardRow's value slot is mono, and a sans
 *  figure placed in it inherits the family unless it states its own
 *  (the Context card's "≈ 67 tokens" shipped mono this way, 2026-08-27). */
export const rowValueClass = "font-sans text-base-app text-ink-1 leading-body";
export const rowMonoClass = "font-mono text-small text-ink-1 tabular";
export const captionClass = "font-sans text-small text-ink-3 leading-caption";
/** A quiet line of prose between blocks: the caption's size and leading one
 *  ink up, because it is a sentence to read, not a label that recedes. The
 *  overview card's applies line, ruled at ink-2 by item 4 of
 *  docs/plans/2026-11-28-card-layout-round.md. */
export const quietLineClass = "font-sans text-small text-ink-2 leading-caption";
/** A row's prose — a tool's description under its mono name: body size and
 *  leading, one ink down from the name it explains. A description is what
 *  the model reads, so it is prose, not a caption (Karthik, 2026-08-29). */
export const rowProseClass = "font-sans text-base-app text-ink-2 leading-body";
/** A path or key in a *label* position -- grey, one step down, no
 *  `tabular` (a path is not a figure). Distinct from `rowMonoClass`,
 *  which is for values the user reads as numbers. */
export const monoLabelClass = "font-mono text-small text-ink-3";
/** The words on a filter chip that names what the list shows (Global's
 *  "Unused in 30 days"): the secondary size, at ink-1, because it is the
 *  list's state, not a label that recedes. */
export const chipLabelClass = "font-sans text-small text-ink-1";

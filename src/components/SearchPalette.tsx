import { Command } from "cmdk";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { MagnifyingGlassIcon } from "./icons";
import { groupLabelClass, captionClass } from "./typeRoles";
import { REVIEW_WAITING_ACTION } from "../utils/proposalCopy";
import { noMatchesLine } from "../utils/agentCopy";

export type SearchKind = "skill" | "rule" | "subagent" | "server" | "mcp_tool";

/** Mirrors `search::SearchHit` (src-tauri/src/search.rs). */
export interface SearchHit {
  kind: SearchKind;
  /** What to select by: the asset path, or the registration key for a
   *  server and for each of its tools. */
  id: string;
  path: string;
  name: string;
  /** The server a tool belongs to; null for every other kind. */
  server: string | null;
  /** "global" or the project root. */
  place: string;
  /** Matched runs sit between U+E000 and U+E001. */
  snippet: string;
  rank: number;
}

/** Something the palette can do rather than open: today, switch an MCP
 *  server off or on for one engine. App builds them; the palette lists them
 *  under "Switch", after the asset groups, and runs `onRun` when one is
 *  picked. An action is never the row Enter picks by default: a switch
 *  writes the user's real config. */
export interface PaletteAction {
  id: string;
  label: string;
  /** A short second word on the right of the row, as a hit's place is. */
  detail?: string;
  /** The query is this action's server name exactly, in any case. When one
   *  is, and the search has returned that MCP server, the server is drawn
   *  first and stays the default, and the Switch group follows it, one ↓
   *  away, ahead of the asset groups (D7 of
   *  docs/plans/2026-11-25-ia-engines-into-global.md, amended by F2). */
  exact?: boolean;
  /** The query is this action's title exactly, ignoring case and outer
   *  whitespace. Its group is then drawn first and it is the row Enter
   *  runs, ahead of every search hit. Set by the palette, not by callers. */
  lead?: boolean;
  /** The heading it is listed under; "Switch" when absent. */
  group?: string;
  onRun: () => void;
}

export interface SearchResponse {
  hits: SearchHit[];
  total: number;
}

const MARK_OPEN = "";
const MARK_CLOSE = "";

/** cmdk's value for a row. Hit values start with their kind, so none can
 *  collide with an action's or with NO_ROW. */
const hitValue = (hit: SearchHit) => `${hit.kind}:${hit.id}:${hit.name}`;
const actionValue = (action: PaletteAction) => `action:${action.id}`;
/** A highlight that names no row, so none is highlighted. */
const NO_ROW = "none:";

/** One row of the list, a hit or an action. */
const rowClass =
  "h-[46px] px-3 rounded-pill flex flex-col justify-center gap-0.5 cursor-pointer hover:bg-plane data-[selected=true]:bg-tint transition-colors duration-nav ease-spring";

/** Fixed group order (Karthik's ruling, 2026-08-28, superseding "glyph rows,
 *  no headings"): a heading does the grouping's job now, so the glyph is
 *  gone. Rows stay in the backend's rank order within their group; a kind
 *  with no hits renders nothing. */
const GROUP_ORDER: { kind: SearchKind; heading: string }[] = [
  { kind: "skill", heading: "Skills" },
  { kind: "server", heading: "MCP servers" },
  { kind: "mcp_tool", heading: "Tools" },
  { kind: "rule", heading: "Rules" },
  { kind: "subagent", heading: "Subagents" },
];

/** The snippet's private-use markers become <mark>; nothing else is parsed. */
export function renderSnippet(snippet: string): ReactNode {
  return snippet.split(MARK_OPEN).flatMap((chunk, i) => {
    if (i === 0) return [chunk];
    const end = chunk.indexOf(MARK_CLOSE);
    if (end === -1) return [chunk];
    return [
      <mark key={i} className="text-ink-1 font-medium">
        {chunk.slice(0, end)}
      </mark>,
      // MARK_CLOSE is one UTF-16 code unit, so this offsets past it exactly.
      chunk.slice(end + 1),
    ];
  });
}

export function placeLabel(place: string): string {
  if (place === "global") return "Global";
  return place.split("/").filter(Boolean).pop() ?? place;
}

interface SearchPaletteProps {
  open: boolean;
  /** The last completed scan; null before the first. The index reflects a
   *  completed scan, so before one there is nothing honest to answer. */
  scannedAt: Date | null;
  onClose: () => void;
  onPick: (hit: SearchHit) => void;
  /** The actions for a query, asked again on every change with the trimmed
   *  query. Not asked before the first scan: the engines they come from are
   *  listed by it. */
  actionsFor?: (query: string) => PaletteAction[];
  /** Actions that need no scan, asked on every change from the first open:
   *  Recent changes and Presets, which read Hanger's own files. Listed after
   *  `actionsFor`'s. */
  scanFreeActionsFor?: (query: string) => PaletteAction[];
  /** An action for the top-ranked hit ("Ask about {name}"); none when there
   *  are no hits, or when the callback returns null. */
  hitActionFor?: (hit: SearchHit) => PaletteAction | null;
  /** Waiting proposals: the backend's `count`, and what Review does. While
   *  `count` is above 0 the Switch group ends with "Review waiting changes",
   *  for an empty query or one its words hold (Gate N). */
  reviewWaiting?: { count: number; onRun: () => void };
}

const DEBOUNCE_MS = 80;

export interface SearchPalettePanelProps {
  query: string;
  onQueryChange: (q: string) => void;
  /** null: nothing asked yet; []: asked, nothing found. */
  hits: SearchHit[] | null;
  /** False before the first scan completes: the pending line shows and nothing is queried. */
  hasScanned: boolean;
  onPick: (hit: SearchHit) => void;
  /** Listed under "Switch" after the asset groups, or right after the
   *  matching server when one is `exact` and that server is among the hits.
   *  While any are listed, neither the hint nor "Nothing matches" shows: the
   *  list is not empty. */
  actions?: PaletteAction[];
  /** The panel's accessible name and the input's. The app passes the real ones;
   *  the Design system page passes sample names so a reader never hears a control that does nothing. */
  dialogLabel: string;
  inputLabel: string;
  autoFocus?: boolean;
}

/**
 * The palette's dialog panel: the `Command` root, the input row and the
 * ranked list, with its three copy states. No `invoke`, no timers, no
 * window listeners — those stay with `SearchPalette`, which owns the wash
 * and the debounced fetch. Kept presentational so the Design system page
 * can render it from fixtures.
 */
export function SearchPalettePanel({
  query,
  onQueryChange,
  hits,
  hasScanned,
  onPick,
  actions,
  dialogLabel,
  inputLabel,
  autoFocus,
}: SearchPalettePanelProps) {
  const q = query.trim();
  // What to act on is the caller's call: the palette asks for switches only
  // after the first scan, and for scan-free actions from the start.
  const shownActions = actions ?? [];
  const hasActions = shownActions.length > 0;
  // On an exact name, the server the search returned under that name leads,
  // and Switch follows it. Both are drawn there, so the arrow keys, which
  // walk the items in DOM order, follow.
  const lowerQ = q.toLowerCase();
  const leadHit = shownActions.some((action) => action.exact)
    ? (hits ?? []).find((hit) => hit.kind === "server" && hit.name.toLowerCase() === lowerQ) ?? null
    : null;
  const leadAction = leadHit ? undefined : shownActions.find((action) => action.lead);
  const actionsLead = leadHit !== null || leadAction !== undefined;
  const leadHeading = leadAction ? leadAction.group ?? "Switch" : undefined;
  const answeredEmpty = hits !== null && hits.length === 0;
  const groups = GROUP_ORDER.map(({ kind, heading }) => ({
    kind,
    heading,
    rows: (hits ?? []).filter((hit) => hit.kind === kind && hit !== leadHit),
  })).filter((group) => group.rows.length > 0);

  // The highlighted row is controlled, because cmdk on its own highlights
  // the first row it draws, and while the search has not answered that is a
  // switch: Enter would write the user's config. The default is the leading
  // server, else the first asset row, else nothing. A row the user moves to
  // with the arrows or the pointer stays theirs while the query stands.
  const firstHit = leadHit ?? groups[0]?.rows[0] ?? null;
  const drawn = [
    ...(leadHit ? [hitValue(leadHit)] : []),
    ...groups.flatMap((group) => group.rows.map(hitValue)),
    ...shownActions.map(actionValue),
  ];
  const [choice, setChoice] = useState<{ query: string; value: string } | null>(null);
  // Bumped to move the highlight back to "nothing" when cmdk picks a row on
  // its own: the value must change for cmdk to take it again.
  const [vetoes, setVetoes] = useState(0);
  const userMove = useRef(false);
  const selected =
    choice && choice.query === q && drawn.includes(choice.value)
      ? choice.value
      : leadAction
      ? actionValue(leadAction)
      : firstHit
        ? hitValue(firstHit)
        : `${NO_ROW}${vetoes}`;
  const onSelectedChange = (value: string) => {
    if (userMove.current) setChoice({ query: q, value });
    else if (value !== selected) setVetoes((n) => n + 1);
  };
  // cmdk changes the highlight synchronously inside its own key, pointer and
  // click handlers. The root's capture-phase and the panel's bubble-phase
  // handlers bracket them, so a change inside the bracket is the user's and
  // any other is cmdk's own pick.
  const markUserMove = () => {
    userMove.current = true;
  };
  const endUserMove = () => {
    userMove.current = false;
  };

  const hitRow = (hit: SearchHit) => (
    <Command.Item
      key={hitValue(hit)}
      value={hitValue(hit)}
      data-kind={hit.kind}
      onSelect={() => onPick(hit)}
      className={rowClass}
    >
      <div className="flex items-center gap-2 min-w-0">
        <span className="text-base-app text-ink-1 truncate">{hit.name}</span>
        {hit.server && (
          <span className="text-base-app text-ink-3 truncate">
            · <span>{hit.server}</span>
          </span>
        )}
        <span className={`ml-auto pl-4 ${captionClass} tabular shrink-0`}>{placeLabel(hit.place)}</span>
      </div>
      <div className={`${captionClass} truncate`}>{renderSnippet(hit.snippet)}</div>
    </Command.Item>
  );

  const hitGroup = (key: string, heading: string, rows: SearchHit[], first: boolean) => (
    <Command.Group key={key} aria-label={heading}>
      {/* cmdk's own `heading` prop marks the string aria-hidden and
          wires aria-labelledby itself; rendered as our own div
          instead so the app's own tokens apply directly — the
          sidebar's own group-label shape (`Sidebar.tsx`'s `grpClass`). */}
      <div
        className={`flex items-center px-3 pb-[5px] ${groupLabelClass} ${first ? "pt-1" : "pt-[11px]"}`}
        aria-hidden="true"
      >
        {heading}
      </div>
      {rows.map(hitRow)}
    </Command.Group>
  );

  // Actions under their headings, each heading where its first action is.
  const actionGroups = [...new Set(shownActions.map((action) => action.group ?? "Switch"))]
    .sort((a, b) => Number(b === leadHeading) - Number(a === leadHeading))
    .map((heading) => ({
      heading,
      rows: shownActions.filter((action) => (action.group ?? "Switch") === heading),
    }));
  const switchGroup = actionGroups.map(({ heading, rows }, i) => (
    <Command.Group key={`actions:${heading}`} aria-label={heading}>
      <div
        className={`flex items-center px-3 pb-[5px] ${groupLabelClass} ${i === 0 && !actionsLead && groups.length === 0 ? "pt-1" : "pt-[11px]"}`}
        aria-hidden="true"
      >
        {heading}
      </div>
      {rows.map((action) => (
        <Command.Item
          key={actionValue(action)}
          value={actionValue(action)}
          data-kind="action"
          onSelect={() => action.onRun()}
          className={rowClass}
        >
          <div className="flex items-center gap-2 min-w-0">
            <span data-action-label className="text-base-app text-ink-1 truncate">
              {action.label}
            </span>
            {action.detail && (
              <span className={`ml-auto pl-4 ${captionClass} shrink-0`}>{action.detail}</span>
            )}
          </div>
        </Command.Item>
      ))}
    </Command.Group>
  ));

  return (
    <div
      role="dialog"
      aria-label={dialogLabel}
      className="w-[560px] max-w-[calc(100vw-32px)] max-h-[60vh] flex flex-col bg-page border border-line rounded-plane shadow-overlay animate-drop overflow-hidden"
      onKeyDown={endUserMove}
      onPointerMove={endUserMove}
      onClick={endUserMove}
    >
      <Command
        shouldFilter={false}
        label={dialogLabel}
        value={selected}
        onValueChange={onSelectedChange}
        onKeyDownCapture={markUserMove}
        onPointerMoveCapture={markUserMove}
        onClickCapture={markUserMove}
        className="flex flex-col min-h-0"
      >
        <div className="p-3 shrink-0">
          <div className="relative h-[30px]">
            <MagnifyingGlassIcon
              size={12}
              className="absolute left-2.5 top-1/2 -translate-y-1/2 text-ink-3 pointer-events-none"
              aria-hidden="true"
            />
            {/* The panel already frames this field, and it's the only focusable
                control inside it, so it opts out of the global focus ring — via
                the unlayered `[cmdk-input]:focus-visible` rule in index.css, not
                a utility class, because a layered utility cannot outrank an
                unlayered one (CSS Cascade 5). The pill's own focus treatment —
                a `--line-2` border, a page ground — is the affordance instead;
                ink-1 read as harsh (Karthik, 2026-08-29). */}
            <Command.Input
              autoFocus={autoFocus}
              value={query}
              onValueChange={onQueryChange}
              aria-label={inputLabel}
              placeholder="Search skills, rules, subagents and MCP servers, or switch a server"
              className="w-full h-full rounded-pill border border-transparent bg-plane pl-[30px] pr-3.5 text-small text-ink-1 placeholder:text-ink-3 focus:border-line-2 focus:bg-page transition-colors duration-hover ease-spring"
            />
          </div>
        </div>
        <Command.List className="flex-1 min-h-0 overflow-y-auto px-3 pb-3 scroll-thin [&_[cmdk-group-items]]:flex [&_[cmdk-group-items]]:flex-col [&_[cmdk-group-items]]:gap-px">
          {!hasScanned ? (
            <p className={`py-8 px-4 text-center ${captionClass}`}>Results show up here once the first scan finishes.</p>
          ) : hasActions ? null : hits === null ? (
            // Covers an empty query and a rejected search alike: neither has an
            // answer to show, so both get the hint rather than an asserted absence.
            <p className={`py-8 px-4 text-center ${captionClass}`}>Type to search names and what's inside.</p>
          ) : answeredEmpty ? (
            <p className={`py-8 px-4 text-center ${captionClass}`}>{noMatchesLine(q)}</p>
          ) : null}
          {leadHit && hitGroup("lead", "MCP servers", [leadHit], true)}
          {actionsLead && switchGroup}
          {groups.map((group, i) => hitGroup(group.kind, group.heading, group.rows, i === 0 && !actionsLead))}
          {!actionsLead && switchGroup}
        </Command.List>
      </Command>
    </div>
  );
}

/**
 * The search palette, opened by ⌘K. A wash over the app,
 * a top-aligned panel, and a cmdk list the backend has already ranked
 * (`shouldFilter={false}`). Hits come back as one ranked list from the
 * backend and are grouped by kind under headings, in fixed group order,
 * each group keeping the backend's own rank order within it.
 */
export default function SearchPalette({
  open,
  scannedAt,
  onClose,
  onPick,
  actionsFor,
  scanFreeActionsFor,
  hitActionFor,
  reviewWaiting,
}: SearchPaletteProps) {
  const [query, setQuery] = useState("");
  // null: nothing asked yet (or the query is empty); []: asked, nothing found.
  const [hits, setHits] = useState<SearchHit[] | null>(null);
  const seq = useRef(0);

  useEffect(() => {
    if (!open) return;
    setQuery("");
    setHits(null);
  }, [open]);

  useEffect(() => {
    if (!open || scannedAt === null) return;
    const q = query.trim();
    if (q === "") {
      // Bump seq so a response for the just-cleared query can't land under the hint.
      seq.current += 1;
      setHits(null);
      return;
    }
    const mine = ++seq.current;
    const timer = setTimeout(() => {
      invoke<SearchResponse>("search_assets", { query: q, limit: 50 })
        .then((res) => {
          if (seq.current === mine) setHits(res.hits);
        })
        .catch(() => {
          // A rejected search is not a "nothing found" answer: back to null
          // so the hint shows instead of asserting an empty result.
          if (seq.current === mine) setHits(null);
        });
    }, DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [open, query, scannedAt]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      onClose();
    };
    // Capture phase, and marked handled: an Esc this closes is not also
    // the overview popover's or App's, whichever listener was added first
    // (Task 6 of docs/plans/2026-11-26-overview-card.md, Review Focus 4).
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [open, onClose]);

  if (!open) return null;

  // Asked on every render, so a new query and the replies the actions are
  // built from both show at once.
  const q = query.trim();
  const review: PaletteAction[] =
    reviewWaiting && reviewWaiting.count > 0 && REVIEW_WAITING_ACTION.toLowerCase().includes(q.toLowerCase())
      ? [{ id: "review-waiting", label: REVIEW_WAITING_ACTION, onRun: reviewWaiting.onRun }]
      : [];
  const scanFreeRaw = scanFreeActionsFor ? scanFreeActionsFor(q) : [];
  const hitAction = scannedAt !== null && hitActionFor && hits?.[0] ? hitActionFor(hits[0]) : null;
  const switches = scannedAt !== null && actionsFor ? actionsFor(q) : [];
  const nothingElse = switches.length === 0 && (scannedAt === null || review.length === 0) && !hitAction;
  // One scan-free row and nothing else, once the search has answered empty, is the row Enter runs, as an exact title is.
  const lone = q !== "" && nothingElse && scanFreeRaw.length === 1 && hits !== null && hits.length === 0;
  const scanFree = scanFreeRaw.map((action) =>
    q !== "" && (lone || action.label.trim().toLowerCase() === q.toLowerCase()) ? { ...action, lead: true } : action,
  );
  const actions = [
    ...switches,
    ...(scannedAt !== null ? review : []),
    ...(hitAction ? [hitAction] : []),
    ...scanFree,
  ];

  return (
    <div
      data-testid="search-wash"
      className="fixed inset-0 z-[100] flex justify-center items-start pt-[12vh] bg-scrim animate-fade-in font-sans"
      onPointerDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <SearchPalettePanel
        query={query}
        onQueryChange={setQuery}
        hits={hits}
        hasScanned={scannedAt !== null}
        onPick={onPick}
        actions={actions}
        dialogLabel="Search"
        inputLabel="Search assets"
        autoFocus
      />
    </div>
  );
}

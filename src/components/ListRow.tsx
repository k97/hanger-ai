import { useContext, useEffect, useRef, type KeyboardEvent, type ReactNode } from "react";
import EngineReachTiles, { type EngineReachInfo, type TileSwitch } from "./EngineReachTiles";
import { CpuChipIcon, ExclamationCircleIcon } from "./icons";
import { KIND_ICON } from "./InspectorCap";
import { SelectionOriginContext } from "./selectionOrigin";

/** `problem`: an MCP config file Hanger could not read or parse, which is
 *  no asset (Appendix A.3/A.4; Task 3 of docs/plans/2026-11-26-global-list.md).
 *  `agent`: a row of Global's Agents group, reachable only from a saved
 *  `global:Agents` preference (known-debt.md), moved off the retired
 *  AssetRow in Task 4. */
export type ListRowKind = "skill" | "rule" | "subagent" | "server" | "agent" | "problem";

const ICON_FOR = {
  skill: KIND_ICON.Skills,
  rule: KIND_ICON.Rules,
  subagent: KIND_ICON.Subagents,
  server: KIND_ICON.Tools,
  agent: CpuChipIcon,
  problem: ExclamationCircleIcon,
} as const;

/** A server's transport, or the folder of a skill whose name another global
 *  skill shares, beside its engine marks. A transport is capped at 160px and
 *  cut with an ellipsis, so a long URL's domain gives way before the name does
 *  (the card row's F4 rule, 2026-11-25, kept). A folder is what tells two rows
 *  apart and is cut at its end, so it widens to 240px first: three of this
 *  machine's ran 159 to 179px (2026-12-07). */
const chipClass = "truncate text-micro font-mono bg-plane border border-line px-2 py-px rounded-pill text-ink-2";

const toneClass = {
  danger: "text-state-danger font-medium",
  warning: "text-state-warning font-medium",
} as const;

export interface ListRowProps {
  kind: ListRowKind;
  name: string;
  /** A server's transport, or the folder that tells a same-name skill apart. */
  chip?: string;
  /** The chip's hover text: a same-name skill's whole folder. Given, the
   *  chip is a folder and widens to 240px before it cuts. */
  chipTitle?: string;
  /** Line 2, left: a description or a status sentence. Absent draws nothing. */
  detail?: string;
  /** Line 2, right: where else the asset is, or a server's figure. */
  figure?: string;
  figureTone?: "danger" | "warning";
  /** Line 2, after the figure, right-aligned: a row action (a repository's
   *  "Turn off here"). Its controls stop their own clicks from selecting. */
  action?: ReactNode;
  /** The engine marks, line 1 right. `null`: the backend gave no verdict. */
  reach: EngineReachInfo[] | null;
  /** Given on MCP servers rows only: each tile's switch (EngineReachTiles). */
  switchFor?: (r: EngineReachInfo) => TileSwitch | null;
  /** The engine Global is seen by, whose tile leads. */
  leadEngine?: string | null;
  /** A file that will not parse: the name recedes, as the table's did. */
  muted?: boolean;
  selected?: boolean;
  /** Absent: the row stands for nothing to open (a config problem), so it
   *  is no stop in the tab order and takes no hover. */
  onSelect?: () => void;
  /** The caller's test id, where a group's rows keep their own
   *  (`not-loaded-row`, `mcp-config-problem-row`). */
  testId?: string;
}

/**
 * One row of Global's list (Task 1 of docs/plans/2026-11-26-global-list.md)
 * and of a repository's (Task 4),
 * after T3 Code's two-line PullRequestListRow and its sidebar rows: the kind's
 * icon, then line 1, the name (13px medium, round 18 q3) and on the right the
 * transport chip and the engine marks; line 2, muted, the detail and on the
 * right one figure. No column headers name any of it.
 *
 * The name truncates; the right slot and the figure never wrap or shrink
 * (Review Focus 1). Hover is `plane`; selected is a quiet `tint` fill in the
 * row's own radius, with no ring or border (Karthik, 2026-12-02: the T3 ring
 * was "harsh"; the fill is what macOS draws behind a selected source-list
 * row). `tint` is the token for selection on the page, which the list lane
 * sits on. Over it `ink-3` falls to 4.15:1 in dark, so a selected row's
 * secondary text is `ink-2`. A selected row takes no hover fill. Focus shows
 * through the global `:focus-visible` ring, and Enter selects (Review Focus 4).
 */
export default function ListRow({
  kind,
  name,
  chip,
  chipTitle,
  detail,
  figure,
  figureTone,
  action,
  reach,
  switchFor,
  leadEngine,
  muted = false,
  selected = false,
  onSelect,
  testId = "list-row",
}: ListRowProps) {
  const rootRef = useRef<HTMLDivElement>(null);
  const origin = useContext(SelectionOriginContext);

  // A selection made elsewhere (the search palette, a restored selection)
  // brings its row into view: `nearest` never scrolls a row already on
  // screen, and a palette pick centres it (Karthik's ruling, 2026-08-29).
  useEffect(() => {
    const row = rootRef.current;
    if (selected && typeof row?.scrollIntoView === "function") {
      // Vertical only: scrollIntoView scrolls every ancestor, and with the
      // inspector open main is narrower than its floor and scrolls sideways,
      // so the nearest-edge scroll slid the list's left inset off screen.
      const x: [HTMLElement, number][] = [];
      for (let p = row.parentElement; p; p = p.parentElement) x.push([p, p.scrollLeft]);
      row.scrollIntoView({ block: origin === "search" ? "center" : "nearest" });
      for (const [p, left] of x) p.scrollLeft = left;
    }
  }, [selected]);

  // Only the row's own key: Enter on a tile switch inside it is the tile's.
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Enter" && e.target === e.currentTarget && onSelect) {
      e.preventDefault();
      onSelect();
    }
  };

  const Icon = ICON_FOR[kind];
  const quiet = selected ? "text-ink-2" : "text-ink-3";

  return (
    <div
      ref={rootRef}
      data-testid={testId}
      data-kind={kind}
      data-selected={selected ? "true" : "false"}
      tabIndex={onSelect ? 0 : undefined}
      onClick={onSelect}
      onKeyDown={onSelect ? onKeyDown : undefined}
      className={`flex items-start gap-2.5 px-2.5 py-[7px] rounded-[6px] font-sans transition-colors duration-hover ease-spring ${
        selected ? "bg-tint" : onSelect ? "cursor-pointer hover:bg-plane" : ""
      }`}
    >
      <span className="flex items-center h-[22px] shrink-0 text-ink-3">
        <Icon size={16} aria-hidden="true" />
      </span>
      <div className="flex-1 min-w-0">
        <div className="flex items-center gap-2 h-[22px] min-w-0">
          <span
            data-testid="list-row-name"
            className={`flex-1 min-w-0 truncate text-base-app font-medium ${muted ? quiet : "text-ink-1"}`}
          >
            {name}
          </span>
          <span data-testid="list-row-trail" className="flex items-center gap-2 shrink-0 whitespace-nowrap">
            {chip && (
              <span data-testid="list-row-chip" title={chipTitle} className={`${chipTitle ? "max-w-60" : "max-w-40"} ${chipClass}`}>
                {chip}
              </span>
            )}
            {reach && <EngineReachTiles reach={reach} switchFor={switchFor} leadEngine={leadEngine} />}
          </span>
        </div>
        {(detail || figure || action) && (
          <div className="flex items-center gap-1.5 mt-px min-w-0">
            {detail && (
              <span data-testid="list-row-detail" className={`min-w-0 truncate text-small ${quiet}`}>
                {detail}
              </span>
            )}
            {figure && (
              <span
                data-testid="list-row-figure"
                className={`ml-auto shrink-0 whitespace-nowrap tabular text-small ${figureTone ? toneClass[figureTone] : quiet}`}
              >
                {figure}
              </span>
            )}
            {action && (
              <span
                data-testid="list-row-action"
                className={`${figure ? "" : "ml-auto "}shrink-0 flex items-center gap-1.5 whitespace-nowrap`}
              >
                {action}
              </span>
            )}
          </div>
        )}
      </div>
    </div>
  );
}

import { Fragment, useId, useRef, useState, type ReactNode } from "react";
import GelMeter from "./GelMeter";
import BrandIcon from "./BrandIcon";
import FindingPopover from "./FindingPopover";
import { LinkStateLegend, type StripReview } from "./SummaryStrip";
import { useScanStampText } from "./ScanStamp";
import { AdjustmentsHorizontalIcon, ChevronDownIcon, ChevronRightIcon, ExclamationTriangleIcon, RotateCcwIcon, Square2StackIcon } from "./icons";
import { captionClass, monoLabelClass, quietLineClass } from "./typeRoles";
import { miniBtnClass } from "./miniButton";
import type { EngineContext } from "../types/engineContext";
import type { EngineStatus } from "../types/engineStatus";
import type { SkillBudget } from "../types/skillBudget";
import type { StateCounts, StateFilter } from "../utils/linkStateCounts";
import { appliesLine, appliesTitle, engineBandFigures, engineStripHeadline, headlineBudget, headlineNote, measuredBudget, NO_TOKEN_FIGURE, NOT_MEASURED_FIGURE } from "../utils/switchCopy";
import {
  ALL_ENGINES,
  COPY_COMMAND,
  ENGINES_CAPTION,
  ENGINES_HEAD,
  ENGINE_COUNTS_HEAD,
  NOT_FOUND_TOOLTIP,
  OPEN_IN_EDITOR,
  REFRESH,
  REFRESHING,
  SETTINGS_MISSING,
  SETTINGS_UNREADABLE,
  STATUS_SETTINGS,
  STATUS_SIGN_IN,
  STATUS_VERSION,
  STORE_HEAD,
  UPDATE_MARK,
  changedTooltip,
  checkedTooltip,
  engineRowValue,
  notReportedTooltip,
  refreshTooltip,
  signInLine,
  statusLine,
  updateNoCommand,
  updateState,
  versionValue,
  rankEngines,
  showsUpdate,
  skillsFigure,
  SKILLS_FIGURE_TITLE,
  noTokenFigureTitle,
  SKILLS_OVER_CAP_NOTE,
  storeAssetsLabel,
} from "../utils/overviewCopy";
import type { RepoUsage } from "../types/usage";
import {
  USAGE_CALLED_HERE,
  USAGE_CALLED_HERE_NOTE,
  USAGE_NESTED_NOTE,
  usageAlsoLoads,
  usageCallsHere,
  usageHeldOnlySince,
  usageNothingHeld,
  usageNotReadNow,
  usageReviewUnused,
  usageSince,
} from "../utils/usageCopy";

/** One kind's share of an engine's budget: a button that opens that kind's
 *  tab. Every string arrives formatted from the caller (`switchCopy`). A
 *  segment with a figure or a caption is drawn whole; one with neither joins
 *  the quiet line, by its label (Q1 of
 *  docs/plans/2026-11-25-decisions-round-2.md). */
export interface StripSegment {
  key: string;
  /** The kind, by its tab's label. */
  label: string;
  /** "≈ 12,400", or "Not measured". */
  value: string;
  /** `false` for "Not measured", which recedes to --ink-3. */
  measured: boolean;
  /** The MCP segment's "M of K servers measured · J off". */
  caption?: string;
  /** Its tab is the one open. */
  pressed: boolean;
  onSelect: () => void;
}

/** The chosen engine's section of the card: Global seen by one engine
 *  (docs/plans/2026-11-25-ia-global-by-engine.md), its budget by kind and
 *  Measure all. Named for the strip's engine mode, which drew it until Task 7
 *  of docs/plans/2026-11-26-overview-card.md moved it here. */
export interface EngineStripFigures {
  segments: StripSegment[];
  measuring: boolean;
  /** Absent for an engine with nothing Hanger can measure (every server
   *  runs on the vendor's, `runsOnVendorServersOnly`), when no Measure all
   *  is drawn. */
  onMeasure?: () => void;
  /** Measure all's tooltip and description (`MEASURE_ALL_CAPTION`). */
  measureCaption: string;
}

/** One engine's asset count on a repository's card. The card formats the
 *  figure; the backend owns it. */
export interface EngineCountRow {
  key: string;
  engineKey: string;
  engineName: string;
  value: number;
}

export interface OverviewCardProps {
  /** App's `engineContexts`, in `get_engine_contexts`' order: the card ranks. */
  engines: EngineContext[];
  /** `null` is All engines. */
  selectedEngineId: string | null;
  /** Absent on a repository's card, which has no engine to pick. */
  onSelectEngine?: (id: string | null) => void;
  /** The old summary's backend-owned total. */
  storeTotal: number;
  /** The store section's head; `STORE_HEAD` by default. A repository passes
   *  its folder's name. */
  storeHead?: string;
  /** Replaces `storeAssetsLabel(storeTotal)` as that section's caption
   *  (a tab's own noun, "48 skills"). `pending` still wins. */
  storeCaption?: string;
  /** Given, the first section lists these rows (none a button, no All
   *  engines row) and `engines` is ignored. Empty draws no section. */
  engineCounts?: EngineCountRow[];
  /** Its own bordered section between the store and the actions. */
  notice?: ReactNode;
  /** The preset menu (`PresetMenu`), right-aligned in the chosen engine's
   *  section footer (the card-layout round's item 6, Gate L2 of
   *  docs/plans/2026-11-28-slice4-recent-profiles-plan.md). Global passes
   *  it; a repository's card does not. */
  presetMenu?: ReactNode;
  /** True before the answer is in: no asset figure is printed anywhere. */
  pending?: boolean;
  /** The link-state meter and legend, drawn with All engines picked. */
  linkLegend: { counts: StateCounts; active: StateFilter; onFilter: (s: StateFilter) => void };
  /** The chosen engine's kinds and Measure all, as the strip's engine mode
   *  takes them; `null` with All engines. */
  engineFigures: EngineStripFigures | null;
  /** `get_skill_budgets`; one engine has an entry today. */
  skillBudgets?: SkillBudget[];
  review: StripReview | null;
  /** The row that opens "Unused in 30 days". Global passes it only with a ready reply that names something; a
   *  repository's card never does. */
  unused?: { total: number; onOpen(): void };
  /** A repository's own assets and the calls made in it (`get_repo_usage`, docs/ipc.md entry 80), drawn after By
   *  engine. Absent, or a `null` reply, draws no section. */
  calledHere?: RepoUsage | null;
  /** `scannedAt` in epoch ms, `null` before the first scan. */
  scan: { scannedAt: number | null; scanning: boolean; onRescan: () => void };
  /** `get_engine_status`' engines; `null` before the first answer, which
   *  draws no Status (pending is not a finding). Absent on a repository. */
  statuses?: EngineStatus[] | null;
  /** The reply's `checks_on`. */
  checksOn?: boolean;
  onRefreshStatus?: () => void;
  statusRefreshing?: boolean;
  /** A settings file's path, to open in the chosen editor. */
  onOpenSettings?: (path: string) => void;
}

/* T3 Code's card, in Hanger's tokens (Task 2 of
   docs/plans/2026-11-26-global-list.md; ThreadDetailsSection.tsx,
   threadDetailsPanelStyles.ts, ThreadDetailsUsage.tsx), matched against
   approved-HI.png. Rows are 32px with the 8px control radius; a kind's row
   is T3's 24px meter row, its bar GelMeter's line tone. The value cell is
   fixed and never wraps; the name truncates. */
const ROW =
  "w-full h-8 items-center gap-2.5 px-2.5 rounded-control text-left text-base-app cursor-pointer transition-colors duration-hover ease-spring";
const ENGINE_GRID = "grid grid-cols-[14px_minmax(0,1fr)_auto]";
const KIND_ROW =
  "w-full h-6 grid grid-cols-[88px_minmax(48px,1fr)_88px] items-center gap-2 px-2.5 rounded-control text-left text-small cursor-pointer transition-colors duration-hover ease-spring";
const STATUS_ROW =
  "w-full h-6 flex items-center gap-1.5 px-2.5 rounded-control text-left text-small cursor-pointer transition-colors duration-hover ease-spring hover:bg-plane-2";
const VALUE = "text-right text-small tabular whitespace-nowrap";
const ACTION_ROW =
  "w-full h-8 flex items-center gap-2.5 px-2.5 rounded-control text-left text-base-app text-ink-1 cursor-pointer transition-[background-color,transform] duration-hover ease-spring hover:bg-plane-2 active:scale-[0.97] disabled:cursor-default disabled:opacity-50";
/** T3's section: 8px in, the --line border between sections. */
const SECTION = "px-2 pt-2 pb-2.5";

/** An engine row's first grid cell. BrandIcon draws nothing for any-agent,
 *  and a missing cell would shift the name into the 14px mark column ("A.."),
 *  so the cell is drawn whether or not a mark is. */
function MarkCell({ engineKey, engineName }: { engineKey: string; engineName: string }) {
  return (
    <span className="flex">
      <BrandIcon engineKey={engineKey} engineName={engineName} size={14} />
    </span>
  );
}

/** A section's head, as T3 heads one: 11px, medium, muted, 32px tall, its
 *  caption at the right. */
function SectionHead({ id, name, caption }: { id: string; name: string; caption?: string }) {
  return (
    <div data-section-head className="flex items-center gap-2 min-h-8 px-2.5 text-micro font-medium text-ink-3">
      <span id={id} className="truncate">
        {name}
      </span>
      {caption && <span className="ml-auto min-w-0 truncate font-normal">{caption}</span>}
    </div>
  );
}

/** A kind's bar, GelMeter's line tone. Phase 1 measures MCP alone, so the
 *  one measured kind is the engine's whole figure and fills its track; the
 *  others are the bare track. Hidden from assistive tech: the row it sits
 *  in already reads the value it draws. */
function KindBar({ label, value }: { label: string; value: number | null }) {
  return (
    <span aria-hidden="true" className="min-w-0">
      <GelMeter tone="line" label={label} max={value ?? undefined} segments={value === null ? [] : [{ key: label, value }]} />
    </span>
  );
}

/**
 * The overview card (docs/plans/2026-11-26-overview-card.md, Task 3): every
 * engine ranked by its tokens every session, then the chosen engine by kind
 * or, with All engines, the store's link state, then Needs review, the
 * unused row and Rescan. Purely presentational — it calls nothing. Global's
 * one summary since Task 7: ProfilePane docks it at the list's top right
 * when there is room, or draws it into `OverviewPopover` from the window
 * bar. It draws its own frame, T3's: 280px, the plane radius, frosted (the
 * page token at 86% over a backdrop blur) with a --line border. The popover adds the overlay
 * elevation; docked, it has none.
 */
export default function OverviewCard({
  engines,
  selectedEngineId,
  onSelectEngine,
  storeTotal,
  storeHead = STORE_HEAD,
  storeCaption,
  engineCounts,
  notice,
  presetMenu,
  pending = false,
  linkLegend,
  engineFigures,
  skillBudgets,
  review,
  unused,
  calledHere,
  scan,
  statuses = null,
  checksOn = true,
  onRefreshStatus,
  statusRefreshing = false,
  onOpenSettings,
}: OverviewCardProps) {
  const cardRef = useRef<HTMLDivElement>(null);
  const reviewRef = useRef<HTMLSpanElement>(null);
  const [reviewOpen, setReviewOpen] = useState(false);
  const enginesHeadId = useId();
  const secondHeadId = useId();
  const calledHereHeadId = useId();
  const measureCaptionId = useId();
  const stampText = useScanStampText(scan.scannedAt === null ? null : new Date(scan.scannedAt));

  const ranked = rankEngines(engines);
  const hasEngines = engineCounts ? engineCounts.length > 0 : ranked.length > 0;
  const chosen = selectedEngineId === null ? null : engines.find((e) => e.engine_id === selectedEngineId) ?? null;
  const showEngine = chosen !== null && engineFigures !== null;

  const rowTone = (selected: boolean) => (selected ? "bg-tint" : "hover:bg-plane-2");

  return (
    <div
      ref={cardRef}
      data-testid="overview-card"
      className="w-[280px] flex flex-col font-flex rounded-plane border border-line bg-page/86 backdrop-blur-frost"
    >
      {/* Engines. Before the first scan has listed any, the section is not
          drawn at all: a head over nothing would read as "no engines"
          (Review Focus 1). */}
      {engineCounts && hasEngines && (
        <section aria-labelledby={enginesHeadId} className={SECTION}>
          <SectionHead id={enginesHeadId} name={ENGINE_COUNTS_HEAD} />
          <div role="group" aria-labelledby={enginesHeadId}>
            {engineCounts.map((row) => (
              <div key={row.key} data-engine-name={row.engineName} className={`${ROW} ${ENGINE_GRID}`}>
                <MarkCell engineKey={row.engineKey} engineName={row.engineName} />
                <span data-cell="name" className="truncate text-ink-1">
                  {row.engineName}
                </span>
                <span data-cell="value" className={`${VALUE} text-ink-2`}>
                  {pending ? "" : storeAssetsLabel(row.value)}
                </span>
              </div>
            ))}
          </div>
        </section>
      )}
      {!engineCounts && hasEngines && (
        <section aria-labelledby={enginesHeadId} className={SECTION}>
          <SectionHead id={enginesHeadId} name={ENGINES_HEAD} caption={ENGINES_CAPTION} />
          <div role="group" aria-labelledby={enginesHeadId}>
            <button
              type="button"
              data-engine-name={ALL_ENGINES}
              aria-current={selectedEngineId === null ? "true" : undefined}
              onClick={() => onSelectEngine?.(null)}
              className={`${ROW} ${ENGINE_GRID} ${rowTone(selectedEngineId === null)}`}
            >
              <span />
              <span data-cell="name" className={`truncate text-ink-1 ${selectedEngineId === null ? "font-medium" : ""}`}>
                {ALL_ENGINES}
              </span>
              <span data-cell="value" className={`${VALUE} text-ink-2`}>
                {pending ? "" : storeAssetsLabel(storeTotal)}
              </span>
            </button>
            {ranked.map((ctx) => {
              const selected = ctx.engine_id === selectedEngineId;
              const value = engineRowValue(ctx);
              const measured = headlineBudget(ctx) !== null;
              const hasUpdate = statuses?.some((st) => st.engine_id === ctx.engine_id && showsUpdate(st, checksOn)) ?? false;
              return (
                <button
                  key={ctx.engine_id}
                  type="button"
                  data-engine-name={ctx.engine_name}
                  aria-current={selected ? "true" : undefined}
                  onClick={() => onSelectEngine?.(ctx.engine_id)}
                  className={`${ROW} ${ENGINE_GRID} ${rowTone(selected)}`}
                >
                  <MarkCell engineKey={ctx.engine_id} engineName={ctx.engine_name} />
                  <span className="flex min-w-0 items-center gap-1.5">
                    <span data-cell="name" className={`truncate text-ink-1 ${selected ? "font-medium" : ""}`}>
                      {ctx.engine_name}
                    </span>
                    {hasUpdate && <UpdateMark />}
                  </span>
                  <span data-cell="value" title={headlineNote(ctx) ?? undefined} className={`${VALUE} ${measured ? "text-ink-2" : "text-ink-3"}`}>
                    {value}
                  </span>
                </button>
              );
            })}
          </div>
        </section>
      )}

      {calledHere && <CalledHereSection headId={calledHereHeadId} reply={calledHere} divided={hasEngines} />}

      {showEngine ? (
        <EngineSection
          headId={secondHeadId}
          ctx={chosen}
          figures={engineFigures}
          skillBudget={skillBudgets?.find((b) => b.engine_id === chosen.engine_id)}
          budgetsLoaded={(skillBudgets?.length ?? 0) > 0}
          measureCaptionId={measureCaptionId}
          divided={hasEngines}
          footer={engineCounts ? undefined : presetMenu}
          status={statuses?.find((st) => st.engine_id === chosen.engine_id) ?? null}
          checksOn={checksOn}
          onRefresh={onRefreshStatus}
          refreshing={statusRefreshing}
          onOpenSettings={onOpenSettings}
        />
      ) : (
        <section aria-labelledby={secondHeadId} className={`${SECTION} ${hasEngines || calledHere ? "border-t border-line" : ""}`}>
          <SectionHead id={secondHeadId} name={storeHead} caption={pending ? undefined : (storeCaption ?? storeAssetsLabel(storeTotal))} />
          <div className="px-2.5 pt-1.5">
            <LinkStateLegend counts={linkLegend.counts} active={linkLegend.active} onFilter={linkLegend.onFilter} />
          </div>
        </section>
      )}

      {notice && <div className="px-2 py-2 border-t border-line">{notice}</div>}

      {/* Actions. Needs review opens the same FindingPopover the strip's
          pill does, from the same `review`; the unused row is Global's way into
          its filter; Rescan carries the scan's age where the strip kept it in
          a tooltip. */}
      <div className="px-2 py-2 border-t border-line">
        {review && review.count > 0 && (
          <span ref={reviewRef} className="relative block">
            <button
              type="button"
              aria-haspopup="dialog"
              aria-expanded={reviewOpen}
              onClick={() => setReviewOpen((v) => !v)}
              className={ACTION_ROW}
            >
              <ExclamationTriangleIcon size={14} aria-hidden="true" className="text-ink-2 shrink-0" />
              <span>Needs review</span>
              <span className="ml-auto text-small text-ink-3 tabular">{review.count}</span>
            </button>
            <FindingPopover
              open={reviewOpen}
              onClose={() => setReviewOpen(false)}
              lines={review.lines}
              actions={review.actions}
              align="right"
              top={34}
              elevated
              clampTo={cardRef}
              anchorRef={reviewRef}
              ariaLabel={`Needs review ${review.count}`}
            />
          </span>
        )}
        {unused && (
          <button type="button" onClick={unused.onOpen} className={ACTION_ROW}>
            <AdjustmentsHorizontalIcon size={14} aria-hidden="true" className="text-ink-2 shrink-0" />
            <span className="tabular">{usageReviewUnused(unused.total)}</span>
          </button>
        )}
        <button type="button" onClick={scan.onRescan} disabled={scan.scanning} className={ACTION_ROW}>
          <RotateCcwIcon size={14} active={scan.scanning} className="text-ink-2 shrink-0" />
          <span>{scan.scanning ? "Scanning" : "Rescan"}</span>
          <span className="ml-auto min-w-0 truncate text-small text-ink-3 tabular">{stampText}</span>
        </button>
      </div>
    </div>
  );
}

/** A repository's own skills, subagents and servers with the calls made in it (frame repo-A2 of
 *  docs/design-ref-prototypes/2026-12-03-usage-show.html): By engine's row with an empty mark cell, the backend's
 *  figure, and the notes that say what the figures cannot. */
function CalledHereSection({ headId, reply, divided }: { headId: string; reply: RepoUsage; divided: boolean }) {
  const notes = [
    ...reply.later.map((e) => usageHeldOnlySince(e.name, e.since_ms)),
    ...(reply.nothing_held.length > 0 ? [usageNothingHeld(reply.nothing_held)] : []),
    ...(reply.unread.length > 0 ? [usageNotReadNow(reply.unread)] : []),
    ...(reply.also ? [usageAlsoLoads(reply.also.engines, reply.also.names)] : []),
    USAGE_CALLED_HERE_NOTE,
    ...(reply.nested ? [USAGE_NESTED_NOTE] : []),
  ];
  return (
    <section aria-labelledby={headId} className={`${SECTION} ${divided ? "border-t border-line" : ""}`}>
      <SectionHead id={headId} name={USAGE_CALLED_HERE} caption={usageSince(reply.since_ms)} />
      <div role="group" aria-labelledby={headId}>
        {/* A skill and a server can share a name: the row's place is its key. */}
        {reply.rows.map((row, i) => (
          <div key={i} data-row-name={row.name} className={`${ROW} ${ENGINE_GRID}`}>
            <span />
            <span data-cell="name" className="truncate text-ink-1">
              {row.name}
            </span>
            <span data-cell="value" className={`${VALUE} ${row.calls === 0 ? "text-ink-3" : "text-ink-2"}`}>
              {usageCallsHere(row.calls)}
            </span>
          </div>
        ))}
      </div>
      {notes.map((note, i) => (
        <p key={i} className={`px-2.5 pt-1 ${captionClass}`}>
          {note}
        </p>
      ))}
    </section>
  );
}

/** The chosen engine: its caption, its figure and Measure all, then one row
 *  per kind. Phase 1 measures MCP alone, so the one measured kind is the
 *  engine's whole figure and fills its track; the others are bare. */
function EngineSection({
  headId,
  ctx,
  figures,
  skillBudget,
  budgetsLoaded,
  measureCaptionId,
  divided,
  footer,
  status,
  checksOn,
  onRefresh,
  refreshing,
  onOpenSettings,
}: {
  headId: string;
  ctx: EngineContext;
  figures: EngineStripFigures;
  skillBudget?: SkillBudget;
  /** `get_skill_budgets` has answered: it always lists the one engine that has a figure, so a loaded list with no entry for this engine means none. */
  budgetsLoaded: boolean;
  measureCaptionId: string;
  divided: boolean;
  footer?: ReactNode;
  status: EngineStatus | null;
  checksOn: boolean;
  onRefresh?: () => void;
  refreshing: boolean;
  onOpenSettings?: (path: string) => void;
}) {
  const headline = engineStripHeadline(ctx, ctx.engine_name);
  const tokens = measuredBudget(ctx);
  const applies = appliesLine(ctx.applies);
  const appliesFull = appliesTitle(ctx.applies, ctx.engine_name);
  return (
    <section aria-labelledby={headId} className={`${SECTION} ${divided ? "border-t border-line" : ""}`}>
      <SectionHead id={headId} name={ctx.engine_name} caption={engineBandFigures(ctx).secondary} />
      <div className="flex items-center gap-2 px-2.5 pb-2">
        {headline.figure === null ? (
          <span className="text-lg-app font-medium text-ink-3">{NOT_MEASURED_FIGURE}</span>
        ) : (
          <span className="flex items-center gap-2" title={headlineNote(ctx) ?? undefined}>
            <span className="text-lg-app font-medium tabular text-ink-1 whitespace-nowrap shrink-0">{headline.figure}</span>
            <span className="text-small text-ink-2">{ENGINES_CAPTION}</span>
          </span>
        )}
        {figures.onMeasure && (
          <>
            <button
              type="button"
              onClick={figures.onMeasure}
              disabled={figures.measuring}
              title={figures.measureCaption}
              aria-describedby={measureCaptionId}
              className={`${miniBtnClass} ml-auto shrink-0 active:scale-[0.97] disabled:cursor-default disabled:opacity-50`}
            >
              {figures.measuring ? "Measuring…" : "Measure all"}
            </button>
            <span id={measureCaptionId} hidden>
              {figures.measureCaption}
            </span>
          </>
        )}
      </div>
      <div data-testid="overview-kinds">
        {figures.segments.map((seg) => {
          // The Skills value cell reads its own budget; its bar stays unmeasured.
          const skills = seg.key === "Skills" ? skillsFigure(skillBudget, budgetsLoaded) : null;
          const value = skills ? skills.value : seg.value;
          const measured = skills ? skills.measured : seg.measured;
          return (
            <Fragment key={seg.key}>
              <button
                type="button"
                data-kind={seg.key}
                aria-pressed={seg.pressed}
                onClick={seg.onSelect}
                className={`${KIND_ROW} ${seg.pressed ? "bg-tint" : "hover:bg-plane-2"}`}
              >
                <span data-cell="name" className={`truncate ${seg.pressed ? "text-ink-1 font-medium" : "text-ink-2"}`}>
                  {seg.label}
                </span>
                <KindBar label={`${seg.label}: ${value}`} value={seg.key === "Skills" ? null : seg.measured ? tokens : null} />
                <span
                  data-cell="value"
                  title={
                    skills?.measured
                      ? SKILLS_FIGURE_TITLE
                      : value === NO_TOKEN_FIGURE
                        ? noTokenFigureTitle(ctx.engine_name, seg.label.toLowerCase())
                        : undefined
                  }
                  className={`${VALUE} ${measured ? "text-ink-2" : "text-ink-3"}`}
                >
                  {value}
                </span>
              </button>
              {skills?.overCap && (
                <p className={`flex items-start gap-2 px-2.5 py-1 ${captionClass}`}>
                  <span aria-hidden className="mt-1.5 size-1.5 shrink-0 rounded-pill bg-state-warning" />
                  {SKILLS_OVER_CAP_NOTE}
                </p>
              )}
            </Fragment>
          );
        })}
      </div>
      {applies && (
        <p data-testid="overview-applies" title={appliesFull ?? undefined} className={`px-2.5 pt-1 ${quietLineClass}`}>
          {applies}
        </p>
      )}
      {status && (
        <StatusBlock
          key={status.engine_id}
          status={status}
          checksOn={checksOn}
          onRefresh={onRefresh}
          refreshing={refreshing}
          onOpenSettings={onOpenSettings}
        />
      )}
      {footer && <div className="flex justify-end px-2.5 pt-2">{footer}</div>}
    </section>
  );
}

/** The update dot, after a name or the chevron; the caller gates it. */
function UpdateMark() {
  return <span role="img" aria-label={UPDATE_MARK} title={UPDATE_MARK} className="size-1.5 shrink-0 rounded-pill bg-fill" />;
}

/** One key and value row of the open Status block. */
function StatusRow({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-0.5 px-2.5 py-1">
      <span className={captionClass}>{label}</span>
      {children}
    </div>
  );
}

/** The Status line (T19; docs/plans/2026-11-28-card-layout-round.md, item 5
 *  of the picked engine's section): closed by default, one row reading the
 *  version and its update state. Opened it shows Version, Sign-in and
 *  Settings, and Refresh at the foot. Open or closed is this component's
 *  own state, closed on mount; `EngineSection` keys it by engine, so a new
 *  pick closes it again. */
function StatusBlock({
  status,
  checksOn,
  onRefresh,
  refreshing,
  onOpenSettings,
}: {
  status: EngineStatus;
  checksOn: boolean;
  onRefresh?: () => void;
  refreshing: boolean;
  onOpenSettings?: (path: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const Chevron = open ? ChevronDownIcon : ChevronRightIcon;
  const state = updateState(status, checksOn);
  const { latest } = status;
  const showCommand = status.installed && checksOn && status.update_available && latest !== null;
  return (
    <div data-testid="engine-status" className="mt-1 border-t border-line pt-1">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
        className={STATUS_ROW}
      >
        <Chevron size={12} aria-hidden="true" className="text-ink-3 shrink-0" />
        <span className="truncate text-ink-2">{statusLine(status, checksOn)}</span>
        {showsUpdate(status, checksOn) && <UpdateMark />}
      </button>
      {open && (
        <div>
          <StatusRow label={STATUS_VERSION}>
            <span className="text-base-app text-ink-1" title={status.installed ? undefined : NOT_FOUND_TOOLTIP}>
              {versionValue(status)}
            </span>
            {state !== null && !(showCommand && status.update_command === null) && (
              <span className="text-small text-ink-2" title={status.checked_at_ms === null ? undefined : checkedTooltip(status.checked_at_ms)}>
                {state}
              </span>
            )}
            {showCommand &&
              (status.update_command === null ? (
                <span className="text-small text-ink-2">{updateNoCommand(latest)}</span>
              ) : (
                <span className="flex items-start gap-1.5">
                  <code className={`${monoLabelClass} min-w-0 flex-1 break-all rounded-control bg-plane-2 px-2 py-1`}>{status.update_command}</code>
                  <button
                    type="button"
                    aria-label={COPY_COMMAND}
                    title={COPY_COMMAND}
                    onClick={() => {
                      navigator.clipboard?.writeText(status.update_command ?? "").catch(() => {});
                    }}
                    className="shrink-0 rounded-control p-1 text-ink-3 cursor-pointer hover:bg-plane-2 hover:text-ink-2"
                  >
                    <Square2StackIcon size={14} aria-hidden="true" />
                  </button>
                </span>
              ))}
          </StatusRow>
          <StatusRow label={STATUS_SIGN_IN}>
            <span
              className="text-base-app text-ink-1"
              title={status.auth.state === "not_reported" ? notReportedTooltip(status.engine_name) : undefined}
            >
              {signInLine(status.auth)}
            </span>
          </StatusRow>
          <StatusRow label={STATUS_SETTINGS}>
            {status.settings.map((f) => (
              <span key={f.path} className="flex flex-col gap-0.5">
                <span className={`${monoLabelClass} break-all`}>{f.path}</span>
                {f.health === "ok" && (
                  <button
                    type="button"
                    title={changedTooltip(f)}
                    onClick={() => onOpenSettings?.(f.path)}
                    className="self-start text-small text-ink-2 cursor-pointer underline-offset-2 hover:text-ink-1 hover:underline"
                  >
                    {OPEN_IN_EDITOR}
                  </button>
                )}
                {f.health === "missing" && <span className="text-small text-ink-3">{SETTINGS_MISSING}</span>}
                {f.health === "unreadable" && <span className="text-small text-ink-3">{SETTINGS_UNREADABLE}</span>}
              </span>
            ))}
          </StatusRow>
          {onRefresh && (
            <div className="px-2.5 pt-1">
              <button
                type="button"
                onClick={onRefresh}
                disabled={refreshing}
                title={refreshTooltip(checksOn)}
                className={`${miniBtnClass} active:scale-[0.97] disabled:cursor-default disabled:opacity-50`}
              >
                {refreshing ? REFRESHING : REFRESH}
              </button>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

import type { ReactNode } from "react";
import BrandIcon from "./BrandIcon";
import ListCard, { ListCardRow } from "./ListCard";
import ReadingProgress from "./ReadingProgress";
import { captionClass, rowValueClass, sectionHeadClass } from "./typeRoles";
import { useUsageProgress } from "../hooks/useUsage";
import type { AssetUsage, CallFigures, EngineLine, UsageProgress } from "../types/usage";
import * as copy from "../utils/usageCopy";

type CountedUsage = Extract<AssetUsage, { state: "counted" }>;

/** A row's two lines: the value over what qualifies it. `end` sets them against the right edge. The second line
 *  wraps, unless `title` gives its full text: then it is one line, cut with an ellipsis. */
function Stack({ main, sub, title, end = false }: { main?: ReactNode; sub?: ReactNode; title?: string; end?: boolean }) {
  return (
    <span className={`flex flex-col gap-0.5 min-w-0 ${end ? "ml-auto items-end tabular" : ""}`}>
      {main !== undefined && <span className={rowValueClass}>{main}</span>}
      {sub && (
        <span title={title} className={title ? `max-w-full truncate ${captionClass}` : captionClass}>
          {sub}
        </span>
      )}
    </span>
  );
}

/** What qualifies the Calls figure, by kind. */
function underCalls(calls: CallFigures, noun: copy.UsageNoun): string | null {
  if (noun === "skill") return copy.usageSkillSplit(calls.by_model, calls.typed);
  if (noun === "subagent") return copy.USAGE_SUBAGENT_CALLS;
  return calls.tools_called === null ? null : copy.usageTools(calls.tools_called, calls.tool_count);
}

/** Both halves go in the label slot. Split across the row's two slots, `ListCardRow`'s label box starts from nothing,
 *  so a long repository line takes the whole row and "Last call" wraps. */
function LastCallRow({ last }: { last: NonNullable<CallFigures["last"]> }) {
  const repo = last.repo ? copy.usageLastRepo(last.repo) : undefined;
  return (
    <ListCardRow
      label={
        <>
          <span className={`shrink-0 whitespace-nowrap ${rowValueClass}`}>{copy.USAGE_LAST_CALL}</span>
          <Stack main={copy.usageLastDay(last.ts_ms)} sub={repo} title={repo} end />
        </>
      }
    />
  );
}

function FigureRows({ calls, noun }: { calls: CallFigures; noun: copy.UsageNoun }) {
  return (
    <>
      <ListCardRow
        label={<Stack main={copy.USAGE_CALLS} sub={underCalls(calls, noun)} />}
        wide={<Stack main={calls.total} end />}
      />
      <ListCardRow label={<Stack main={copy.USAGE_SESSIONS} />} wide={<Stack main={calls.sessions} end />} />
      {calls.last && <LastCallRow last={calls.last} />}
    </>
  );
}

/** Above the engine lines: the three figures, or "No calls", or why there is no figure. */
function Summary({ usage, noun }: { usage: CountedUsage; noun: copy.UsageNoun }) {
  const { calls, engines } = usage;
  if (calls && calls.total > 0) return <FigureRows calls={calls} noun={noun} />;
  const uncounted = engines.filter((l) => !l.counts_kind).map((l) => l.name);
  const why = uncounted.length > 0 ? copy.usageUncounted(uncounted, noun) : null;
  if (calls === null) return why && <ListCardRow label={<Stack sub={why} />} />;
  // The engines that read 0 over the whole of the section's dates.
  const silent = engines.filter((l) => l.calls === 0 && l.since_ms === null).map((l) => l.name);
  return <ListCardRow label={<Stack main={copy.usageNoCalls(silent)} sub={why} />} />;
}

/** A line with no figure: counted and never called yet, else counted and not read now, else not counted for the kind.
 *  `line.unread` is set only beside a figure, so it cannot say the second. */
function withoutFigure({ nothing_held, counts_kind }: EngineLine): string {
  if (nothing_held) return copy.USAGE_NOTHING_HELD_YET;
  return counts_kind ? copy.USAGE_NO_FIGURE_NOW : copy.USAGE_NOT_COUNTED;
}

function EngineRow({ line }: { line: EngineLine }) {
  return (
    <ListCardRow
      data-testid="usage-engine-row"
      icon={<BrandIcon engineKey={line.engine_key} engineName={line.name} size={14} />}
      label={<span className={`truncate min-w-0 ${rowValueClass}`}>{line.name}</span>}
      wide={
        line.calls === null ? (
          <span className="text-ink-3">{withoutFigure(line)}</span>
        ) : (
          <span className="tabular">{copy.usageEngineFigure(line.calls, line.since_ms, line.unread)}</span>
        )
      }
    />
  );
}

const footLine = (text: string) => <p className={`mt-2 ${captionClass}`}>{text}</p>;

function Counted({ usage, noun, newer }: { usage: CountedUsage; noun: copy.UsageNoun; newer: ReactNode }) {
  return (
    <Frame
      since={usage.since_ms}
      foot={
        <>
          {usage.preloaded && footLine(copy.USAGE_PRELOADED)}
          {newer}
        </>
      }
    >
      <Summary usage={usage} noun={noun} />
      {usage.engines.map((line) => (
        <EngineRow key={line.engine_key} line={line} />
      ))}
    </Frame>
  );
}

function Frame({ since = null, foot, children }: { since?: number | null; foot?: ReactNode; children: ReactNode }) {
  return (
    <section data-testid="usage-section" className="mx-[12px] my-3.5">
      <div className="flex items-baseline justify-between gap-2 mb-2">
        <h3 className={sectionHeadClass}>{copy.USAGE_HEAD}</h3>
        {since !== null && <span className={captionClass}>{copy.usageSince(since)}</span>}
      </div>
      <ListCard>{children}</ListCard>
      {foot}
    </section>
  );
}

/**
 * One asset's Usage section, first in the inspector's Details tab. Every figure is the backend's
 * (`get_asset_usage`, and a long read's percent from `useUsageProgress`, or `progress` given in its place);
 * nothing is drawn without a reply, or for one that has neither an engine nor a figure.
 */
export default function UsageSection({
  usage,
  noun,
  progress: given,
}: {
  usage: AssetUsage | null;
  noun: copy.UsageNoun;
  progress?: UsageProgress | null;
}) {
  const live = useUsageProgress();
  const progress = given === undefined ? live : given;
  const percent = progress?.percent;
  // Under figures already held, a later read says that it is under way.
  const newer = progress?.first_read_done && typeof percent === "number" && footLine(copy.usageReadingNewer(percent));
  switch (usage?.state) {
    case "off":
      return (
        <Frame>
          <ListCardRow label={<Stack main={copy.USAGE_OFF} sub={copy.USAGE_OFF_HINT} />} />
        </Frame>
      );
    case "not_read_yet":
      // The read has finished since this reply, which is being asked for again: neither of its lines is true now.
      if (progress?.first_read_done) return null;
      return (
        <Frame>
          {typeof percent === "number" ? (
            <div className="flex flex-col gap-1.5 px-3 py-[9px]">
              <ReadingProgress percent={percent} row />
              <p className={captionClass}>{copy.USAGE_FIRST_READ_NOTE}</p>
            </div>
          ) : (
            <ListCardRow label={<Stack main={copy.USAGE_NOT_READ_YET} />} />
          )}
        </Frame>
      );
    case "no_calls_held":
      return (
        <Frame foot={newer}>
          <ListCardRow label={<Stack main={copy.usageNothingHeld(usage.engines)} />} />
        </Frame>
      );
    case "counted":
      return usage.engines.length === 0 && usage.calls === null ? null : (
        <Counted usage={usage} noun={noun} newer={newer} />
      );
    default:
      return null;
  }
}

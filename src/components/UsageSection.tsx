import type { ReactNode } from "react";
import BrandIcon from "./BrandIcon";
import ListCard, { ListCardRow } from "./ListCard";
import { captionClass, rowValueClass, sectionHeadClass } from "./typeRoles";
import type { AssetUsage, CallFigures, EngineLine } from "../types/usage";
import * as copy from "../utils/usageCopy";

type CountedUsage = Extract<AssetUsage, { state: "counted" }>;

/** A row's two lines: the value over what qualifies it. */
function Stack({ main, sub, end = false }: { main?: ReactNode; sub?: ReactNode; end?: boolean }) {
  return (
    <span className={`flex flex-col gap-0.5 min-w-0 ${end ? "items-end tabular" : ""}`}>
      {main !== undefined && <span className={rowValueClass}>{main}</span>}
      {sub && <span className={captionClass}>{sub}</span>}
    </span>
  );
}

/** What qualifies the Calls figure, by kind. */
function underCalls(calls: CallFigures, noun: copy.UsageNoun): string | null {
  if (noun === "skill") return copy.usageSkillSplit(calls.by_model, calls.typed);
  if (noun === "subagent") return copy.USAGE_SUBAGENT_CALLS;
  return calls.tools_called === null ? null : copy.usageTools(calls.tools_called, calls.tool_count);
}

function FigureRows({ calls, noun }: { calls: CallFigures; noun: copy.UsageNoun }) {
  return (
    <>
      <ListCardRow
        label={<Stack main={copy.USAGE_CALLS} sub={underCalls(calls, noun)} />}
        wide={<Stack main={calls.total} end />}
      />
      <ListCardRow label={<Stack main={copy.USAGE_SESSIONS} />} wide={<Stack main={calls.sessions} end />} />
      {calls.last && (
        <ListCardRow
          label={<Stack main={copy.USAGE_LAST_CALL} />}
          wide={
            <Stack
              main={copy.usageLastDay(calls.last.ts_ms)}
              sub={calls.last.repo && copy.usageLastRepo(calls.last.repo)}
              end
            />
          }
        />
      )}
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

function EngineRow({ line }: { line: EngineLine }) {
  return (
    <ListCardRow
      data-testid="usage-engine-row"
      icon={<BrandIcon engineKey={line.engine_key} engineName={line.name} size={14} />}
      label={<span className={`truncate min-w-0 ${rowValueClass}`}>{line.name}</span>}
      wide={
        line.calls === null ? (
          <span className="text-ink-3">{line.nothing_held ? copy.USAGE_NOTHING_HELD_YET : copy.USAGE_NOT_COUNTED}</span>
        ) : (
          <span className="tabular">{copy.usageEngineFigure(line.calls, line.since_ms, line.unread)}</span>
        )
      }
    />
  );
}

function Counted({ usage, noun }: { usage: CountedUsage; noun: copy.UsageNoun }) {
  return (
    <Frame
      since={usage.since_ms}
      foot={usage.preloaded && <p className={`mt-2 ${captionClass}`}>{copy.USAGE_PRELOADED}</p>}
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
 * (`get_asset_usage`); nothing is drawn without a reply, or for one that has neither an engine nor a figure.
 */
export default function UsageSection({ usage, noun }: { usage: AssetUsage | null; noun: copy.UsageNoun }) {
  switch (usage?.state) {
    case "off":
      return (
        <Frame>
          <ListCardRow label={<Stack main={copy.USAGE_OFF} sub={copy.USAGE_OFF_HINT} />} />
        </Frame>
      );
    case "not_read_yet":
      return (
        <Frame>
          <ListCardRow label={<Stack main={copy.USAGE_NOT_READ_YET} />} />
        </Frame>
      );
    case "no_calls_held":
      return (
        <Frame>
          <ListCardRow label={<Stack main={copy.usageNothingHeld(usage.engines)} />} />
        </Frame>
      );
    case "counted":
      return usage.engines.length === 0 && usage.calls === null ? null : <Counted usage={usage} noun={noun} />;
    default:
      return null;
  }
}

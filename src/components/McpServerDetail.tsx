import { useEffect, useRef, useState } from "react";
import OverlayThumb from "./OverlayThumb";
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import { MANAGE_URL } from "../utils/mcpServerView";
import { diffLaunch, type LaunchDiffToken } from "../utils/launchDiff";
import { joinNames } from "../utils/prose";
import { originRow, type OriginWire } from "../utils/assetProvenance";
import EngineLabel from "./EngineLabel";
import InfoPopover from "./InfoPopover";
import Tooltip from "./Tooltip";
import OriginValue from "./OriginValue";
import UnderlineTabs from "./UnderlineTabs";
import ListCard, { ListCardRow } from "./ListCard";
import UsageSection from "./UsageSection";
import { useUsageQuery } from "../hooks/useUsage";
import type { AssetUsage, UsageTarget } from "../types/usage";
import { Blocks } from "./MarkdownDoc";
import { toBlocks } from "../utils/skillDocument";
import { miniBtnClass, miniSetClass } from "./miniButton";
import {
  sectionHeadClass,
  rowLabelClass,
  rowValueClass,
  rowMonoClass,
  rowProseClass,
  captionClass,
  monoLabelClass,
} from "./typeRoles";
import type { ProbeView, ToolCost } from "../utils/probeView";
import type { ContextItem } from "../types/engineContext";
import { readOnlyLine, removeConfirmLine, stateLabel } from "../utils/switchCopy";
import OverflowMenu, { menuActionClass } from "./OverflowMenu";
import { DropdownMenuItem } from "./ui/dropdown-menu";
import LayerSwitch from "./LayerSwitch";
import {
  EllipsisVerticalIcon,
  RevealInFileManagerIcon,
  ServerRelayIcon,
  TagIcon,
  SignalIcon,
  ArrowPathRoundedSquareIcon,
  WrenchScrewdriverIcon,
  ArchiveBoxIcon,
  ChatBubbleOvalLeftIcon,
  KeyIcon,
  ArrowsRightLeftIcon,
  DocumentTextIcon,
  ArrowDownTrayIcon,
  ChevronDownIcon,
} from "./icons";

/**
 * The inspector panel for one MCP server.
 *
 * Every other asset lives in exactly one place, so `AssetDetail`'s flat shape —
 * one name, one path, one version — fits it. An MCP server does not: it has N
 * config paths, no version until a handshake, and 17–20 tools. Forcing it
 * through `AssetDetail` would put a comma-joined blob in `details?: string`.
 *
 * Built to docs/hanger-mcp-panel.html, whose every value was probed from a real
 * machine. The context-budget bar in that study is deliberately absent here:
 * the ~40-tool ceiling is third-party guidance, not measured, and spec §5.5
 * excludes it.
 */

interface Registration {
  /** `(config_path, server_name)` — this registration's identity. */
  key: string;
  host: string;
  /** `global` | `user` | `local` | `project` — where the declaration lives. */
  tier: string;
  /** The host id whose engine context can switch this registration:
   *  the scope's agent on a machine-level row, `null` on a project or local
   *  one. Read by `Flyout`, which finds that engine's context in App's copy;
   *  this panel reads only what
   *  `switches` hands it. Always set by `buildMcpServerView`, optional so a
   *  hand-built view needs no engine. */
  engineId?: string | null;
  configPath: string;
  command: string;
  /** What this registration launches, already redacted by the backend. */
  launchDisplay: string;
  /** Where this registration reaches the server, as the backend sanitised it
   *  (`Tool.transport`): `stdio`, `claude.ai`, or an endpoint whose userinfo
   *  and query string are already stripped (`dialect::sanitise_url`). The
   *  server-wide `transport` cannot stand in for it — that is one arm's
   *  value (`group_servers` takes the first registration's), and telling two
   *  remote arms apart is exactly what it is needed for. */
  transport?: string;
  /** True when this registration reaches its server through a local bridge
   *  (mcp-remote) rather than declaring the endpoint directly. Backend-owned
   *  (`Tool.bridged`) — never inferred here from `launchDisplay`'s text. */
  bridged?: boolean;
  /** The backend's resolved origin for this registration, narrowed at the
   *  boundary (`assetProvenance.ts`, `OriginWire`). Per registration, not per
   *  server -- the same server can be a plugin-store delivery under one
   *  host's config and a bare launch under another's, so this cannot live on
   *  `McpServerView` itself. */
  origin?: OriginWire;
  /** True when the backend could not check every place a source is named for
   *  this registration -- a different fact from finding nothing, and
   *  `originRow` words them differently. */
  originBlocked?: boolean;
  /**
   * Present only while a process matching this launch is running.
   *
   * Absent is the ordinary state, not a fault: stdio servers are started on
   * demand by whichever host needs them, so most registrations are idle most
   * of the time.
   *
   * `attributed` is false when identical declarations mean the process could
   * have come from any of them. Present on all of them either way, because
   * the auto-probe must not spawn a second copy of a server that is already
   * up; only the claim on screen narrows.
   */
  running?: { pid: number; spawningHost?: string; attributed: boolean };
}

/** The panel's own name for the probe union -- `answered` carries the tool
 *  list and its optional cost, `failed` carries only the error. See
 *  `src/utils/probeView.ts` for why the wire cannot express this directly. */
type VerifiedIdentity = ProbeView;

/** Every registration that launches the server the same way, collapsed to
 *  one Tools block regardless of whether any of them has been probed yet.
 *  `result` is absent until at least one member has; once set, it is
 *  whichever member's probe is shown -- the same "first succeeded"
 *  attribution the Identity section already uses above, not a
 *  reconciliation across the group (spec §5.7). */
interface SpecGroup {
  /** What made these registrations one group: the launch they share, or --
   *  for a direct remote declaration, which has no launch at all -- the
   *  sanitised endpoint they dial. Also the block's label and React key: two
   *  remote groups both had `launchDisplay` `""` and collided on both. */
  key: string;
  launchDisplay: string;
  regs: Registration[];
  result?: VerifiedIdentity;
}

export interface McpServerView {
  name: string;
  /** Executable Verify will run. */
  command: string;
  transport: string;
  registrations: Registration[];
  /** Variable NAMES only. Values are read once at the parse boundary and never kept (scanning.md §7). */
  envKeys: string[];
}

interface Props {
  server: McpServerView;
  /** Probe results by REGISTRATION key. Two hosts can launch the same server
   *  differently, so there is no such thing as the server's tool list. */
  verified?: Record<string, VerifiedIdentity>;
  /** The user asked: Verify, or the re-check. Always reaches the server. */
  onVerify?: (registrationKey: string) => void;
  /**
   * The panel opened, and this launch has no answer yet.
   *
   * Distinct from `onVerify` because it is not a request to start anything:
   * the backend answers from its cache where it can, and declines to spawn a
   * server that is already running. `running` is the second half of that
   * decision and is supplied from here rather than recomputed in Rust — the
   * `running · pid N` line below is rendered from the same fact, and a spawn
   * decision that contradicts what is on screen would be worse than the
   * process-table refresh it saves.
   */
  onAutoProbe?: (registrationKey: string, running: boolean) => void;
  /**
   * Registration keys the backend declined to probe, because the launch is
   * already running.
   *
   * From the answer, never from `reg.running`. A process list can be minutes
   * old, so a launch can read as stopped here while the machine says
   * otherwise — `cached_probe` checks the live process table before it starts
   * anything, and this is how it says it did. Deriving the state from the
   * panel's own snapshot instead would explain an empty block by saying nobody
   * had asked, at exactly the moment that was false.
   */
  declined?: readonly string[];
  /** Registration keys with a request in flight. More than one launch spec
   *  can be in flight at once now that the panel asks on open. */
  verifying?: readonly string[];
  /** Which tab is open. Owned by `Flyout`, not this panel: `Flyout` carries
   *  the tab across the point where this panel is unmounted for
   *  `AssetDetail` or back, and now also across a search-palette pick that
   *  must land on "primary" even while this same panel stays mounted for a
   *  different server (Karthik's ruling, 2026-08-29) — a change only Flyout
   *  can make by re-rendering this prop, since nothing here re-reads it once
   *  mounted. "primary" is this panel's first tab, Tools. This panel only
   *  reports a user-driven switch back up, through `onTabChange`. */
  tab?: "primary" | "details";
  /** The user moved to another tab. */
  onTabChange?: (tab: "primary" | "details") => void;
  /**
   * Open a config file in whatever editor the app opens assets in.
   *
   * Not optional, and not `openPath` here: this panel does not own the
   * `editor_app` preference or the first-use picker, and a bare
   * `openPath(configPath)` hands the file to whatever owns `.json` instead
   * — which is how Open config and the cap's Open came to launch two
   * different editors on the same machine (Karthik, 2026-08-30). Required so
   * the compiler, not a screenshot, is what proves the route is wired.
   */
  onOpenConfig: (path: string) => void;
  /**
   * What an engine said about a registration, by REGISTRATION key: present
   * only for a row whose engine's context holds an item of the same key. A
   * row without one draws nothing new, so nothing is claimed before that
   * engine's context lands. Built by `Flyout`.
   */
  switches?: Record<string, RegistrationSwitch>;
  /** The switch on that registration's row was clicked. */
  onSwitch?: (registrationKey: string) => void;
  /** The engine ids Global's overview card lists (`get_engine_contexts`). A row whose
   *  `engineId` is one of them names its engine as a link that shows Global
   *  seen by it; any other row names it in plain text. */
  linkedEngines?: readonly string[];
  /** A row's engine name was clicked: pick that engine on Global. */
  onOpenEngine?: (engineId: string) => void;
  /** Copy to… and Remove, in a registration row's menu. Offered on a row
   *  with a switch and no read-only reason: only what Hanger can read and
   *  write. Both take that registration's key. */
  entryActions?: { onCopy: (registrationKey: string) => void; onRemove: (registrationKey: string) => void };
}

/** The engine name as a link: a text button, underlined on hover, the idiom
 *  of SwitchNotice's Undo (DESIGN.md, SwitchNotice). The underline is drawn
 *  on the name inside `EngineLabel`, which is inline-flex and so would not
 *  inherit a decoration from here. */
const engineLinkClass = "group min-w-0 flex cursor-pointer text-left";

/** One registration's item in its engine's context. */
export interface RegistrationSwitch {
  /** The host id the switch is asked of. */
  engineId: string;
  /** The backend's display name for the engine (`EngineContext.engine_name`). */
  engineName: string;
  item: ContextItem;
  /** Its request is in flight (`useMcpSwitch`'s `busyKeys`). */
  busy: boolean;
  /** The engine's `can_add_servers`: Remove is offered only where Hanger can write. */
  canAdd?: boolean;
}

/** The switch button: a button pressed by its state, holding the track
 *  (DESIGN.md §7). Born on the Engines pane, retired with it on 2026-11-25
 *  (docs/plans/2026-11-25-ia-global-by-engine.md); this is its copy. */
const switchBtnClass =
  "shrink-0 grid place-items-center rounded-pill cursor-pointer disabled:cursor-default disabled:opacity-50";

/** Stable empty default, so the effect below does not see a new array every
 *  render. */
const NONE_IN_FLIGHT: readonly string[] = [];
const NONE_DECLINED: readonly string[] = [];

/** How long a probe must run before it is worth saying so. */
const PENDING_DELAY_MS = 250;

/** Hanger starts its own private copy, performs the handshake, and stops it.
 *  "Asking the server" is the vocabulary the resting state already uses. */
const PROBE_PENDING = "Asking the server…";

/** Why an empty Tools block is not a failure. Nothing went wrong: a host has
 *  this server running, asking it means starting a second copy, and some
 *  servers permit exactly one — a bot token with a single long-poll
 *  connection, an OAuth callback port. The re-check beside this is there for
 *  anyone who wants to ask anyway. */
const DECLINED_RUNNING =
  "This server is already running. Asking for its tool list means starting a second copy, and some servers only allow one at a time, so Hanger left it alone.";

/**
 * Shown while Hanger is asking, and only after a quarter-second.
 *
 * Probes on this machine measure 100ms-1.3s; spades-audio answers in 196ms.
 * An indicator that appeared the instant a request left would flash and
 * vanish on every fast server, which reads as a glitch rather than as
 * progress — so nothing is drawn at all until the wait is long enough to be
 * worth explaining. The whole block appears at once, text and frame
 * together, rather than an empty frame growing a line.
 */
function ProbePending() {
  const [longEnough, setLongEnough] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setLongEnough(true), PENDING_DELAY_MS);
    return () => clearTimeout(timer);
  }, []);
  if (!longEnough) return null;
  return (
    <div className="border border-dashed border-line-2 rounded-inner px-[14px] py-[18px] flex items-center gap-2 text-small text-ink-3">
      <ServerRelayIcon size={12} active aria-hidden="true" />
      {PROBE_PENDING}
    </div>
  );
}

/* Sections separate on whitespace, not a rule. The --line border in this
   panel family means header-from-body (Flyout, ReviewInspector) -- spending
   it between content sections too left this the only panel in the app
   drawing one, and the skill panel beside it has never needed one. Every
   section here already leads with an eyebrow and encloses a bordered card;
   that is the structure, and a rule on top of it was a third statement of
   the same boundary.

   Margins, not padding, and the exact string AssetDetail uses: adjacent
   margins collapse to one gap, adjacent padding sums to two. The same 14px
   spelled `py-` drew twice the gap here that `my-` drew next door.

   14px is the panes' block gap, reused deliberately (Karthik, 2026-08-26).
   `src/__tests__/spacingContract.ts` holds the one value both rhythm guards
   read, so the inspector and the panes cannot drift apart. */
const SECTION = "mx-[12px] my-3.5";
/** Counts beside a heading stay grey — secondary next to the heading they qualify. */
const COUNT = "font-mono text-small text-ink-3 tabular";

/** The filename a config path ends in -- what the verdict card's labels need
 *  to tell two same-host registrations apart, without a whole path's worth
 *  of directory noise. */
function basename(path: string): string {
  const parts = path.split("/");
  return parts[parts.length - 1];
}

/**
 * A registration's origin, reduced to the identity `originsAgree` (below)
 * compares -- `origin.kind` paired with `origin.url` where present,
 * otherwise `origin.label`, so two registrations pointing at the same repo
 * through the same URL agree only when Hanger learned it the same way.
 * `kind` is not a field like `commit` that two agreeing registrations can
 * differ on freely: it is what the collapsed row's tooltip states --
 * "Hanger read this from the plugin that installed it" versus "the launch
 * command" versus "The asset declares this" are different claims about how
 * Hanger knows, not cosmetic variation on one fact. Two registrations
 * resolving the same URL by different mechanisms are not the same fact, and
 * collapsing them would show the first one's tooltip asserted of both -- the
 * exact failure the six tooltip strings exist to prevent. (This function's
 * first version left `kind` out and collapsed that case silently; every
 * registration keeps its own tooltip once it falls through to
 * per-registration rendering instead, so more divergence here is more
 * truth, not more noise.) Two registrations with no origin at all resolve
 * to the same sentinel, so they agree too -- the ordinary case, and
 * `originRow` already renders nothing for it either way. A blocked check
 * (`originBlocked`) is its own third state, distinct from both "has an
 * origin" and "found nothing" -- null-prefixed so it can never collide with
 * a real label.
 */
function originKeyOf(reg: Pick<Registration, "origin" | "originBlocked">): string {
  if (reg.origin) return `${reg.origin.kind}:${reg.origin.url ?? reg.origin.label}`;
  if (reg.originBlocked) return "\u0000blocked";
  return "\u0000none";
}

/** "3.1 kB" or "431 B" — the backend's own byte count, never re-measured. */
function formatBytes(n: number): string {
  return n < 1024 ? `${n} B` : `${(n / 1024).toFixed(1)} kB`;
}

function relativeTime(then: number): string {
  const secs = Math.max(0, Math.round((Date.now() - then) / 1000));
  if (secs < 60) return `${secs}s ago`;
  const mins = Math.round(secs / 60);
  if (mins < 60) return `${mins}m ago`;
  const hours = Math.round(mins / 60);
  if (hours < 24) return `${hours}h ago`;
  return `${Math.round(hours / 24)}d ago`;
}

/**
 * One registration's own probe result on its "Registered in" row — "N
 * tools" or "verify failed". Nothing renders before a probe: the action
 * that produces a result lives in the Tools section now, not here.
 *
 * Ruled 2026-08-18, superseding 2026-08-16's placement: that ruling put
 * Verify on this row because Tools blocks were then one per REGISTRATION,
 * so a block's own label would have repeated whatever field it fell back
 * to — config path, host, launch, all already shown here. Task 9 replaced
 * that with one block per launch SPEC: a spec group is already labelled by
 * its own launch when more than one exists, which repeats nothing this row
 * says, so the collision that forced the move is gone. The affordance
 * belongs where the tool list it produces is about to appear.
 */
function RegistrationVerifyStatus({ result }: { result?: VerifiedIdentity }) {
  if (!result) return null;
  if (result.kind === "failed") {
    return <span className="font-mono text-small text-state-danger">verify failed</span>;
  }
  return (
    <span className={monoLabelClass}>
      {result.tools.length === 1 ? "1 tool" : `${result.tools.length} tools`}
    </span>
  );
}

/**
 * The Verify affordance for one spec group, not one registration. A group's
 * members share a launch and therefore share a tool list (Task 9's
 * premise), so probing any single member answers for the whole group —
 * `registrationKey` is just the handle `onVerify` needs to find that member
 * again, not an invitation to render one button per registration in a
 * group. The group is the honest unit.
 */
function VerifyButton({
  registrationKey,
  onVerify,
}: {
  registrationKey: string;
  onVerify?: (registrationKey: string) => void;
}) {
  return (
    <button
      type="button"
      onClick={() => onVerify?.(registrationKey)}
      className="self-start shrink-0 text-small text-ink-2 border border-line-2 px-2.5 py-px rounded-pill cursor-pointer hover:bg-plane-2 hover:text-ink-1 transition-colors duration-hover"
    >
      Measure
    </button>
  );
}

/**
 * Re-probes a spec group that has already answered once. Quiet at rest —
 * ink-3 lifting to ink-1 on hover, no border — because it corrects an
 * answer already on screen rather than asking a question for the first
 * time, which is what earns Verify its louder, bordered pill and is
 * exactly what this control is not. Icon-only, so the accessible name
 * carries the whole meaning; it does not change while in flight the way
 * Verify's visible label does, since the spin animation already says so.
 *
 * "Measure again" and "Measure" were "Check again" and "Verify" until
 * Karthik's answer to Q1 of docs/plans/2026-11-25-ia-engines-into-global.md
 * (2026-11-25): one action, one verb, the Engines tab's "Measure all".
 *
 * Nothing reads this list's tool count today: probing is session-only
 * (`useState` in the panel that owns `verified`), so a result never grows
 * stale without a restart clearing it first. It exists ahead of that need
 * because stage 3 persists probe results across sessions, and a cached list
 * with no way to recheck it would have nowhere to put this control if it
 * arrived only once the cache did.
 */
function CheckAgainButton({
  registrationKey,
  verifying,
  onVerify,
}: {
  registrationKey: string;
  verifying: boolean;
  onVerify?: (registrationKey: string) => void;
}) {
  return (
    <Tooltip label="Measure again" placement="bottom">
      <button
        type="button"
        onClick={() => onVerify?.(registrationKey)}
        disabled={verifying}
        aria-label="Measure again"
        className="shrink-0 text-ink-3 hover:text-ink-1 transition-colors duration-hover cursor-pointer disabled:opacity-60 disabled:cursor-default"
      >
        <ServerRelayIcon size={13} active={verifying} aria-hidden="true" />
      </button>
    </Tooltip>
  );
}

/** A probed registration's result: its tool list, or the error the handshake
 *  reported instead. Shared by the Tools section's single-probed (unlabelled)
 *  and multi-probed (labelled) layouts, so the two never drift apart. */
function ProbedToolList({ result }: { result: VerifiedIdentity }) {
  if (result.kind === "failed") {
    return <p className="text-small text-state-danger leading-caption">{result.error}</p>;
  }
  return (
    // Not height-capped. DESIGN.md's 240px rule covers DisclosureBanner
    // regions; this is the panel's primary content, and a nested scrollbar
    // inside a scrolling panel is worse than a long page.
    //
    // No header, no schema column, no per-tool figure: a probed tool is a
    // name and a description and the row shows exactly that. The section's
    // accounting lives in the Context-per-request ledger; a per-tool size
    // has no decision attached to it, so it earns no place here.
    <ListCard>
      {result.tools.map((tool) => (
        <div key={tool.name} className="flex flex-col gap-[3px] px-3 py-[9px]">
          {/* Tool names are code identifiers, so the mono face is semantic
              here rather than decorative. Medium, not the role's regular:
              the name anchors a block of prose set in the same size beneath
              it (Karthik, 2026-08-29, on seeing the prose land). */}
          <span className={`${rowMonoClass} font-medium min-w-0 truncate`}>
            {tool.name}
          </span>
          {/* A description is a small document of its own -- paragraphs,
              a server's bullet lists, backticked parameter names -- and
              collapsing it into one span erased all of that at caption
              size (Karthik, 2026-08-29). Same parser as the Content tab. */}
          {tool.description && (
            <div data-testid="tool-description" className={`${rowProseClass} [&>:last-child]:mb-0`}>
              <Blocks blocks={toBlocks(tool.description)} />
            </div>
          )}
        </div>
      ))}
    </ListCard>
  );
}

/**
 * What a request actually carries for one spec group's tools -- the byte and
 * token accounting `cost` already holds. Extracted so each spec group in the
 * multi-spec Tools layout can render its own ledger directly above its own
 * `ProbedToolList`, rather than one figure floating above every group's list
 * with nothing saying which list it describes.
 */
function ContextPerRequest({ cost }: { cost: ToolCost }) {
  return (
    <ListCard>
        <ListCardRow
          label={
            <span className="flex flex-col gap-0.5 min-w-0">
              <span className={rowValueClass}>Descriptions</span>
              <span className={captionClass}>
                {cost.describedToolCount} of {cost.toolCount} tools carry one
              </span>
            </span>
          }
          value={
            <span className="flex flex-col gap-0.5 items-end">
              <span className={rowValueClass}>
                ≈ {cost.estimatedTokens.toLocaleString("en-US")} tokens
              </span>
              <span className={captionClass}>{formatBytes(cost.descriptionBytesTotal)}</span>
            </span>
          }
        />
        <ListCardRow
          label={
            <span className="flex flex-col gap-0.5 min-w-0">
              <span className={rowValueClass}>Input schemas</span>
              <span className={captionClass}>
                Usually the larger part of a definition
              </span>
            </span>
          }
        wide={<span className={captionClass}>Not measured</span>}
      />
    </ListCard>
  );
}

/**
 * How the ledger above got its figures, and what it cannot reach. Lives
 * behind the info trigger in whichever header row owns the ledger -- the
 * section heading when there is one launch spec, the block's own launch line
 * when there are several. Read once and then in the way, which is what a
 * popover is for.
 */
const CONTEXT_NOTE =
  "A request carries a name, a description and an input schema for every tool. This weighs " +
  "the descriptions in the list below; the schemas are never stored, so nothing here can " +
  "weigh them. Token figures are bytes divided by four, so treat them as a size, not a count.";

/**
 * The one trigger both of this panel's ledgers hang their note from.
 *
 * "About the request figures", where the skill panel says "About the context
 * figures". Deliberately two strings, not one shared constant -- Karthik's
 * ruling, 2026-08-26, after a naming brief. An icon-only button is named
 * entirely by its aria-label, and the guidance that decided it is that an
 * accessible name has to stand up without visual context: tabbing here, a
 * screen reader says "About the request figures, button, collapsed", and
 * "these figures" would have pointed at something the listener has not
 * necessarily reached. Each label names the section it sits in -- "Context
 * per request" here, "Context" there.
 *
 * No verb, on purpose. The disclosure pattern announces `aria-expanded`
 * itself, so "Show" would duplicate the state the screen reader already
 * speaks.
 */
function ContextNote() {
  return <InfoPopover label="About the request figures">{CONTEXT_NOTE}</InfoPopover>;
}

/** One side of an aligned launch-spec diff: which host(s) launch it this
 *  way, and the tokens themselves with the differing ones picked out. Same
 *  mono face and warning color the per-registration launch line already
 *  uses when `diverges` is true (above, in "Registered in") -- this is a
 *  closer look at the same fact, not a different vocabulary for it. */
function LaunchDiffLine({ label, tokens }: { label: string; tokens: LaunchDiffToken[] }) {
  return (
    <div className="flex flex-col gap-px min-w-0">
      <span className={`${monoLabelClass} truncate`}>{label}</span>
      <div className="flex flex-wrap gap-x-1.5 gap-y-px font-mono text-small">
        {tokens.map((token, i) => (
          <span key={i} className={token.differs ? "text-state-warning font-medium" : "text-ink-1"}>
            {token.text}
          </span>
        ))}
      </div>
    </div>
  );
}

export default function McpServerDetail({
  server,
  verified,
  onVerify,
  onAutoProbe,
  declined = NONE_DECLINED,
  verifying = NONE_IN_FLIGHT,
  tab: tabProp,
  onTabChange,
  onOpenConfig,
  switches,
  onSwitch,
  linkedEngines,
  onOpenEngine,
  entryActions,
}: Props) {
  // The registration whose Remove is asking, inline in its row.
  const [confirmingRemove, setConfirmingRemove] = useState<string | null>(null);
  // Tools first, Details second: the tool list is what "is this server
  // healthy" reduces to, and it is the only content most opens need. Flyout's
  // own value, not a local copy: a new server keeps whatever tab the last one
  // was showing -- both tabs exist for every server, so the tab is the
  // user's question and survives the walk down a table -- and lands back on
  // Tools for a search-palette pick, because both of those are Flyout's
  // calls to make, not this panel's.
  const tab: "tools" | "details" = tabProp === "details" ? "details" : "tools";
  const changeTab = (next: "tools" | "details") => {
    onTabChange?.(next === "tools" ? "primary" : next);
  };

  // Asked only while Details is up. The server form: an asset target on a tool row carries no tool count.
  // Asked again when the registrations change (a Remove, a Copy to), which no focus or `usage-changed` follows.
  // Keyed on their joined keys: `server` itself is rebuilt on every render.
  const usageTarget: UsageTarget = { kind: "server", name: server.name };
  const usage = useUsageQuery<AssetUsage>(
    "get_asset_usage",
    tab === "details" ? { target: usageTarget } : null,
    server.registrations.map((r) => r.key).join("\n")
  );

  // Whether the Identity Origin row's delivery-facts disclosure is open --
  // the same state `AssetDetail`'s own Origin row keeps, reset the same way:
  // belongs to the server on screen, not carried to the next one. This panel
  // is never remounted or keyed by `server.name` in `Flyout` (`tab` above is
  // Flyout's own prop for exactly this reason: switching servers must not
  // remount the panel, or `asked` below would forget which launches it has
  // already probed), so without the effect below an open disclosure on one
  // server would still read open on the next.
  const [originOpen, setOriginOpen] = useState(false);
  useEffect(() => {
    setOriginOpen(false);
  }, [server.name]);

  // Counts the rows below, not unique hosts. spades-audio is 3 registrations
  // across 2 hosts -- a count that disagreed with the visible row count would
  // read as a bug. The prototype said "3 hosts" and was simply wrong.
  const regCount = server.registrations.length;

  // Every registration that has been probed, in order. The Tools section's
  // shape depends only on how many of these there are -- see the section
  // below.
  const probed = server.registrations
    .map((reg) => ({ reg, result: verified?.[reg.key] }))
    .filter((p): p is { reg: Registration; result: VerifiedIdentity } => !!p.result);

  // Every registration grouped by the launch it shares, whether or not it
  // has been probed -- three registrations agreeing on one launch render one
  // tool list, not three identical ones (spec §5.7), and a launch nobody has
  // probed yet still needs to exist as its own group so Verify has somewhere
  // to go. Order follows each spec's first appearance in `server.registrations`.
  //
  // Counting unprobed registrations here (not just probed ones, as the old
  // `toolsGroups` did) closes a gap the previous version of this comment
  // recorded as known: a server with two genuinely different launches, one
  // probed and one not, used to collapse to a single group and render its
  // one probed block unlabelled, floating free of the launch that produced
  // it. With every registration counted, that server correctly has two
  // groups, and the probed one is labelled like any other sibling.
  /* What makes two registrations the same thing to ask.
     `launchDisplay` for anything with a local launch, exactly as before. A
     DIRECT remote registration has none -- no dialect puts a URL into
     command/args, as the bridge note below says itself -- so every one of
     them used to fold into a single ""-keyed group, and a server declared at
     two different endpoints rendered one arm's tools with the other arm
     erased. Its endpoint is what identifies it, and `transport` is that
     endpoint in the only form allowed on screen: sanitised by the backend,
     userinfo and query string already stripped.
     Two arms differing only in their query string still fold together here.
     The raw URL never crosses IPC and `url_fingerprint` may not be rendered,
     logged or serialised, so that comparison belongs to the server list's
     agreement verdict, which does hold it -- this is the honest
     approximation available to the panel, not a claim the two are one. */
  const specKeyOf = (r: Registration) => r.launchDisplay || r.transport || "";

  const specGroups: SpecGroup[] = [];
  for (const reg of server.registrations) {
    const result = verified?.[reg.key];
    const group = specGroups.find((g) => g.key === specKeyOf(reg));
    if (group) {
      group.regs.push(reg);
      // First succeeded wins, same attribution the Identity section already
      // uses below -- so a later member's failure never displaces a result
      // already showing, and an early failure never hides a later success.
      // Only fall through to the first result overall when every member of
      // the group failed, and never overwrite with "still unprobed".
      if (result && (!group.result || (group.result.kind === "failed" && result.kind !== "failed"))) {
        group.result = result;
      }
    } else {
      specGroups.push({
        key: specKeyOf(reg),
        launchDisplay: reg.launchDisplay,
        regs: [reg],
        result,
      });
    }
  }

  // Protocol revision and capabilities come from the same handshake as a
  // tool list, so the Identity section reads whichever registration answered
  // first rather than trying to reconcile several. That pick is the same
  // class of ambiguity this task exists to close, just moved from the tool
  // list to server version/protocol/capabilities -- and unlike the tool
  // list, nothing else on screen flags when it matters (the divergence
  // banner fires on launchDisplay, not on a handshake result, so two
  // identically-launched registrations can still answer differently with
  // nothing above saying so). Attribution, not reconciliation: when more
  // than one registration answered, the count slot below names which one
  // this is -- it does not compare them or flag disagreement, which is a
  // stage-2 concern with its own mechanism.
  const succeeded = probed.filter(
    (p): p is { reg: Registration; result: Extract<VerifiedIdentity, { kind: "answered" }> } =>
      p.result.kind === "answered"
  );
  const anyVerifiedEntry = succeeded[0];
  const anyVerified = anyVerifiedEntry?.result;

  // The single spec's own result, narrowed once here rather than re-indexed
  // (and re-narrowed) at every read below -- `specGroups[0].result.kind`
  // repeated inline does not stay narrowed across expressions.
  const soloResult = specGroups.length === 1 ? specGroups[0].result : undefined;

  // Nothing to spawn: a Claude.ai connector lives on Anthropic's servers, a
  // remote server answers over HTTP. Both are real MCP servers; neither is a
  // local process.
  /** What a registration launches, as the backend redacted it. */
  const launchOf = (r: { launchDisplay: string }) => r.launchDisplay;

  /* The reason this panel exists rather than nested rows: the same server can
     be wired differently by different hosts, and nothing else on the machine
     can see across them. Silent when they agree — a "no divergence" badge on
     every server would be noise. */
  const launches = new Set(server.registrations.map(launchOf).filter(Boolean));
  const launchesDiverge = launches.size > 1;

  /* The same finding for servers that are dialled rather than launched.
     `launches` above is built from `launchDisplay` and drops every empty
     one, so two direct remote registrations pointed at different endpoints
     could never make it true however far apart they were -- the list row
     said Conflicting (the backend compares fingerprints) and the panel that
     exists to explain the conflict said nothing. Bridged registrations are
     excluded: a bridge HAS a launch and is already counted above, and one
     bridge beside one direct sibling is the case the note further down
     covers rather than a divergence. */
  const remoteEndpoints = new Set(
    server.registrations
      .filter((r) => !r.bridged && !r.launchDisplay)
      .map((r) => r.transport)
      .filter(Boolean)
  );
  const endpointsDiverge = remoteEndpoints.size > 1;
  const diverges = launchesDiverge || endpointsDiverge;

  /* The Origin row's counterpart to `diverges` above: whether every
     registration resolves to the same origin, not just whether every launch
     does. `AssetDetail` puts an asset's origin in its Identity card;
     `McpServerDetail` used to put it inside every "Registered in" block
     instead, on the claim that this panel has no Identity card -- wrong,
     Identity & capabilities sits right above it, so a server with one
     registration (the common case) buried its origin under a level every
     other asset shows it above. When every registration agrees, the origin
     now renders once, in Identity & capabilities, and the per-registration
     line is dropped -- the same move `launchesDiverge` already makes for the
     launch line, and for the same reason: restating an agreeing value once
     per row was the noise it removed. Divergence keeps exactly today's
     per-registration rendering, silently: showing one value in Identity
     would assert it of every registration, which is false the moment they
     disagree. `originKeyOf` (above) is what "agree" means here. */
  const originsAgree = server.registrations.every(
    (reg) => originKeyOf(reg) === originKeyOf(server.registrations[0])
  );
  /* The one Origin row to show in Identity when every registration agrees --
     any registration's own origin/originBlocked works, since agreement means
     they all resolve to the same key; the first is simplest, the same
     "first wins" attribution the Identity section's verified fields already
     use below. Null both when the agreed state is "no origin at all"
     (nothing to show, matching `originRow`'s own null for that case) and
     when the registrations disagree. */
  const commonOriginView = originsAgree
    ? originRow(server.registrations[0].origin, server.registrations[0].originBlocked)
    : null;

  // `specGroups` already dedups by exact launchDisplay match (above), so
  // filtering out the empty-launch group here leaves exactly one entry per
  // distinct non-empty launch -- the same count `launches` reports. This is
  // what the aligned diff below iterates: comparing against an empty
  // baseline (a connector-ish registration with no command sorted first)
  // would show every token as differing for no real reason.
  const divergingGroups = specGroups.filter((g) => g.launchDisplay);

  /* `a8ba0c9` (backend) folds a registration reached through the local
     mcp-remote bridge to the same comparison key as a direct sibling of the
     same endpoint, so the pair never reaches `diverges` above -- a direct
     registration's `launchDisplay` is always empty (no dialect ever puts a
     URL into `command`/`args`), so it drops out of `launches` entirely and
     the bridged registration's own display is the only thing left standing.
     That is correct, but silent: nothing said why a bridge and a direct
     declaration of the same server were never flagged as a conflict.

     Fix round 1: the note this renders used to say the two registrations
     WERE the same server. That is not knowable here. `directRemoteRegs`
     matches ANY empty-launch registration by name -- a bridged "notion"
     and an unrelated direct "notion" at a different endpoint under a
     different host would produce the identical rendering, and the old copy
     asserted an identity nothing on this panel can confirm. The backend's
     `Agreement` verdict is what actually compares `url_fingerprint`
     (`mcp::agreement::comparison_key`), and it does not cross IPC to this
     component -- only to `McpServerRow` on the server list, which is where
     "they agree" carries real authority. Threading `url_fingerprint` (or
     the verdict itself) down to this panel would answer it properly, but
     `url_fingerprint` carries a locked invariant against being rendered,
     logged, or serialised (`dialect.rs`'s doc comment on the field) --
     loosening that is Karthik's call, parked, not made here.

     What the note says now is scoped to what IS true by construction: the
     bridge's relationship to its own endpoint. `unwrap_bridge` resolved it
     to the URL it proxies, so "this is a local bridge process, not a
     separate server" holds regardless of any sibling registration. It
     still renders only when the panel holds both shapes -- a bridge with
     no direct sibling (or vice versa) has nothing to contrast, and a real
     divergence already has its own warning above -- but that condition no
     longer needs to be watertight proof of shared identity, because the
     softened claim does not depend on it. */
  const bridgedRegs = server.registrations.filter((r) => r.bridged);
  const directRemoteRegs = server.registrations.filter((r) => !r.bridged && !r.launchDisplay);
  const showsBridgeNote = !diverges && bridgedRegs.length > 0 && directRemoteRegs.length > 0;

  /* The verdict card: one stated fact instead of leaving the reader to count
     registration rows and cross-reference config paths themselves. A lone
     host declaring the server twice is its own kind of surprise, worth
     naming beside -- not instead of -- whether the launches themselves
     agree. */
  /* Which engines declared it more than once, and how many did. The clause
     this feeds used to be a boolean spelled as a number -- any repeat at all
     rendered the literal word "twice", so three declarations by one engine
     read "twice", and two engines that each declared it twice read "the same
     engine" (found 2026-08-30). One shape, true of every case, is Karthik's
     ruling on the fix: the count of repeats is not stated, only that there
     were some and by how many engines. */
  const perHost = new Map<string, number>();
  for (const reg of server.registrations) {
    perHost.set(reg.host, (perHost.get(reg.host) ?? 0) + 1);
  }
  const repeatingEngines = [...perHost.values()].filter((n) => n > 1).length;
  const repeatClause =
    repeatingEngines === 0
      ? ""
      : repeatingEngines === 1
        ? ", more than once by the same engine"
        : `, more than once by ${repeatingEngines} engines`;
  const headline = `Declared ${regCount} times${repeatClause}`;
  const verdictWarns = diverges || repeatingEngines > 0;
  /* Host, or "host (config basename)" when that same host declares the
     server more than once -- otherwise a same-engine list reads as one
     voice repeated rather than as two separate declarations. */
  const labels = server.registrations.map((reg) =>
    server.registrations.filter((r) => r.host === reg.host).length > 1
      ? `${reg.host} (${basename(reg.configPath)})`
      : reg.host
  );
  // Only the agreeing case gets a sentence here. A diverging launch is
  // already explained beside the diff that shows which part differs
  // (Registered in, below) -- saying so twice was the defect this task
  // exists to remove, and this panel's rule is said once.
  const detail = !diverges
    ? `All ${regCount} launches agree — the same command from ${joinNames(labels)}.`
    : undefined;
  /* A run no single declaration can claim belongs to the server, not to a
     row -- the rows above stay silent and the verdict card says it once. Pids
     and hosts are deduplicated because every identical declaration carries
     the same match, and joined rather than counted: a figure on screen comes
     from the backend (`.claude/rules/invariants.md`). The reason is left at
     "nothing in the process says", not "the declarations are identical" --
     `detail` above has already said that, and this panel says a thing once. */
  const unattributedRuns = server.registrations
    .map((reg) => reg.running)
    .filter((run): run is NonNullable<typeof run> => !!run && !run.attributed);
  const runPids = [...new Set(unattributedRuns.map((run) => String(run.pid)))];
  const runHosts = [
    ...new Set(
      unattributedRuns
        .map((run) => run.spawningHost)
        .filter((host): host is string => !!host)
    ),
  ];
  const runningNote =
    runPids.length > 0
      ? `Running as ${runPids.length === 1 ? "pid" : "pids"} ${joinNames(runPids)}` +
        `${runHosts.length > 0 ? `, started by ${joinNames(runHosts)}` : ""}. ` +
        `Nothing in the process says which declaration it came from.`
      : undefined;

  /* Compare scrolls to the aligned launch diff two sections down; a ref
     rather than an anchor + hash because this is the panel's own scroll
     container jumping to its own content, not navigation the URL should
     remember. */
  const launchDiffRef = useRef<HTMLDivElement>(null);

  const isConnector = server.transport === "claude.ai";
  // Remote servers ARE verifiable now — dialled rather than spawned. Only a
  // Claude.ai connector has nothing Hanger can reach at all.
  const isRemote =
    !isConnector &&
    server.command.trim() === "" &&
    /^https?:\/\//.test(server.transport);

  /* Nothing here can be asked anything: a Claude.ai connector runs on
     Anthropic's servers, and a declaration with neither a command nor an
     http endpoint has no target at all. Asking anyway produces "Could not
     start ``" — a failure message the user never invited, arriving on its
     own the moment the panel opens. */
  const nothingToAsk = isConnector || (server.command.trim() === "" && !isRemote);

  /* Whether a launch is running, as far as this panel's own snapshot goes.
     `some`, not the first row: the registrations of one spec share a launch,
     so a process under any of them is the group's answer, and reading only
     the first row would miss the case where it is Claude Desktop's copy that
     is up. This is a HINT sent to the backend, not a safety decision — the
     snapshot can be missing or minutes old, so `cached_probe` confirms
     against the live process table before it starts anything. */
  const isRunning = (group: SpecGroup) => group.regs.some((reg) => !!reg.running);

  /* Ask about ONE launch at a time, and never one that has been asked already.

     One at a time is not politeness. A server whose hosts pin two different
     versions has two launches here, and firing both in the same tick starts
     two third-party processes simultaneously — for a port-bound or singleton
     server, the second takes the port or the token from the first, and the
     loser's EADDRINUSE is then written as that launch's answer for seven days.
     Verify could only ever start one at a time; asking on open must not be
     worse than the button it replaced. `verifying` covers the user's own
     clicks too, so a manual probe pauses the automatic ones rather than racing
     them.

     Keyed `${key}:${running}` rather than by key alone, so that a launch which
     was declined while running is asked again once it stops, and not before. A
     launch that already has an answer is never asked again either way. */
  const asked = useRef<Set<string>>(new Set());
  const unanswered = specGroups
    // Opening the panel never starts a launch every engine has switched off; one
    // with no switch entry counts as loaded, since Hanger cannot see otherwise.
    .filter((group) => !group.result && group.regs.some((reg) => switches?.[reg.key]?.item.state !== "off"))
    .map((group) => `${group.regs[0].key}:${isRunning(group)}`);
  // The dependency is the serialised request list, not the array: `specGroups`
  // is rebuilt every render and would re-run this on every keystroke
  // elsewhere in the tree. The ref makes a re-run harmless regardless, which
  // matters under StrictMode's double-invoked effects.
  const requests = unanswered.join("|");
  // A boolean, not a count — `no-frontend-counting` permits `names.length > 0`
  // and forbids assigning the length itself.
  const somethingInFlight = verifying.length > 0;
  useEffect(() => {
    if (!onAutoProbe || nothingToAsk || somethingInFlight) return;
    const next = (requests ? requests.split("|") : []).find(
      (request) => !asked.current.has(request)
    );
    if (!next) return;
    asked.current.add(next);
    const separator = next.lastIndexOf(":");
    onAutoProbe(next.slice(0, separator), next.slice(separator + 1) === "true");
  }, [requests, nothingToAsk, onAutoProbe, somethingInFlight]);

  return (
    <div data-testid="mcp-detail-root" className="flex-1 min-h-0 flex flex-col font-sans text-base-app text-ink-1">
      {/* No header of its own. The Flyout's chrome carries both the server
          name and the transport chip; this panel rendering either one again
          produced a visible duplicate. Twice now — the <h2> first, then the
          chip — so the rule is worth stating: the chrome owns identity, this
          component owns content. */}

      <UnderlineTabs
        tabs={[
          {
            id: "tools",
            label: "Tools",
            // Honest in the same single-spec case the section head's own
            // count slot below is honest in, and for the same reason --
            // more than one launch spec can mean more than one tool
            // surface, so a count here would claim to speak for a server
            // that has no one figure. The backend's own count, never
            // `.tools.length`: a probe's tool list can outrun what the
            // store paid to keep (`cost.toolCount` already reconciles that).
            count: soloResult?.kind === "answered" ? soloResult.cost?.toolCount : undefined,
          },
          { id: "details", label: "Details" },
        ]}
        active={tab}
        onChange={(id) => changeTab(id === "details" ? "details" : "tools")}
        ariaLabel="Inspector view"
      />

      {/* One scroll region for the whole panel, as in AssetDetail. The tools
          list used to cap itself at 240px, which meant two nested scrollbars
          and a list you could only read a sixth of at a time. */}
      <div className="flex-1 min-h-0 overflow-y-auto scroll-overlay">
        <OverlayThumb />
      {tab === "tools" ? (
        <div role="tabpanel" id="panel-tools" aria-labelledby="tab-tools">
        {/* What a request actually carries, ahead of the list that produced
            it. Only knowable once a probe has answered -- `cost` travels
            with the same handshake result the tool list itself came from,
            so nothing here can exist before that. The union's `failed` arm
            has no `cost` at all, so `kind === "answered"` is the whole
            check; `.cost` on top of that is still needed because it stays
            optional even on an answered probe. Before the narrowing, a
            failed probe still built a `cost` object (zeroed, over an empty
            tool list -- the backend did not special-case it), which is why
            a bare `.cost` truthy check would have drawn "0 of 0 tools carry
            one" for a server that never answered. */}
        {soloResult?.kind === "answered" && soloResult.cost && (
          <section className={SECTION}>
            {/* items-center, not items-baseline: the trigger is a glyph, and
                a glyph has no baseline to share with the eyebrow beside it. */}
            <div className="flex items-center justify-between gap-2 mb-2">
              <h3 className={sectionHeadClass}>Context per request</h3>
              <ContextNote />
            </div>
            <ContextPerRequest cost={soloResult.cost} />
          </section>
        )}
        <section className={SECTION}>
          <div className="flex items-baseline justify-between gap-2 mb-2">
            <h3 className={sectionHeadClass}>Tools</h3>
            {/* A tool count is honest in this slot only when the server has a
                single launch spec -- one launch means one tool surface, so
                the number can only ever mean one thing. With more than one
                spec, two registrations can expose two different tool
                surfaces, and one number here would read as the server's;
                each spec keeps its own count beside its own launch label
                instead (below), and this slot falls back to the registration
                count, which is true regardless of how many specs there are.
                Verify and Check-again live here too, in the single-spec case,
                for the same reason: with only one launch to act on, this slot
                is unambiguous, and Karthik's call (2026-08-18) is that the
                affordance belongs where the eye already is rather than below
                an otherwise-empty block. */}
            {/* `nothingToAsk`, not `!isConnector`: an empty-command declaration
                with no http endpoint has no program to start and no target to
                dial either, and the auto-probe already refuses it. Offering
                Verify anyway invited a click that could only ever produce
                "Could not start ``" and cache that failure. Same test on both
                surfaces, so they cannot disagree about whether the question is
                askable. */}
            {!nothingToAsk && specGroups.length === 1 ? (
              soloResult ? (
                <span className="inline-flex items-center gap-2">
                  <span className={COUNT}>
                    {soloResult.kind === "failed"
                      ? "—"
                      : soloResult.cost?.toolCount ?? soloResult.tools.length}
                  </span>
                  <CheckAgainButton
                    registrationKey={specGroups[0].regs[0].key}
                    verifying={verifying.includes(specGroups[0].regs[0].key)}
                    onVerify={onVerify}
                  />
                </span>
              ) : verifying.includes(specGroups[0].regs[0].key) ? (
                // Nothing. The panel asks on open now, so a control here would
                // read Verify, then Verifying…, then be replaced by a count,
                // three states inside a fast server's 200ms. The block below
                // says a probe is running, and only once it has run long
                // enough to be worth saying.
                null
              ) : (
                <VerifyButton
                  registrationKey={specGroups[0].regs[0].key}
                  onVerify={onVerify}
                />
              )
            ) : (
              <span className={COUNT}>
                {regCount === 1 ? "1 registration" : `${regCount} registrations`}
              </span>
            )}
          </div>
          {isConnector ? (
            // A connector runs on Anthropic's servers -- there is no local
            // process to spawn and nothing Hanger can dial, so this is the
            // whole Tools section regardless of anything else about it.
            <div className="border border-dashed border-line-2 rounded-inner px-[14px] py-[18px] flex flex-col gap-2 items-start">
              <p className={captionClass}>
                Runs on Anthropic&rsquo;s servers, not on this machine.
              </p>
              {/* A dead end should still point somewhere. There is no file to
                  open and nothing to verify, but the place this is managed is
                  knowable, so offer it rather than stopping at "nothing
                  local to inspect". */}
              {MANAGE_URL["claude-ai"] && (
                <button
                  type="button"
                  onClick={() => openUrl(MANAGE_URL["claude-ai"].url).catch(() => {})}
                  className="text-small border border-line-2 text-ink-2 px-2.5 py-px rounded-pill cursor-pointer hover:bg-plane-2 hover:text-ink-1 transition-colors duration-hover"
                >
                  {MANAGE_URL["claude-ai"].label} ↗
                </button>
              )}
            </div>
          ) : specGroups.length === 1 ? (
            // Nothing to disambiguate when every registration of this server
            // shares one launch, probed or not -- `specGroups` counts all of
            // them, not just the probed ones, so this branch and the labelled
            // one below always agree with how many specs the server actually
            // has.
            specGroups[0].result ? (
              // Count and Check-again moved up to the section header (above) --
              // one spec means that slot is unambiguous, so the block itself
              // is just the list, same shape as the section's simplest case.
              <div data-testid="tools-block">
                <ProbedToolList result={specGroups[0].result} />
              </div>
            ) : verifying.includes(specGroups[0].regs[0].key) ? (
              <ProbePending />
            ) : (
              <div className="border border-dashed border-line-2 rounded-inner px-[14px] py-[18px] flex flex-col gap-2 items-start">
                <p className={captionClass}>
                  {declined.includes(specGroups[0].regs[0].key)
                    ? DECLINED_RUNNING
                    : isRemote
                    ? "Asks the endpoint for its tool list. No credentials are sent."
                    : "Tools are only known by asking the server."}
                </p>
                {/* Verify itself now lives in the section header (above), not
                    here -- this explains why the list is empty; the header is
                    where the action to fill it lives. */}
              </div>
            )
          ) : (
            <div className="flex flex-col gap-3">
              {specGroups.map((group) => (
                <div key={group.key} data-testid="tools-block" className="flex flex-col gap-1.5">
                  <div className="flex items-center justify-between gap-2">
                    {/* The spec this block's tools came from -- the rule this
                        redesign exists to hold: a tool count never appears
                        without the launch that produced it. `key`, not
                        `launchDisplay`: a direct remote registration has no
                        launch, and an empty label beside a count is the same
                        unattributed number under a different name. */}
                    <span className={`${monoLabelClass} truncate`}>
                      {group.key}
                    </span>
                    {group.result && (
                      <span className="inline-flex items-center gap-2">
                        <span className={COUNT}>
                          {group.result.kind === "failed"
                            ? "—"
                            : group.result.cost?.toolCount ?? group.result.tools.length}
                        </span>
                        <CheckAgainButton
                          registrationKey={group.regs[0].key}
                          verifying={verifying.includes(group.regs[0].key)}
                          onVerify={onVerify}
                        />
                        {/* This block has no heading of its own, so the note
                            hangs from the nearest row that owns its figures --
                            beside the count it explains. Gated on exactly what
                            gates the ledger below, or a failed probe would
                            offer an explanation of numbers it never drew. */}
                        {group.result.kind === "answered" && group.result.cost && <ContextNote />}
                      </span>
                    )}
                  </div>
                  {/* Which registrations share this spec -- host + tier, not
                      the path, same convention the old per-registration label
                      used. Plural when more than one host launches it
                      identically. */}
                  <span className={`${monoLabelClass} truncate`}>
                    {group.regs.map((r) => `${r.host} · ${r.tier}`).join(", ")}
                  </span>
                  {/* Same `kind` check as the single-spec ledger above: the
                      union's `failed` arm has no `cost` at all, so this can
                      no longer read a zeroed one for a probe that never
                      answered. `group.result` is set regardless of outcome
                      (first member wins until a success arrives). */}
                  {group.result?.kind === "answered" && group.result.cost && (
                    <ContextPerRequest cost={group.result.cost} />
                  )}
                  {group.result ? (
                    <ProbedToolList result={group.result} />
                  ) : verifying.includes(group.regs[0].key) ? (
                    <ProbePending />
                  ) : (
                    <>
                      {/* Same explanation as the single-spec block above, per
                          launch: one spec of a server can be running while
                          another sits idle. */}
                      {declined.includes(group.regs[0].key) && (
                        <p className={captionClass}>{DECLINED_RUNNING}</p>
                      )}
                      <VerifyButton
                        registrationKey={group.regs[0].key}
                        onVerify={onVerify}
                      />
                    </>
                  )}
                </div>
              ))}
            </div>
          )}
        </section>
        </div>
      ) : tab === "details" ? (
        <div role="tabpanel" id="panel-details" aria-labelledby="tab-details">
        <UsageSection usage={usage} noun="server" />
        <section className={SECTION}>
          <div className="flex items-baseline justify-between gap-2 mb-2">
            <h3 className={sectionHeadClass}>Identity & capabilities</h3>
            <span className={COUNT}>
              {anyVerified
                ? `verified ${relativeTime(anyVerified.verifiedAt)}${
                    // More than one registration answered, so this could be any
                    // of them -- name whose result is showing, same "host ·
                    // tier" convention the Tools section uses below.
                    succeeded.length > 1
                      ? ` · ${anyVerifiedEntry.reg.host} · ${anyVerifiedEntry.reg.tier}`
                      : ""
                  }`
                : "unknown"}
            </span>
          </div>
          {(commonOriginView || anyVerified) && (
            <ListCard>
              {/* Origin, first -- the same position AssetDetail's Identity
                  card gives it. Rendered only when every registration agrees
                  (`commonOriginView`, computed above beside `diverges`); a
                  divergent server keeps its per-registration Origin lines in
                  "Registered in" below instead, and this card has nothing to
                  say about it. Same disclosure shape as AssetDetail's own
                  Origin row -- "Installed" included here, unlike the
                  per-registration line's inline summary below, because that
                  omission existed only to keep a compact per-row line from
                  growing a third fact; a disclosure has room for all three. */}
              {commonOriginView && (
                <>
                  <ListCardRow
                    data-testid="identity-row-origin"
                    icon={<ArrowDownTrayIcon size={14} aria-hidden="true" />}
                    label="Origin"
                    wide={<OriginValue origin={commonOriginView} variant="identity" />}
                    trailing={
                      commonOriginView.subRows.length > 0 ? (
                        <button
                          type="button"
                          data-testid="origin-disclosure"
                          aria-expanded={originOpen}
                          aria-label={originOpen ? "Hide origin details" : "Show origin details"}
                          onClick={() => setOriginOpen((v) => !v)}
                          className="p-1 -m-1 text-ink-3 hover:text-ink-1 transition-colors duration-hover cursor-pointer"
                        >
                          <ChevronDownIcon
                            size={12}
                            aria-hidden="true"
                            className={
                              originOpen
                                ? "rotate-180 transition-transform duration-hover"
                                : "transition-transform duration-hover"
                            }
                          />
                        </button>
                      ) : undefined
                    }
                  />
                  {originOpen &&
                    commonOriginView.subRows.map((r) => (
                      <div
                        key={r.label}
                        data-testid="origin-sub-row"
                        className="flex items-center gap-2.5 pl-9 pr-3 py-[9px] min-h-9 bg-card"
                      >
                        <span className={`min-w-0 flex-1 ${rowLabelClass}`}>{r.label}</span>
                        <span className={`ml-auto shrink-0 ${r.mono ? rowMonoClass : rowValueClass}`}>
                          {r.value}
                        </span>
                      </div>
                    ))}
                </>
              )}
              {anyVerified && (
                <>
                  {anyVerified.serverVersion && (
                    <ListCardRow
                      data-testid="identity-row-server"
                      icon={<TagIcon size={14} aria-hidden="true" />}
                      label="Server"
                      value={anyVerified.serverVersion}
                    />
                  )}
                  {anyVerified.protocolVersion && (
                    <ListCardRow
                      data-testid="identity-row-protocol"
                      icon={<SignalIcon size={14} aria-hidden="true" />}
                      label="Protocol"
                      value={`MCP ${anyVerified.protocolVersion}`}
                    />
                  )}
                  <ListCardRow
                    data-testid="identity-row-transport"
                    icon={<ArrowPathRoundedSquareIcon size={14} aria-hidden="true" />}
                    label="Transport"
                    value={server.transport}
                  />
                  <ListCardRow
                    data-testid="identity-row-tools"
                    icon={<WrenchScrewdriverIcon size={14} aria-hidden="true" />}
                    label="Tools"
                    wide={anyVerified.capabilities.includes("tools") ? "offered" : "not offered"}
                  />
                  <ListCardRow
                    data-testid="identity-row-resources"
                    icon={<ArchiveBoxIcon size={14} aria-hidden="true" />}
                    label="Resources"
                    wide={anyVerified.capabilities.includes("resources") ? "offered" : "not offered"}
                  />
                  <ListCardRow
                    data-testid="identity-row-prompts"
                    icon={<ChatBubbleOvalLeftIcon size={14} aria-hidden="true" />}
                    label="Prompts"
                    wide={anyVerified.capabilities.includes("prompts") ? "offered" : "not offered"}
                  />
                </>
              )}
            </ListCard>
          )}
          {!anyVerified && (
            <p className={captionClass}>
              Version, protocol revision and capabilities are only knowable by handshake. Nothing on
              disk records them.
            </p>
          )}
        </section>

        {/* The verdict, stated once: how many declarations, whether they
            agree, and the two actions that follow from either answer. Only
            worth a card once there is more than one registration to compare
            -- a lone declaration has nothing to agree or disagree with
            itself. */}
        {regCount >= 2 && (
          <section className={SECTION}>
            <ListCard>
              <div
                className="flex flex-col gap-[3px] px-3 py-[9px] text-small"
                data-testid="verdict-card"
              >
                <span className="flex items-center gap-2">
                  <i
                    aria-hidden="true"
                    className={`w-2 h-2 rounded-pill shrink-0 not-italic ${
                      verdictWarns ? "bg-state-warning" : "bg-state-success"
                    }`}
                  />
                  <span className="font-medium">{headline}</span>
                </span>
                {detail && (
                  <span className={captionClass}>{detail}</span>
                )}
                {runningNote && (
                  <span className={captionClass} data-testid="verdict-running">
                    {runningNote}
                  </span>
                )}
              </div>
            </ListCard>
            <div className={`${miniSetClass} mt-2`}>
              {diverges && (
                <button
                  type="button"
                  className={miniBtnClass}
                  onClick={() => launchDiffRef.current?.scrollIntoView?.({ block: "nearest" })}
                >
                  <ArrowsRightLeftIcon size={13} aria-hidden="true" />
                  Compare
                </button>
              )}
              <button
                type="button"
                className={miniBtnClass}
                onClick={() => onOpenConfig(server.registrations[0].configPath)}
              >
                <DocumentTextIcon size={13} aria-hidden="true" />
                Open config
              </button>
            </div>
          </section>
        )}

        <section className={SECTION}>
          <div className="flex items-baseline justify-between gap-2 mb-2">
            <h3 className={sectionHeadClass}>Registered in</h3>
            <span className={COUNT}>
              {`${regCount} ${regCount === 1 ? "registration" : "registrations"}`}
            </span>
          </div>
          <ListCard>
            {server.registrations.map((reg, i) => {
              // Origin is per registration, not per server: `buildMcpServerView`
              // groups by name, so the same server can be a plugin-store
              // delivery under one host's config and a bare launch under
              // another's. Rendered only when there is something to say --
              // `originRow` returns null for the ordinary case of no origin
              // found, and restating that on every row would be the same
              // noise the launch line above was trimmed of.
              //
              // Suppressed entirely when every registration agrees
              // (`originsAgree`, computed beside `diverges` above): the
              // agreed value renders once, in Identity & capabilities,
              // instead, and repeating it here would be that same noise
              // under a different name. Costs nothing in the ordinary
              // no-origin case either -- `originRow` already returns null
              // there, so this line changed nothing on screen for it.
              const originView = originsAgree ? null : originRow(reg.origin, reg.originBlocked);
              // Named only two facts on purpose (commit, delivering plugin) --
              // the install date lives in the Origin row's own disclosure
              // elsewhere and would be one fact too many for a compact line.
              const deliveryFacts = originView?.subRows.filter((r) => r.label !== "Installed") ?? [];
              // This registration's item in its engine's context, once that
              // engine has answered. Absent for a project or local row, a
              // host with no engine id, and before the first reply.
              const sw = switches?.[reg.key];
              // The engine this row's name links to on Global: only one
              // the overview card lists. A project or local row has no
              // engine id, so it names its host in plain text.
              const linkEngine =
                onOpenEngine && reg.engineId && linkedEngines?.includes(reg.engineId) ? reg.engineId : null;
              return (
              <div
                key={`${reg.configPath}-${i}`}
                className="flex flex-col gap-[3px] px-3 py-[9px] text-small"
                data-testid="registration-row"
              >
                <span className="flex items-center gap-2 min-w-0">
                  {/* reg.host is the display name (hostLabel); the map resolves names too. */}
                  {linkEngine ? (
                    <button type="button" onClick={() => onOpenEngine?.(linkEngine)} className={engineLinkClass}>
                      <EngineLabel engineKey={reg.host} className="text-small font-medium">
                        <span className="underline-offset-2 group-hover:underline">{reg.host}</span>
                      </EngineLabel>
                    </button>
                  ) : (
                    <EngineLabel engineKey={reg.host} className="text-small font-medium">
                      {reg.host}
                    </EngineLabel>
                  )}
                  <span className="ml-auto text-small text-ink-3">
                    {reg.tier}
                  </span>
                  {/* Named by engine and file, not by the server: the server
                      is this panel's title, and one engine can declare it in
                      two files, which would be two buttons with one name. */}
                  {sw &&
                    (sw.item.read_only === null ? (
                      <button
                        type="button"
                        aria-pressed={sw.item.state === "on"}
                        aria-label={`${sw.engineName}, ${reg.configPath}`}
                        disabled={sw.busy}
                        onClick={() => onSwitch?.(reg.key)}
                        className={switchBtnClass}
                      >
                        <LayerSwitch on={sw.item.state === "on"} />
                      </button>
                    ) : (
                      <span className={`shrink-0 w-[26px] text-right ${captionClass}`}>
                        {stateLabel(sw.item.state)}
                      </span>
                    ))}
                  {sw && sw.item.read_only === null && entryActions && (
                    <OverflowMenu
                      trigger={(triggerProps) => (
                        <button
                          type="button"
                          aria-label={`More actions, ${sw.engineName}, ${reg.configPath}`}
                          className="shrink-0 p-1 rounded-pill grid place-items-center text-ink-3 hover:bg-plane-2 hover:text-ink-1 transition-colors duration-hover cursor-pointer"
                          {...triggerProps}
                        >
                          <EllipsisVerticalIcon size={14} aria-hidden="true" />
                        </button>
                      )}
                      ariaLabel={`Actions for ${sw.engineName}, ${reg.configPath}`}
                      align="right"
                      className="min-w-[184px] p-1"
                    >
                      {() => (
                        <>
                          <DropdownMenuItem onClick={() => entryActions.onCopy(reg.key)} className={menuActionClass}>
                            <span>Copy to…</span>
                          </DropdownMenuItem>
                          {sw.canAdd && (
                            <DropdownMenuItem onClick={() => setConfirmingRemove(reg.key)} className={menuActionClass}>
                              <span>Remove</span>
                            </DropdownMenuItem>
                          )}
                        </>
                      )}
                    </OverflowMenu>
                  )}
                </span>
                {sw && entryActions && confirmingRemove === reg.key && (
                  <div className="flex flex-col gap-1.5 py-1" data-testid="remove-confirm">
                    <span className={captionClass}>
                      {removeConfirmLine({ server: sw.item.name, engine: sw.engineName })}
                    </span>
                    <div className="flex gap-2">
                      <button
                        type="button"
                        className={miniBtnClass}
                        onClick={() => {
                          setConfirmingRemove(null);
                          entryActions.onRemove(reg.key);
                        }}
                      >
                        Remove
                      </button>
                      <button type="button" className={miniBtnClass} onClick={() => setConfirmingRemove(null)}>
                        Cancel
                      </button>
                    </div>
                  </div>
                )}
                <div className="flex items-center gap-1.5 min-w-0">
                  <span className={`${monoLabelClass} truncate flex-1`}>
                    {reg.configPath}
                  </span>
                  {/* Naming a file without letting you reach it is the same dead
                      end the connector state had. */}
                  <Tooltip label="Reveal in Finder" placement="bottom">
                    <button
                      type="button"
                      aria-label={`Reveal ${reg.configPath}`}
                      onClick={() => revealItemInDir(reg.configPath).catch(() => {})}
                      className="shrink-0 p-1 rounded-pill grid place-items-center text-ink-3 hover:bg-plane-2 hover:text-ink-1 transition-colors duration-hover cursor-pointer"
                    >
                      <RevealInFileManagerIcon size={13} aria-hidden="true" />
                    </button>
                  </Tooltip>
                </div>
                {sw && sw.item.read_only !== null && (
                  <span className={captionClass}>
                    {readOnlyLine(sw.item.read_only, {
                      engine: sw.engineName,
                      server: sw.item.name,
                      file: sw.item.config_path,
                    })}
                  </span>
                )}
                {originView && (
                  <div className="flex items-center gap-1.5 min-w-0" data-testid="registration-origin">
                    <OriginValue origin={originView} variant="registration" />
                  </div>
                )}
                {deliveryFacts.length > 0 && (
                  <span className={captionClass} data-testid="registration-origin-detail">
                    {deliveryFacts.map((r) => `${r.label} ${r.value}`).join(" · ")}
                  </span>
                )}
                {/* What it launches -- only when hosts disagree about it. An
                    agreeing launch is already implied by every sibling row
                    saying nothing, and restating it three times over was the
                    noise this task removes; said once (2026-08-22), it comes
                    back the moment there is something to compare it against. */}
                {diverges && launchOf(reg) && (
                  <span className="font-mono text-small truncate text-state-warning">
                    {launchOf(reg)}
                  </span>
                )}
                {/* This registration's own probe result, once one exists.
                    Absent for a Claude.ai connector -- there is nothing local
                    to spawn, so it is never probed. */}
                {!isConnector && (
                  <RegistrationVerifyStatus result={verified?.[reg.key]} />
                )}
                {/* Shown only when true. Most servers are started on demand, so
                    "not running" is the normal state and badging every row with
                    it would read as an error rather than as information. */}
                {reg.running?.attributed && (
                  <span className="font-mono text-small text-state-success">
                    {`running · pid ${reg.running.pid}`}
                    {reg.running.spawningHost ? ` · ${reg.running.spawningHost}` : ""}
                  </span>
                )}
              </div>
              );
            })}
          </ListCard>
          {endpointsDiverge && (
            <p className="text-small text-state-warning leading-caption mt-2">
              These hosts reach {server.name} at different endpoints. Whichever you are using
              decides which server answers.
            </p>
          )}
          {launchesDiverge && (
            <>
              <p className="text-small text-state-warning leading-caption mt-2">
                These hosts launch {server.name} differently. Whichever you are using decides
                which version you get.
              </p>
              {/* The prose above says THAT the launches differ; this says
                  WHERE. Kept beneath rather than replacing it -- the sentence
                  still answers "should I care" at a glance, and the aligned
                  lines answer "which part" for anyone who reads on. Diffed
                  against the FIRST diverging spec only, the same "first wins"
                  attribution the Identity section above already uses -- not
                  an N-way alignment matrix. For the common two-host case this
                  is the whole picture; for three or more, every comparison
                  shares one baseline rather than comparing every pair. */}
              <div ref={launchDiffRef} data-testid="launch-diff" className="flex flex-col gap-2 mt-2">
                {divergingGroups.slice(1).map((group) => {
                  const diff = diffLaunch(divergingGroups[0].launchDisplay, group.launchDisplay);
                  const label = (g: SpecGroup) => g.regs.map((r) => `${r.host} · ${r.tier}`).join(", ");
                  return (
                    <div
                      key={group.launchDisplay}
                      className="border border-line rounded-inner px-[11px] py-[9px] flex flex-col gap-1.5"
                    >
                      <LaunchDiffLine label={label(divergingGroups[0])} tokens={diff.a} />
                      <LaunchDiffLine label={label(group)} tokens={diff.b} />
                    </div>
                  );
                })}
              </div>
            </>
          )}
          {showsBridgeNote && (
            <p data-testid="bridge-note" className={`${captionClass} mt-2`}>
              One of these registrations reaches {server.name} through mcp-remote, a local bridge
              process, not a separate MCP server. It forwards to whatever endpoint it is configured
              with. Whether that matches another registration here is what the server list&rsquo;s
              agreement reading settles, not this panel.
            </p>
          )}
        </section>

        {server.envKeys.length > 0 && (
          <section className={SECTION}>
            <div className="flex items-baseline justify-between gap-2 mb-2">
              <h3 className={sectionHeadClass}>Environment</h3>
              <span className={COUNT}>{server.envKeys.length}</span>
            </div>
            <ListCard>
              {server.envKeys.map((key) => (
                <ListCardRow
                  key={key}
                  icon={<KeyIcon size={14} aria-hidden="true" />}
                  label={<span className="font-mono">{key}</span>}
                />
              ))}
            </ListCard>
            <p className={`${captionClass} mt-2`}>
              Names only. Hanger reads a value just to check it for secret patterns, and never keeps or shows it.
            </p>
          </section>
        )}
        </div>
      ) : null}
      </div>
    </div>
  );
}

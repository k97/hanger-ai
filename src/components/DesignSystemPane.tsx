import { useEffect, useRef, useState, type ComponentType, type ReactNode } from "react";
import { MessageScroller } from "@shadcn/react/message-scroller";
import GelMeter from "./GelMeter";
import ReadingProgress from "./ReadingProgress";
import MechanismGlyph, { type MechanismWord } from "./MechanismGlyph";
import EngineReachTiles from "./EngineReachTiles";
import EngineLabel from "./EngineLabel";
import BrandIcon from "./BrandIcon";
import CategoryFilterCards, { type CategoryType } from "./CategoryFilterCards";
import DisclosureBanner from "./DisclosureBanner";
import Tooltip from "./Tooltip";
import GroupHead from "./GroupHead";
import { repoRowDetail, repoRowFigure } from "../utils/listRowCopy";
import ListRow from "./ListRow";
import { LinkStateLegend } from "./SummaryStrip";
import OverviewCard, { type OverviewCardProps } from "./OverviewCard";
import OverviewPopover from "./OverviewPopover";
import OverviewHost from "./OverviewHost";
import { ScanStatusIndicator } from "./ScanStatusIndicator";
import HangerMark from "./HangerMark";
import { Tabs, TabsContent, TabsIndicator, TabsList, TabsTrigger } from "./ui/tabs";
import { Popover, PopoverContent, PopoverTrigger } from "./ui/popover";
import { HoverCard, HoverCardContent, HoverCardTrigger } from "./ui/hover-card";
import { Toggle } from "./ui/toggle";
import { Switch } from "./ui/switch";
import { Tooltip as UiTooltip, TooltipContent, TooltipTrigger } from "./ui/tooltip";
import UnderlineTabs from "./UnderlineTabs";
import ViewControl, { type ServerGrouping, type ServerSort } from "./ViewControl";
import OverflowMenu from "./OverflowMenu";
import AddServerPane from "./AddServerPane";
import AddServerScreen, { type AddScreenApi } from "./AddServerScreen";
import EngineTickRows, { SaveIn } from "./EngineTickRows";
import PasteBox from "./PasteBox";
import ResultRows from "./ResultRows";
import ReadBackCard from "./ReadBackCard";
import RegistrySearch, { type RegistryApi } from "./RegistrySearch";
import { PASTE_EXAMPLES } from "../utils/addScreenCopy";
import { parsePaste, type PasteReading } from "../utils/pasteServer";
import type { AddEngine as AddEngineRef, NewServer, RegistrySearch as RegistryAnswer } from "../types/newServer";
import { DropdownMenuItem, DropdownMenuSeparator } from "./ui/dropdown-menu";
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from "./ui/collapsible";
import { Separator } from "./ui/separator";
import CollapsibleGroup from "./CollapsibleGroup";
import InfoPopover from "./InfoPopover";
import FindingChip from "./FindingChip";
import FindingPopover from "./FindingPopover";
import InspectorCap from "./InspectorCap";
import AssetActions from "./AssetActions";
import ListCard, { ListCardRow } from "./ListCard";
import ReachCard from "./ReachCard";
import UsageSection from "./UsageSection";
import { unusedDisabledReason } from "../utils/usageCopy";
import ReviewPillActions from "./ReviewPillActions";
import OriginValue from "./OriginValue";
import ScanStamp from "./ScanStamp";
import OverlayThumb from "./OverlayThumb";
import NotLoadedGroup from "./NotLoadedGroup";
import KeptSkillsGroup from "./KeptSkillsGroup";
import GroupTicks, { groupHead, type TickGroup } from "./GroupTicks";
import KeptSkillDetail from "./KeptSkillDetail";
import GhSkillUpdate from "./GhSkillUpdate";
import HangerSkillUpdate from "./HangerSkillUpdate";
import { SearchPalettePanel } from "./SearchPalette";
import { SwitchNoticePill } from "./SwitchNotice";
import { RecentChanges } from "./RecentChanges";
import { PluginsList } from "./PluginsPane";
import { PresetMenu, ProfileControl } from "./ProfileControl";
import { ProfilePreview } from "./ProfilePreview";
import ProposalPill from "./ProposalPill";
import ProposalBand from "./ProposalBand";
import SkillInstallCard from "./SkillInstallCard";
import { AskBarView, sendButtonClass } from "./AskBarView";
import { AskActions } from "./AskActions";
import { AskText } from "./AskText";
import { AskSteps } from "./AskSteps";
import type { AgentSetup } from "../types/agent";
import ModelPicker, { type ModelLists } from "./ModelPicker";
import { Reference } from "./AgentReference";
import { PromptInput, PromptInputBody, PromptInputFooter, PromptInputSubmit, PromptInputTextarea } from "./ui/prompt-input";
import { Tool, ToolHeader } from "./ui/tool";
import { Conversation, ConversationContent, ConversationEmptyState } from "./ui/conversation";
import { Message, MessageContent } from "./ui/message";
import { Confirmation, ConfirmationAction, ConfirmationActions, ConfirmationRequest, ConfirmationTitle } from "./ui/confirmation";
import LayerSwitch from "./LayerSwitch";
import AllEnginesSwitch from "./AllEnginesSwitch";
import HeaderSwitch from "./HeaderSwitch";
import MarkdownDoc from "./MarkdownDoc";
import type { Block } from "../utils/skillDocument";
import { captionClass, groupLabelClass, rowValueClass, sectionHeadClass } from "./typeRoles";
import { miniBtnClass, miniBtnFillClass, miniBtnTonalClass, miniSetClass } from "./miniButton";
import * as Icons from "./icons";
import {
  CodeBracketIcon,
  Cog6ToothIcon,
  ComputerDesktopIcon,
  Disc3Icon,
  DocumentIcon,
  EllipsisVerticalIcon,
  ExclamationTriangleIcon,
  AdjustmentsHorizontalIcon,
  PuzzlePieceIcon,
  HomeIcon,
  ClockIcon,
  FolderClockIcon,
  FolderIcon,
  FolderSymlinkIcon,
  GaugeIcon,
  LinkIcon,
  PanelRightIcon,
  RotateCcwIcon,
  SearchIcon,
  Square2StackIcon,
  SwatchIcon,
  strokeFor,
} from "./icons";
import { BRAND_IDS } from "../data/brands";
import EmptyState from "./EmptyState";
import EditorPicker from "./EditorPicker";
import EditorSetting from "./EditorSetting";
import SettingsPane from "./SettingsPane";
import SettingsSection from "./SettingsSection";
import SettingsGroup from "./SettingsGroup";
import SettingsRow from "./SettingsRow";
import SettingsNav from "./SettingsNav";
import { AiKeysSectionView } from "./settings/AiKeysSection";
import engineStatusReply from "../__tests__/fixtures/engineStatusReply.json";
import type { EngineStatusReply } from "../types/engineStatus";
import type { StateFilter } from "../utils/linkStateCounts";
import { skillStateLabel, skillSwitchLabel } from "../utils/switchCopy";
import {
  type DesignSectionId,
  SAMPLE_ASSET,
  SAMPLE_ASSET_BROKEN,
  SAMPLE_ASSET_DRIFTED,
  SAMPLE_CATEGORY_COUNTS,
  SAMPLE_COUNTS,
  SAMPLE_EDITORS,
  SAMPLE_FINDINGS,
  SAMPLE_FINDING_LINES,
  SAMPLE_ENGINES,
  SAMPLE_ENGINE_STRIP,
  SAMPLE_REPO_CALLED_HERE,
  SAMPLE_REPO_ENGINE_COUNTS,
  SAMPLE_OVERVIEW_ENGINES,
  SAMPLE_NOT_LOADED,
  SAMPLE_ORIGIN,
  SAMPLE_ORIGIN_BLOCKED,
  SAMPLE_REACH,
  SAMPLE_USAGE,
  SAMPLE_USAGE_PROGRESS,
  sampleTileSwitch,
  SAMPLE_REVIEW,
  SAMPLE_REVIEW_ISSUE,
  SAMPLE_SCAN_STATUS,
  SAMPLE_SEARCH_HITS,
  SAMPLE_SEGMENTS,
  SAMPLE_SWITCH_NOTICES,
  SAMPLE_PENDING,
  SAMPLE_INSTALL_PROPOSAL,
  SAMPLE_PROPOSALS,
  sampleReadInstallFile,
  SAMPLE_ASK_STATES,
  SAMPLE_ASK_NOW,
  SAMPLE_ASK_SUGGESTIONS,
  SAMPLE_ASK_ALL_SUGGESTIONS,
  SAMPLE_CONVERSATION_LINES,
  type AskState,
  SAMPLE_AGENT_ASSETS,
  SAMPLE_AGENT_PENDING,
  sampleAgentEngine,
  SAMPLE_ALL_ENGINES_HEADERS,
  SAMPLE_SKILL_HEADERS,
  SAMPLE_KEPT_SKILLS,
  SAMPLE_KEPT_SKILLS_SELECTED,
  SAMPLE_KEPT_SKILL_DETAILS,
  SAMPLE_RECENT_CHANGES,
  SAMPLE_PLUGINS,
  SAMPLE_PLUGINS_NOT_INSTALLED,
  SAMPLE_PRESETS,
  SAMPLE_PRESET_PLAN,
  SAMPLE_GH_SKILL,
  SAMPLE_HANGER_SOURCE,
  SAMPLE_UPDATE_PROPOSAL,
  SAMPLE_TABS,
  SAMPLE_AI_KEYS_API,
  SAMPLE_ASK_MODELS,
  AGENT_AUTO,
  AGENT_NO_KEY,
  AGENT_ONE_KEY,
  AGENT_TWO_KEYS,
} from "../data/designSystemFixtures";

interface DesignSystemPaneProps {
  /** The section the sidebar chose; the page scrolls to it. */
  section: DesignSectionId;
}

/* ── Runtime token reading ────────────────────────────────────────────────
   Values come from the running theme, never from source: the page has no
   hex to fall out of date, and a swatch reads whatever the app is actually
   painting. The observer follows the `dark` class on the root, so a theme
   flip in Settings re-reads without a prop. */
function useTokenValue(name: string): string {
  const [value, setValue] = useState("");
  useEffect(() => {
    if (typeof window === "undefined" || typeof getComputedStyle !== "function") return;
    const read = () =>
      setValue(getComputedStyle(document.documentElement).getPropertyValue(name).trim());
    read();
    if (typeof MutationObserver === "undefined") return;
    const observer = new MutationObserver(read);
    observer.observe(document.documentElement, { attributes: true, attributeFilter: ["class"] });
    return () => observer.disconnect();
  }, [name]);
  return value;
}

function Swatch({ token, note, gradient }: { token: string; note?: string; gradient?: boolean }) {
  const value = useTokenValue(token);
  return (
    <div className="flex items-center gap-3 min-w-0">
      <span
        aria-hidden="true"
        className="w-9 h-9 shrink-0 rounded-inner border border-line"
        style={gradient ? { backgroundImage: `var(${token})` } : { background: `var(${token})` }}
      />
      <span className="min-w-0">
        <span className="block font-mono text-small text-ink-1 truncate">{token}</span>
        <span className="block font-mono text-micro text-ink-3 truncate" title={value}>
          {value || "—"}
          {note ? <span className="font-sans"> · {note}</span> : null}
        </span>
      </span>
    </div>
  );
}

function TokenValue({ token }: { token: string }) {
  const value = useTokenValue(token);
  return <span className="font-mono text-micro text-ink-3">{value || "—"}</span>;
}

/* ── Page furniture ─────────────────────────────────────────────────────── */
const eyebrowClass =
  "font-flex text-micro font-medium tracking-[.06em] uppercase text-ink-3";

function Section({
  id,
  label,
  lede,
  children,
}: {
  id: DesignSectionId;
  label: string;
  lede: string;
  children: ReactNode;
}) {
  return (
    <section id={`ds-${id}`} aria-labelledby={`ds-${id}-heading`} className="pt-7 first:pt-2">
      <div className={`flex items-center gap-2.5 px-3 pb-2 ${eyebrowClass}`}>
        <h2 id={`ds-${id}-heading`}>{label}</h2>
        <i className="flex-1 h-px bg-line" />
      </div>
      <p className="px-3 pb-4 text-small text-ink-2 leading-[1.55] max-w-[74ch]">{lede}</p>
      <div className="px-3 flex flex-col gap-5">{children}</div>
    </section>
  );
}

/** One rendered thing with its provenance. `sample` marks fixture-fed
 *  renderings so a figure on this page is never read as the machine.
 *  `unclipped` is for a specimen whose menu or popover opens below its
 *  trigger: the box's scroll container would otherwise swallow it. */
const SAMPLE_AGENT_HOST = {
  resolveAsset: (id: string) => SAMPLE_AGENT_ASSETS[id] ?? null,
  resolveEngine: sampleAgentEngine,
  pending: SAMPLE_AGENT_PENDING,
};

/** What an answer's text block can hold, for the AskText specimen: the shapes the document parser reads. */
const ASK_TEXT_SAMPLE = [
  "Two engines read it: **the first** from `~/.first/skills` and **the second** from `~/.second/skills`.",
  "- The first engine\n- The second engine\n  - through a symlink",
  "| Engine | Reads it |\n| --- | --- |\n| First | yes |\n| Second | yes |",
  "```sh\nls ~/.first/skills\nls ~/.second/skills\n```",
  "More in [the docs](https://example.com/docs/skills).",
].join("\n\n");

/** An answer written to do harm. Every piece must come out as text. The words are split where a scan would trip on them. */
const ASK_TEXT_HOSTILE = [
  '<script>steal(1)</script> <img src=x onerror="steal(2)">',
  "[a](javascript:" + "alert" + "(1)) ![x](https://evil.example/p.png) [d](data:text/html;base64,AAAA)",
  "pay\u202Ecod.exe",
].join("\n\n");

/** One state of the Ask bar: the real `AskBarView` in a relative, fixed-height box, because the bar is
 *  `absolute` at the foot of the main column and needs a column to sit in. Every handler does nothing. */
function AskBarSpecimen({ s }: { s: AskState }) {
  const fieldRef = useRef<HTMLTextAreaElement | null>(null);
  return (
    <div className="flex max-w-[46rem] flex-col gap-2">
      <span className="font-flex text-micro text-ink-3">{s.label}</span>
      <div data-testid={`ask-state-${s.id}`} className={`relative w-full overflow-hidden rounded-control border border-line ${s.open && s.expanded ? "bg-page" : "bg-sidebar"} ${s.box}`}>
        <AskBarView
          {...SAMPLE_AGENT_HOST}
          open={s.open}
          expanded={s.expanded ?? false}
          subjectName="writing-great-skills"
          setup={s.setup}
          setupFailed={false}
          turns={s.turns}
          startError={null}
          question=""
          suggestions={SAMPLE_ASK_SUGGESTIONS}
          allSuggestions={SAMPLE_ASK_ALL_SUGGESTIONS}
          threads={s.threads ?? []}
          now={SAMPLE_ASK_NOW}
          fieldRef={fieldRef}
          onDecide={() => {}}
          isBusy={() => false}
          onOpenSettings={() => {}}
          onOpen={() => {}}
          onQuestion={() => {}}
          onSend={() => {}}
          onStop={() => {}}
          onNewChat={() => {}}
          onToggleExpand={() => {}}
          onOpenThread={() => {}}
          onPick={() => {}}
          models={SAMPLE_ASK_MODELS}
          onRetry={() => {}}
          onCheckAgain={() => {}}
        />
      </div>
    </div>
  );
}

/** The model picker's chip in six states; each menu opens on a click and every pick does nothing. */
function ModelPickerSpecimen() {
  const fieldRef = useRef<HTMLTextAreaElement | null>(null);
  const draw = (label: string, setup: AgentSetup, models: ModelLists) => (
    <div className="flex flex-col gap-2">
      <span className="font-flex text-micro text-ink-3">{label}</span>
      <ModelPicker setup={setup} models={models} live={false} fieldRef={fieldRef} onOpen={() => {}} onPick={() => {}} onAuto={() => {}} onOpenSettings={() => {}} />
    </div>
  );
  return (
    <div className="flex flex-wrap gap-x-8 gap-y-4">
      {draw("Nothing picked: Auto", AGENT_AUTO, SAMPLE_ASK_MODELS)}
      {draw("No key saved: Select model", AGENT_NO_KEY, {})}
      {draw("Two vendors, a model picked", AGENT_TWO_KEYS, SAMPLE_ASK_MODELS)}
      {draw("One vendor: no heading", AGENT_ONE_KEY, SAMPLE_ASK_MODELS)}
      {draw("A list loading", AGENT_TWO_KEYS, { ...SAMPLE_ASK_MODELS, anthropic: "loading" })}
      {draw("A list that failed", AGENT_TWO_KEYS, { ...SAMPLE_ASK_MODELS, anthropic: "failed" })}
    </div>
  );
}

function Specimen({
  name,
  file,
  note,
  sample = true,
  unclipped = false,
  children,
}: {
  name: string;
  file: string;
  note?: string;
  sample?: boolean;
  unclipped?: boolean;
  children: ReactNode;
}) {
  return (
    <figure>
      <div className={`border border-line rounded-plane p-4 ${unclipped ? "" : "overflow-x-auto"}`}>
        {children}
      </div>
      <figcaption className="flex items-baseline gap-2 flex-wrap px-1 pt-1.5 font-flex text-micro text-ink-3">
        <span className="font-medium text-ink-2">{name}</span>
        <span className="font-mono">{file}</span>
        {note && <span>· {note}</span>}
        {sample && <span className="ml-auto uppercase tracking-[.06em]">sample</span>}
      </figcaption>
    </figure>
  );
}

function Group({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div>
      <div className={`${eyebrowClass} pb-2`}>{label}</div>
      {children}
    </div>
  );
}

const swatchGridClass = "grid grid-cols-[repeat(auto-fill,minmax(230px,1fr))] gap-x-6 gap-y-3";

/** Four sample groups, each with a few rows, in a short scrolling box so the
 *  ticks have somewhere to jump. The ids are the specimen's own: the page
 *  also draws KeptSkillsGroup and NotLoadedGroup, which carry Global's. */
const SAMPLE_TICK_GROUPS: (TickGroup & { rows: string[] })[] = [
  { id: "ds-ticks-skills", label: "Skills", count: 554, rows: ["zoom-out", "xlsx", "web-perf", "webgl-laser", "vercel-react-best-practices"] },
  { id: "ds-ticks-tools", label: "MCP servers", count: 33, rows: ["figma", "linear", "playwright"] },
  { id: "ds-ticks-rules", label: "Rules", count: 3, rows: ["house-style", "commit-messages", "review"] },
  { id: "ds-ticks-subagents", label: "Subagents", count: 302, rows: ["code-reviewer", "planner", "researcher", "tester"] },
];

const SAMPLE_SETTINGS_SECTIONS = [
  { id: "general", label: "General", icon: Icons.Cog6ToothIcon },
  { id: "ai-keys", label: "AI keys", icon: Icons.KeyIcon },
  { id: "privacy", label: "Privacy", icon: Icons.ShieldCheckIcon },
];

/** Its own Tabs root: SettingsNav draws inside the one its caller owns. */
function SettingsNavSpecimen() {
  const [section, setSection] = useState("general");
  return (
    <Tabs orientation="vertical" value={section} onValueChange={(value) => setSection(String(value))} className="flex gap-6">
      <SettingsNav sections={SAMPLE_SETTINGS_SECTIONS} />
      {SAMPLE_SETTINGS_SECTIONS.map((s) => (
        <TabsContent key={s.id} value={s.id} className={`min-w-0 flex-1 ${captionClass}`}>
          The {s.label} section's body goes here.
        </TabsContent>
      ))}
    </Tabs>
  );
}

function GroupTicksSpecimen() {
  return (
    <MessageScroller.Provider defaultScrollPosition="start" autoScroll={false}>
      <MessageScroller.Root className="relative max-w-md h-48 flex flex-col">
        <GroupTicks groups={SAMPLE_TICK_GROUPS} />
        <MessageScroller.Viewport
          role="region"
          aria-label="Design system"
          data-list-viewport
          className="flex-1 min-h-0 overflow-y-auto ml-12 border border-line rounded-plane pb-1.5"
        >
          <MessageScroller.Content role="list" aria-live="off">
            {SAMPLE_TICK_GROUPS.map((g) => (
              <MessageScroller.Item key={g.id} messageId={g.id} role="listitem">
                <section>
                  <h3 id={g.id} className={`px-3.5 pt-2.5 pb-1 ${groupLabelClass}`}>
                    {groupHead(g.label, g.count)}
                  </h3>
                  {g.rows.map((r) => (
                    <div key={r} className={`px-3.5 py-1.5 ${rowValueClass}`}>
                      {r}
                    </div>
                  ))}
                </section>
              </MessageScroller.Item>
            ))}
          </MessageScroller.Content>
        </MessageScroller.Viewport>
      </MessageScroller.Root>
    </MessageScroller.Provider>
  );
}

/** The switch pattern: a button named for its subject carries aria-pressed,
 *  and the LayerSwitch inside it only draws the state. The row class is the
 *  link map's layers-panel row, repeated here as the pill pair is. */
const sampleSwitchRowClass =
  "w-full h-7 px-1.5 rounded-soft flex items-center justify-between font-flex text-small text-ink-1 hover:bg-plane-2 transition-colors duration-hover cursor-pointer";

/** The paste box, live: type or paste, and the refusal under it is the parser's own. */
function PasteBoxSpecimen() {
  const [text, setText] = useState("");
  const read = text.trim() === "" ? null : parsePaste(text);
  return (
    <PasteBox
      value={text}
      refusal={read && !read.ok ? read.refusal.code : null}
      onChange={(next) => setText(next)}
      onReadNow={() => {}}
      onRegistryFill={() => {}}
      registryApi={SAMPLE_REGISTRY_API}
    />
  );
}

const SAMPLE_ADD_SCREEN_ENGINES: AddEngineRef[] = [
  { id: "sample-a", name: "Sample engine", engineKey: "claude_code" },
  { id: "sample-b", name: "Second sample", engineKey: "codex" },
  { id: "sample-c", name: "Third sample", engineKey: "gemini_cli" },
];

// A specimen makes no IPC call: the stubs answer what the commands would. The second sample is the one engine that
// can take a command from a repository; the others say why not, in the add table's own lines.
const SAMPLE_ADD_SCREEN_API: AddScreenApi = {
  check: async () => ({
    fields: [],
    findings: [],
    engines: [
      { engine_id: "sample-a", take: { kind: "limit", code: "no_entry_write" }, note: null },
      { engine_id: "sample-b", take: { kind: "ok" }, note: null },
      { engine_id: "sample-c", take: { kind: "limit", code: "needs_trust" }, note: null },
    ],
  }),
  add: () => Promise.reject("write_failed"),
  undo: () => Promise.reject("not_undoable"),
};

/** "Add to" and "Save in", drawn as the screen draws them from a repository: one engine ticked, two with their reason. */
function EngineRowsSpecimen() {
  const [scope, setScope] = useState<"global" | "repository">("repository");
  const [ticked, setTicked] = useState<ReadonlySet<string>>(new Set(["sample-b"]));
  return (
    <div className="flex flex-col gap-4">
      <SaveIn value={scope} onChange={setScope} />
      <EngineTickRows
        engines={SAMPLE_ADD_SCREEN_ENGINES}
        check={{
          fields: [],
          findings: [],
          engines: [
            { engine_id: "sample-a", take: { kind: "limit", code: "no_entry_write" }, note: null },
            { engine_id: "sample-b", take: { kind: "ok" }, note: null },
            { engine_id: "sample-c", take: { kind: "limit", code: "needs_trust" }, note: null },
          ],
        }}
        ticked={ticked}
        serverName="context7"
        inRepository={scope === "repository"}
        onToggle={(id, on) => setTicked((s) => new Set(on ? [...s, id] : [...s].filter((x) => x !== id)))}
      />
    </div>
  );
}

/** The result rows after a partial add: two engines written, one refused, with Undo and Try again live over local state. */
function ResultRowsSpecimen() {
  const [removed, setRemoved] = useState<ReadonlySet<string>>(new Set());
  const reply = (id: string) => ({ context: {} as never, receipt_id: `r-${id}`, undoable: true as const });
  return (
    <ResultRows
      server={SAMPLE_NEW_SERVER}
      engines={SAMPLE_ADD_SCREEN_ENGINES}
      outcomes={[
        { status: "added", engineId: "sample-a", engineName: "Sample engine", reply: reply("a") },
        { status: "added", engineId: "sample-b", engineName: "Second sample", reply: reply("b") },
        { status: "refused", engineId: "sample-c", engineName: "Third sample", code: "unparseable" },
      ]}
      adding={false}
      removed={removed}
      undoing={new Set()}
      undoRefused={{}}
      inRepository={false}
      onUndo={(id) => setRemoved((s) => new Set(s).add(id))}
      onRetry={() => {}}
      onDone={() => {}}
    />
  );
}

/** The read-back card for the README block of the design: a dropped value, a variable, an engine-free card. */
function ReadBackCardSpecimen() {
  const first = parsePaste(PASTE_EXAMPLES.json);
  const reading: PasteReading | null = first.ok ? first.reading : null;
  const [server, setServer] = useState<NewServer | null>(reading?.server ?? null);
  if (!reading || !server) return null;
  return <ReadBackCard reading={reading} server={server} onChange={setServer} fields={[]} findings={[]} />;
}

function LayerSwitchSpecimen() {
  const [on, setOn] = useState(false);
  return (
    <div className="w-[190px]">
      <button type="button" aria-pressed={on} onClick={() => setOn((v) => !v)} className={sampleSwitchRowClass}>
        Sample switch
        <LayerSwitch on={on} />
      </button>
      <button type="button" aria-pressed disabled className={`${sampleSwitchRowClass} disabled:opacity-50 disabled:cursor-default disabled:hover:bg-transparent`}>
        Sample switch, disabled
        <LayerSwitch on disabled />
      </button>
    </div>
  );
}

/** The MCP server inspector's header row with its switch for every engine,
 *  in each of the three states. The title and transport chip classes are
 *  `Flyout.tsx`'s header, repeated here as the pill pair is; each row names a
 *  different sample server, so no two switches share a name. */
const sampleHeaderTitleClass = "text-lg-app font-medium tracking-[-0.3px] text-ink-1 truncate max-w-[280px] font-sans";
const sampleHeaderChipClass =
  "shrink-0 text-small font-mono px-2 py-px rounded-pill bg-tint text-ink-1 whitespace-nowrap";

function AllEnginesSwitchSpecimen() {
  return (
    <div className="w-[384px] flex flex-col gap-3">
      {SAMPLE_ALL_ENGINES_HEADERS.map(({ server, transport, state }) => (
        <div key={server} className="flex items-center gap-2 min-w-0">
          <span className={sampleHeaderTitleClass}>{server}</span>
          <span className={sampleHeaderChipClass}>{transport}</span>
          <AllEnginesSwitch server={server} state={state} pending={false} onToggle={() => {}} />
        </div>
      ))}
    </div>
  );
}

/** A store skill's inspector header with its On/Off switch: On, Off, and
 *  pending while its request runs. The words are `switchCopy`'s, as the
 *  inspector's are; the title class is `Flyout.tsx`'s header, as above. */
function HeaderSwitchSpecimen() {
  return (
    <div className="w-[384px] flex flex-col gap-3">
      {SAMPLE_SKILL_HEADERS.map(({ skill, on, pending }) => (
        <div key={skill} className="flex items-center gap-2 min-w-0">
          <span className={sampleHeaderTitleClass}>{skill}</span>
          <HeaderSwitch
            testId="sample-header-switch"
            label={skillSwitchLabel(skill, on)}
            pressed={on}
            on={on}
            stateWord={skillStateLabel(on)}
            pending={pending}
            onToggle={() => {}}
          />
        </div>
      ))}
    </div>
  );
}

/** A body small enough to read at a glance and wide enough to show the block
 *  kinds MarkdownDoc actually renders differently. */
const SAMPLE_DOC_BLOCKS: Block[] = [
  { kind: "heading", level: 2, spans: [{ text: "Reading a skill" }] },
  {
    kind: "paragraph",
    spans: [
      { text: "A skill's body is rendered as a document, not as " },
      { text: "pre", code: true },
      { text: " text." },
    ],
  },
  {
    kind: "list",
    ordered: false,
    items: [
      { spans: [{ text: "Lists keep the body role" }] },
      { spans: [{ text: "Code keeps its own leading" }] },
    ],
  },
  { kind: "code", language: "bash", text: "bun run tauri dev" },
];


function SearchPaletteSpecimen() {
  const [query, setQuery] = useState("screenshot");
  return (
    <SearchPalettePanel
      query={query}
      onQueryChange={setQuery}
      hits={SAMPLE_SEARCH_HITS}
      hasScanned
      onPick={() => {}}
      dialogLabel="Sample search palette"
      inputLabel="Sample search field"
      autoFocus={false}
    />
  );
}

/* ── The page ───────────────────────────────────────────────────────────── */

const MECHANISMS: MechanismWord[] = ["symlink", "copy", "drift", "broken", "none"];

/** The three stacks, in the order the root and the utilities meet them. The
 *  stack string is read from the theme by TokenValue, never typed here. */
const FAMILIES: { token: string; family: string; role: string }[] = [
  { token: "--font-sans", family: "font-sans", role: "body — the document root" },
  { token: "--font-flex", family: "font-flex", role: "the utility voice — eyebrows, stamps, chips" },
  { token: "--font-mono", family: "font-mono", role: "paths, values, code" },
];

/** `role` mirrors the Role column of DESIGN.md §2's table. */
const TYPE_ROWS: { utility: string; px: string; role: string; sample: ReactNode }[] = [
  { utility: "text-display", px: "32px", role: "display", sample: <span className="text-display font-medium tabular tracking-[-0.5px] leading-display text-ink-1">142</span> },
  { utility: "text-lg-app", px: "16px", role: "titles", sample: <span className="text-lg-app text-ink-2">assets in the global store · 6 engines</span> },
  { utility: "text-base-app", px: "13px", role: "body", sample: <span className="text-base-app font-medium text-ink-1">writing-great-skills</span> },
  { utility: "text-small", px: "12px", role: "secondary", sample: <span className="text-small text-ink-2">Symlink — edits to the source reach every destination</span> },
  { utility: "text-micro · badges and chips only", px: "11px", role: "badges and chips", sample: <span className="text-micro font-medium text-ink-3 bg-plane-2 px-2 py-0.5 rounded-pill font-flex">Global</span> },
  { utility: "font-mono text-micro", px: "11px", role: "paths and values", sample: <span className="font-mono text-micro text-ink-3">~/.agents/skills/writing-great-skills/SKILL.md</span> },
  { utility: "leading-body", px: "20px", role: "leading", sample: <span className="block whitespace-normal max-w-[230px] text-base-app text-ink-1 leading-body">Scans the directories those engines read from and shows whether it still matches its source.</span> },
  { utility: "leading-caption", px: "16px", role: "leading", sample: <span className="block whitespace-normal max-w-[230px] text-small text-ink-3 leading-caption">Installed 2026-08-14 · tracked by a harness convention, not an interface of its own.</span> },
  { utility: "leading-code", px: "18px", role: "leading", sample: <span className="block whitespace-normal max-w-[230px] font-mono text-small text-ink-1 leading-code">~/.claude/skills/writing-great-skills/SKILL.md — twenty-two lines.</span> },
];

const RADII: { utility: string; token: string }[] = [
  { utility: "rounded-plane", token: "--radius-plane" },
  { utility: "rounded-inner", token: "--radius-inner" },
  { utility: "rounded-soft", token: "--radius-soft" },
  { utility: "rounded-pill", token: "--radius-pill" },
];

const BEATS: { utility: string; token: string; where: string }[] = [
  { utility: "duration-hover", token: "--dur-hover", where: "hover and colour" },
  { utility: "duration-nav", token: "--dur-nav", where: "selection and navigation" },
  { utility: "duration-press", token: "--dur-press", where: "press, enter and exit" },
];

/** The stroke ladder, read live from `strokeFor` rather than listed here, so
 *  the specimen cannot drift from icons.tsx's own answer. */
const ICON_SIZE_BANDS = [12, 13, 14, 16, 20, 24];

/** The rail's marks in the rail's order (IconRail.tsx), where four stack at
 *  one size and any optical mismatch reads as a wobble. */
const RAIL_MARKS: { name: string; Icon: ComponentType<{ size?: number }> }[] = [
  { name: "HomeIcon", Icon: HomeIcon },
  { name: "FolderSymlinkIcon", Icon: FolderSymlinkIcon },
  { name: "PuzzlePieceIcon", Icon: PuzzlePieceIcon },
  { name: "ComputerDesktopIcon", Icon: ComputerDesktopIcon },
  { name: "ExclamationTriangleIcon", Icon: ExclamationTriangleIcon },
  { name: "ClockIcon", Icon: ClockIcon },
  { name: "AdjustmentsHorizontalIcon", Icon: AdjustmentsHorizontalIcon },
  { name: "SwatchIcon", Icon: SwatchIcon },
  { name: "Cog6ToothIcon", Icon: Cog6ToothIcon },
];

/** Every mark icons.tsx exports, read off the module rather than listed, so
 *  a new export appears here without anyone remembering to add it. */
const ICON_ROSTER = Object.entries(Icons)
  .filter(([name, value]) => name.endsWith("Icon") && typeof value === "function")
  .sort(([a], [b]) => a.localeCompare(b))
  .map(([name, value]) => ({ name, Icon: value as ComponentType<{ size?: number }> }));

// The pill pair, once hoisted in DiscoveryPane.tsx (removed, round 50); the cap
// button and field as hoisted in App.tsx. Repeated here rather than exported — one place should
// own them, and that place does not exist yet (recorded in DESIGN.md).
const SAMPLE_NEW_SERVER: NewServer = {
  name: "files",
  launch: { kind: "command", command: "npx", args: ["-y", "@acme/files"] },
  env: [{ key: "ACME_TOKEN", var: "ACME_TOKEN" }],
  headers: [],
};

const SAMPLE_REGISTRY_ANSWER: RegistryAnswer = {
  results: [
    {
      registry_name: "io.acme/files",
      version: "1.2.3",
      description: "Reads and writes files in a folder you choose.",
      repository_url: "https://github.com/acme/files",
      published_at: new Date(Date.now() - 3 * 86_400_000).toISOString(),
      kind: "npm",
      refused: null,
    },
    {
      registry_name: "io.acme/old",
      version: "0.4.0",
      description: "An earlier server.",
      repository_url: null,
      published_at: null,
      kind: "npm",
      refused: "not_active",
    },
  ],
  next_cursor: null,
};

const SAMPLE_REGISTRY_API: RegistryApi = {
  search: async () => SAMPLE_REGISTRY_ANSWER,
  entry: async () => SAMPLE_NEW_SERVER,
};

const primaryPillClass =
  "h-[30px] px-4 rounded-pill border border-transparent bg-fill text-on-fill text-small font-medium cursor-pointer transition-transform duration-press ease-spring active:scale-[0.96]";
const secondaryPillClass =
  "h-[30px] px-4 rounded-pill border border-line-2 text-small font-medium text-ink-1 cursor-pointer transition-colors duration-nav ease-spring hover:bg-plane-2 disabled:opacity-50 disabled:cursor-default";
const capButtonClass =
  "relative w-[27px] h-[27px] rounded-pill inline-flex items-center justify-center text-ink-2 hover:bg-tint-plane hover:text-ink-1 transition-colors duration-hover ease-spring cursor-pointer";
const listRowClass = (active: boolean) =>
  `flex items-center gap-2 h-8 px-3 rounded-pill cursor-pointer transition-colors duration-nav ease-spring ${
    active ? "bg-tint-plane text-tint-ink" : "text-ink-2 hover:bg-tint-plane"
  }`;

/**
 * Design system — the system, rendered by the app that uses it.
 *
 * Every component on this page is the real one, imported and rendered with
 * sample props; tokens are read from the running theme. Nothing here is a
 * picture, so nothing here can drift from the app. Dev builds only
 * (Karthik's ruling, 2026-08-16); the written counterpart is
 * .claude/DESIGN.md.
 */
export default function DesignSystemPane({ section }: DesignSystemPaneProps) {
  useEffect(() => {
    const target = document.getElementById(`ds-${section}`);
    if (target && typeof target.scrollIntoView === "function") {
      target.scrollIntoView({ behavior: "smooth", block: "start" });
    }
  }, [section]);

  // Local state so interactive specimens actually interact.
  const [stateFilter, setStateFilter] = useState<StateFilter>(null);
  const [category, setCategory] = useState<CategoryType | null>(null);
  const [replay, setReplay] = useState(0);
  const [selectedRow, setSelectedRow] = useState<string | null>(SAMPLE_ASSET.id ?? null);
  const [segment, setSegment] = useState(SAMPLE_SEGMENTS[0].id);
  const [settingsSection, setSettingsSection] = useState("general");
  const [tab, setTab] = useState(SAMPLE_TABS[0].id);
  const [grouping, setGrouping] = useState<ServerGrouping>("server");
  const [sort, setSort] = useState<ServerSort>("attention");
  const [unusedOnly, setUnusedOnly] = useState(false);
  // The overview popover's specimen: its own sample trigger and open state.
  const [overviewOpen, setOverviewOpen] = useState(false);
  // The Toggle specimen's pressed state.
  const [togglePressed, setTogglePressed] = useState(true);
  const overviewAnchorRef = useRef<HTMLButtonElement>(null);
  const [hostSlot, setHostSlot] = useState<HTMLElement | null>(null);
  // The surfaces a finding popover clamps against, standing in for the
  // inspector column and a placecard.
  const capHostRef = useRef<HTMLDivElement>(null);
  const chipHostRef = useRef<HTMLDivElement>(null);
  const popoverHostRef = useRef<HTMLDivElement>(null);


  const scannedAt = new Date(Date.now() - 4 * 60_000);
  // The overview card's specimens share one sample: the props ProfilePane
  // hands the card, with handlers that do nothing but the legend's.
  const overview: OverviewCardProps = {
    engines: SAMPLE_OVERVIEW_ENGINES,
    selectedEngineId: null,
    onSelectEngine: () => {},
    storeTotal: SAMPLE_COUNTS.total,
    linkLegend: { counts: SAMPLE_COUNTS, active: stateFilter, onFilter: setStateFilter },
    engineFigures: null,
    review: {
      count: 2,
      lines: [
        { severity: "warning", text: SAMPLE_REVIEW_ISSUE.problem, detail: SAMPLE_REVIEW_ISSUE.name },
        { severity: "danger", text: SAMPLE_FINDING_LINES[1] },
      ],
    },
    scan: { scannedAt: scannedAt.getTime(), scanning: false, onRescan: () => {} },
  };

  return (
    // The pane paints no ground of its own: <main>'s sheet is the ground, and a full-bleed bg-page here would square off the sheet's corner from inside (every screen carries the corner — Karthik, 2026-08-28).
    <div className="flex-1 flex flex-col h-full min-h-0 overflow-hidden font-sans">
      <header className="px-[18px] pt-[18px] pb-1 shrink-0">
        <div className="flex items-baseline gap-3.5 mb-[7px]">
          <h1 className="text-lg-app font-medium tracking-[-0.2px] text-ink-1">
            The system, rendered by the app that uses it
          </h1>
          <span className="ml-auto font-flex text-micro text-ink-3 shrink-0">Dev builds only</span>
        </div>
        <p className="text-small text-ink-2 leading-[1.55] max-w-[74ch]">
          Every component below is the real one, imported and rendered with sample data; every
          token value is read from the running theme. Nothing here is a picture, so nothing here
          can drift from the app. The written counterpart is .claude/DESIGN.md.
        </p>
      </header>

      <div className="flex-1 min-h-0 overflow-y-auto mx-[18px] mt-3.5 pb-8 border border-line rounded-tl-plane rounded-tr-plane">
        <Section
          id="colour"
          label="Colour"
          lede="Ink and paper. Every neutral is a value step, never a hue. Saturated colour appears in exactly three places — system state, the brand mark, and the aqua gel on the meter's linked share and on an on switch. Flip Appearance in Settings and every value below follows."
        >
          <Group label="Ground and ink">
            <div className={swatchGridClass}>
              <Swatch token="--page" note="window ground" />
              <Swatch token="--sidebar" note="the shell's material: the rail column and every cap. A tint over the window's vibrancy, so the swatch is the tint, not what you see on screen — that moves with whatever sits behind the window" />
              <Swatch token="--plane" note="list and card surface" />
              <Swatch token="--plane-2" note="hover / press step" />
              <Swatch token="--tint" note="selection on the page" />
              <Swatch token="--tint-plane" note="selection on the plane" />
              <Swatch token="--tint-ink" note="text on tint" />
              <Swatch token="--line" note="border" />
              <Swatch token="--line-2" note="stronger border" />
              <Swatch token="--ink-1" note="primary text" />
              <Swatch token="--ink-2" note="secondary text" />
              <Swatch token="--ink-3" note="muted text" />
            </div>
          </Group>
          <Group label="The one strong action">
            <div className={swatchGridClass}>
              <Swatch token="--fill" />
              <Swatch token="--on-fill" />
            </div>
          </Group>
          <Group label="Saturated — three places, no more">
            <div className={swatchGridClass}>
              <Swatch token="--brand" note="the hanger mark only" />
              <Swatch token="--state-success" note="linked" />
              <Swatch token="--state-warning" note="drifted" />
              <Swatch token="--state-danger" note="broken" />
              <Swatch token="--gel-aqua" gradient note="the meter's linked share, and an on switch" />
            </div>
          </Group>
          <Group label="Overlays">
            <div className={swatchGridClass}>
              <Swatch token="--scrim" note="modal wash" />
              <Swatch token="--bar-track" note="the meter's recessed track" />
              <Swatch token="--gel-gloss" gradient note="glass over every meter segment" />
            </div>
            <div className="mt-4 flex items-center gap-4">
              <div className="w-36 h-16 rounded-plane bg-page shadow-overlay border border-line" aria-hidden="true" />
              <span className="text-small text-ink-2 max-w-[48ch]">
                The system's one elevation, tokened, for surfaces that appear on request above the
                map canvas. Everything else stays flat.
              </span>
            </div>
          </Group>
        </Section>

        <Section
          id="geometry"
          label="Geometry"
          lede="Three radii for surfaces, one soft radius for the rail's buttons, pills for every control. Spacing rides Tailwind's 4px grid; anything off it is stated at the call site as an arbitrary value, and the 18px gutter is a token. The shell's cap is 36px; the content sheet under it opens 18px in from its top rule, the same as from its sides, and the first column after the rail rounds its top-left corner on every screen."
        >
          <div className="flex items-end gap-6 flex-wrap">
            {RADII.map((r) => (
              <div key={r.utility} className="flex flex-col items-center gap-2">
                <div className={`w-20 h-12 border border-line-2 ${r.utility}`} aria-hidden="true" />
                <span className="font-mono text-micro text-ink-2">{r.utility}</span>
                <TokenValue token={r.token} />
              </div>
            ))}
            <div className="flex flex-col items-center gap-2">
              <div className="h-12 flex items-end gap-3">
                <div className="w-[18px] h-12 bg-tint-plane" aria-hidden="true" />
                <div className="w-2 h-12 bg-tint-plane" aria-hidden="true" />
              </div>
              <span className="font-mono text-micro text-ink-2">--gutter · --step</span>
              <span className="font-mono text-micro text-ink-3">
                <TokenValue token="--gutter" /> · <TokenValue token="--step" />
              </span>
            </div>
          </div>
        </Section>

        <Section
          id="motion"
          label="Motion"
          lede="One spring, three beats. Hover, navigation and press each have a duration; enter and exit ride the press beat. Hover the pills, then replay the entrances."
        >
          <div className="flex items-center gap-3 flex-wrap">
            {BEATS.map((b) => (
              <span
                key={b.utility}
                className={`h-[30px] px-4 rounded-pill border border-line-2 text-small text-ink-1 inline-flex items-center gap-2 cursor-default transition-colors ease-spring hover:bg-tint-plane ${b.utility}`}
              >
                {b.utility}
                <TokenValue token={b.token} />
              </span>
            ))}
            <span className="font-mono text-micro text-ink-3">
              --spring <TokenValue token="--spring" />
            </span>
          </div>
          <div className="flex items-center gap-4">
            <button onClick={() => setReplay((n) => n + 1)} className={secondaryPillClass}>
              Replay entrances
            </button>
            <div key={replay} className="flex items-center gap-3">
              <div className="w-28 h-10 rounded-inner border border-line bg-page animate-drop grid place-items-center text-micro text-ink-3">
                animate-drop
              </div>
              <div className="h-8 px-4 rounded-pill bg-fill text-on-fill text-small inline-flex items-center animate-rise">
                animate-rise
              </div>
              <div className="w-28 h-10 rounded-inner border border-line bg-page flex flex-col items-center justify-center gap-1 text-micro text-ink-3">
                <Disc3Icon size={16} active />
                aim-spin aim-loop
              </div>
              <div className="w-28 h-10 rounded-inner border border-line bg-page flex flex-col items-center justify-center gap-1 text-micro text-ink-3">
                <FolderClockIcon size={16} />
                aim-once
              </div>
            </div>
          </div>
        </Section>

        <Section
          id="type"
          label="Typography"
          lede="Three font tokens, one system stack, five sizes, two weights. Each size carries one role rather than a free choice. Figures that change wear the tabular utility so they never jitter; the utility voice is font-flex, micro, uppercase and tracked."
        >
          <Group label="Families">
            <div className="border border-line rounded-plane px-4">
              {FAMILIES.map((f) => (
                <div
                  key={f.token}
                  className="grid grid-cols-[190px_1fr] items-baseline gap-4 py-3 border-b border-line last:border-b-0"
                >
                  <span className="min-w-0">
                    <span className="block font-mono text-micro text-ink-3">{f.token}</span>
                    <span className="block font-flex text-micro text-ink-3">{f.role}</span>
                  </span>
                  <span className={`min-w-0 flex flex-col gap-1 ${f.family}`}>
                    <span className="text-base-app text-ink-1 truncate">Sphinx of black quartz, judge my vow.</span>
                    <span className="text-small text-ink-2 tabular">142 · 1.2.0 · 2026-08-28</span>
                    <span className="truncate">
                      <TokenValue token={f.token} />
                    </span>
                  </span>
                </div>
              ))}
            </div>
            <p className="pt-2 text-small text-ink-2 leading-caption max-w-[74ch]">
              --font-sans and --font-flex are declared with the same stack today (tokens.css:65-66): the two
              names mark two roles, not two faces. On macOS the stack resolves to the system UI face — it
              begins -apple-system — and the page shows what the theme returns rather than naming one.
            </p>
          </Group>
          <Group label="Scale">
            <div className="border border-line rounded-plane px-4">
              {TYPE_ROWS.map((row) => (
                <div
                  key={row.utility}
                  className="grid grid-cols-[190px_110px_1fr] items-baseline gap-4 py-3 border-b border-line last:border-b-0"
                >
                  <span className="font-mono text-micro text-ink-3">
                    {row.utility} <span className="font-sans">· {row.px}</span>
                  </span>
                  <span className="font-flex text-micro text-ink-3 truncate">{row.role}</span>
                  <span className="min-w-0 truncate">{row.sample}</span>
                </div>
              ))}
              <div className="grid grid-cols-[190px_110px_1fr] items-baseline gap-4 py-3">
                <span className="font-mono text-micro text-ink-3">
                  font-medium <span className="font-sans">· the only other weight</span>
                </span>
                <span className="font-flex text-micro text-ink-3">weight</span>
                <span className="text-base-app text-ink-1">
                  Regular 400 beside <b className="font-medium">medium 500</b> — nothing heavier exists.
                </span>
              </div>
            </div>
          </Group>
        </Section>

        <Section
          id="iconography"
          label="Iconography"
          lede="Heroicons outline, never used raw: sized() applies two corrections — the stroke is 24 over the box, landing at 1.0px on screen at 16px and floored at the family's 1.5 above it, and a per-mark optical factor evens out how much of the grid each mark inks. Brand marks come from one sprite, referenced by id."
        >
          <Specimen name="Stroke ladder" file="icons.tsx" note="the stroke is 24 over the box, so it lands at 1.0px at 16 and floors at the family's 1.5 above it, where 20 and 24 keep their drawn weight — a mark's own optical factor can push its box past 16 the same way, so the rail's 1.12 marks settle at 1.12px">
            <div className="flex items-end gap-8">
              {ICON_SIZE_BANDS.map((size) => (
                <div key={size} className="flex flex-col items-center gap-2 text-ink-1">
                  <FolderIcon size={size} />
                  <span className="font-mono text-micro text-ink-3 tabular">
                    {size} · {String(strokeFor(size))}
                  </span>
                </div>
              ))}
            </div>
          </Specimen>

          <Specimen name="Optical alignment" file="icons.tsx" note="the rail's marks at 16; per-mark optical factors are measured ink-extent ratios, and anything within 4% is left at 1">
            <div className="flex items-center gap-5 text-ink-2">
              {RAIL_MARKS.map(({ name, Icon }) => (
                <Icon key={name} size={16} />
              ))}
            </div>
          </Specimen>

          <Specimen name="Roster" file="icons.tsx" note="Heroicons outline, seven static lucide, twenty animated lucide, three hand-drawn — DESIGN.md §4">
            <div className="grid grid-cols-[repeat(auto-fill,minmax(176px,1fr))] gap-x-4 gap-y-4">
              {ICON_ROSTER.map(({ name, Icon }) => (
                <div key={name} className="flex flex-col items-center gap-1.5 min-w-0 text-ink-1">
                  <Icon size={16} />
                  <span className="font-mono text-micro text-ink-3 whitespace-nowrap">{name}</span>
                </div>
              ))}
            </div>
          </Specimen>

          <Specimen name="Brand marks" file="BrandIcon.tsx · brands.ts" note="colour where the brand has colour, currentColor where monochrome; a brand that ships a dark twin swaps marks with the theme. The generic fallback draws for any unmapped id and reports the id once per session, so it is not drawn here">
            <div className="flex items-end gap-5 flex-wrap text-ink-1">
              {BRAND_IDS.map((id) => (
                <div key={id} className="flex flex-col items-center gap-1.5">
                  <BrandIcon engineKey={id} size={16} />
                  <span className="font-mono text-micro text-ink-3">{id}</span>
                </div>
              ))}
            </div>
          </Specimen>
        </Section>

        <Section
          id="controls"
          label="Controls"
          lede="Pills everywhere. The single strong action per region is fill; everything else outlines. Chips press into tint, list rows press into tint on the plane."
        >
          <Specimen name="Pill pair" file="DesignSystemPane.tsx" note="class strings kept on this page; Discovery's copy went with the page">
            <div className="flex items-center gap-2 flex-wrap">
              <button className={primaryPillClass}>Open</button>
              <button className={secondaryPillClass}>Cancel</button>
              <button className={secondaryPillClass} disabled>
                Disabled
              </button>
              <button className="h-[30px] min-w-[108px] px-3.5 inline-flex items-center justify-center gap-2 rounded-pill border border-line-2 text-small font-medium text-ink-1 cursor-pointer transition-[background-color,transform] duration-hover ease-spring hover:bg-plane-2 active:scale-[0.96]">
                <RotateCcwIcon size={13} />
                Rescan
              </button>
            </div>
          </Specimen>

          <Specimen name="Cap button" file="App.tsx" note="the content cap's toolbar control; the search field moved to the palette">
            <div className="flex items-center gap-2.5">
              {/* Sample controls never borrow a real control's accessible
                  name — a reader would hear a toggle that toggles nothing. */}
              <Tooltip label="Sample cap button" placement="bottom">
                <button aria-label="Sample cap button" className={capButtonClass}>
                  <PanelRightIcon size={16} aria-hidden="true" />
                </button>
              </Tooltip>
            </div>
          </Specimen>

          <Specimen name="CategoryFilterCards" file="CategoryFilterCards.tsx" note="press one; empty categories hide; Global with no engine hides MCP servers at zero too (mcpZeroExempt), and an engine picked draws its own kinds (kinds)">
            <CategoryFilterCards
              {...SAMPLE_CATEGORY_COUNTS}
              selectedCategory={category}
              onSelectCategory={setCategory}
              loading={false}
            />
          </Specimen>

          <Specimen name="EmptyState" file="EmptyState.tsx" note="eight near-identical planes, now one component (T5)">
            <EmptyState
              icon={<SearchIcon size={40} className="text-ink-3 mb-2" />}
              headline="No results"
              sub="Try a different search term."
            />
          </Specimen>

          <Specimen name="Source-list rows" file="SourceListShell.tsx" note="the second column's row idiom">
            <div className="w-56 flex flex-col">
              <div className={`${eyebrowClass} px-2.5 pt-1 pb-[5px]`}>Scope</div>
              <div role="button" tabIndex={0} aria-current="true" className={listRowClass(true)}>
                <span className="flex-1 min-w-0 truncate text-base-app font-medium">Global</span>
                <span className="text-micro tabular font-flex shrink-0 text-tint-ink opacity-70">142</span>
              </div>
              <div role="button" tabIndex={0} className={listRowClass(false)}>
                <span className="flex-1 min-w-0 truncate text-base-app">metrics-board</span>
                <span className="text-micro tabular font-flex shrink-0 text-ink-3">82</span>
              </div>
            </div>
          </Specimen>

          <Specimen name="Tooltip" file="Tooltip.tsx" note="hover the button">
            <Tooltip label="Sample tooltip">
              <button aria-label="Sample tooltip" className={capButtonClass}>
                <HangerMark size={15} />
              </button>
            </Tooltip>
          </Specimen>

          <Specimen name="HoverCard" file="ui/hover-card.tsx" note="focus or hover the trigger">
            <HoverCard>
              <HoverCardTrigger
                render={<button type="button" aria-label="Skills · 7" className={miniBtnClass} />}
                delay={100}
              >
                Skills · 7
              </HoverCardTrigger>
              <HoverCardContent
                side="right"
                align="center"
                sideOffset={8}
                className="whitespace-nowrap px-3 py-2 text-small font-medium text-ink-3"
              >
                <span data-testid="ds-hover-card-content">Skills · 7</span>
              </HoverCardContent>
            </HoverCard>
          </Specimen>

          <Specimen name="MarkdownDoc" file="MarkdownDoc.tsx" note="a skill body rendered as a document — heading, prose, list and code, each on its own leading">
            <div className="w-full max-w-[520px]">
              <MarkdownDoc blocks={SAMPLE_DOC_BLOCKS} />
            </div>
          </Specimen>

          <Specimen name="Toggle · Tooltip" file="ui/toggle.tsx" note="shadcn's Toggle and Tooltip on Base UI, in Hanger's tokens: the overview card's window-bar button, 28px with the 8px control radius, --plane-2 on hover and --tint while pressed; the tip is Tooltip.tsx's look, after 80ms">
            <UiTooltip>
              <TooltipTrigger render={<span className="flex shrink-0" />}>
                <Toggle pressed={togglePressed} onPressedChange={setTogglePressed} aria-label="Sample toggle">
                  <GaugeIcon size={16} aria-hidden="true" />
                </Toggle>
              </TooltipTrigger>
              <TooltipContent side="bottom">Sample toggle</TooltipContent>
            </UiTooltip>
          </Specimen>

          <Specimen name="Popover" file="ui/popover.tsx" note="shadcn's Popover on Base UI, in Hanger's tokens: the page, the plane radius and the overlay elevation, with no padding of its own; Esc or a click outside closes it" unclipped>
            <Popover>
              <PopoverTrigger className={miniBtnClass}>Sample popover</PopoverTrigger>
              <PopoverContent side="bottom" align="start" className="p-3 text-small text-ink-2">
                Whatever the popover holds draws its own layout.
              </PopoverContent>
            </Popover>
          </Specimen>

          <Specimen name="Collapsible · Separator" file="ui/collapsible.tsx" note="shadcn's Collapsible and Separator on Base UI, in Hanger's tokens: a trigger that folds its panel, with nothing moving; the 1px rule is --line">
            <Collapsible defaultOpen className="w-[320px]">
              <CollapsibleTrigger className="flex items-center gap-2 w-full h-8 text-small text-ink-3 hover:text-ink-1">
                <span className="shrink-0">Sample fold</span>
                <Separator className="flex-1" />
              </CollapsibleTrigger>
              <CollapsibleContent className="text-small text-ink-2">Whatever the panel holds draws its own layout.</CollapsibleContent>
            </Collapsible>
          </Specimen>

          <Specimen name="Tabs" file="ui/tabs.tsx" note="shadcn's Tabs on Base UI, in Hanger's tokens: the track under CategoryFilterCards; the capsule slides on the nav beat. A `list` variant on TabsList is the bare vertical column SettingsNav uses, and TabsContent is its panel">
            <Tabs value={segment} onValueChange={(value) => setSegment(String(value))}>
              <TabsList aria-label="Sample segments">
                <TabsIndicator />
                {SAMPLE_SEGMENTS.map((s) => (
                  <TabsTrigger key={s.id} value={s.id}>
                    <span>{s.label}</span>
                    <span className={`text-micro tabular ${s.id === segment ? "text-ink-2" : "text-ink-3"}`}>{s.count}</span>
                  </TabsTrigger>
                ))}
              </TabsList>
            </Tabs>
          </Specimen>

          <Specimen
            name="Switch"
            file="ui/switch.tsx"
            note="Base UI's Switch in Hanger's tokens, for every on/off setting. It is a role=switch with aria-checked, named by its row's label, and Space toggles it. The track is glass with an aqua glow under the thumb that moves with it. The thumb is a white bead that stretches and turns clear while pressed. State is position and glow, never words. Off, on, off with its label, and disabled, which goes grayscale and dims."
          >
            <div className="flex items-center gap-4">
              <Switch aria-label="Sample off" />
              <Switch aria-label="Sample on" defaultChecked />
              <label htmlFor="ds-switch-labelled" className={rowValueClass}>
                Sample setting
              </label>
              <Switch id="ds-switch-labelled" />
              <Switch aria-label="Sample disabled" disabled />
            </div>
          </Specimen>

          <Specimen name="UnderlineTabs" file="UnderlineTabs.tsx" note="switches views inside one surface; weight and the rule are all that change">
            <UnderlineTabs tabs={SAMPLE_TABS} active={tab} onChange={setTab} ariaLabel="Sample tabs" />
          </Specimen>

          <Specimen name="ViewControl" file="ViewControl.tsx" note="press it; grouping, sort and Show are kept, so the check mark moves. The second has no MCP rows beside it, and a Show choice that cannot be made yet" unclipped>
            <ViewControl
              rows={{ grouping, sort, onGroupingChange: setGrouping, onSortChange: setSort }}
              show={{ unusedOnly, disabledReason: null, onChange: setUnusedOnly }}
            />
            <ViewControl
              show={{ unusedOnly: false, disabledReason: unusedDisabledReason({ state: "short_history", held_since_ms: null }), onChange: () => {} }}
            />
          </Specimen>

          <Specimen name="OverflowMenu" file="OverflowMenu.tsx" note="drawn with ui/dropdown-menu.tsx, shadcn's DropdownMenu on Base UI in Hanger's tokens: the trigger is the caller's; ↑/↓ move the --tint highlight, and picking an item closes the menu" unclipped>
            <OverflowMenu
              trigger={(triggerProps) => (
                <button type="button" aria-label="Sample overflow menu" className={capButtonClass} {...triggerProps}>
                  <EllipsisVerticalIcon size={16} aria-hidden="true" />
                </button>
              )}
              ariaLabel="Sample overflow menu"
              align="left"
              className="min-w-[184px] p-1"
            >
              {() => (
                <>
                  <DropdownMenuItem>Sample item one</DropdownMenuItem>
                  <DropdownMenuItem>Sample item two</DropdownMenuItem>
                  <DropdownMenuSeparator />
                  <DropdownMenuItem>Sample item three</DropdownMenuItem>
                </>
              )}
            </OverflowMenu>
          </Specimen>

          <Specimen name="InfoPopover" file="InfoPopover.tsx" note="a footnote that opens on click and stays put; not a Tooltip" unclipped>
            <div className="flex items-center justify-between w-[320px]">
              <span className={sectionHeadClass}>Context</span>
              <InfoPopover label="About the sample figures">
                Every figure on this page is a literal chosen to show a component's shape. None of
                it was read from this machine.
              </InfoPopover>
            </div>
          </Specimen>

          <Specimen name="Mini button" file="miniButton.ts" note="the 26px tier; fill is the cap's Link to…, tonal is the header's second action, outlined is the in-section set">
            <div className={miniSetClass}>
              <button type="button" className={miniBtnFillClass}>
                <LinkIcon size={13} aria-hidden="true" />
                Link to…
              </button>
              <button type="button" className={miniBtnTonalClass}>
                Sample tonal
              </button>
              <button type="button" className={miniBtnClass}>
                Sample outlined
              </button>
            </div>
          </Specimen>

          <Specimen name="RegistrySearch" file="RegistrySearch.tsx" note="the top of the same column; a version Hanger can't add has its reason where the button would be">
            <div className="max-w-[352px]">
              <RegistrySearch
                onFill={() => {}}
                api={SAMPLE_REGISTRY_API}
                initial={{ query: "files", answer: SAMPLE_REGISTRY_ANSWER }}
              />
            </div>
          </Specimen>

          <Specimen name="AddServerPane" file="AddServerPane.tsx" note="the inspector column's whole body for Add server: the paste screen with the column's padding, under a cap that carries the one head; a copy reads its entry first and has no paste box">
            <div className="max-w-[384px]">
              <AddServerPane
                engines={SAMPLE_ADD_SCREEN_ENGINES}
                api={SAMPLE_ADD_SCREEN_API}
                registryApi={SAMPLE_REGISTRY_API}
                onAdded={() => {}}
                onCancel={() => {}}
              />
            </div>
          </Specimen>

          <Specimen name="PasteBox" file="PasteBox.tsx" note="the Add server screen's one text box; type or paste a command, a URL or JSON and the line under it is what the reader says about text it won't read">
            <div className="max-w-[352px]">
              <PasteBoxSpecimen />
            </div>
          </Specimen>

          <Specimen name="ReadBackCard" file="ReadBackCard.tsx" note="what Hanger read from the paste: the launch is shown whole and wrapped as text, a pasted value is named as dropped, and the judge's refusal would sit under the field it is about">
            <div className="max-w-[352px]">
              <ReadBackCardSpecimen />
            </div>
          </Specimen>

          <Specimen name="EngineTickRows" file="EngineTickRows.tsx" note="Save in and Add to: a tick for each engine, ticked where Hanger can add, and each engine's reason on its row before Add; the lines are the add table's, the same a result row shows">
            <div className="max-w-[352px]">
              <EngineRowsSpecimen />
            </div>
          </Specimen>

          <Specimen name="ResultRows" file="ResultRows.tsx" note="what each engine answered after Add: Added with its Undo, Not added with the add table's reason and Try again, and Removed once an Undo has been taken">
            <div className="max-w-[352px]">
              <ResultRowsSpecimen />
            </div>
          </Specimen>

          <Specimen name="AddServerScreen" file="AddServerScreen.tsx" note="the whole screen over stubs: paste a command, and the engines that can take it are ticked from a repository">
            <div className="max-w-[384px]">
              <AddServerScreen
                engines={SAMPLE_ADD_SCREEN_ENGINES}
                repository={{ path: "/sample/repository" }}
                api={SAMPLE_ADD_SCREEN_API}
                registryApi={SAMPLE_REGISTRY_API}
                onAdded={() => {}}
                onCancel={() => {}}
              />
            </div>
          </Specimen>

          <Specimen name="LayerSwitch" file="LayerSwitch.tsx" note="press it; the button is named for its subject and carries aria-pressed, the track only draws the state. The second row cannot be toggled, so it goes grayscale">
            <LayerSwitchSpecimen />
          </Specimen>

          <Specimen name="FindingChip" file="FindingChip.tsx" note="the count is the line count, one per finding; the popover clamps inside the 300px box around it" unclipped>
            <div ref={chipHostRef} className="relative w-[300px] flex items-center gap-2">
              <FindingChip
                severity="warning"
                lines={[{ severity: "warning", text: SAMPLE_REVIEW_ISSUE.problem }]}
                onReview={() => {}}
                elevated
                clampTo={chipHostRef}
              />
              <FindingChip
                severity="danger"
                lines={SAMPLE_FINDING_LINES.map((text) => ({ severity: "danger" as const, text }))}
                onReview={() => {}}
                elevated
                clampTo={chipHostRef}
              />
            </div>
          </Specimen>

          <Specimen name="FindingPopover" file="FindingPopover.tsx" note="the panel FindingChip and the strip's review pill both open; a warning line with a detail, a danger line without" unclipped>
            <div ref={popoverHostRef} className="relative w-[300px] h-[190px]">
              <FindingPopover
                open
                onClose={() => {}}
                lines={[
                  { severity: "warning", text: SAMPLE_REVIEW_ISSUE.problem, detail: SAMPLE_REVIEW_ISSUE.name },
                  { severity: "danger", text: SAMPLE_FINDING_LINES[1] },
                ]}
                align="left"
                elevated
                clampTo={popoverHostRef}
                anchorRef={popoverHostRef}
                ariaLabel="Sample findings"
                actions={
                  <div className={miniSetClass}>
                    <button type="button" onClick={() => {}} className={miniBtnClass}>
                      Needs review →
                    </button>
                  </div>
                }
              />
            </div>
          </Specimen>

          <Specimen
            name="EditorPicker"
            file="EditorPicker.tsx"
            note="the first-use picker (Open in editor, no editor remembered yet); props in, callbacks out, no IPC — both states shown live. The real component is a fixed, viewport-covering overlay, so each frame below traps it with `contain-paint`, which makes the overlay's own inset-0 relative to the frame instead of the page"
            unclipped
          >
            <div className="flex flex-wrap gap-4">
              <div className="relative w-[420px] h-[360px] contain-paint border border-line rounded-inner">
                <EditorPicker
                  assetName="ui-typography"
                  editors={SAMPLE_EDITORS}
                  onPick={() => {}}
                  onChooseOther={() => {}}
                  onCancel={() => {}}
                />
              </div>
              <div className="relative w-[420px] h-[220px] contain-paint border border-line rounded-inner">
                <EditorPicker
                  assetName="ui-typography"
                  editors={[]}
                  onPick={() => {}}
                  onChooseOther={() => {}}
                  onCancel={() => {}}
                />
              </div>
            </div>
          </Specimen>

          <Specimen
            name="EditorSetting"
            file="EditorSetting.tsx"
            note="the control inside Settings' Editor row: the chips, or Choose an app… when nothing was detected. No label, border or margin of its own; the row supplies them. Both states shown live"
          >
            <div className="flex flex-col gap-4 max-w-[420px]">
              <EditorSetting editors={SAMPLE_EDITORS} chosen={SAMPLE_EDITORS[2].name} onChoose={() => {}} onChooseOther={() => {}} />
              <EditorSetting editors={[]} chosen={null} onChoose={() => {}} onChooseOther={() => {}} />
            </div>
          </Specimen>

          <Specimen
            name="SettingsPane"
            file="SettingsPane.tsx"
            note="the Settings screen: the section list and the chosen section, fed fixture props from SETTINGS_SECTIONS; export and import call the native file dialogs only on a click, and the AI keys and Permissions sections ask live commands when chosen, so leave General selected to stay off IPC"
          >
            <div className="h-[420px] overflow-hidden flex flex-col">
              <SettingsPane
                themePref="auto"
                onTheme={() => {}}
                detectedEditors={SAMPLE_EDITORS}
                chosenEditor={SAMPLE_EDITORS[2].name}
                onChooseEditor={() => {}}
                onChooseOtherApp={() => {}}
                updateChecksOn
                onUpdateChecks={() => {}}
                consentCrash
                onConsentCrash={() => {}}
                consentUsage={false}
                onConsentUsage={() => {}}
                onImported={() => {}}
                usageCounting={false}
                onUsageCounting={() => {}}
                section={settingsSection}
                onSection={setSettingsSection}
              />
            </div>
          </Specimen>

          <Specimen
            name="SettingsSection"
            file="SettingsSection.tsx"
            note="a Settings section: a level-3 heading in the section-head role over a column of groups"
          >
            <div className="max-w-[420px]">
              <SettingsSection title="Privacy">
                <SettingsGroup>
                  <SettingsRow label="Usage analytics">
                    <span className={captionClass}>Off</span>
                  </SettingsRow>
                </SettingsGroup>
              </SettingsSection>
            </div>
          </Specimen>

          <Specimen
            name="SettingsGroup"
            file="SettingsGroup.tsx"
            note="a flat card with a --line border and the inner radius; titled it is a group named by its title, a rule between rows, an optional note under the card"
          >
            <div className="flex flex-col gap-6 max-w-[420px]">
              <SettingsGroup title="Engines" footer="Changes take effect at once.">
                <SettingsRow label="Update checks" description="Looks for new versions of your engines.">
                  <span className={captionClass}>On</span>
                </SettingsRow>
                <SettingsRow label="Crash reports">
                  <span className={captionClass}>Off</span>
                </SettingsRow>
              </SettingsGroup>
              <SettingsGroup>
                <SettingsRow label="Untitled group">
                  <span className={captionClass}>One row, no rule</span>
                </SettingsRow>
              </SettingsGroup>
            </div>
          </Specimen>

          <Specimen
            name="SettingsRow"
            file="SettingsRow.tsx"
            note="label and optional description on the left, the control on the right; a field or switch takes its label through htmlFor, and `below` draws full width under the row"
          >
            <div className="max-w-[420px] border border-line rounded-inner">
              <SettingsRow label="Crash reports" description="Sends a report when Hanger crashes." htmlFor="ds-settings-row-crash">
                <Switch id="ds-settings-row-crash" />
              </SettingsRow>
              <Separator />
              <SettingsRow label="Import settings" below={<p className={captionClass}>Nothing is overwritten until you confirm.</p>}>
                <button type="button" className={miniBtnClass}>
                  Import…
                </button>
              </SettingsRow>
            </div>
          </Specimen>

          <Specimen
            name="AiKeysSection"
            file="settings/AiKeysSection.tsx"
            note="the Settings AI keys section, drawn from AiKeysSectionView with fixture data and no IPC: one group per provider, a write-only password field with Save, Remove only for a Keychain key, and a Model row once any key exists. The states shown are a saved key, a shell key and none"
          >
            <div className="max-w-[640px]">
              <AiKeysSectionView api={SAMPLE_AI_KEYS_API} />
            </div>
          </Specimen>

          <Specimen
            name="SettingsNav"
            file="SettingsNav.tsx"
            note="the Settings section list: Base UI tabs, vertical, on the sidebar's own rows; arrows select, Home and End jump. Drawn inside a Tabs root the caller owns"
          >
            <SettingsNavSpecimen />
          </Specimen>
        </Section>

        <Section
          id="components"
          label="Composites"
          lede="Imported, not imitated. Each specimen is the component the panes render, fed sample props; captions name the file."
        >
          <Specimen name="LinkStateLegend" file="SummaryStrip.tsx" note="the link-state meter and its legend, in the overview card's store section and a repository's card: GelMeter above linked, drifted, broken and local only, each a toggle that filters the list">
            <LinkStateLegend counts={SAMPLE_COUNTS} active={stateFilter} onFilter={setStateFilter} />
          </Specimen>

          <Specimen name="OverviewCard · an engine picked" file="OverviewCard.tsx" note="Global's overview, at T3's size: 280px, frosted, a --line border, docked at the list's top right when there is room or in the window bar's popover. Every engine as a 32px row, ranked by its tokens every session, Not measured last; the picked engine by kind on 24px meter rows, a 3px line-tone GelMeter with an end tick, only MCP measured in Phase 1; then its Status line, closed, with the update mark on the engine that has one; then Needs review and Rescan">
            <div>
              <OverviewCard
                {...overview}
                selectedEngineId={SAMPLE_OVERVIEW_ENGINES[1].engine_id}
                engineFigures={SAMPLE_ENGINE_STRIP}
                presetMenu={<PresetMenu onSave={() => {}} onLoad={() => {}} onRecent={() => {}} />}
                statuses={(engineStatusReply as EngineStatusReply).engines}
                onRefreshStatus={() => {}}
                onOpenSettings={() => {}}
              />
            </div>
          </Specimen>

          <Specimen name="OverviewCard · All engines" file="OverviewCard.tsx" note="no engine picked: the second section is the global store with its total and the link-state meter and legend, whose toggles filter the list (round 14 q2)">
            <div>
              <OverviewCard {...overview} unused={{ total: 6, onOpen: () => {} }} />
            </div>
          </Specimen>

          <Specimen name="OverviewCard · a repository" file="OverviewCard.tsx" note="a repository's figures: By engine lists the engines that reach it with their asset counts, none a button and no All engines row; then Its assets, called here: the repository's own skills, subagents and servers with the calls made in it, at most four, No calls receding, and the notes on later history, uncounted engines and the working folder; the store section is headed by the folder's name; a notice, when given, is its own bordered section above the actions">
            <div>
              <OverviewCard
                {...overview}
                onSelectEngine={undefined}
                engineCounts={SAMPLE_REPO_ENGINE_COUNTS}
                calledHere={SAMPLE_REPO_CALLED_HERE}
                storeHead="hanger-ai"
                notice={<p className="px-2.5 text-small text-ink-2">Linked from the global store.</p>}
              />
            </div>
          </Specimen>

          <Specimen name="OverviewCard · before the first scan" file="OverviewCard.tsx" note="no engines listed yet: no Engines head over nothing; nothing scanned and nothing to review">
            <div>
              <OverviewCard
                {...overview}
                engines={[]}
                storeTotal={0}
                linkLegend={{ counts: { linked: 0, drifted: 0, broken: 0, local: 0, total: 0 }, active: null, onFilter: () => {} }}
                review={null}
                scan={{ scannedAt: null, scanning: false, onRescan: () => {} }}
              />
            </div>
          </Specimen>

          <Specimen name="OverviewPopover" file="OverviewPopover.tsx" note="the card from the window bar when there is no room to dock it: press the sample toggle. shadcn's Popover on Base UI, right-aligned under its anchor, with the overlay elevation around the card's frost; Esc or a click outside closes it, and nothing animates" unclipped>
            <div className="flex items-center gap-2.5">
              <UiTooltip>
                <TooltipTrigger render={<span className="flex shrink-0" />}>
                  <Toggle
                    ref={overviewAnchorRef}
                    pressed={overviewOpen}
                    onPressedChange={() => setOverviewOpen((v) => !v)}
                    aria-label="Sample overview"
                    aria-haspopup="dialog"
                    aria-expanded={overviewOpen}
                  >
                    <GaugeIcon size={16} aria-hidden="true" />
                  </Toggle>
                </TooltipTrigger>
                <TooltipContent side="bottom">Sample overview</TooltipContent>
              </UiTooltip>
              <OverviewPopover open={overviewOpen} onClose={() => setOverviewOpen(false)} anchorRef={overviewAnchorRef}>
                <OverviewCard {...overview} />
              </OverviewPopover>
            </div>
          </Specimen>

          <Specimen name="OverviewHost" file="OverviewHost.tsx" note="the overview card's chrome in one component: the window-bar button (portalled into a cap slot), the popover it opens when the card does not dock, the docked frame, and ⌘E. This sample is not docked, so the button opens the popover">
            <div className="flex items-center gap-2.5">
              <span ref={setHostSlot} className="flex shrink-0" />
              <OverviewHost card={<OverviewCard {...overview} />} capSlot={hostSlot} docked={false} hidden={false} />
            </div>
          </Specimen>

          <Specimen name="ReviewPillActions" file="ReviewPillActions.tsx" note="the review pill's action row; a duplicate among the issues withholds Show in list, and no issue at all renders nothing">
            <ReviewPillActions
              issues={[SAMPLE_REVIEW_ISSUE, { ...SAMPLE_REVIEW_ISSUE, id: "Skills:duplicate:/sample", kind: "duplicate" }]}
              onStateFilterChange={() => {}}
              onReview={() => {}}
            />
          </Specimen>

          <Specimen name="GelMeter" file="GelMeter.tsx" note="aqua marks the linked share only; the review split stays glass; the line tone, the overview card's kind rows, is a 3px ink bar against a max with an end tick, never aqua, and an empty segments list is the bare track">
            <div className="flex flex-col gap-4">
              <GelMeter
                label={`${SAMPLE_COUNTS.linked} linked, ${SAMPLE_COUNTS.drifted} drifted, ${SAMPLE_COUNTS.broken} broken, ${SAMPLE_COUNTS.local} local only`}
                segments={[
                  { key: "linked", value: SAMPLE_COUNTS.linked, aqua: true },
                  { key: "drifted", value: SAMPLE_COUNTS.drifted, barClass: "bg-state-warning" },
                  { key: "broken", value: SAMPLE_COUNTS.broken, barClass: "bg-state-danger" },
                  { key: "local", value: SAMPLE_COUNTS.local },
                ]}
              />
              <GelMeter
                label={`${SAMPLE_REVIEW.broken} broken, ${SAMPLE_REVIEW.drifted} drifted, ${SAMPLE_REVIEW.duplicate} duplicated, ${SAMPLE_REVIEW.parse} won't parse`}
                segments={[
                  { key: "broken", value: SAMPLE_REVIEW.broken, barClass: "bg-state-danger" },
                  { key: "drifted", value: SAMPLE_REVIEW.drifted, barClass: "bg-state-warning" },
                  { key: "duplicate", value: SAMPLE_REVIEW.duplicate, barClass: "bg-line-2" },
                  { key: "parse", value: SAMPLE_REVIEW.parse, barClass: "bg-line" },
                ]}
              />
              <GelMeter tone="line" max={12400} label="Line: 9,951 of 12,400" segments={[{ key: "line", value: 9951 }]} />
              <GelMeter tone="line" label="Line: not measured" segments={[]} />
            </div>
          </Specimen>

          <Specimen name="MechanismGlyph" file="MechanismGlyph.tsx" note="five backend words; hover for the signed tooltip">
            <div className="flex items-center gap-6 flex-wrap">
              {MECHANISMS.map((m) => (
                <span key={m} className="inline-flex items-center gap-2 text-small text-ink-2">
                  <MechanismGlyph mechanism={m} places={m === "symlink" ? ["metrics-board", "mei-recipes"] : undefined} />
                  <span className="font-mono text-micro">{m}</span>
                </span>
              ))}
            </div>
          </Specimen>

          <Specimen name="EngineReachTiles" file="EngineReachTiles.tsx" note="reached engines wear their mark; unreached are empty slots">
            <EngineReachTiles reach={SAMPLE_REACH} />
          </Specimen>

          <Specimen name="EngineReachTiles · switches" file="EngineReachTiles.tsx" note="on Global's MCP servers rows a tile is that engine's switch, here the second one; off is an outline ring, another engine's tile while one is picked fades to 40%, a read-only one fades to 60% with its reason as the tip">
            <div className="flex items-start gap-6 flex-wrap">
              <div className="flex flex-col gap-1.5">
                <EngineReachTiles reach={SAMPLE_REACH.slice(0, 3)} switchFor={sampleTileSwitch("off")} />
                <span className={captionClass}>Off</span>
              </div>
              <div className="flex flex-col gap-1.5">
                <EngineReachTiles reach={SAMPLE_REACH.slice(0, 3)} switchFor={sampleTileSwitch("on")} leadEngine="claude" />
                <span className={captionClass}>Another engine picked</span>
              </div>
              <div className="flex flex-col gap-1.5">
                <EngineReachTiles
                  reach={SAMPLE_REACH.slice(0, 3)}
                  switchFor={sampleTileSwitch("on", "managed_by_plugin")}
                />
                <span className={captionClass}>Read-only</span>
              </div>
            </div>
          </Specimen>

          <Specimen name="EngineLabel · BrandIcon" file="EngineLabel.tsx · BrandIcon.tsx" note="the one icon-plus-name compound">
            <div className="flex items-center gap-6 flex-wrap text-small text-ink-1">
              <EngineLabel engineKey="claude" engineName="Claude Code">Claude Code</EngineLabel>
              <EngineLabel engineKey="codex" engineName="Codex">Codex</EngineLabel>
              <EngineLabel engineKey="gemini" engineName="Gemini CLI">Gemini CLI</EngineLabel>
              <span className="inline-flex items-center gap-2">
                <BrandIcon engineKey="claude" size={16} />
                <BrandIcon engineKey="codex" size={16} />
                <BrandIcon engineKey="gemini" size={16} />
                <BrandIcon engineKey="antigravity" size={16} />
                <BrandIcon engineKey="claude_desktop" size={16} />
                <BrandIcon engineKey="vscode" size={16} />
              </span>
            </div>
          </Specimen>

          <Specimen name="DisclosureBanner" file="DisclosureBanner.tsx" note="three variants; the count prefixes the summary">
            <div className="flex flex-col gap-2">
              <DisclosureBanner variant="warning" summary="scan warnings" count={2}>
                <p className="text-small text-ink-2">Two roots could not be read. Sample text.</p>
              </DisclosureBanner>
              <DisclosureBanner variant="info" summary="nested repos" count={4}>
                <p className="text-small text-ink-2">Four directories are repositories in their own right. Sample text.</p>
              </DisclosureBanner>
              <DisclosureBanner variant="error" summary="Per-asset project links have not been recorded yet">
                <p className="text-small text-ink-2">A notice that is a sentence, not a tally. Sample text.</p>
              </DisclosureBanner>
            </div>
          </Specimen>

          <Specimen name="GroupHead · a repository's rows" file="GroupHead.tsx" note="a group's head on Global's list and a repository's, after T3's shelf head: the label, a 1px rule, the backend's figure. Under it, ListRows as a repository draws them: the Engine word on the left of line 2, the State word on the right, coloured for a drift or a file that won't parse. Select a row">
            <div className="max-w-[640px] flex flex-col">
              <GroupHead label="Sample group" figure={3} />
              <div className="flex flex-col gap-px">
                {[SAMPLE_ASSET, SAMPLE_ASSET_DRIFTED, SAMPLE_ASSET_BROKEN].map((item) => {
                  const figure = repoRowFigure(item);
                  return (
                    <ListRow
                      key={item.id}
                      kind={item.category === "Rules" ? "rule" : item.category === "Subagents" ? "subagent" : "skill"}
                      name={item.name}
                      detail={repoRowDetail(item)}
                      figure={figure.text}
                      figureTone={figure.tone}
                      reach={null}
                      muted={item.parseStatus === "failed"}
                      selected={selectedRow === item.id}
                      onSelect={() => setSelectedRow(item.id ?? null)}
                    />
                  );
                })}
              </div>
            </div>
          </Specimen>

          <Specimen name="ListRow" file="ListRow.tsx" note="Global's two-line row, after T3 Code: name, then a server's transport and the engine marks; the description or status sentence below, and one figure on the right. Line 2 draws only what exists. Hover a row; the second is selected; the third won't parse">
            <div className="max-w-[640px] flex flex-col gap-px">
              <ListRow
                kind="skill"
                name="writing-great-skills"
                detail="Write a skill an agent can follow"
                figure="In 2 projects"
                reach={SAMPLE_REACH.slice(0, 3)}
                selected={false}
                onSelect={() => {}}
              />
              <ListRow
                kind="server"
                name="chrome-devtools"
                chip="stdio"
                detail="Registered in 2 engines"
                figure="12 tools"
                reach={SAMPLE_REACH.slice(0, 2)}
                switchFor={sampleTileSwitch("on")}
                selected
                onSelect={() => {}}
              />
              <ListRow kind="rule" name="AGENTS.md" figure="Global only" reach={SAMPLE_REACH.slice(0, 1)} muted selected={false} onSelect={() => {}} />
            </div>
          </Specimen>

          <Specimen name="ScanStatusIndicator" file="ScanStatusIndicator.tsx" note="the foot line's live progress: a scan, and with none running a long read of the session files">
            <div className="flex items-center gap-6 flex-wrap">
              <ScanStatusIndicator status={SAMPLE_SCAN_STATUS} progress={null} />
              <ScanStatusIndicator status={{ phase: "idle", activeRootLabel: null, queued: 0 }} progress={SAMPLE_USAGE_PROGRESS} />
            </div>
          </Specimen>

          <Specimen name="ReadingProgress" file="ReadingProgress.tsx" note="a long read of the session files, a percent over the line-tone progress meter: under a setting in Settings → Data, and as the Usage section's row">
            <div className="max-w-[384px] flex flex-col gap-4">
              <ReadingProgress percent={SAMPLE_USAGE_PROGRESS.percent!} />
              <ReadingProgress percent={SAMPLE_USAGE_PROGRESS.percent!} row />
            </div>
          </Specimen>

          <Specimen name="HangerMark" file="HangerMark.tsx" note="--brand, currentColor, three sizes" sample={false}>
            <div className="flex items-end gap-6">
              <HangerMark size={22} />
              <HangerMark size={32} />
              <HangerMark size={48} />
            </div>
          </Specimen>

          <Specimen name="InspectorCap" file="InspectorCap.tsx" note="the inspector column's cap; when the row overflows the chip sheds into the header's ⋮, leaving a dot on the glyph" unclipped>
            {/* Wider than the inspector's 384px floor so nothing sheds here
                and the chip is on the surface. */}
            <div ref={capHostRef} className="relative w-[448px] border border-line rounded-inner bg-page">
              <InspectorCap
                asset={{ category: "Skills" }}
                place="Global"
                findings={SAMPLE_FINDINGS}
                inspectorExpanded={false}
                clampTo={capHostRef}
                hasActions
                onReview={() => {}}
                onToggleExpanded={() => {}}
                onToggleInspector={() => {}}
              />
            </div>
          </Specimen>

          <Specimen name="AssetActions" file="AssetActions.tsx" note="the inspector header's actions: the split button (the editor's mark opens in it; the chevron lists the editors and Finder), then the ⋮ with Update, Link to…, Needs review, Copy path and Reveal in Finder. Sample editor; Update does nothing" unclipped>
            <div className="flex items-center justify-end w-[384px] border border-line rounded-inner bg-page p-2">
              <AssetActions
                chosenEditor="Sample editor"
                onOpenInEditor={() => {}}
                onOpenWith={() => {}}
                onLink={() => {}}
                onCopyPath={() => {}}
                onReveal={() => {}}
                onUpdate={() => {}}
                findings={SAMPLE_FINDINGS}
                onReview={() => {}}
              />
            </div>
          </Specimen>

          <Specimen name="ListCard · ListCardRow" file="ListCard.tsx" note="icon · label · right-aligned value; the divider lives on row after row">
            <div className="max-w-[384px]">
              <ListCard>
                {/* A long value is capped by the caller, the way the Identity
                    card's Path row does it: the row lets the value shrink
                    and ellipsize, but the label's box grows from zero, so
                    an uncapped path starves the label first. */}
                <ListCardRow
                  icon={<DocumentIcon size={14} aria-hidden="true" />}
                  label={<span className="font-mono">SKILL.md</span>}
                  value={
                    <span className="block max-w-55 truncate" title="~/.agents/skills/writing-great-skills">
                      ~/.agents/skills/writing-great-skills
                    </span>
                  }
                />
                <ListCardRow icon={<LinkIcon size={14} aria-hidden="true" />} label="Mechanism" wide="Symlink" />
                <ListCardRow
                  icon={<Square2StackIcon size={14} aria-hidden="true" />}
                  label="Copies"
                  value="3"
                  trailing={
                    <Tooltip label="Sample row action" placement="bottom">
                      <button
                        type="button"
                        aria-label="Sample row action"
                        className="ml-auto w-[21px] h-[21px] rounded-pill grid place-items-center text-ink-3 hover:bg-plane-2 hover:text-ink-1 transition-colors duration-hover cursor-pointer"
                      >
                        <CodeBracketIcon size={13} aria-hidden="true" />
                      </button>
                    </Tooltip>
                  }
                />
              </ListCard>
            </div>
          </Specimen>

          <Specimen name="ReachCard" file="ReachCard.tsx" note="the inspector's Reach section; press a plate, or arrow across them">
            <div className="max-w-[384px]">
              <ReachCard reach={SAMPLE_REACH} />
            </div>
          </Specimen>

          <Specimen name="UsageSection" file="UsageSection.tsx" note="the first section of an inspector's Details tab: a skill's calls beside a loader Hanger does not count, under a later read, a skill with none that a subagent preloads, a server with an engine it cannot read now, counting off, and a first read under way">
            <div className="max-w-[384px]">
              {SAMPLE_USAGE.map((s, i) => (
                <UsageSection key={i} usage={s.usage} noun={s.noun} progress={s.progress ?? null} />
              ))}
            </div>
          </Specimen>

          <Specimen name="OriginValue" file="OriginValue.tsx" note="in a row's wide slot, as the Identity card feeds it; a link out when the origin carries a URL, muted when Hanger could not check">
            {/* The muted form carries no size of its own; the row's slot
                sets it, so the value is shown where it lives. */}
            <div className="max-w-[384px]">
              <ListCard>
                <ListCardRow label="Origin" wide={<OriginValue origin={SAMPLE_ORIGIN} variant="identity" />} />
                <ListCardRow label="Origin" wide={<OriginValue origin={SAMPLE_ORIGIN_BLOCKED} variant="identity" />} />
              </ListCard>
            </div>
          </Specimen>

          <Specimen name="ScanStamp" file="ScanStamp.tsx" note="an age that re-reads every 30 s; null reads as not scanned">
            <div className="flex items-center gap-6">
              <ScanStamp scannedAt={scannedAt} className="font-flex text-micro text-ink-3" />
              <ScanStamp scannedAt={null} className="font-flex text-micro text-ink-3" />
            </div>
          </Specimen>

          <Specimen name="OverlayThumb" file="OverlayThumb.tsx" note="the inspector body's scrollbar, drawn over the content instead of beside it: the native bar is hidden and this thumb rides in the scroller's 6px side padding, so nothing moves. It shows while the pointer is over the box or the box is scrolling, and only where the content overflows; it takes no pointer, so it cannot be dragged. Sample lines">
            <div className="max-w-[384px] h-32 flex flex-col border border-line rounded-plane">
              <div className="flex-1 min-h-0 overflow-y-auto scroll-overlay">
                <OverlayThumb />
                {Array.from({ length: 12 }, (_, i) => (
                  <div key={i} className={`mx-[12px] py-1 ${captionClass}`}>
                    Sample line {i + 1}
                  </div>
                ))}
              </div>
            </div>
          </Specimen>

          <Specimen name="CollapsibleGroup" file="CollapsibleGroup.tsx" note="a folding group on Global's list, after T3's shelf head: the label, a 1px rule, the figure where there is one, and a chevron that points down while open; the whole head is the button. Sample rows">
            <div className="max-w-[534px]">
              <CollapsibleGroup id="sample-collapsible-group" label="Sample group" figure={2}>
                <ListRow kind="skill" name="sample-one" detail="Sample detail" reach={null} selected={false} onSelect={() => {}} />
                <ListRow kind="rule" name="sample-two" detail="Sample detail" reach={null} selected={false} onSelect={() => {}} />
              </CollapsibleGroup>
            </div>
          </Specimen>

          <Specimen name="NotLoadedGroup" file="NotLoadedGroup.tsx" note="Not loaded by ‹engine›, at the end of Global's list: folded until asked, no figure, each row with ReachCard's reason; a row opens the inspector">
            <div className="max-w-[534px] border border-line rounded-plane pb-1.5">
              <NotLoadedGroup engineName={SAMPLE_ENGINES[1].engine_name} rows={SAMPLE_NOT_LOADED} defaultOpen />
            </div>
          </Specimen>

          <Specimen name="KeptSkillsGroup" file="KeptSkillsGroup.tsx" note="Switched off, after the Skills group on Global, or just before Not loaded by when a picked engine shows no Skills rows: the backend's count in the head, no figure when an engine is picked, each row the skill's name and that it is off for every engine; a row opens the kept skill in the inspector. Sample skills; the rows do nothing">
            <div className="max-w-[534px] border border-line rounded-plane pb-1.5">
              <KeptSkillsGroup kept={SAMPLE_KEPT_SKILLS} showFigure selectedKey={SAMPLE_KEPT_SKILLS_SELECTED} />
            </div>
          </Specimen>

          <Specimen name="GroupTicks" file="GroupTicks.tsx" note="in the left margin of Global's lane, one tick per group on screen and none for a single group: ticks rest short and dim, the brighter, longer one is the group in view; hover the rail and they all grow, the one under the pointer most; hover one for the header's own words, click it to bring that header to the top. Sample groups">
            <GroupTicksSpecimen />
          </Specimen>

          <Specimen name="KeptSkillDetail" file="KeptSkillDetail.tsx" note="a kept skill's inspector body, under the header that holds its one switch: off for every engine, when it was switched off and what Hanger did with it; the second also says a skill of its name is back in the store and that the switch-off did not finish">
            <div className="max-w-[384px] flex flex-col gap-3">
              {SAMPLE_KEPT_SKILL_DETAILS.map((skill) => (
                <div key={skill.key} className="border border-line rounded-plane flex">
                  <KeptSkillDetail skill={skill} />
                </div>
              ))}
            </div>
          </Specimen>

          <Specimen name="GhSkillUpdate" file="GhSkillUpdate.tsx" note="The line under a store skill's name that says why gh won't update it: a pinned skill, then one gh has no source for. A skill gh will update draws nothing here; its Update is in the header ⋮ (AssetActions). Sample skills">
            <div className="max-w-[384px] flex flex-col gap-3">
              <GhSkillUpdate skill={{ ...SAMPLE_GH_SKILL, pinned: true }} />
              <GhSkillUpdate skill={{ ...SAMPLE_GH_SKILL, source_url: null }} />
            </div>
          </Specimen>

          <Specimen name="HangerSkillUpdate" file="HangerSkillUpdate.tsx" note="Update on the inspector of a skill Hanger installed itself: where it came from (the install record's repository and commit), a note when the folder has been changed since, the button, and the line the last press left: up to date, an update waiting for approval, or why it could not be prepared. Sample skill; Update does nothing">
            <div className="max-w-[384px] flex flex-col gap-3">
              <HangerSkillUpdate source={SAMPLE_HANGER_SOURCE} pending={false} line={null} onUpdate={() => {}} />
              <HangerSkillUpdate source={{ ...SAMPLE_HANGER_SOURCE, changed_locally: true }} pending={false} line="The update to pdf-forms is waiting for your approval." onUpdate={() => {}} />
              <HangerSkillUpdate source={SAMPLE_HANGER_SOURCE} pending line="pdf-forms is up to date." onUpdate={() => {}} />
            </div>
          </Specimen>

          <Specimen name="SearchPalette" file="SearchPalette.tsx" note="⌘K's panel without its wash; the rows are fixtures in the backend's order and the mark is the matched run — type, and nothing filters, because the backend ranks" unclipped>
            <SearchPaletteSpecimen />
          </Specimen>

          <Specimen name="AllEnginesSwitch" file="AllEnginesSwitch.tsx" note="the MCP server inspector's header with its switch for every engine: On, On in some, Off. The button is named for what it does, carries aria-pressed (mixed for On in some) and is disabled while its group runs; the switches here are samples and do nothing">
            <AllEnginesSwitchSpecimen />
          </Specimen>

          <Specimen name="HeaderSwitch" file="HeaderSwitch.tsx" note="the switch at the end of an inspector header, here a store skill's: On, Off, and pending while its request runs. AllEnginesSwitch above is the same switch with an MCP server's words. The button is named for what a click does and carries aria-pressed; the switches here are samples and do nothing">
            <HeaderSwitchSpecimen />
          </Specimen>

          <Specimen name="SwitchNotice" file="SwitchNotice.tsx" note="the pill without its fixed band and status region; a switch with its Undo, and a failure. It stays until dismissed or replaced, because it carries Undo — the buttons here are samples and do nothing">
            <div className="flex flex-col items-start gap-3">
              {SAMPLE_SWITCH_NOTICES.map((notice) => (
                <SwitchNoticePill
                  key={notice.line}
                  notice={notice}
                  onUndo={() => {}}
                  onDismiss={() => {}}
                  undoLabel="Sample undo"
                  dismissLabel="Sample dismiss"
                />
              ))}
            </div>
          </Specimen>

          <Specimen name="RecentChanges" file="RecentChanges.tsx" note="the Recent changes sheet's list, reached from ⌘K: the backend's count in the heading, one row per write Hanger made with the server or skill it kept off, newest first. Undo on every row; Restore on file and key writes, where a key write's says why it can't, and it writes only from the warning it opens. What is unavailable says why on hover. Sample rows; the buttons do nothing">
            <div className="border border-line rounded-plane">
              <RecentChanges changes={SAMPLE_RECENT_CHANGES} onUndo={async () => {}} onRestore={async () => {}} />
            </div>
          </Specimen>

          <Specimen name="PluginsList" file="PluginsPane.tsx" note="the Plugins screen's list: the engine's plugins with Turn on or Turn off, Update and Uninstall (each of the last two asks inline first), a setup line where a plugin has settings only the engine can ask for, Marketplaces with Add marketplace and Remove, and the Hooks file and Plugin cache rows with Open in editor. The figures are the backend's. Sample plugins; the buttons do nothing, and a missing engine draws one line">
            <div className="flex flex-col gap-4">
              <div className="border border-line rounded-plane">
                <PluginsList plugins={SAMPLE_PLUGINS} busy={false} onChange={() => {}} onInstall={() => {}} onAdd={() => {}} onRemove={() => {}} onOpen={() => {}} />
              </div>
              <div className="border border-line rounded-plane">
                <PluginsList plugins={SAMPLE_PLUGINS_NOT_INSTALLED} busy={false} onChange={() => {}} onInstall={() => {}} onAdd={() => {}} onRemove={() => {}} onOpen={() => {}} />
              </div>
            </div>
          </Specimen>

          <Specimen name="PresetMenu" file="ProfileControl.tsx" note="the overview card's preset menu, right-aligned in the picked engine's section footer on Global's card only: Save preset… and Load preset… open the Presets sheet on its field or its list, and Recent changes opens that sheet. The items do nothing here">
            <div className="flex justify-end w-[280px]">
              <PresetMenu onSave={() => {}} onLoad={() => {}} onRecent={() => {}} />
            </div>
          </Specimen>

          <Specimen name="ProfileControl" file="ProfileControl.tsx" note="the Presets sheet, reached from the card's menu or ⌘K: a short explainer and four numbered steps under the heading, the save field with what it saves, then each saved preset with the backend's server figure and its age, Load and Delete. A taken name says so inline with Replace and Cancel, never a dialog; Delete is one click and its tooltip says what it does. Sample presets; nothing is written">
            <div className="border border-line rounded-plane">
              <ProfileControl
                profiles={SAMPLE_PRESETS}
                onSave={async (name) => ({ name, saved_at_ms: Date.now(), server_count: 4 })}
                onDelete={async () => {}}
                preview={() => null}
              />
            </div>
          </Specimen>

          <Specimen name="ProfilePreview" file="ProfilePreview.tsx" note="what loading a preset would change, under its row on the Presets sheet: the backend's three figures, a line per change and per server Hanger will leave alone with its reason, and the Turn everything else off checkbox, which asks again. Load is disabled when nothing would change. Sample plan; the buttons do nothing">
            <div className="border border-line rounded-plane p-3 max-w-[560px]">
              <ProfilePreview
                name="Sample coding"
                plan={SAMPLE_PRESET_PLAN}
                everythingElseOff={false}
                onToggleEverythingElseOff={() => {}}
                onLoad={() => {}}
                onCancel={() => {}}
              />
            </div>
          </Specimen>

          <Specimen name="ProposalPill" file="ProposalPill.tsx" note="the switch notice's waiting variant: what an engine asks Hanger to change, or the backend's count when several wait, and Review. It has no dismiss and goes when nothing waits; the button here is a sample and does nothing">
            <div className="flex flex-col items-start gap-3">
              {SAMPLE_PENDING.map((pending) => (
                <ProposalPill key={pending.count} pending={pending} onReview={() => {}} reviewLabel="Sample review" />
              ))}
            </div>
          </Specimen>

          <Specimen name="ProposalBand" file="ProposalBand.tsx" note="the approval band, at the top of the item's own inspector or under the pill: each waiting change, oldest first and at most five, headed by the pill's line, then what Hanger would change (lines and commands verbatim, in mono) and Approve and Decline. Sample proposals; the buttons do nothing">
            <div className="max-w-[384px]">
              <ProposalBand proposals={SAMPLE_PROPOSALS} onDecide={() => {}} isBusy={() => false} approveLabel="Sample approve" declineLabel="Sample decline" />
            </div>
          </Specimen>

          <Specimen name="SkillInstallCard" file="SkillInstallCard.tsx" note="the install an agent proposed, under the approval band's line: where the skill comes from and goes, every file with its size and type, the flags, and each text file's text. SKILL.md opens whole, a script opens at its first 200 lines marked Runs code, another text file opens when asked with Show all for the rest, and a binary file has no body. Sample data: nothing is fetched or read">
            <div className="max-w-[384px]">
              <SkillInstallCard preview={SAMPLE_INSTALL_PROPOSAL} readFile={sampleReadInstallFile} />
            </div>
            {/* The same card for the person's own Update: each file marked against the install record, one the new folder lost, and the
                warning for a folder they changed. */}
            <div className="max-w-[384px] mt-4">
              <SkillInstallCard preview={SAMPLE_UPDATE_PROPOSAL} readFile={sampleReadInstallFile} />
            </div>
          </Specimen>

          <Specimen name="AskBarView" file="AskBarView.tsx" note="the floating Ask bar, once per state, each the real bar in a fixed box that stands in for the main column (the bar is absolute at the foot of it): at rest as a pill with the field and ⌘J; focused before a thread with the question chips, All suggestions and the history icon; the model picker (click the chip) for a person with a key in two providers; no key, which sends a person to Settings; streaming with Stop where Send was, and the answer arriving as text with its caret (the validated answer takes the same place, as in the full-screen state after it); full screen (Expand) with tool lines, an answer and its references, the one centred column; a change waiting in the approval band; an answer cut for length and said so; a refusal; a busy provider with its own words under the line; and the history menu with no earlier chats (click the clock). Sample data; nothing sends, and the field and buttons do nothing">
            <div className="flex flex-col gap-6">
              {SAMPLE_ASK_STATES.map((s) => (
                <AskBarSpecimen key={s.id} s={s} />
              ))}
            </div>
          </Specimen>

          <Specimen name="AskSteps" file="AskSteps.tsx" note="what a run did before it answered, as one group under the question: while it works, the shimmering Working line, open, with a line for each tool step so far and, between them, the text a reply said while it ran tools (or the line alone before the first step); the shimmer stops at the first word of the answer and the group closes; once the run is over, Worked for its measured time, closed; and for a chat opened from disk, the steps it kept (it has no time). The header is the only control: a click opens or closes the list. Sample tool names; nothing runs">
            <div data-testid="ask-steps-specimen" className="flex max-w-[384px] flex-col gap-3">
              <AskSteps calls={["find_assets", "reach"]} live answered={false} />
              <AskSteps calls={["find_assets", "reach"]} live answered={false} narration={[{ at: 1, text: "Now the engines that read it." }]} />
              <AskSteps calls={[]} live answered={false} />
              <AskSteps calls={["find_assets", "reach"]} live={false} answered workedMs={12_400} />
              <AskSteps calls={["find_assets", "reach"]} live={false} answered workedMs={65_000} />
              <AskSteps calls={["find_assets", "reach"]} live={false} answered />
            </div>
          </Specimen>

          <Specimen name="AskActions" file="AskActions.tsx" note="the row under the last answer: two icon buttons, Copy answer, which puts the answer's text blocks on the clipboard and turns into a check named Copied for two seconds once the clipboard took it, and Try again, which asks the same question again; each says its name in a tip. At the right edge, when the answer was produced as a local time, quiet, with the full date and time in its title; a turn with no time draws none. References are not text and are not copied. Sample answer and a fixed sample time; Try again does nothing here">
            <div data-testid="ask-actions-specimen" className="max-w-[384px]">
              <AskActions answer={{ blocks: [{ kind: "text", text: "Sample answer text." }], shortened: false }} at={new Date(2026, 11, 2, 14, 14).getTime()} onRetry={() => {}} />
            </div>
          </Specimen>

          <Specimen name="AskText" file="AskText.tsx" note="one text block of a validated answer, read as markdown and drawn as elements, on the answer's own type: paragraphs, bold, code and a list; a table; a fenced block with a Copy code button in its corner, which copies that block's text only and turns into a check named Copied for two seconds; and a link, drawn as its text and its address with no underline, no button and nothing to click. The last block is a hostile answer drawn as text: a script tag, an image tag with a handler, a javascript: link, an image and a data: link make no element, and a bidi control inside a word is removed. Sample text; nothing is fetched or sent">
            <div data-testid="ask-text-specimen" className="flex max-w-[384px] flex-col gap-3 text-base-app text-ink-1 leading-body">
              <AskText text={ASK_TEXT_SAMPLE} />
              <AskText text={ASK_TEXT_HOSTILE} />
            </div>
          </Specimen>

          <Specimen name="ModelPicker" file="ModelPicker.tsx" unclipped note="the Ask bar's model chip and its popover. The chip is borderless 13px text: the vendor's mark and the stored model. Clicking it opens a 420px popover upward from the chip's right edge. A rail (All, then one mark per keyed vendor) filters the list, and a search field sits above it. The list holds Auto and each vendor's models, with a heading per vendor in All and a check on the one that runs. With one keyed vendor there is no rail and no heading. A list shows placeholder rows while it loads. If it fails, its existing failure line shows and the stored model can still be picked. A search with no hit says so. Sample names; nothing is asked and a pick does nothing">
            <ModelPickerSpecimen />
          </Specimen>

          <Specimen name="SendButton · gel-send" file="AskBarView.tsx" note="the Ask bar's Send and Stop buttons, one material: the meter's gel under its gloss, the Switch's lit edge, a soft glow underneath, and the arrow in the Switch bead's white. Stop swaps the arrow for a square. The --send-* tokens in tokens.css hold the colours, so the ink gel or a dark arrow is a change there. Disabled goes grey at half strength. Hover brightens a button and a press dims it, so try both with a pointer. Sample buttons; nothing sends">
            <div data-testid="send-button-specimen" className="flex flex-wrap items-end gap-x-8 gap-y-4">
              {(
                [
                  ["Rest", "Send", false, false],
                  ["Empty field: disabled", "Send", true, false],
                  ["Running: Stop", "Stop", false, true],
                ] as const
              ).map(([label, name, disabled, stop]) => (
                <div key={label} className="flex flex-col items-start gap-2">
                  <span className="font-flex text-micro text-ink-3">{label}</span>
                  <button type="button" aria-label={name} disabled={disabled} className={sendButtonClass}>
                    {stop ? <Icons.StopIcon size={12} aria-hidden="true" /> : <Icons.ArrowUpIcon size={14} aria-hidden="true" />}
                  </button>
                </div>
              ))}
            </div>
          </Specimen>

          <Specimen name="AgentReference" file="AgentReference.tsx" note="what an answer's asset, engine and proposal blocks draw as: the asset as a list row, the engine by its mark and name, a proposal by the ask line the approval band uses. The blocks carry ids and the names are the backend's, so an id the backend no longer knows reads as unavailable (the last row). Sample ids; nothing is a link">
            <div data-testid="agent-reference-specimen" className="flex max-w-[384px] flex-col gap-3">
              <Reference block={{ kind: "asset", asset_id: "agent-sample-skill" }} host={SAMPLE_AGENT_HOST} />
              <Reference block={{ kind: "engine", engine_id: "claude-code" }} host={SAMPLE_AGENT_HOST} />
              <Reference block={{ kind: "proposal", proposal_id: SAMPLE_PROPOSALS[0].id }} host={SAMPLE_AGENT_HOST} />
              <Reference block={{ kind: "asset", asset_id: "agent-sample-gone" }} host={SAMPLE_AGENT_HOST} />
            </div>
          </Specimen>

          <Specimen name="PromptInput" file="ui/prompt-input.tsx" note="a question box, trimmed from Vercel AI Elements (Apache-2.0): a form around a bordered group, a borderless field and a footer holding the submit button. Enter is a newline; the button takes its look from the host (the fill mini here). Sample text; the button does nothing. The Ask bar draws its own field through it, with the group restyled: see the AskBarView specimen">
            <div className="max-w-[384px]">
              <PromptInput onSubmit={() => {}}>
                <PromptInputBody>
                  <PromptInputTextarea rows={3} className="resize-y" aria-label="Sample question" defaultValue="Sample question" />
                </PromptInputBody>
                <PromptInputFooter>
                  <PromptInputSubmit className={miniBtnFillClass}>Sample ask</PromptInputSubmit>
                </PromptInputFooter>
              </PromptInput>
            </div>
          </Specimen>

          <Specimen name="Tool" file="ui/tool.tsx" note="one streamed tool line in the Ask bar, trimmed from Vercel AI Elements (Apache-2.0): the mark and Hanger's title for the tool. Static: no button, no state. Sample title">
            <div className="max-w-[384px]">
              <Tool>
                <ToolHeader title="Sample tool title" />
              </Tool>
            </div>
          </Specimen>

          <Specimen name="Confirmation" file="ui/confirmation.tsx" note="a proposal's card inside the approval band, trimmed from Vercel AI Elements (Apache-2.0): the ask line, the request, then the two actions as the mini pair. A plain group, not an alert. Sample words; the buttons do nothing">
            <div className="max-w-[384px]">
              <Confirmation approval={{ id: "sample" }} state="approval-requested">
                <ConfirmationTitle className={sectionHeadClass}>Sample engine asks to switch sample-server off</ConfirmationTitle>
                <ConfirmationRequest>
                  <span className={captionClass}>Sample: Hanger will run</span>
                </ConfirmationRequest>
                <ConfirmationActions className="justify-start self-start">
                  <ConfirmationAction className={miniBtnClass}>Sample approve</ConfirmationAction>
                  <ConfirmationAction className={miniBtnClass}>Sample decline</ConfirmationAction>
                </ConfirmationActions>
              </Confirmation>
            </div>
          </Specimen>

          <Specimen name="Conversation" file="ui/conversation.tsx" note="the Ask bar's scroll region, trimmed from Vercel AI Elements (Apache-2.0), in its two modes. Top: the log that stays pinned to its foot while the reader is there and lets go once they scroll up, with an empty state beneath. Middle: the bar's mode (follow off), which pins the new question to the top instead, leaves a spacer under a short answer, and draws a scroll-to-bottom pill while more than 20px sit below the view; the pill is measured, so it shows only in the app and only at the top of a list this tall. No export. Sample lines and words">
            <div data-testid="conversation-specimens" className="flex max-w-[384px] flex-col gap-3">
              <div className="flex h-32 rounded-control border border-line">
                <Conversation aria-label="Sample conversation">
                  <ConversationContent>
                    {["Sample line one", "Sample line two", "Sample line three", "Sample line four", "Sample line five", "Sample line six"].map((t) => (
                      <p key={t} className={captionClass}>{t}</p>
                    ))}
                  </ConversationContent>
                </Conversation>
              </div>
              <div data-testid="conversation-ask-specimen" className="flex h-32 rounded-control border border-line">
                <Conversation follow={false} aria-label="Sample conversation that does not follow">
                  <ConversationContent>
                    {SAMPLE_CONVERSATION_LINES.map((t) => (
                      <p key={t} className={captionClass}>{t}</p>
                    ))}
                  </ConversationContent>
                </Conversation>
              </div>
              <div className="flex h-24 rounded-control border border-line">
                <ConversationEmptyState title="Sample empty title" description="Sample empty description" />
              </div>
            </div>
          </Specimen>

          <Specimen name="Message" file="ui/message.tsx" note="one side of the exchange in the Ask bar, trimmed from Vercel AI Elements (Apache-2.0): the person's message in a plate set to the right, the answer plain and to the left. Text only, never parsed. Sample words">
            <div className="flex max-w-[384px] flex-col gap-3">
              <Message from="user">
                <MessageContent>Sample question</MessageContent>
              </Message>
              <Message from="assistant">
                <MessageContent>Sample answer in plain text</MessageContent>
              </Message>
            </div>
          </Specimen>
        </Section>
      </div>

      <div className="h-8 shrink-0 flex items-center px-[18px] gap-3.5 font-flex text-micro text-ink-3">
        <span>Dev builds only · every figure on this page is sample data</span>
      </div>
    </div>
  );
}

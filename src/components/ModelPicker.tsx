import { useCallback, useRef, useState, type RefObject } from "react";
import { Command } from "cmdk";
import BrandIcon from "./BrandIcon";
import { CheckIcon, ChevronDownIcon, CpuChipIcon, MagnifyingGlassIcon } from "./icons";
import { Popover, PopoverContent, PopoverTrigger } from "./ui/popover";
import { captionClass, rowProseClass } from "./typeRoles";
import { cn } from "../lib/utils";
import type { AgentSetup } from "../types/agent";
import type { AiProvider, ModelChoices } from "../utils/aiKeysClient";
import {
  AGENT_PICKER_LABEL,
  ALL_VENDORS_LABEL,
  AUTO_LABEL,
  NO_KEY_LINE,
  OPEN_SETTINGS_LABEL,
  SEARCH_MODELS_LABEL,
  SELECT_MODEL_LABEL,
  autoUsesLine,
  noMatchesLine,
  providerName,
} from "../utils/agentCopy";
import { modelsEmptyLine, modelsFailedLine } from "../utils/aiKeysCopy";

/** What the picker knows of one vendor's models: still asked, refused, or listed. */
export type ModelList = "loading" | "failed" | ModelChoices;
export type ModelLists = Partial<Record<AiProvider, ModelList>>;

/** The chip: borderless, a row taller than the suggestion chips for the hit target, the body role in ink-2. */
const chipClass = cn(rowProseClass, "h-8 max-w-[14rem] shrink-0 gap-1.5 px-2 inline-flex items-center rounded-control");

/** The title band is 36px (`h-9`). The popover opens upward from the field and lists every model a key can see; Base UI caps it
 *  to the room above the field, which runs to the window's top edge, so it is told to stop a gap short of the band. */
const BAND = 36;
const GAP = 8;
const COLLISION_PADDING = { top: BAND + GAP, right: 5, bottom: 5, left: 5 };

const AUTO = "auto";
/** The rail's "every vendor" state. It is state, not copy: the slot's label is `ALL_VENDORS_LABEL`, which may be reworded. */
const ALL = "all";
const rowClass =
  "flex min-h-7 w-full cursor-pointer select-none items-center gap-2 rounded-soft px-1.5 font-flex text-small text-ink-1 transition-colors duration-hover data-[selected=true]:bg-tint";
const railButtonClass =
  "inline-flex h-8 w-9 shrink-0 cursor-pointer items-center justify-center rounded-soft font-sans text-small text-ink-2 transition-colors duration-hover hover:bg-tint-plane hover:text-ink-1 aria-pressed:bg-tint-plane aria-pressed:font-medium aria-pressed:text-ink-1";

/** A provider's mark. The brand sprite has Claude and Gemini; it has none for OpenAI, so that one is a neutral chip icon. */
function ProviderMark({ provider, size = 14 }: { provider: AiProvider; size?: number }) {
  if (provider === "openai") return <CpuChipIcon size={size} className="shrink-0" aria-hidden="true" />;
  return <BrandIcon engineKey={provider === "anthropic" ? "claude_ai" : "gemini"} size={size} />;
}

/** Placeholder rows while a list loads: tokens only, no words, and not options, so the arrow keys skip them. */
function Skeleton() {
  return (
    <>
      {[0, 1, 2].map((i) => (
        <div key={i} data-testid="model-skeleton" aria-hidden="true" className="mx-1.5 my-1 h-5 rounded-soft bg-tint motion-safe:animate-pulse" />
      ))}
    </>
  );
}

const keyedOf = (setup: AgentSetup) => setup.providers.filter((p) => p.state !== "none").map((p) => p.provider);
const storedOf = (setup: AgentSetup, provider: AiProvider) => setup.providers.find((p) => p.provider === provider)?.model ?? null;
const valueOf = (provider: AiProvider, id: string) => `${provider}:${id}`;

/**
 * The popover's body: a vendor rail, a search field over one list. Mounted only while the popover is open, so the search, the
 * rail's pick and the highlight start over every time. cmdk owns the keys: typing stays in the field, the arrows move the
 * highlight (`data-selected`), Enter picks it. `shouldFilter` is off because the rows are filtered here, in the order the
 * lists came, and cmdk's own ranking would reorder the grouped list. cmdk spends `aria-selected` on the highlight, so a
 * row's check is `aria-checked`.
 */
function Panel({
  setup,
  models,
  searchRef,
  onPick,
  onAuto,
}: {
  setup: AgentSetup;
  models: ModelLists;
  searchRef: RefObject<HTMLInputElement | null>;
  onPick: (provider: AiProvider, model: string) => void;
  onAuto: () => void;
}) {
  const { selected, auto } = setup;
  const keyed = keyedOf(setup);
  const [vendor, setVendor] = useState<AiProvider | typeof ALL>(ALL);
  const [query, setQuery] = useState("");

  // A long list opens at its top; the checked row is brought to the middle once the popup has been sized (the next frame).
  const reveal = useCallback((row: HTMLElement | null) => {
    if (row) requestAnimationFrame(() => row.scrollIntoView({ block: "center" }));
  }, []);

  // Auto runs the first keyed vendor's model, as the backend picks it: the stored one while the list still holds it, else the list's selection.
  const autoList = models[keyed[0]];
  const autoStored = storedOf(setup, keyed[0]);
  const autoModel = typeof autoList !== "object" ? null : autoStored && autoList.models.includes(autoStored) ? autoStored : autoList.selected;

  // The one check in the whole popover says what runs: Auto while nothing is picked, else the selected vendor's stored model.
  const listed = selected ? models[selected] : undefined;
  const current = selected && !auto ? (storedOf(setup, selected) ?? (typeof listed === "object" ? listed.selected : null)) : null;
  const checked = auto ? AUTO : current && selected ? valueOf(selected, current) : null;

  // What is on screen for a search and a rail pick, in the order the lists came; the first value is where the highlight lands.
  const layout = (text: string, which: typeof vendor) => {
    const q = text.trim().toLowerCase();
    const showAuto = q === "" || AUTO.includes(q);
    const sections = keyed
      .filter((provider) => which === ALL || provider === which)
      .map((provider) => {
        const list = models[provider] ?? "loading";
        const own = storedOf(setup, provider);
        const all = list === "loading" ? [] : list === "failed" ? (own ? [own] : []) : list.models;
        const line = list === "failed" ? modelsFailedLine(provider) : list !== "loading" && list.models.length === 0 ? modelsEmptyLine(provider) : null;
        const ids = all.filter((id) => q === "" || id.toLowerCase().includes(q) || providerName(provider).toLowerCase().includes(q));
        return { provider, ids, line, loading: list === "loading" };
      });
    const first = showAuto ? AUTO : sections.flatMap((s) => s.ids.map((id) => valueOf(s.provider, id)))[0];
    return { showAuto, sections, empty: !showAuto && sections.every((s) => !s.loading && !s.line && s.ids.length === 0), first };
  };
  const { showAuto, sections, empty } = layout(query, vendor);
  const headed = keyed.length > 1 && vendor === ALL;
  const [highlight, setHighlight] = useState<string>(() => checked ?? layout("", ALL).first ?? AUTO);

  const pick = (value: string) => {
    if (value === AUTO) return onAuto();
    const at = value.indexOf(":");
    onPick(value.slice(0, at) as AiProvider, value.slice(at + 1));
  };
  const narrow = (which: typeof vendor) => {
    setVendor(which);
    setHighlight(layout(query, which).first ?? highlight);
  };
  const rail = (which: typeof vendor, name: string, inner: React.ReactNode) => (
    <button
      key={which}
      type="button"
      aria-pressed={vendor === which}
      aria-label={which === ALL ? undefined : name}
      className={railButtonClass}
      // Keep the caret in the search field: a press on the rail must not take focus from it.
      onMouseDown={(e) => e.preventDefault()}
      onClick={() => narrow(which)}
    >
      {inner}
    </button>
  );

  // cmdk names its input by the root's `label` (aria-labelledby), so the root carries the field's name and the list its own.
  return (
    <Command label={SEARCH_MODELS_LABEL} shouldFilter={false} loop value={highlight} onValueChange={setHighlight} className="flex min-h-0 w-full">
      {keyed.length > 1 && (
        <div className="flex w-11 shrink-0 flex-col items-center gap-0.5 overflow-y-auto border-r border-line bg-plane p-1">
          {rail(ALL, ALL_VENDORS_LABEL, ALL_VENDORS_LABEL)}
          {keyed.map((provider) => rail(provider, providerName(provider), <ProviderMark provider={provider} size={16} />))}
        </div>
      )}
      <div className="flex min-h-0 min-w-0 flex-1 flex-col">
        <div className="flex h-9 shrink-0 items-center gap-2 border-b border-line px-3 text-ink-3">
          <MagnifyingGlassIcon size={14} className="shrink-0" aria-hidden="true" />
          <Command.Input
            ref={searchRef}
            value={query}
            onValueChange={(next) => {
              setQuery(next);
              setHighlight(layout(next, vendor).first ?? highlight);
            }}
            placeholder={SEARCH_MODELS_LABEL}
            autoComplete="off"
            spellCheck={false}
            className="h-full min-w-0 flex-1 bg-page font-sans text-base-app text-ink-1 placeholder:text-ink-3"
          />
        </div>
        <Command.List label={AGENT_PICKER_LABEL} className="min-h-0 flex-1 overflow-y-auto p-1 scroll-thin">
          {showAuto && (
            <Command.Item value={AUTO} aria-checked={auto} onSelect={pick} className={cn(rowClass, "py-1")} onMouseDown={(e) => e.preventDefault()}>
              <span className="flex min-w-0 flex-1 flex-col">
                <span>{AUTO_LABEL}</span>
                {autoModel && <span className={cn(captionClass, "truncate")}>{autoUsesLine(autoModel)}</span>}
              </span>
              {auto && <CheckIcon size={12} className="shrink-0" aria-hidden="true" />}
            </Command.Item>
          )}
          {sections.map(({ provider, ids, line, loading }) => {
            if (!loading && !line && ids.length === 0) return null;
            return (
              <div key={provider} role="group" aria-label={providerName(provider)}>
                {headed && (
                  <div aria-hidden="true" className="flex items-center gap-1.5 px-1.5 py-1 font-flex text-micro text-ink-3">
                    <ProviderMark provider={provider} />
                    {providerName(provider)}
                  </div>
                )}
                {loading && <Skeleton />}
                {line && <p className={cn(captionClass, "px-1.5 py-1")}>{line}</p>}
                {ids.map((id) => {
                  const value = valueOf(provider, id);
                  return (
                    <Command.Item key={value} value={value} aria-checked={value === checked} onSelect={pick} ref={value === checked ? reveal : undefined} className={rowClass} onMouseDown={(e) => e.preventDefault()}>
                      <span className="min-w-0 flex-1 truncate">{id}</span>
                      {value === checked && <CheckIcon size={12} className="shrink-0" aria-hidden="true" />}
                    </Command.Item>
                  );
                })}
              </div>
            );
          })}
          {empty && <p className={cn(captionClass, "px-1.5 py-1")}>{noMatchesLine(query.trim())}</p>}
        </Command.List>
      </div>
    </Command>
  );
}

/**
 * The Ask bar's model picker: the chip at the right of the toolbar beside Send, and one popover that lists each keyed
 * vendor's models, opening upward from it (variant A of 2026-12-02-model-picker-variants.html). The chip reads "Select
 * model" with no key saved (its popover holds the way to Settings), "Auto" until the person picks, and then the vendor's
 * mark beside the model's name. "Auto" is the list's first row: it forgets the pick, and the backend goes back to the
 * first keyed vendor. Picking a row of another vendor hands the host both names. The lists are the host's to load
 * (`onOpen` fires on every open) and to cache; the stored model, not the list's selection, wins the check, because a
 * list's selection is only the default until a pick is stored. The popover marks itself `data-model-picker` so the bar
 * leaves its Esc and a press inside it alone.
 */
export default function ModelPicker({
  setup,
  models,
  live,
  fieldRef,
  onOpen,
  onPick,
  onAuto,
  onOpenSettings,
}: {
  setup: AgentSetup;
  models: ModelLists;
  live: boolean;
  fieldRef: RefObject<HTMLTextAreaElement | null>;
  onOpen: () => void;
  onPick: (provider: AiProvider, model: string) => void;
  onAuto: () => void;
  onOpenSettings: () => void;
}) {
  const { selected, auto } = setup;
  const [open, setOpen] = useState(false);
  const searchRef = useRef<HTMLInputElement | null>(null);
  const keyed = keyedOf(setup);
  // What the chip says and what a screen reader hears: no key, nothing picked, or the pick.
  const chip =
    selected === null
      ? { label: SELECT_MODEL_LABEL, name: SELECT_MODEL_LABEL, mark: null }
      : auto
        ? { label: AUTO_LABEL, name: `${AGENT_PICKER_LABEL} ${AUTO_LABEL}`, mark: null }
        : { label: storedOf(setup, selected) ?? providerName(selected), name: `${AGENT_PICKER_LABEL} ${providerName(selected)}`, mark: selected };
  const done = (act: () => void) => {
    act();
    setOpen(false);
  };

  return (
    <Popover
      open={open}
      onOpenChange={(next) => {
        setOpen(next);
        if (next) onOpen();
      }}
    >
      <PopoverTrigger
        data-testid="ask-provider"
        aria-label={chip.name}
        disabled={live}
        className={cn(chipClass, "cursor-pointer transition-colors duration-hover hover:text-ink-1 aria-expanded:text-ink-1 disabled:cursor-default disabled:opacity-50 disabled:hover:text-ink-2")}
      >
        {chip.mark && <ProviderMark provider={chip.mark} />}
        <span className="truncate">{chip.label}</span>
        <ChevronDownIcon size={12} className="shrink-0" aria-hidden="true" />
      </PopoverTrigger>
      {open && (
        <PopoverContent
          side="top"
          align="end"
          sideOffset={6}
          collisionPadding={COLLISION_PADDING}
          initialFocus={keyed.length > 0 ? searchRef : undefined}
          finalFocus={fieldRef}
          aria-label={AGENT_PICKER_LABEL}
          data-model-picker=""
          className={keyed.length > 0 ? "flex w-[420px] max-h-[min(360px,var(--available-height))] overflow-hidden border border-line p-0" : "w-72 border border-line p-1"}
        >
          {keyed.length === 0 ? (
            <>
              <p className={cn(captionClass, "px-1.5 py-1")}>{NO_KEY_LINE}</p>
              <button
                type="button"
                className={cn(rowClass, "h-7 text-left")}
                onClick={() => done(onOpenSettings)}
              >
                {OPEN_SETTINGS_LABEL}
              </button>
            </>
          ) : (
            <Panel
              setup={setup}
              models={models}
              searchRef={searchRef}
              onPick={(provider, model) => done(() => onPick(provider, model))}
              onAuto={() => done(onAuto)}
            />
          )}
        </PopoverContent>
      )}
    </Popover>
  );
}

import { useCallback, type RefObject } from "react";
import BrandIcon from "./BrandIcon";
import { ChevronDownIcon, CpuChipIcon } from "./icons";
import OverflowMenu from "./OverflowMenu";
import { DropdownMenuItem, DropdownMenuLabel, DropdownMenuRadioGroup, DropdownMenuRadioItem } from "./ui/dropdown-menu";
import { captionClass } from "./typeRoles";
import { cn } from "../lib/utils";
import type { AgentSetup } from "../types/agent";
import type { AiProvider, ModelChoices } from "../utils/aiKeysClient";
import { AGENT_PICKER_LABEL, AUTO_LABEL, NO_KEY_LINE, OPEN_SETTINGS_LABEL, SELECT_MODEL_LABEL, autoUsesLine, providerName } from "../utils/agentCopy";
import { modelsEmptyLine, modelsFailedLine } from "../utils/aiKeysCopy";

/** What the picker knows of one vendor's models: still asked, refused, or listed. */
export type ModelList = "loading" | "failed" | ModelChoices;
export type ModelLists = Partial<Record<AiProvider, ModelList>>;

/** The chip's look, the suggestion chips' family: borderless, one row height, ink-2. */
const chipClass = "h-7 max-w-[14rem] shrink-0 gap-1.5 px-1.5 inline-flex items-center rounded-control font-sans text-small text-ink-2";

/** The title band is 36px (`h-9`). The menu opens upward from the field and lists every model a key can see; Base UI caps it
 *  to the room above the field, which runs to the window's top edge, so it is told to stop a gap short of the band. */
const BAND = 36;
const GAP = 8;
const COLLISION_PADDING = { top: BAND + GAP, right: 5, bottom: 5, left: 5 };

/** A provider's mark. The brand sprite has Claude and Gemini; it has none for OpenAI, so that one is a neutral chip icon. */
function ProviderMark({ provider }: { provider: AiProvider }) {
  if (provider === "openai") return <CpuChipIcon size={14} className="shrink-0" aria-hidden="true" />;
  return <BrandIcon engineKey={provider === "anthropic" ? "claude_ai" : "gemini"} size={14} />;
}

/** Placeholder rows while a list loads: tokens only, no words, and not menu items, so the arrow keys skip them. */
function Skeleton() {
  return (
    <>
      {[0, 1, 2].map((i) => (
        <div key={i} data-testid="model-skeleton" aria-hidden="true" className="mx-1.5 my-1 h-5 rounded-soft bg-tint motion-safe:animate-pulse" />
      ))}
    </>
  );
}

/**
 * The Ask bar's model picker: the chip in the toolbar, and one menu that lists each keyed vendor's models, opening upward
 * from the field. The chip reads "Select model" with no key saved (its menu holds the way to Settings), "Auto" until the
 * person picks, and then the vendor's mark beside the model's name. "Auto" is the menu's first row: it forgets the pick, and
 * the backend goes back to the first keyed vendor. Picking a row of another vendor hands the host both names. The lists are
 * the host's to load (`onOpen` fires on every open) and to cache; the stored model, not the list's selection, wins the
 * check, because a list's selection is only the default until a pick is stored.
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
  // A long list opens at its top; the checked row is brought to the middle once the popup has been sized (the next frame).
  const reveal = useCallback((row: HTMLElement | null) => {
    if (row) requestAnimationFrame(() => row.scrollIntoView({ block: "center" }));
  }, []);
  const keyed = setup.providers.filter((p) => p.state !== "none");
  const stored = (provider: AiProvider) => setup.providers.find((p) => p.provider === provider)?.model ?? null;
  const headed = keyed.length > 1;
  // What the chip says and what a screen reader hears: no key, nothing picked, or the pick.
  const chip =
    selected === null
      ? { label: SELECT_MODEL_LABEL, name: SELECT_MODEL_LABEL, mark: null }
      : auto
        ? { label: AUTO_LABEL, name: `${AGENT_PICKER_LABEL} ${AUTO_LABEL}`, mark: null }
        : { label: stored(selected) ?? providerName(selected), name: `${AGENT_PICKER_LABEL} ${providerName(selected)}`, mark: selected };
  // Auto runs the first keyed vendor's model, as the backend picks it: the stored one while the list still holds it, else the list's selection.
  const autoList = keyed.length > 0 ? models[keyed[0].provider] : undefined;
  const autoStored = keyed.length > 0 ? stored(keyed[0].provider) : null;
  const autoModel = typeof autoList !== "object" ? null : autoStored && autoList.models.includes(autoStored) ? autoStored : autoList.selected;

  const rows = (provider: AiProvider): { ids: string[]; line: string | null; loading: boolean } => {
    const list = models[provider] ?? "loading";
    if (list === "loading") return { ids: [], line: null, loading: true };
    const own = stored(provider);
    if (list === "failed") return { ids: own ? [own] : [], line: modelsFailedLine(provider), loading: false };
    return { ids: list.models, line: list.models.length === 0 ? modelsEmptyLine(provider) : null, loading: false };
  };

  return (
    <OverflowMenu
      ariaLabel={AGENT_PICKER_LABEL}
      align="left"
      side="top"
      collisionPadding={COLLISION_PADDING}
      finalFocus={fieldRef}
      onOpenChange={(open) => open && onOpen()}
      className="w-72 rounded-plane p-1"
      trigger={(p) => (
        <button
          type="button"
          {...p}
          data-testid="ask-provider"
          aria-label={chip.name}
          disabled={live}
          className={cn(chipClass, "cursor-pointer transition-colors duration-hover hover:text-ink-1 disabled:cursor-default disabled:opacity-50 disabled:hover:text-ink-2")}
        >
          {chip.mark && <ProviderMark provider={chip.mark} />}
          <span className="truncate">{chip.label}</span>
          <ChevronDownIcon size={12} className="shrink-0" aria-hidden="true" />
        </button>
      )}
    >
      {() =>
        keyed.length === 0 ? (
          <>
            <p className={cn(captionClass, "px-1.5 py-1")}>{NO_KEY_LINE}</p>
            <DropdownMenuItem onClick={onOpenSettings}>{OPEN_SETTINGS_LABEL}</DropdownMenuItem>
          </>
        ) : (
          <>
            <DropdownMenuRadioGroup value={auto ? AUTO_LABEL : null} onValueChange={onAuto} aria-label={AUTO_LABEL}>
              <DropdownMenuRadioItem value={AUTO_LABEL} closeOnClick className="h-auto min-h-7 py-1">
                <span className="flex min-w-0 flex-col">
                  <span>{AUTO_LABEL}</span>
                  {autoModel && <span className={cn(captionClass, "truncate")}>{autoUsesLine(autoModel)}</span>}
                </span>
              </DropdownMenuRadioItem>
            </DropdownMenuRadioGroup>
            {keyed.map(({ provider }) => {
              const { ids, line, loading } = rows(provider);
              // Only the selected vendor's group carries a check, and none while Auto is chosen: one row in the whole menu says what runs.
              const listed = models[provider];
              const current = provider === selected && !auto ? (stored(provider) ?? (typeof listed === "object" ? listed.selected : null)) : null;
              return (
                <DropdownMenuRadioGroup key={provider} value={current} onValueChange={(model) => onPick(provider, model as string)} aria-label={headed ? undefined : providerName(provider)}>
                  {headed && (
                    <DropdownMenuLabel className="flex items-center gap-1.5">
                      <ProviderMark provider={provider} />
                      {providerName(provider)}
                    </DropdownMenuLabel>
                  )}
                  {loading && <Skeleton />}
                  {line && <p className={cn(captionClass, "px-1.5 py-1")}>{line}</p>}
                  {ids.map((id) => (
                    <DropdownMenuRadioItem key={id} value={id} closeOnClick ref={id === current ? reveal : undefined}>
                      <span className="min-w-0 truncate">{id}</span>
                    </DropdownMenuRadioItem>
                  ))}
                </DropdownMenuRadioGroup>
              );
            })}
          </>
        )
      }
    </OverflowMenu>
  );
}

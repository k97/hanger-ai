import type { RefObject } from "react";
import BrandIcon from "./BrandIcon";
import { ChevronDownIcon, CpuChipIcon } from "./icons";
import OverflowMenu from "./OverflowMenu";
import { DropdownMenuLabel, DropdownMenuRadioGroup, DropdownMenuRadioItem } from "./ui/dropdown-menu";
import { captionClass } from "./typeRoles";
import { cn } from "../lib/utils";
import type { AgentSetup } from "../types/agent";
import type { AiProvider, ModelChoices } from "../utils/aiKeysClient";
import { AGENT_PICKER_LABEL, providerName } from "../utils/agentCopy";
import { modelsEmptyLine, modelsFailedLine } from "../utils/aiKeysCopy";

/** What the picker knows of one vendor's models: still asked, refused, or listed. */
export type ModelList = "loading" | "failed" | ModelChoices;
export type ModelLists = Partial<Record<AiProvider, ModelList>>;

/** The chip's look, the suggestion chips' family: borderless, one row height, ink-2. */
const chipClass = "h-7 max-w-[14rem] shrink-0 gap-1.5 px-1.5 inline-flex items-center rounded-control font-sans text-small text-ink-2";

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
 * from the field. Picking a row of another vendor hands the host both names. The lists are the host's to load (`onOpen`
 * fires on every open) and to cache; the stored model, not the list's selection, wins the check, because a list's
 * selection is only the default until a pick is stored.
 */
export default function ModelPicker({
  setup,
  selected,
  models,
  live,
  fieldRef,
  onOpen,
  onPick,
}: {
  setup: AgentSetup;
  selected: AiProvider;
  models: ModelLists;
  live: boolean;
  fieldRef: RefObject<HTMLTextAreaElement | null>;
  onOpen: () => void;
  onPick: (provider: AiProvider, model: string) => void;
}) {
  const keyed = setup.providers.filter((p) => p.state !== "none");
  const stored = (provider: AiProvider) => setup.providers.find((p) => p.provider === provider)?.model ?? null;
  const chipLabel = stored(selected) ?? providerName(selected);
  const headed = keyed.length > 1;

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
      finalFocus={fieldRef}
      onOpenChange={(open) => open && onOpen()}
      className="w-72 rounded-plane p-1"
      trigger={(p) => (
        <button
          type="button"
          {...p}
          data-testid="ask-provider"
          aria-label={`${AGENT_PICKER_LABEL} ${providerName(selected)}`}
          disabled={live}
          className={cn(chipClass, "cursor-pointer transition-colors duration-hover hover:text-ink-1 disabled:cursor-default disabled:opacity-50 disabled:hover:text-ink-2")}
        >
          <ProviderMark provider={selected} />
          <span className="truncate">{chipLabel}</span>
          <ChevronDownIcon size={12} className="shrink-0" aria-hidden="true" />
        </button>
      )}
    >
      {() =>
        keyed.map(({ provider }) => {
          const { ids, line, loading } = rows(provider);
          // Only the selected vendor's group carries a check: one row in the whole menu says what runs.
          const listed = models[provider];
          const current = provider === selected ? (stored(provider) ?? (typeof listed === "object" ? listed.selected : null)) : null;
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
                <DropdownMenuRadioItem key={id} value={id} closeOnClick>
                  <span className="min-w-0 truncate">{id}</span>
                </DropdownMenuRadioItem>
              ))}
            </DropdownMenuRadioGroup>
          );
        })
      }
    </OverflowMenu>
  );
}

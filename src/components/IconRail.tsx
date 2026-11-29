import { AdjustmentsHorizontalIcon, ClockIcon, PuzzlePieceIcon, ComputerDesktopIcon, ExclamationTriangleIcon, Cog6ToothIcon, FolderSymlinkIcon, SwatchIcon, MagnifyingGlassIcon, HomeIcon } from "./icons";
import HangerMark from "./HangerMark";
import Tooltip from "./Tooltip";

interface IconRailProps {
  active: "machine" | "linkmap" | "review" | "recent" | "presets" | "plugins" | "agent" | "settings" | "design";
  needsReviewCount: number;
  onSelectMachine: () => void;
  onSelectLinkMap: () => void;
  onSelectReview: () => void;
  onSelectRecent: () => void;
  onSelectPresets: () => void;
  onSelectPlugins: () => void;
  onSelectAgent: () => void;
  /** Opens the search palette; ⌘K does the same. An action, not a place —
   *  it never reads as current. */
  onOpenSearch: () => void;
  /** The design-system page. Present in dev builds only — the shell passes
   *  it under import.meta.env.DEV and the entry does not otherwise exist
   *  (Karthik's ruling, 2026-08-16). */
  onSelectDesign?: () => void;
  onSelectSettings: () => void;
}

// 32×32, radius 10 (--radius-soft), quiet --sidebar-sel fill on current: a
// neutral step off the sidebar surface, never a brand hue.
const railBtnClass =
  "relative w-8 h-8 rounded-soft grid place-items-center text-sidebar-ink hover:bg-sidebar-sel hover:text-ink-1 transition-colors duration-nav ease-spring cursor-pointer";
const railBtnActiveClass =
  "relative w-8 h-8 rounded-soft grid place-items-center bg-sidebar-sel text-sidebar-sel-ink transition-colors duration-nav ease-spring cursor-pointer";

/** Leftmost shell column: the sections, plus settings.
 *
 *  Needs review sits below a rule because it is a different kind of place —
 *  My machine and the link map are where things are, Needs review is
 *  what is wrong with them, and Recent changes beneath it is what Hanger
 *  changed. Needs review's badge is the count of unresolved decisions. */
export default function IconRail({
  active,
  needsReviewCount,
  onSelectMachine,
  onSelectLinkMap,
  onSelectReview,
  onSelectRecent,
  onSelectPresets,
  onSelectPlugins,
  onSelectAgent,
  onOpenSearch,
  onSelectDesign,
  onSelectSettings,
}: IconRailProps) {
  return (
    <nav
      aria-label="Sections"
      data-testid="icon-rail"
      className="w-14 shrink-0 flex flex-col items-center pb-2.5 gap-[3px]"
    >
      {/* The mark is the home button (Karthik's ruling, 2026-08-15): from
          any inner screen it lands on My machine › Global, same as the
          machine button below it. Visually it stays the bare brand mark. */}
      <Tooltip label="My machine › Global">
        <button
          aria-label="Hanger"
          onClick={onSelectMachine}
          className="mt-[6px] cursor-pointer transition-opacity duration-hover ease-spring hover:opacity-75"
        >
          <HangerMark size={22} />
        </button>
      </Tooltip>

      <div className="w-6 h-px bg-line-2 opacity-45 my-[9px]" />

      {/* Beneath the mark and above the places (Karthik's ruling,
          2026-08-28, superseding 2026-08-27): the palette is an action over
          the whole machine, so it sits above the places rather than among
          them — never aria-current. */}
      <Tooltip label="Search  ⌘K">
        <button aria-label="Search" onClick={onOpenSearch} className={railBtnClass}>
          <MagnifyingGlassIcon size={16} aria-hidden="true" />
        </button>
      </Tooltip>

      <div className="w-6 h-px bg-line-2 opacity-45 my-[9px]" />

      <Tooltip label="My machine">
        <button
          aria-label="My machine"
          aria-current={active === "machine" ? "true" : undefined}
          onClick={onSelectMachine}
          className={active === "machine" ? railBtnActiveClass : railBtnClass}
        >
          <HomeIcon size={16} aria-hidden="true" />
        </button>
      </Tooltip>

      <Tooltip label="Link map">
        <button
          aria-label="Link map"
          aria-current={active === "linkmap" ? "true" : undefined}
          onClick={onSelectLinkMap}
          className={active === "linkmap" ? railBtnActiveClass : railBtnClass}
        >
          <FolderSymlinkIcon size={16} aria-hidden="true" />
        </button>
      </Tooltip>

      {/* A place, so above the divider with the other two: an engine's
          plugins are managed here, not listed on Global (Plugins pane
          layout ruling A, 2026-11-28). */}
      <Tooltip label="Plugins">
        <button
          aria-label="Plugins"
          aria-current={active === "plugins" ? "true" : undefined}
          onClick={onSelectPlugins}
          className={active === "plugins" ? railBtnActiveClass : railBtnClass}
        >
          <PuzzlePieceIcon size={16} aria-hidden="true" />
        </button>
      </Tooltip>

      {/* The agent's own screen, about the whole machine (option C of
          docs/plans/2026-11-28-phaseB-surface-layout.md): a place, so it
          sits with the others, directly after Plugins. */}
      <Tooltip label="Agent">
        <button
          aria-label="Agent"
          aria-current={active === "agent" ? "true" : undefined}
          onClick={onSelectAgent}
          className={active === "agent" ? railBtnActiveClass : railBtnClass}
        >
          <ComputerDesktopIcon size={16} aria-hidden="true" />
        </button>
      </Tooltip>

      <div className="w-6 h-px bg-line-2 opacity-45 my-[9px]" />

      <Tooltip label={`Needs review — ${needsReviewCount} flagged`}>
        <button
          aria-label={`Needs review — ${needsReviewCount} flagged`}
          aria-current={active === "review" ? "true" : undefined}
          onClick={onSelectReview}
          className={active === "review" ? railBtnActiveClass : railBtnClass}
        >
          {needsReviewCount > 0 && (
            <span aria-hidden="true" className="absolute -top-[3px] -right-1 min-w-4 h-4 px-1 rounded-pill bg-fill text-on-fill text-[9px] leading-4 font-flex tabular">
              {needsReviewCount}
            </span>
          )}
          <ExclamationTriangleIcon size={16} aria-hidden="true" />
        </button>
      </Tooltip>

      <Tooltip label="Recent changes">
        <button
          aria-label="Recent changes"
          aria-current={active === "recent" ? "true" : undefined}
          onClick={onSelectRecent}
          className={active === "recent" ? railBtnActiveClass : railBtnClass}
        >
          <ClockIcon size={16} aria-hidden="true" />
        </button>
      </Tooltip>

      <Tooltip label="Presets">
        <button
          aria-label="Presets"
          aria-current={active === "presets" ? "true" : undefined}
          onClick={onSelectPresets}
          className={active === "presets" ? railBtnActiveClass : railBtnClass}
        >
          <AdjustmentsHorizontalIcon size={16} aria-hidden="true" />
        </button>
      </Tooltip>

      <div className="flex-1" />

      {/* Below the spacer with Settings: it is about the app, not a place
          where assets are. */}
      {onSelectDesign && (
        <Tooltip label="Design system">
          <button
            aria-label="Design system"
            aria-current={active === "design" ? "true" : undefined}
            onClick={onSelectDesign}
            className={active === "design" ? railBtnActiveClass : railBtnClass}
          >
            <SwatchIcon size={16} aria-hidden="true" />
          </button>
        </Tooltip>
      )}

      <Tooltip label="Settings">
        <button
          aria-label="Settings"
          aria-current={active === "settings" ? "true" : undefined}
          onClick={onSelectSettings}
          className={active === "settings" ? railBtnActiveClass : railBtnClass}
        >
          <Cog6ToothIcon size={16} aria-hidden="true" />
        </button>
      </Tooltip>
    </nav>
  );
}

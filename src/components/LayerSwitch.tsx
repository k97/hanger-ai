/** A row's switch, drawn as the shared Switch (`ui/switch.tsx`) draws it,
 *  scaled to 26×16: through the same two utilities (`glass-switch`,
 *  `glass-switch-thumb`, index.css), with a 1px edge leaving a 24×14 content
 *  box and a 10px bead 2px in from either end (ml-0.5), travelling 10px. The
 *  track's size and travel are the two variables below; the utilities draw the
 *  glow, the bead's position and its stretch from one number, `--sw-p`: On is
 *  1, `mixed` ("on in some") is 0.5, so the glow and the bead rest mid-track,
 *  and Off sets none and keeps the registered 0.
 *  Hover is the enclosing button's, not the span's: On and mixed lift the glass
 *  (brightness), Off takes its rim up one ink step. The press is the button's
 *  too (`:active`, in the utility). Disabled buttons do not lift or press
 *  (the classes are written whole: Tailwind scans for literals).
 *  `disabled` means "cannot be toggled" and draws grayscale (the button dims
 *  itself); a request in flight is the button's `disabled` and `aria-busy`
 *  alone, which dims and does not gray, so a toggle never flashes gray.
 *  Decorative — the row's aria-pressed carries the state. */
/** The state as classes, written whole: the number `--sw-p` plus the hover that fits the state. */
function stateClass(on: boolean, mixed: boolean): string {
  if (mixed) return "[--sw-p:0.5] [button:hover:not(:disabled)_&]:brightness-110";
  if (on) return "[--sw-p:1] [button:hover:not(:disabled)_&]:brightness-110";
  return "[button:hover:not(:disabled)_&]:border-ink-3";
}

export default function LayerSwitch({ on, mixed = false, disabled = false }: { on: boolean; mixed?: boolean; disabled?: boolean }) {
  return (
    <span
      data-testid="layer-switch"
      aria-hidden="true"
      className={`glass-switch inline-flex items-center shrink-0 w-6.5 h-4 rounded-pill border [--sw-thumb:10px] [--sw-travel:10px] ${stateClass(on, mixed)}${disabled ? " grayscale" : ""}`}
    >
      <span className="glass-switch-thumb block ml-0.5 rounded-pill" />
    </span>
  );
}

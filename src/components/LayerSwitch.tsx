/** A row's switch, drawn as the shared Switch (`ui/switch.tsx`) draws it,
 *  scaled to 26×16: a 1px edge leaves a 24×14 content box, and a 10px thumb
 *  sits 2px in from either end (ml-0.5, translate-x-2.5), the Switch's
 *  insets. On is the aqua gel (`gel-fill`) with an --on-fill thumb; off is
 *  GelMeter's recessed track (`gel-track`) with an --ink-3 thumb.
 *  Decorative — the row's aria-pressed carries the state. */
export default function LayerSwitch({ on }: { on: boolean }) {
  return (
    <span
      data-testid="layer-switch"
      aria-hidden="true"
      className={`inline-flex items-center shrink-0 w-6.5 h-4 rounded-pill border transition-colors duration-hover ease-spring ${
        on ? "gel-fill border-transparent" : "gel-track border-line-2"
      }`}
    >
      <span
        className={`block size-2.5 ml-0.5 rounded-pill transition-transform duration-hover ease-spring ${
          on ? "bg-on-fill translate-x-2.5" : "bg-ink-3"
        }`}
      />
    </span>
  );
}

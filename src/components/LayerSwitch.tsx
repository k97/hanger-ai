/** A row's switch, drawn as the shared Switch (`ui/switch.tsx`) draws it,
 *  scaled to 26×16: a 1px edge leaves a 24×14 content box, and a 10px thumb
 *  sits 2px in from either end (ml-0.5, translate-x-2.5), the Switch's
 *  insets. On is the aqua gel (`gel-fill`) with an --on-fill thumb; off is
 *  GelMeter's recessed track (`gel-track`) with an --ink-3 thumb. `mixed` is
 *  "on in some": the same gel with the thumb resting mid-track (half of On's
 *  travel), so it is neither On nor Off.
 *  Hover is the enclosing button's, not the span's: On and mixed lift the
 *  gel (brightness), Off darkens its thumb and rim one ink step. Disabled
 *  buttons do not lift (the classes are written whole: Tailwind scans for
 *  literals). Decorative — the row's aria-pressed carries the state. */
export default function LayerSwitch({ on, mixed = false }: { on: boolean; mixed?: boolean }) {
  const lit = on || mixed;
  return (
    <span
      data-testid="layer-switch"
      aria-hidden="true"
      className={`inline-flex items-center shrink-0 w-6.5 h-4 rounded-pill border transition-colors duration-hover ease-spring ${
        lit ? "gel-fill border-transparent [button:hover:not(:disabled)_&]:brightness-110" : "gel-track border-line-2 [button:hover:not(:disabled)_&]:border-ink-3"
      }`}
    >
      <span
        className={`block size-2.5 ml-0.5 rounded-pill transition-transform duration-hover ease-spring ${
          mixed ? "bg-on-fill translate-x-1.25" : on ? "bg-on-fill translate-x-2.5" : "bg-ink-3 [button:hover:not(:disabled)_&]:bg-ink-2"
        }`}
      />
    </span>
  );
}

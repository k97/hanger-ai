import { Switch as SwitchPrimitive } from "@base-ui/react/switch";
import { cn } from "../../lib/utils";

/* Base UI's Switch, restyled to Hanger's tokens (the Settings on/off rows,
   docs/plans/2026-11-30-settings-ia.md). Built by hand over the primitive:
   `shadcn add switch` was not run, and there is no shadcn file to diff against.
   Base UI owns the behaviour: a focusable root with role "switch" and
   `aria-checked`, Space to toggle, and a hidden checkbox that takes the id, so
   a `<label htmlFor>` names it and a click on the label toggles it. Its state
   rides on `data-checked` and `data-unchecked`.

   The state is shown by position and tint, never by words: off is GelMeter's
   recessed track (--bar-track, `gel-track`) with a --line-2 edge and an --ink-3
   thumb at the left; on is the aqua gel under its gloss (`gel-fill`, the same
   utility GelMeter's linked share uses) with the thumb in --on-fill, moved
   16px right. The track is 36x20 with a 1px edge, so its content box is 34x18
   and a 14px thumb sits 2px in from either end (ml-0.5, translate-x-4).
   There is no focus-ring utility: the one global ring is unlayered and would
   outrank it (.claude/rules/invariants.md). `cn` is the local helper. */

function Switch({ className, ...props }: SwitchPrimitive.Root.Props) {
  return (
    <SwitchPrimitive.Root
      data-slot="switch"
      className={cn(
        "inline-flex items-center shrink-0 w-9 h-5 rounded-pill border border-line-2 cursor-pointer transition-colors duration-hover ease-spring data-unchecked:gel-track data-checked:gel-fill data-checked:border-transparent",
        className,
      )}
      {...props}
    >
      <SwitchPrimitive.Thumb
        data-slot="switch-thumb"
        className="block size-3.5 ml-0.5 rounded-pill transition-transform duration-hover ease-spring pointer-events-none data-unchecked:bg-ink-3 data-checked:bg-on-fill data-checked:translate-x-4"
      />
    </SwitchPrimitive.Root>
  );
}

export { Switch };

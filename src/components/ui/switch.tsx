import { Switch as SwitchPrimitive } from "@base-ui/react/switch";
import { cn } from "../../lib/utils";

/* Base UI's Switch, restyled to Hanger's tokens (the Settings on/off rows,
   docs/plans/2026-11-30-settings-ia.md). Built by hand over the primitive:
   `shadcn add switch` was not run, and there is no shadcn file to diff against.
   Base UI owns the behaviour: a focusable root with role "switch" and
   `aria-checked`, Space to toggle, and a hidden checkbox that takes the id, so
   a `<label htmlFor>` names it and a click on the label toggles it. Its state
   rides on `data-checked`, `data-unchecked` and `data-disabled`.

   The look is the glass switch (Karthik, 2026-12-02: L5 "Inner light" with
   L1's glass-bead press), drawn by two utilities in index.css that LayerSwitch
   draws through too, so the two sizes cannot drift. The track is a translucent
   glass with an aqua glow under the thumb that follows it; the thumb is a
   white glass bead that stretches and turns clear while the pointer is down.
   The state is position and glow, never words. The track is 36x20 with a 1px
   edge, so its content box is 34x18; the 14px bead sits 2px in from either end
   (ml-0.5) and travels 16px. Size and travel are the two variables below, and
   the utilities do the rest from one number, `--sw-p`, which `data-checked`
   sets to 1. A disabled switch (Base UI's `disabled`, "cannot be toggled")
   goes grayscale and dims; it is not the pending state of a request in flight,
   which has no Switch caller today.
   There is no focus-ring utility: the one global ring is unlayered and would
   outrank it (.claude/rules/invariants.md). `cn` is the local helper. */

function Switch({ className, ...props }: SwitchPrimitive.Root.Props) {
  return (
    <SwitchPrimitive.Root
      data-slot="switch"
      className={cn(
        "glass-switch inline-flex items-center shrink-0 w-9 h-5 rounded-pill border cursor-pointer [--sw-thumb:14px] [--sw-travel:16px] data-checked:[--sw-p:1] data-disabled:grayscale data-disabled:opacity-50 data-disabled:cursor-default",
        className,
      )}
      {...props}
    >
      <SwitchPrimitive.Thumb
        data-slot="switch-thumb"
        className="glass-switch-thumb block ml-0.5 rounded-pill pointer-events-none"
      />
    </SwitchPrimitive.Root>
  );
}

export { Switch };

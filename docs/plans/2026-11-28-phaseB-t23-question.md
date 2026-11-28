# Round 48: T23, the format for model output on screen

You asked on 2026-11-27 (round 28, Q2) to be asked this again before
anything puts model output on screen. Phase B (P8, the in-app agent) gets
there at its Task 11. Wave 1 is still finishing, so I'm asking now, while
there's time for you to think it over. Nothing in P8 has started.

**What the answer has to carry in phase B:** a short answer, plus
references by id to assets, engines and proposals. The screen shows those
references with Hanger's own rows and chips, never as the model's text.

**Option (a): an A2UI catalogue made of Hanger's specimened components.**

- `@a2ui/react` 0.16.1 was published on 2026-11-23 under Apache-2.0. Its
  peer range is `react ^17 || ^18 || ^19`. **Nothing has been rendered
  with it here**, so React 19 support is only what the package claims.
- It brings in seven packages Hanger doesn't have: `@a2ui/web_core`, `lit`,
  `@preact/signals-core`, `zod ^3.25`, `zod-to-json-schema`, `markdown-it`
  and `validate-color`.
- The package is still at 0.x, while the A2UI spec it renders is at 1.0.
  It accepts custom catalogues, so the model could only name components
  Hanger lists.
- If you pick this, P8's Task 13 first mounts `@a2ui/react` under React 19
  with one catalogue component. If that fails, it stops and this question
  comes back to you.

**Option (b): a typed format of Hanger's own.**

- A Rust enum that the backend validates before anything crosses IPC,
  drawn by components that already have specimens. No new dependencies.
- The model can't ask for anything outside the enum. What A2UI would give
  for free (a standard other tools speak) is lost.

**On the subscription route (Task 11, Step 3):** no answer from Anthropic
is recorded. So, as the plan says, nothing builds a subscription route. The
only path is `--bare` with your own `ANTHROPIC_API_KEY` from the shell.

:::question
Which format should model output on screen use in phase B?

- [ ] (a) An A2UI catalogue of Hanger's specimened components, via `@a2ui/react` 0.16.1, pinned exactly
- [ ] (b) Hanger's own typed format: a Rust enum validated at the boundary, drawn by existing components
:::

The plan asks for the facts only, with no pick from me, so there is no
recommendation on this one.

## Answer (Karthik, 2026-11-28)

**(b) Hanger's own typed format:** a Rust enum validated at the boundary,
drawn by existing specimened components. No `@a2ui/react` and no new
dependencies. P8's Task 13 follows branch (b). The subscription route stays
unbuilt: `--bare` with the user's own `ANTHROPIC_API_KEY` is the only path.

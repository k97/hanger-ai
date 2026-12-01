import type { GhSkill, GhSkills, GhUpdated } from "../types/vendorCli";

/**
 * `gh skill` replies built the way `vendor_cli::gh_skill` builds them, from
 * the real gh output in `src-tauri/tests/fixtures/vendor_cli/gh/`.
 *
 * `list` sets `count` to the length of the list it returns, so
 * the replies here are built from their rows and the figure cannot drift
 * from them (see `keptOffFixtures.ts` for why that matters).
 */

/** `list.json`'s user-scope row, mapped by `list_with`: gh prints `""` for a
 *  local install's version, which becomes `null`, and its `sourceURL` is the
 *  local folder it came from. */
export const LOCAL_SKILL: GhSkill = {
  name: "h1-sample",
  path: "/var/folders/rm/hmcr4mjn0z5fs1pkt87v6j400000gn/T/tmp.XA6hd7WL99/.agents/skills/h1-sample",
  source_url: "/var/folders/rm/hmcr4mjn0z5fs1pkt87v6j400000gn/T/tmp.XA6hd7WL99/src/h1-sample",
  version: null,
  pinned: false,
  switch: { key: "skill:h1-sample", read_only: null },
};

export function skillsOf(skills: GhSkill[]): GhSkills {
  return { status: "ready", skills, count: skills.length };
}

/** `update` that changed a skill installed at a version. The producer always
 *  answers `undoable: false`: the receipt has no reverse. */
export const UPDATED: GhUpdated = {
  name: "h1-sample",
  changed: true,
  previous_version: "v1.0.0",
  receipt_id: "cmd:00000000-0000-4000-8000-000000000003",
  undoable: false,
};

/** `update` that changed nothing: `changed.then(...)` keeps no receipt. */
export const UNCHANGED: GhUpdated = { name: "h1-sample", changed: false, previous_version: "v1.0.0", receipt_id: null, undoable: false };

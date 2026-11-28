import type { GhInstalled, GhSearch, GhSearchHit, GhSkill, GhSkills, GhUpdated } from "../types/vendorCli";

/**
 * `gh skill` replies built the way `vendor_cli::gh_skill` builds them, from
 * the real gh output in `src-tauri/tests/fixtures/vendor_cli/gh/`.
 *
 * `search` and `list` set `count` to the length of the list they return, so
 * the replies here are built from their rows and the figure cannot drift
 * from them (see `keptOffFixtures.ts` for why that matters).
 */

/** `search.json`'s first row (gh 2.102.0), mapped by `search_with`. */
export const PDF_HIT: GhSearchHit = {
  name: "pdf",
  repo: "SpaceZephyr/myskill",
  description:
    "Comprehensive PDF manipulation toolkit for extracting text and tables, creating new PDFs, merging/splitting documents, and handling forms. When Claude needs to fill in a PDF form or programmatically process, generate, or analyze PDF documents at scale.",
  stars: 342,
};

export function searchOf(hits: GhSearchHit[]): GhSearch {
  return { hits, count: hits.length };
}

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

/** `install`: a skill Hanger can switch carries a receipt whose reverse
 *  switches it off. */
export const INSTALLED: GhInstalled = {
  name: "pdf",
  path: "/Users/demo/.agents/skills/pdf",
  read_only: null,
  receipt_id: "cmd:00000000-0000-4000-8000-000000000001",
};

/** `install` of a skill Hanger can't switch: `record` still keeps a receipt,
 *  with no reverse, so the reply carries an id that cannot be undone. */
export const INSTALLED_READ_ONLY: GhInstalled = {
  ...INSTALLED,
  read_only: "other_volume",
  receipt_id: "cmd:00000000-0000-4000-8000-000000000002",
};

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

/** `update` of a skill with no version: the receipt is kept with no reverse. */
export const UPDATED_NO_VERSION: GhUpdated = {
  name: "h1-sample",
  changed: true,
  previous_version: null,
  receipt_id: "cmd:00000000-0000-4000-8000-000000000004",
  undoable: false,
};

/** `update` from a source with no GitHub URL: a version and a receipt, but the
 *  receipt's reverse is empty, so the reply says it cannot be undone. */
export const UPDATED_LOCAL_SOURCE: GhUpdated = { ...UPDATED, undoable: false };

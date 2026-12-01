// @vitest-environment happy-dom
import { describe, it, expect } from "vitest";
import fs from "fs";
import path from "path";

// A pasted command, URL or JSON block is text the person got from somewhere else. The Add server screen draws it
// back as text nodes only, so no pasted line can become markup, a link or a navigation. This guard refuses every DOM
// sink that parses a string as markup, and every anchor, in the files that draw or read the paste. The scan reads
// every line, comments included, so a note about a sink names it as "markup" rather than spelling it.

const SRC_ROOT = path.resolve(__dirname, "..");
// Every non-test component whose name starts AddServer is the screen or its shell: a new one is read without being
// listed. The rest are named, because their names do not say they belong.
const GLOB_DIR = "components";
const GLOB = /^AddServer.*\.tsx$/;
const LISTED = [
  "components/PasteBox.tsx",
  "components/ReadBackCard.tsx",
  "components/EngineTickRows.tsx",
  "components/ResultRows.tsx",
  "components/RegistrySearch.tsx",
  "hooks/useAddServer.ts",
  "hooks/useNewServerCheck.ts",
  "utils/pasteServer.ts",
  "utils/addScreenCopy.ts",
];
const globbed = (): string[] =>
  fs
    .readdirSync(path.join(SRC_ROOT, GLOB_DIR))
    .filter((f) => GLOB.test(f) && !/\.test\.tsx?$/.test(f))
    .sort()
    .map((f) => `${GLOB_DIR}/${f}`);
const files = (): string[] => [...new Set([...globbed(), ...LISTED])];

const MARKUP_SINK = /dangerouslySetInnerHTML|innerHTML|insertAdjacentHTML|outerHTML/;
// A pasted URL is shown as text: an anchor, a `href` or a call that opens it would make it a link.
const LINK_MAKER = /<a[\s>]|href=|openUrl|window\.open|location\.(href|assign)/;
// The draft is never kept: no browser storage and no preference write.
const KEEPS_DRAFT = /localStorage|sessionStorage|indexedDB|set_preference/;

// A reasoned exception, matched on file and trimmed line text; a stale entry fails, so the list cannot rot.
const LINK_ALLOWLIST: { file: string; line: string; reason: string }[] = [
  {
    file: "components/RegistrySearch.tsx",
    line: 'import { openUrl } from "@tauri-apps/plugin-opener";',
    reason: "The Registry's own listing links to its repository; the address is the Registry's answer, not the paste",
  },
  {
    file: "components/RegistrySearch.tsx",
    line: "onClick={() => openUrl(r.repository_url!).catch(() => {})}",
    reason: "Opens a listing's repository address from the Registry's reply, never text the person pasted",
  },
];

function hits(pattern: RegExp): { file: string; line: string; at: number }[] {
  const out: { file: string; line: string; at: number }[] = [];
  for (const rel of files()) {
    fs.readFileSync(path.join(SRC_ROOT, rel), "utf-8")
      .split("\n")
      .forEach((line, i) => {
        if (pattern.test(line)) out.push({ file: rel, line: line.trim(), at: i + 1 });
      });
  }
  return out;
}
const show = (h: { file: string; line: string; at: number }[]) => h.map((x) => `${x.file}:${x.at}: ${x.line}`);

describe("No markup sinks, links or storage where the Add server screen draws a paste", () => {
  it("reads every file it names, and none is empty", () => {
    for (const rel of files()) expect(fs.readFileSync(path.join(SRC_ROOT, rel), "utf-8").length, rel).toBeGreaterThan(0);
  });

  it("the glob matches the screen and its shell, and fails if it ever matches nothing", () => {
    // AddServerScreen.tsx and AddServerPane.tsx exist today; a glob that found neither is a glob that broke.
    expect(globbed()).toEqual(expect.arrayContaining(["components/AddServerPane.tsx", "components/AddServerScreen.tsx"]));
    expect(globbed().length).toBeGreaterThan(0);
  });

  it("uses no dangerouslySetInnerHTML, innerHTML, insertAdjacentHTML or outerHTML", () => {
    expect(show(hits(MARKUP_SINK))).toEqual([]);
  });

  it("makes no link out of a pasted address", () => {
    const loose = hits(LINK_MAKER).filter((h) => !LINK_ALLOWLIST.some((a) => a.file === h.file && a.line === h.line));
    expect(show(loose)).toEqual([]);
  });

  it("every link allowlist entry still matches a line", () => {
    const all = hits(LINK_MAKER);
    const stale = LINK_ALLOWLIST.filter((a) => !all.some((h) => h.file === a.file && h.line === a.line));
    expect(stale.map((a) => `${a.file}: ${a.line}`)).toEqual([]);
  });

  it("keeps the draft nowhere", () => {
    expect(show(hits(KEEPS_DRAFT))).toEqual([]);
  });
});
